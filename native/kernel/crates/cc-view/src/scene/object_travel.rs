//! Port of `src/object-travel.js` (292 lines at 251d40bb), lane screen-scene: a record's travel at a frame, from a
//! take's object track (a hinged door, a carried cup) or its route, carried down the grouping hierarchy; and
//! `objectTracksOf` of `src/domains/motion/object-tracks.js` (the tracks the installed takes hold, across the cast).
//!
//! Routes (`object.path`, object-path.js objectTransformAt) are answered by object_path.rs; the corpus holds none.

use super::character_playback::Take;
use super::js::num_or;
use super::three_object::{self as t, M4};
use cc_doc::json::Value;
use cc_doc::math;

/// One object track: whose take, its frame count, and the arrays placedTake keeps (pos, quat, world, vis).
#[derive(Debug, Clone)]
pub struct Track {
	pub frame_count: usize,
	pub pos: Option<Vec<f32>>,
	pub quat: Option<Vec<f32>>,
	/// placedTake marks every frame of a tracked record as world (`world: Uint8Array(F).fill(1)`).
	pub world: bool,
	pub vis: Option<Vec<u8>>,
}

/// domains/motion/object-tracks.js `objectTracksOf`: id -> track, a later character's take winning.
pub fn object_tracks_of(takes: &[&Take]) -> Vec<(String, Track)> {
	let mut out: Vec<(String, Track)> = Vec::new();
	for take in takes {
		for (id, track) in &take.objects {
			let entry = Track { frame_count: take.frame_count, pos: track.pos.clone(), quat: track.quat.clone(), world: track.pos.is_some(), vis: track.vis.clone() };
			match out.iter_mut().find(|(k, _)| k == id) {
				Some(slot) => slot.1 = entry,
				None => out.push((id.clone(), entry)),
			}
		}
	}
	out
}

pub struct Tracks<'a>(pub &'a [(String, Track)]);

impl<'a> Tracks<'a> {
	pub fn get(&self, id: &str) -> Option<&'a Track> {
		self.0.iter().find(|(k, _)| k == id).map(|(_, v)| v)
	}
	pub fn size(&self) -> usize {
		self.0.len()
	}
}

const DEG: f64 = math::PI / 180.0;

fn compose_record(x: f64, y: f64, z: f64, rot_x: f64, rot: f64, rot_z: f64, object: &Value, order: t::Order) -> M4 {
	let q = t::q_from_euler([rot_x * DEG, rot * DEG, rot_z * DEG], order);
	let s = [num_or(object.get("scaleX"), 1.0), num_or(object.get("scaleY"), 1.0), num_or(object.get("scaleZ"), 1.0)];
	t::compose([x, y, z], q, s)
}

/// `authoredMatrix(object)`.
pub fn authored_matrix(object: &Value) -> M4 {
	let n = |k: &str| num_or(object.get(k), 0.0);
	compose_record(n("x"), n("y"), n("z"), n("rotX"), n("rot"), n("rotZ"), object, t::Order::Xyz)
}

/// JS `travelPose(object, at)`: (rotX, rot, rotZ).
pub fn travel_pose(object: &Value, rot: Option<f64>, bank: f64, pitch: f64) -> (f64, f64, f64) {
	(num_or(object.get("rotX"), 0.0) - pitch, rot.unwrap_or_else(|| num_or(object.get("rot"), 0.0)), num_or(object.get("rotZ"), 0.0) + bank)
}

fn track_frame(track: &Track, frame: f64) -> usize {
	let r = math::round(frame);
	let r = if r.is_nan() { 0.0 } else { r };
	r.min(track.frame_count as f64 - 1.0).max(0.0) as usize
}

fn track_matrix(object: &Value, frame: f64, tracks: &Tracks) -> Option<M4> {
	let id = object.get("id").and_then(Value::as_str)?;
	let track = tracks.get(id)?;
	let (pos, quat) = (track.pos.as_ref()?, track.quat.as_ref()?);
	let f = track_frame(track, frame);
	let p = [pos[f * 3] as f64, pos[f * 3 + 1] as f64, pos[f * 3 + 2] as f64];
	let q = [quat[f * 4] as f64, quat[f * 4 + 1] as f64, quat[f * 4 + 2] as f64, quat[f * 4 + 3] as f64];
	let s = [num_or(object.get("scaleX"), 1.0), num_or(object.get("scaleY"), 1.0), num_or(object.get("scaleZ"), 1.0)];
	Some(t::compose(p, q, s))
}

fn vis_at(id: &str, frame: f64, tracks: &Tracks) -> Option<bool> {
	let track = tracks.get(id)?;
	let vis = track.vis.as_ref()?;
	Some(vis[track_frame(track, frame)] == 1)
}

fn lookup<'a>(objects: &'a [Value], id: &str) -> Option<&'a Value> {
	objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id))
}

/// JS `trackShown(id, frame, take, objects)`.
pub fn track_shown(id: &str, frame: f64, tracks: &Tracks, objects: Option<&[Value]>) -> bool {
	let own = vis_at(id, frame, tracks);
	if own == Some(false) {
		return false;
	}
	let mut driven = own == Some(true);
	if let Some(objects) = objects {
		if tracks.size() > 0 {
			let mut seen = vec![id.to_string()];
			let mut parent = lookup(objects, id).and_then(|o| o.get("parent")).and_then(Value::as_str).map(str::to_string);
			while let Some(p) = parent {
				if seen.contains(&p) {
					break;
				}
				seen.push(p.clone());
				let shown = vis_at(&p, frame, tracks);
				let only = lookup(objects, &p).and_then(|o| o.get("showOnlyInTake")).and_then(Value::as_bool) == Some(true);
				if shown == Some(false) || (shown.is_none() && only) {
					return false;
				}
				driven |= shown == Some(true);
				parent = lookup(objects, &p).and_then(|o| o.get("parent")).and_then(Value::as_str).map(str::to_string);
			}
		}
	}
	driven || objects.and_then(|o| lookup(o, id)).and_then(|o| o.get("showOnlyInTake")).and_then(Value::as_bool) != Some(true)
}

fn held(id: &str, frame: f64, tracks: &Tracks) -> bool {
	let Some(track) = tracks.get(id) else { return false };
	// hold is not written by placedTake; world is 1 on every frame of a tracked record
	let _ = track_frame(track, frame);
	track.world
}

fn own_travel_matrix(object: &Value, frame: f64, tracks: &Tracks, frame_count: f64) -> Option<M4> {
	if let Some(m) = track_matrix(object, frame, tracks) {
		return Some(m);
	}
	if object.get("path").map_or(true, Value::is_null) {
		return None;
	}
	let at = super::object_path::object_transform_at(object, frame, frame_count)?;
	let (rx, ry, rz) = travel_pose(object, at.rot, at.bank, at.pitch);
	Some(compose_record(at.x, at.y, at.z, rx, ry, rz, object, t::Order::Yxz))
}

fn ancestors_of<'a>(objects: &'a [Value], object: &Value) -> Vec<&'a Value> {
	let mut chain = Vec::new();
	let mut seen = vec![object.get("id").and_then(Value::as_str).unwrap_or("").to_string()];
	let mut parent_id = object.get("parent").and_then(Value::as_str).map(str::to_string);
	while let Some(pid) = parent_id {
		if seen.contains(&pid) {
			break;
		}
		seen.push(pid.clone());
		let Some(parent) = lookup(objects, &pid) else { break };
		if parent.get("attach").map_or(false, |a| !a.is_null() && a != &Value::Bool(false)) {
			break;
		}
		chain.push(parent);
		parent_id = parent.get("parent").and_then(Value::as_str).map(str::to_string);
	}
	chain
}

fn attached(object: &Value) -> bool {
	object.get("attach").map_or(false, |a| !matches!(a, Value::Null | Value::Bool(false)))
}
fn has_path(object: &Value) -> bool {
	object.get("path").map_or(false, |p| !matches!(p, Value::Null | Value::Bool(false)))
}

/// route-owner.js `routeOwnerFor(objects, id)` (screen-handles' module, read here for an Empty's ride): the record
/// itself when it has a route, else the first routed descendant level by level, in record order.
fn route_owner_for<'a>(objects: &'a [Value], id: &str) -> Option<&'a Value> {
	let selected = lookup(objects, id)?;
	if has_path(selected) {
		return Some(selected);
	}
	let order = |o: &Value| objects.iter().position(|x| std::ptr::eq(x, o)).unwrap_or(usize::MAX);
	let mut seen = vec![id.to_string()];
	let mut level = vec![selected];
	while !level.is_empty() {
		let mut next = Vec::new();
		let mut best: Option<&Value> = None;
		for node in &level {
			let nid = node.get("id").and_then(Value::as_str).unwrap_or("");
			for child in objects.iter().filter(|o| o.get("parent").and_then(Value::as_str) == Some(nid)) {
				let cid = child.get("id").and_then(Value::as_str).unwrap_or("").to_string();
				if seen.contains(&cid) {
					continue;
				}
				seen.push(cid);
				if !attached(child) && has_path(child) && best.map_or(true, |b| order(child) < order(b)) {
					best = Some(child);
				}
				next.push(child);
			}
		}
		if best.is_some() {
			return best;
		}
		level = next;
	}
	None
}

fn ridden<'a>(objects: &'a [Value], object: &Value) -> Option<&'a Value> {
	if has_path(object) || attached(object) || object.get("renderer").and_then(Value::as_str) != Some("empty") {
		return None;
	}
	let id = object.get("id").and_then(Value::as_str)?;
	let owner = route_owner_for(objects, id)?;
	(owner.get("id") != object.get("id")).then_some(owner)
}

/// JS `sceneObjectTravelMatrixAt(objects, id, frame, take)`.
pub fn scene_object_travel_matrix_at(objects: &[Value], id: &str, frame: f64, tracks: &Tracks, frame_count: f64) -> Option<M4> {
	let object = lookup(objects, id)?;
	if attached(object) {
		return None;
	}
	if let Some(owner) = ridden(objects, object) {
		let oid = owner.get("id").and_then(Value::as_str).unwrap_or("");
		if let Some(ride) = scene_object_carry_matrix_at(objects, oid, frame, tracks, frame_count) {
			return Some(t::mul(&ride, &authored_matrix(object)));
		}
	}
	let chain = ancestors_of(objects, object);
	let mut moved = false;
	let mut motion = t::IDENTITY;
	for ancestor in chain.iter().rev() {
		let Some(own) = own_travel_matrix(ancestor, frame, tracks, frame_count) else { continue };
		if held(ancestor.get("id").and_then(Value::as_str).unwrap_or(""), frame, tracks) {
			motion = t::IDENTITY;
		}
		motion = t::mul(&t::mul(&motion, &own), &t::invert(&authored_matrix(ancestor)));
		moved = true;
	}
	let own = own_travel_matrix(object, frame, tracks, frame_count);
	if !moved && own.is_none() {
		return None;
	}
	if let Some(own) = own {
		if held(id, frame, tracks) {
			return Some(own);
		}
	}
	Some(t::mul(&motion, &own.unwrap_or_else(|| authored_matrix(object))))
}

/// JS `sceneObjectCarryMatrixAt(objects, id, frame, take)`.
pub fn scene_object_carry_matrix_at(objects: &[Value], id: &str, frame: f64, tracks: &Tracks, frame_count: f64) -> Option<M4> {
	let object = lookup(objects, id)?;
	if attached(object) {
		return None;
	}
	let travel = scene_object_travel_matrix_at(objects, id, frame, tracks, frame_count)?;
	Some(t::mul(&travel, &t::invert(&authored_matrix(object))))
}
