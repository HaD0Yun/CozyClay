//! `src/object-travel.js` whole, over a take as the page holds it (lane tr-camera): `{ frameCount, fps, objectTracks }`
//! with each object track's channels (`pos`, `quat`, `vis`, `lvl`, `hold`, `world`, `frameCount`), answered for the
//! page's readers through `view.camera` (camera/tr_camera.rs). The functions keep the JS names and order.
//! object_travel.rs is the kernel view's reading of the same file over the installed takes (no lvl, hold or fps).

use super::js::num_or;
use super::object_path::object_transform_at_fps;
use super::three_object::{self as t, M4};
use crate::camera::three_math::{Euler, EulerOrder, Matrix4, Quaternion};
use crate::handles::route_owner::route_owner_for;
use cc_doc::json::Value;
use cc_doc::math;

const DEG: f64 = math::PI / 180.0;

/// One object track of a compiled take (typed arrays as numbers).
#[derive(Debug, Clone, Default)]
pub struct PageTrack {
	pub frame_count: f64,
	pub pos: Option<Vec<f64>>,
	pub quat: Option<Vec<f64>>,
	pub vis: Option<Vec<f64>>,
	pub lvl: Option<Vec<f64>>,
	pub hold: Option<Vec<f64>>,
	pub world: Option<Vec<f64>>,
}

fn numbers(v: Option<&Value>) -> Option<Vec<f64>> {
	match v? {
		Value::Arr(items) => Some(items.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()),
		Value::Obj(fields) => {
			// a typed array that went through JSON.stringify as { "0": .., "1": .. }
			let mut out = vec![f64::NAN; fields.len()];
			for (k, x) in fields {
				if let Ok(i) = k.parse::<usize>() {
					if i < out.len() {
						out[i] = x.as_f64().unwrap_or(f64::NAN);
					}
				}
			}
			Some(out)
		}
		_ => None,
	}
}

impl PageTrack {
	pub fn from_value(v: &Value) -> PageTrack {
		PageTrack {
			frame_count: v.get("frameCount").and_then(Value::as_f64).unwrap_or(f64::NAN),
			pos: numbers(v.get("pos")),
			quat: numbers(v.get("quat")),
			vis: numbers(v.get("vis")),
			lvl: numbers(v.get("lvl")),
			hold: numbers(v.get("hold")),
			world: numbers(v.get("world")),
		}
	}
}

/// The take: its timeline (`frameCount`, `fps`, read by objectTransformAt) and its object tracks by id.
#[derive(Debug, Clone, Default)]
pub struct PageTake {
	pub frame_count: f64,
	pub fps: f64,
	pub tracks: Vec<(String, PageTrack)>,
}

impl PageTake {
	/// `{ frameCount, fps, objectTracks: { id: track } | [[id, track]] }`.
	pub fn from_value(v: Option<&Value>) -> PageTake {
		let Some(v) = v else { return PageTake { frame_count: f64::NAN, fps: f64::NAN, tracks: Vec::new() } };
		PageTake {
			frame_count: v.get("frameCount").and_then(Value::as_f64).unwrap_or(f64::NAN),
			fps: v.get("fps").and_then(Value::as_f64).unwrap_or(f64::NAN),
			tracks: tracks_of(v.get("objectTracks")),
		}
	}
	fn get(&self, id: &str) -> Option<&PageTrack> {
		self.tracks.iter().find(|(k, _)| k == id).map(|(_, t)| t)
	}
}

/// An `objectTracks` value: an object by id or a list of `[id, track]` (a Map's entries).
pub fn tracks_of(v: Option<&Value>) -> Vec<(String, PageTrack)> {
	match v {
		Some(Value::Obj(fields)) => fields.iter().map(|(k, x)| (k.clone(), PageTrack::from_value(x))).collect(),
		Some(Value::Arr(items)) => items
			.iter()
			.filter_map(|e| {
				let pair = e.as_arr()?;
				Some((pair.first()?.as_str()?.to_string(), PageTrack::from_value(pair.get(1)?)))
			})
			.collect(),
		_ => Vec::new(),
	}
}

fn compose(x: f64, y: f64, z: f64, rot_x: f64, rot: f64, rot_z: f64, object: &Value, order: t::Order) -> M4 {
	let q = t::q_from_euler([rot_x * DEG, rot * DEG, rot_z * DEG], order);
	let s = [num_or(object.get("scaleX"), 1.0), num_or(object.get("scaleY"), 1.0), num_or(object.get("scaleZ"), 1.0)];
	t::compose([x, y, z], q, s)
}

fn authored_matrix(object: &Value) -> M4 {
	let n = |k: &str| num_or(object.get(k), 0.0);
	compose(n("x"), n("y"), n("z"), n("rotX"), n("rot"), n("rotZ"), object, t::Order::Xyz)
}

/// What objectTransformAt answers: x, y, z, rot (null unless the record faces its travel), bank, pitch.
pub type At = super::object_path::At;

/// JS `travelPose(object, at)`: { rotX, rot, rotZ }.
pub fn travel_pose(object: &Value, rot: Option<f64>, bank: Option<f64>, pitch: Option<f64>) -> (f64, f64, f64) {
	(
		num_or(object.get("rotX"), 0.0) - pitch.unwrap_or(0.0),
		rot.or_else(|| object.get("rot").filter(|v| !v.is_null()).map(super::js::to_number)).unwrap_or(0.0),
		num_or(object.get("rotZ"), 0.0) + bank.unwrap_or(0.0),
	)
}

fn track_frame(track: &PageTrack, frame: f64) -> usize {
	let r = math::round(frame);
	let r = if r.is_nan() || r == 0.0 { 0.0 } else { r };
	let v = (track.frame_count - 1.0).min(r).max(0.0);
	if v.is_nan() {
		0
	} else {
		v as usize
	}
}

fn at(arr: &[f64], i: usize) -> f64 {
	arr.get(i).copied().unwrap_or(f64::NAN)
}

fn track_matrix(object: &Value, frame: f64, take: &PageTake) -> Option<M4> {
	let track = take.get(object.get("id").and_then(Value::as_str)?)?;
	let pos = track.pos.as_ref()?;
	let quat = track.quat.as_deref().unwrap_or(&[]);
	let f = track_frame(track, frame);
	let p = [at(pos, f * 3), at(pos, f * 3 + 1), at(pos, f * 3 + 2)];
	let q = [at(quat, f * 4), at(quat, f * 4 + 1), at(quat, f * 4 + 2), at(quat, f * 4 + 3)];
	let s = [num_or(object.get("scaleX"), 1.0), num_or(object.get("scaleY"), 1.0), num_or(object.get("scaleZ"), 1.0)];
	Some(t::compose(p, q, s))
}

fn vis_at(id: &str, frame: f64, take: &PageTake) -> Option<bool> {
	let track = take.get(id)?;
	let vis = track.vis.as_ref()?;
	Some(at(vis, track_frame(track, frame)) == 1.0)
}

fn lookup<'a>(objects: &'a [Value], id: &str) -> Option<&'a Value> {
	objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id))
}

fn parent_of(objects: &[Value], id: &str) -> Option<String> {
	lookup(objects, id).and_then(|o| o.get("parent")).and_then(Value::as_str).map(str::to_string)
}

/// JS `trackShown(id, frame, take, objects)`.
pub fn track_shown(id: &str, frame: f64, take: &PageTake, objects: Option<&[Value]>) -> bool {
	let own = vis_at(id, frame, take);
	if own == Some(false) {
		return false;
	}
	let mut driven = own == Some(true);
	if let Some(objects) = objects {
		if !take.tracks.is_empty() {
			let mut seen = vec![id.to_string()];
			let mut parent = parent_of(objects, id);
			while let Some(p) = parent {
				if seen.contains(&p) {
					break;
				}
				seen.push(p.clone());
				let shown = vis_at(&p, frame, take);
				let only = lookup(objects, &p).and_then(|o| o.get("showOnlyInTake")) == Some(&Value::Bool(true));
				if shown == Some(false) || (shown.is_none() && only) {
					return false;
				}
				driven |= shown == Some(true);
				parent = parent_of(objects, &p);
			}
		}
	}
	driven || objects.and_then(|o| lookup(o, id)).and_then(|o| o.get("showOnlyInTake")) != Some(&Value::Bool(true))
}

/// JS `trackLevel(id, frame, take)`: the lvl track's value clamped to 0..4, else 1.
pub fn track_level(id: &str, frame: f64, take: &PageTake) -> f64 {
	let value = match take.get(id) {
		Some(track) => match &track.lvl {
			Some(lvl) => at(lvl, track_frame(track, frame)),
			None => 1.0,
		},
		None => 1.0,
	};
	if value.is_finite() {
		4f64.min(0f64.max(value))
	} else {
		1.0
	}
}

fn held(id: &str, frame: f64, take: &PageTake) -> bool {
	let Some(track) = take.get(id) else { return false };
	let f = track_frame(track, frame);
	track.hold.as_ref().is_some_and(|h| at(h, f) == 1.0) || track.world.as_ref().is_some_and(|w| at(w, f) == 1.0)
}

fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) | Some(Value::Bool(false)) => false,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		_ => true,
	}
}

/// JS `objectTransformAt(object, frame, take)` with the take's timeline.
pub fn transform_at(object: &Value, frame: f64, take: &PageTake) -> Option<At> {
	object_transform_at_fps(object, frame, take.frame_count, take.fps)
}

fn own_travel_matrix(object: &Value, frame: f64, take: &PageTake) -> Option<M4> {
	if let Some(m) = track_matrix(object, frame, take) {
		return Some(m);
	}
	if !truthy(object.get("path")) {
		return None;
	}
	let a = transform_at(object, frame, take)?;
	let (rx, ry, rz) = travel_pose(object, a.rot, Some(a.bank), Some(a.pitch));
	Some(compose(a.x, a.y, a.z, rx, ry, rz, object, t::Order::Yxz))
}

fn ancestors_of<'a>(objects: &'a [Value], object: &Value) -> Vec<&'a Value> {
	let mut chain = Vec::new();
	let mut seen = vec![object.get("id").and_then(Value::as_str).unwrap_or("").to_string()];
	let mut parent_id = object.get("parent").and_then(Value::as_str).map(str::to_string);
	while let Some(pid) = parent_id.filter(|p| !p.is_empty()) {
		if seen.contains(&pid) {
			break;
		}
		seen.push(pid.clone());
		let Some(parent) = lookup(objects, &pid) else { break };
		if truthy(parent.get("attach")) {
			break;
		}
		chain.push(parent);
		parent_id = parent.get("parent").and_then(Value::as_str).map(str::to_string);
	}
	chain
}

/// The routed descendant an Empty rides (scene-objects.js EMPTY_KIND is "empty").
fn ridden<'a>(objects: &'a [Value], object: &Value) -> Option<&'a Value> {
	if truthy(object.get("path")) || truthy(object.get("attach")) || object.get("renderer").and_then(Value::as_str) != Some("empty") {
		return None;
	}
	let id = object.get("id").and_then(Value::as_str);
	let owner = &objects[route_owner_for(objects, id)?];
	(!std::ptr::eq(owner, object) && owner.get("id") != object.get("id")).then_some(owner)
}

/// JS `sceneObjectTravelMatrixAt(objects, id, frame, take)`.
pub fn scene_object_travel_matrix_at(objects: &[Value], id: &str, frame: f64, take: &PageTake) -> Option<M4> {
	let object = lookup(objects, id)?;
	if truthy(object.get("attach")) {
		return None;
	}
	if let Some(owner) = ridden(objects, object) {
		let oid = owner.get("id").and_then(Value::as_str).unwrap_or("");
		if let Some(ride) = scene_object_carry_matrix_at(objects, oid, frame, take) {
			return Some(t::mul(&ride, &authored_matrix(object)));
		}
	}
	let chain = ancestors_of(objects, object);
	let mut moved = false;
	let mut motion = t::IDENTITY;
	for ancestor in chain.iter().rev() {
		let Some(own) = own_travel_matrix(ancestor, frame, take) else { continue };
		if held(ancestor.get("id").and_then(Value::as_str).unwrap_or(""), frame, take) {
			motion = t::IDENTITY;
		}
		motion = t::mul(&t::mul(&motion, &own), &t::invert(&authored_matrix(ancestor)));
		moved = true;
	}
	let own = own_travel_matrix(object, frame, take);
	if !moved && own.is_none() {
		return None;
	}
	if let Some(own) = own {
		if held(id, frame, take) {
			return Some(own);
		}
	}
	Some(t::mul(&motion, &own.unwrap_or_else(|| authored_matrix(object))))
}

/// JS `sceneObjectCarryMatrixAt(objects, id, frame, take)`.
pub fn scene_object_carry_matrix_at(objects: &[Value], id: &str, frame: f64, take: &PageTake) -> Option<M4> {
	let object = lookup(objects, id)?;
	if truthy(object.get("attach")) {
		return None;
	}
	let travel = scene_object_travel_matrix_at(objects, id, frame, take)?;
	Some(t::mul(&travel, &t::invert(&authored_matrix(object))))
}

/// JS `carriedPointAt(objects, objectId, point, frame, take)`: None when the point comes back unchanged.
pub fn carried_point_at(objects: &[Value], object_id: Option<&str>, point: &Value, frame: f64, take: &PageTake) -> Option<Value> {
	let object_id = object_id.filter(|s| !s.is_empty())?;
	if !truthy(Some(point)) {
		return None;
	}
	let carry = scene_object_carry_matrix_at(objects, object_id, frame, take)?;
	let n = |k: &str| point.get(k).map(super::js::to_number).unwrap_or(f64::NAN);
	let y = match point.get("y") {
		None | Some(Value::Null) => 0.0,
		Some(v) => super::js::to_number(v),
	};
	let p = t::apply_m4([n("x"), y, n("z")], &carry);
	Some(if point.get("y").is_none() {
		Value::obj(vec![("x", Value::Num(p[0])), ("z", Value::Num(p[2]))])
	} else {
		Value::obj(vec![("x", Value::Num(p[0])), ("y", Value::Num(p[1])), ("z", Value::Num(p[2]))])
	})
}

fn wrap_degrees(value: f64) -> f64 {
	let wrapped = (((value + 180.0) % 360.0) + 360.0) % 360.0 - 180.0;
	if wrapped == -180.0 {
		180.0
	} else {
		wrapped
	}
}

/// `{ ...object, key: value }` in JS's key order: a present key keeps its place, a new one goes last.
fn with(object: &Value, fields: &[(&str, f64)]) -> Value {
	let mut out = object.clone();
	for (k, v) in fields {
		out.set(k, Value::Num(*v));
	}
	out
}

fn record_at(object: &Value, pose: &M4) -> Value {
	let (position, q, _) = t::decompose(pose);
	let mut fields = vec![("x", position[0]), ("y", position[1]), ("z", position[2])];
	let zero = |k: &str| num_or(object.get(k), 0.0) == 0.0;
	if zero("rotX") && zero("rotZ") && q[0].abs() < 1e-9 && q[2].abs() < 1e-9 {
		fields.push(("rot", wrap_degrees((2.0 * math::atan2(q[1], q[3])) / DEG)));
	} else {
		let e = Euler::from_quaternion(Quaternion::from_arr(q), EulerOrder::XYZ);
		fields.push(("rotX", e.x / DEG));
		fields.push(("rot", e.y / DEG));
		fields.push(("rotZ", e.z / DEG));
	}
	with(object, &fields)
}

fn tracked(take: &PageTake, record: &Value) -> bool {
	record.get("id").and_then(Value::as_str).and_then(|id| take.get(id)).is_some_and(|t| t.pos.is_some())
}

fn placed_at(objects: &[Value], object: &Value, frame: f64, take: &PageTake) -> Option<Value> {
	if truthy(object.get("attach"))
		|| (!tracked(take, object) && !ancestors_of(objects, object).iter().any(|a| truthy(a.get("path")) || tracked(take, a)) && ridden(objects, object).is_none())
	{
		let a = transform_at(object, frame, take)?;
		let zero = |k: &str| num_or(object.get(k), 0.0) == 0.0;
		if a.bank == 0.0 && a.pitch == 0.0 && zero("rotX") && zero("rotZ") {
			let mut out = with(object, &[("x", a.x), ("y", a.y), ("z", a.z)]);
			match a.rot {
				Some(r) => out.set("rot", Value::Num(r)),
				// `rot: at.rot ?? object.rot`: undefined (no key in JSON) when the record has none
				None => match object.get("rot") {
					Some(rot) => {
						let rot = rot.clone();
						out.set("rot", rot)
					}
					None => {}
				},
			}
			return Some(out);
		}
		let (rx, ry, rz) = travel_pose(object, a.rot, Some(a.bank), Some(a.pitch));
		return Some(record_at(object, &compose(a.x, a.y, a.z, rx, ry, rz, object, t::Order::Yxz)));
	}
	let id = object.get("id").and_then(Value::as_str).unwrap_or("");
	let m = scene_object_travel_matrix_at(objects, id, frame, take)?;
	Some(record_at(object, &m))
}

/// JS `sceneObjectsAt(objects, frame, take)`: None when nothing moves (the list comes back as it is); else each record
/// as it stands, or None for one left as it is (the caller keeps its own object), with `hidden: true` where the take
/// hides it.
pub fn scene_objects_at(objects: &[Value], frame: f64, take: &PageTake) -> Option<Vec<Option<Value>>> {
	let has_track = |o: &Value| o.get("id").and_then(Value::as_str).is_some_and(|id| take.get(id).is_some());
	if !objects.iter().any(|o| truthy(o.get("path")) || truthy(o.get("showOnlyInTake")) || has_track(o)) {
		return None;
	}
	Some(
		objects
			.iter()
			.map(|object| {
				let placed = placed_at(objects, object, frame, take);
				let record = placed.as_ref().unwrap_or(object);
				let id = record.get("id").and_then(Value::as_str).unwrap_or("");
				if track_shown(id, frame, take, Some(objects)) {
					placed
				} else {
					let mut out = record.clone();
					out.set("hidden", Value::Bool(true));
					Some(out)
				}
			})
			.collect(),
	)
}

/// A matrix as three's `elements` (column-major).
pub fn matrix_value(m: &M4) -> Value {
	Value::Arr(m.iter().map(|x| Value::Num(*x)).collect())
}

#[allow(dead_code)]
fn _uses(_: Matrix4) {}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json;

	fn take(text: &str) -> PageTake {
		PageTake::from_value(Some(&json::parse(text).unwrap()))
	}

	#[test]
	fn level_clamps_and_defaults() {
		let tk = take(r#"{"frameCount":3,"fps":24,"objectTracks":{"a":{"frameCount":3,"lvl":[0,7,-1]}}}"#);
		assert_eq!(track_level("a", 0.0, &tk), 0.0);
		assert_eq!(track_level("a", 1.0, &tk), 4.0);
		assert_eq!(track_level("a", 2.0, &tk), 0.0);
		assert_eq!(track_level("a", 9.0, &tk), 0.0);
		assert_eq!(track_level("b", 0.0, &tk), 1.0);
	}

	#[test]
	fn shown_follows_vis_and_groups() {
		let tk = take(r#"{"objectTracks":{"g":{"frameCount":2,"vis":[0,1]}}}"#);
		let objects = json::parse(r#"[{"id":"g"},{"id":"c","parent":"g"},{"id":"k","showOnlyInTake":true}]"#).unwrap();
		let list = objects.as_arr().unwrap();
		assert!(!track_shown("c", 0.0, &tk, Some(list)));
		assert!(track_shown("c", 1.0, &tk, Some(list)));
		assert!(!track_shown("k", 0.0, &tk, Some(list)));
		assert!(track_shown("c", 0.0, &tk, None));
	}

	#[test]
	fn a_tracked_parent_carries_its_child() {
		// the parent moves +1 in x on frame 1; the child authored at x=2 rides along
		let tk = take(r#"{"objectTracks":{"p":{"frameCount":2,"pos":[0,0,0,1,0,0],"quat":[0,0,0,1,0,0,0,1]}}}"#);
		let objects = json::parse(r#"[{"id":"p","x":0,"y":0,"z":0},{"id":"c","parent":"p","x":2,"y":0,"z":0}]"#).unwrap();
		let list = objects.as_arr().unwrap();
		let m = scene_object_travel_matrix_at(list, "c", 1.0, &tk).unwrap();
		assert!((m[12] - 3.0).abs() < 1e-12);
		let p = carried_point_at(list, Some("p"), &json::parse(r#"{"x":1,"z":0}"#).unwrap(), 1.0, &tk).unwrap();
		assert_eq!(p.to_json(), r#"{"x":2,"z":0}"#);
		let at = scene_objects_at(list, 1.0, &tk).unwrap();
		let c = at[1].as_ref().unwrap();
		assert_eq!(c.get("x").and_then(Value::as_f64), Some(3.0));
		assert_eq!(c.get("rot").and_then(Value::as_f64), Some(0.0));
	}

	#[test]
	fn nothing_moves_answers_none() {
		let objects = json::parse(r#"[{"id":"a","x":1}]"#).unwrap();
		assert!(scene_objects_at(objects.as_arr().unwrap(), 0.0, &PageTake::default()).is_none());
	}
}
