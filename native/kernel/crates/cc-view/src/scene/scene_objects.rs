//! Port of `src/scene-objects.js` (1281 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Part ported here: kinds, sizes, defaults and the draw of a record; the gizmo patches (translatePatch, rotatePatch, scalePatch, screenRotatePatch, wrapAngle) are screen-handles' handles/object_patch.rs.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;
use cc_doc::math;
use super::js::{finite, num_or, nullish};
use super::three_object::{self as t};

/// JS `createSceneObject`.
pub fn create_scene_object(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js createSceneObject")
}

/// JS `createCutoutObject`.
pub fn create_cutout_object(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js createCutoutObject")
}

/// JS `duplicateCutoutOptions`.
pub fn duplicate_cutout_options(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js duplicateCutoutOptions")
}

/// JS `createMeshObject`.
pub fn create_mesh_object(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js createMeshObject")
}

/// JS `duplicateMeshOptions`.
pub fn duplicate_mesh_options(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js duplicateMeshOptions")
}

/// JS `createSculptObject`.
pub fn create_sculpt_object(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js createSculptObject")
}

/// JS `duplicateSculptOptions`.
pub fn duplicate_sculpt_options(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js duplicateSculptOptions")
}

/// JS `objectPatchFields`.
pub fn object_patch_fields(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js objectPatchFields")
}

/// JS `groupUnderNewEmpty`.
pub fn group_under_new_empty(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js groupUnderNewEmpty")
}

/// JS `normalizeSceneObject`.
pub fn normalize_scene_object(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js normalizeSceneObject")
}

/// JS `serializeScene`.
pub fn serialize_scene(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js serializeScene")
}

/// JS `loadScene`.
pub fn load_scene(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js loadScene")
}

/// JS `translatePatch`.
pub fn translate_patch(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js translatePatch")
}

/// JS `rotatePatch`.
pub fn rotate_patch(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js rotatePatch")
}

/// JS `scalePatch`.
pub fn scale_patch(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js scalePatch")
}

/// JS `screenRotatePatch`.
pub fn screen_rotate_patch(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js screenRotatePatch")
}

/// JS `DEFAULT_SCENE_OBJECTS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn default_scene_objects() -> Value {
	todo!("screen-scene: src/scene-objects.js DEFAULT_SCENE_OBJECTS")
}

/// JS `SCENE_STORAGE_KEY` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn scene_storage_key() -> Value {
	todo!("screen-scene: src/scene-objects.js SCENE_STORAGE_KEY")
}

/// JS `SCENE_QUARANTINE_KEY` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn scene_quarantine_key() -> Value {
	todo!("screen-scene: src/scene-objects.js SCENE_QUARANTINE_KEY")
}

/// JS `SCENE_VERSION`.
pub const SCENE_VERSION: f64 = 1.0;

/// JS `OBJECT_LIBRARY` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn object_library() -> Value {
	todo!("screen-scene: src/scene-objects.js OBJECT_LIBRARY")
}

/// JS `CUTOUT_THICKNESS`.
pub const CUTOUT_THICKNESS: f64 = 0.02;

/// JS `CUTOUT_DEFAULT_HEIGHT`.
pub const CUTOUT_DEFAULT_HEIGHT: f64 = 1.8;

/// JS `EMPTY_MARKER_SIZE`.
pub const EMPTY_MARKER_SIZE: f64 = 0.3;

/// JS `OBJECT_MENU_ENTRIES` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn object_menu_entries() -> Value {
	todo!("screen-scene: src/scene-objects.js OBJECT_MENU_ENTRIES")
}

/// JS `OBJECT_COLORS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn object_colors() -> Value {
	todo!("screen-scene: src/scene-objects.js OBJECT_COLORS")
}

/// JS `normalizeObjectColor`.
pub fn normalize_object_color(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js normalizeObjectColor")
}

/// JS `rememberObjectColor`.
pub fn remember_object_color(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js rememberObjectColor")
}

/// JS `readStoredObjectColors`.
pub fn read_stored_object_colors(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js readStoredObjectColors")
}

/// JS `writeStoredObjectColors`.
pub fn write_stored_object_colors(_args: &[Value]) -> Value {
	todo!("screen-scene: src/scene-objects.js writeStoredObjectColors")
}


// ---------------------------------------------------------------------------------------------------------------
// Ported: the record functions the draw and the editing lanes read (typed over the JS records as JSON values).

pub const EMPTY_KIND: &str = "empty";
pub const SCULPT_KIND: &str = "sculpt";
pub const MESH_KIND: &str = "mesh";
pub const CUTOUT_KIND: &str = "cutout";
pub const LIGHT_KIND: &str = "light";
pub const TEXT_KIND: &str = "text";
const DEG: f64 = math::PI / 180.0;
const TRANSLATE_SNAP: f64 = 0.05;
/// studio-elements.js object.position / rotation / scale limits (WORLD: the room scale).
const POSITION_MIN: [f64; 3] = [-super::world_scale::WORLD.position, 0.0, -super::world_scale::WORLD.position];
const POSITION_MAX: [f64; 3] = [super::world_scale::WORLD.position, super::world_scale::WORLD.position, super::world_scale::WORLD.position];
const SCALE_MIN: f64 = 0.01;
const SCALE_MAX: f64 = super::world_scale::WORLD.scale;
/// JS `SCENE_ATTACH_BONES`.
pub const SCENE_ATTACH_BONES: [&str; 15] = ["hips", "spine", "chest", "neck", "head", "leftShoulder", "leftElbow", "leftHand", "rightShoulder", "rightElbow", "rightHand", "leftKnee", "leftFoot", "rightKnee", "rightFoot"];

fn clamp(v: f64, min: f64, max: f64) -> f64 {
	max.min(min.max(v))
}
fn id_of(o: &Value) -> Option<&str> {
	o.get("id").and_then(Value::as_str)
}
fn renderer(o: &Value) -> Option<&str> {
	o.get("renderer").and_then(Value::as_str)
}

/// JS `wrapAngle(deg)`: folded into -180..180 (the rotation envelope).
pub fn wrap_angle(deg: f64) -> f64 {
	let (min, span) = (-180.0, 360.0);
	(((deg - min) % span) + span) % span + min
}
fn tidy(value: f64) -> f64 {
	let r = math::round(value * 1e9) / 1e9;
	if r == 0.0 {
		0.0
	} else {
		r
	}
}
/// JS `tidyAngle(deg)`.
pub fn tidy_angle(deg: f64) -> f64 {
	tidy(wrap_angle(tidy(deg)))
}
/// JS `Number(value.toFixed(4))`.
fn fixed4(v: f64) -> f64 {
	format!("{v:.4}").parse().unwrap_or(v)
}
fn snap_to(value: f64, step: f64) -> f64 {
	fixed4(if step > 0.0 { math::round(value / step) * step } else { value })
}

/// TRANSFORM_LIMITS[key](value), or None for a key that is not a transform channel.
pub fn transform_limit(key: &str, value: f64) -> Option<f64> {
	Some(match key {
		"x" => clamp(value, POSITION_MIN[0], POSITION_MAX[0]),
		"y" => clamp(value, POSITION_MIN[1], POSITION_MAX[1]),
		"z" => clamp(value, POSITION_MIN[2], POSITION_MAX[2]),
		"rot" | "rotX" | "rotZ" => wrap_angle(value),
		"scaleX" | "scaleY" | "scaleZ" => clamp(value, SCALE_MIN, SCALE_MAX),
		_ => return None,
	})
}
const TRANSFORM_KEYS: [&str; 9] = ["x", "y", "z", "rot", "rotX", "rotZ", "scaleX", "scaleY", "scaleZ"];

/// JS `isEmptyObject(object)`.
pub fn is_empty_object(object: &Value) -> bool {
	matches!(renderer(object), Some(EMPTY_KIND) | Some(LIGHT_KIND))
}

/// The library entry's (supportY, height) of a kind (objectLibraryEntry).
fn entry_height(kind: Option<&str>) -> Option<f64> {
	Some(match kind? {
		"cube" | "sphere" | "cylinder" | "cone" | "sculpt" => 1.0,
		"capsule" => 1.4,
		"plane" | "empty" | "effect" | "light" | "point-light" | "spot-light" | "directional-light" => 0.0,
		"cutout" => 1.8,
		"mesh" => 1.0,
		"text" => 0.3,
		_ => return None,
	})
}

/// JS `supportHeightForObject(object)`.
pub fn support_height_for_object(object: &Value) -> f64 {
	if !matches!(object, Value::Obj(_)) {
		return 0.0;
	}
	let pick = nullish(object.get("supportY")).or(nullish(object.get("height")));
	let local = match pick {
		Some(v) => super::js::to_number(v),
		None => entry_height(renderer(object)).unwrap_or(f64::NAN),
	};
	if local.is_finite() {
		local
	} else {
		0.0
	}
}

/// JS `cutoutFootprint(height, aspect, stretch)`: (width, depth).
pub fn cutout_footprint(height: f64, aspect: f64, stretch: f64) -> (f64, f64) {
	let s = if stretch.is_finite() { clamp(stretch, 0.1, 10.0) } else { 1.0 };
	(height.max(0.05) * clamp(aspect, 0.02, 50.0) * s, CUTOUT_THICKNESS)
}

/// JS `sceneObjectHierarchyId(id)` / `sceneObjectIdFromHierarchy(hierarchyId)`.
pub fn scene_object_hierarchy_id(id: &str) -> String {
	format!("object:{id}")
}
pub fn scene_object_id_from_hierarchy(hierarchy_id: &str) -> Option<&str> {
	hierarchy_id.strip_prefix("object:")
}

/// JS `descendantsOf(objects, id)`: in breadth order, record order within a level.
pub fn descendants_of<'a>(objects: &'a [Value], id: &str) -> Vec<&'a Value> {
	let mut out = Vec::new();
	let mut seen = vec![id.to_string()];
	let mut frontier = vec![id.to_string()];
	while !frontier.is_empty() {
		let mut next = Vec::new();
		for o in objects {
			let parent = o.get("parent").and_then(Value::as_str);
			let oid = id_of(o).unwrap_or("").to_string();
			if parent.map_or(false, |p| !p.is_empty() && frontier.iter().any(|f| f == p)) && !seen.contains(&oid) {
				seen.push(oid.clone());
				out.push(o);
				next.push(oid);
			}
		}
		frontier = next;
	}
	out
}

fn rot3(o: &Value) -> [f64; 3] {
	[num_or(o.get("rotX"), 0.0), num_or(o.get("rot"), 0.0), num_or(o.get("rotZ"), 0.0)]
}
fn orientation_of(o: &Value) -> t::Q {
	let r = rot3(o);
	t::q_from_euler([r[0] * DEG, r[1] * DEG, r[2] * DEG], t::Order::Xyz)
}
/// Euler.setFromQuaternion(q, "XYZ"): radians.
fn euler_xyz(q: t::Q) -> [f64; 3] {
	let m = t::compose([0.0; 3], q, [1.0; 3]);
	let (m11, m12, m13) = (m[0], m[4], m[8]);
	let (m22, m23) = (m[5], m[9]);
	let (m32, m33) = (m[6], m[10]);
	let c = clamp(m13, -1.0, 1.0);
	// Math.asin
	let y = math::atan2(c, math::sqrt((1.0 - c) * (1.0 + c)));
	if m13.abs() < 0.9999999 {
		[math::atan2(-m23, m33), y, math::atan2(-m12, m11)]
	} else {
		[math::atan2(m32, m22), y, 0.0]
	}
}
fn euler_near(q: t::Q, near: &Value) -> [f64; 3] {
	let e = euler_xyz(q);
	let here = rot3(near);
	let c0 = [e[0] / DEG, e[1] / DEG, e[2] / DEG].map(tidy_angle);
	let c1 = [e[0] / DEG + 180.0, 180.0 - e[1] / DEG, e[2] / DEG + 180.0].map(tidy_angle);
	let distance = |tr: &[f64; 3]| tr.iter().enumerate().fold(0.0, |s, (i, v)| s + wrap_angle(v - here[i]).abs());
	if distance(&c1) < distance(&c0) {
		c1
	} else {
		c0
	}
}

/// What `rigidMotionBetween` answers.
#[derive(Debug, Clone)]
pub struct RigidMotion {
	pub quaternion: t::Q,
	/// Row-major 3 x 3 of the turn.
	pub matrix: [f64; 9],
	pub yaw: f64,
	pub from: [f64; 3],
	pub to: [f64; 3],
}

/// JS `rigidMotionBetween(before, after)`.
pub fn rigid_motion_between(before: &Value, after: &Value) -> Option<RigidMotion> {
	if rot3(before) == rot3(after) {
		return None;
	}
	let mut q = t::q_mul(orientation_of(after), t::q_invert(orientation_of(before)));
	if q[3] < 0.0 {
		q = [-q[0], -q[1], -q[2], -q[3]];
	}
	if q[3] > 1.0 - 1e-15 {
		return None;
	}
	let [x, y, z, w] = q;
	let p = |o: &Value| [num_or(o.get("x"), 0.0), num_or(o.get("y"), 0.0), num_or(o.get("z"), 0.0)];
	Some(RigidMotion {
		quaternion: q,
		matrix: [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w), 2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w), 2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
		yaw: tidy_angle((2.0 * math::atan2(y, w)) / DEG),
		from: p(before),
		to: p(after),
	})
}

/// JS `carryPointByMotion(point, motion)`.
pub fn carry_point_by_motion(point: [f64; 3], m: &RigidMotion) -> [f64; 3] {
	let (dx, dy, dz) = (point[0] - m.from[0], point[1] - m.from[1], point[2] - m.from[2]);
	let r = &m.matrix;
	[tidy(m.to[0] + r[0] * dx + r[1] * dy + r[2] * dz), tidy(m.to[1] + r[3] * dx + r[4] * dy + r[5] * dz), tidy(m.to[2] + r[6] * dx + r[7] * dy + r[8] * dz)]
}

fn descendants_that_turn(objects: &[Value], id: &str) -> Vec<String> {
	let mut out: Vec<String> = Vec::new();
	let mut frontier = vec![id.to_string()];
	while !frontier.is_empty() {
		let mut next = Vec::new();
		for o in objects {
			let oid = id_of(o).unwrap_or("").to_string();
			let parent = o.get("parent").and_then(Value::as_str).filter(|p| !p.is_empty());
			if parent.map_or(true, |p| !frontier.iter().any(|f| f == p)) || oid == id || out.contains(&oid) || o.get("attach").map_or(false, |a| !a.is_null() && a != &Value::Bool(false)) {
				continue;
			}
			out.push(oid.clone());
			next.push(oid);
		}
		frontier = next;
	}
	out
}

/// objectOpacity(value): a missing value (undefined) is NaN, so 1.
fn object_opacity(v: Option<&Value>) -> f64 {
	let n = v.map_or(f64::NAN, super::js::to_number);
	if n.is_finite() {
		n.max(0.05).min(1.0)
	} else {
		1.0
	}
}

fn path_value(p: &super::object_path::ObjectPath) -> Value {
	let num = Value::Num;
	let timing = p.timing.as_ref().map_or(Value::Null, |tm| {
		Value::obj(vec![
			("cuts", Value::Arr(tm.cuts.iter().map(|(t, d)| Value::obj(vec![("t", num(*t)), ("d", num(*d))])).collect())),
			("envelopes", Value::Arr(tm.envelopes.iter().map(|e| Value::Arr(e.iter().map(|v| num(*v)).collect())).collect())),
		])
	});
	Value::obj(vec![
		("points", Value::Arr(p.points.iter().map(|q| Value::obj(vec![("x", num(q.x)), ("y", num(q.y)), ("z", num(q.z))])).collect())),
		("marks", Value::Arr(p.marks.iter().map(|m| Value::obj(vec![("t", num(m.t)), ("bank", num(m.bank)), ("pitch", num(m.pitch))])).collect())),
		("timing", timing),
		("speed", num(p.speed)),
		("faceTravel", Value::Bool(p.face_travel)),
		("loop", Value::Bool(p.r#loop)),
		("extend", Value::Bool(p.extend)),
	])
}
fn translated_path(path: &Value, d: [f64; 3]) -> Value {
	super::object_path::translate_object_path(path, d[0], d[1], d[2]).map_or(Value::Null, |p| path_value(&p))
}

/// JS `updateSceneObject(objects, id, patch)`: the records after the patch (the same list when nothing changed:
/// None). Children ride a move and a turn of their parent. The look, grasp, text and sculpt-recipe parts of a patch
/// are other groups' modules (object-look.js, text-record.js, sculpt-recipe.js) and are not applied here: a patch
/// that carries one is refused with that reason.
pub fn update_scene_object(objects: &[Value], id: &str, patch: &Value) -> Result<Option<Vec<Value>>, String> {
	for key in ["recipe", "text", "grasp", "material", "finish", "light", "glow", "lookPreset"] {
		if patch.get(key).is_some() {
			return Err(format!("updateSceneObject: the {key} part of a patch is not ported (its module is another group's)"));
		}
	}
	let mut changed = false;
	let target = objects.iter().find(|o| id_of(o) == Some(id));
	let carried: Vec<String> = target.map(|_| descendants_of(objects, id).iter().filter_map(|o| id_of(o).map(str::to_string)).collect()).unwrap_or_default();
	let mut delta = [0.0f64; 3];
	if let Some(target) = target {
		for (k, axis) in ["x", "y", "z"].iter().enumerate() {
			let Some(v) = patch.get(axis) else { continue };
			let value = super::js::to_number(v);
			if !value.is_finite() {
				continue;
			}
			delta[k] = transform_limit(axis, value).unwrap() - target.get(axis).map_or(f64::NAN, super::js::to_number);
		}
	}
	let shifts = delta[0] != 0.0 || delta[1] != 0.0 || delta[2] != 0.0;
	let mut turn: Option<RigidMotion> = None;
	let mut turning: Vec<String> = Vec::new();
	if let Some(target) = target {
		let attached = target.get("attach").map_or(false, |a| !a.is_null() && a != &Value::Bool(false));
		if !attached && !carried.is_empty() {
			let mut after = Value::obj(vec![
				("x", Value::Num(num_or(target.get("x"), 0.0) + delta[0])),
				("y", Value::Num(num_or(target.get("y"), 0.0) + delta[1])),
				("z", Value::Num(num_or(target.get("z"), 0.0) + delta[2])),
			]);
			for key in ["rotX", "rot", "rotZ"] {
				let value = patch.get(key).map_or(f64::NAN, super::js::to_number);
				after.set(key, Value::Num(if value.is_finite() { transform_limit(key, value).unwrap() } else { num_or(target.get(key), 0.0) }));
			}
			turn = rigid_motion_between(target, &after);
			if turn.is_some() {
				turning = descendants_that_turn(objects, id);
			}
		}
	}
	let num = |o: &Value, k: &str| o.get(k).map_or(f64::NAN, super::js::to_number);
	let mut next = Vec::with_capacity(objects.len());
	for object in objects {
		let oid = id_of(object).unwrap_or("");
		if oid != id {
			if (!shifts && turn.is_none()) || !carried.iter().any(|c| c == oid) {
				next.push(object.clone());
				continue;
			}
			if let Some(turn) = &turn {
				if turning.iter().any(|c| c == oid) {
					let mut update: Vec<(&str, Value)> = Vec::new();
					let orbit = carry_point_by_motion([num(object, "x"), num(object, "y"), num(object, "z")], turn);
					for (k, axis) in ["x", "y", "z"].iter().enumerate() {
						let bounded = transform_limit(axis, orbit[k]).unwrap();
						if bounded != num_or(object.get(axis), 0.0) {
							update.push((axis, Value::Num(bounded)));
						}
					}
					let euler = euler_near(t::q_mul(turn.quaternion, orientation_of(object)), object);
					for (k, key) in ["rotX", "rot", "rotZ"].iter().enumerate() {
						if euler[k] != num_or(object.get(key), 0.0) {
							update.push((key, Value::Num(euler[k])));
						}
					}
					if let Some(path) = nullish(object.get("path")) {
						if shifts {
							let moved = translated_path(path, delta);
							if moved.to_json() != path.to_json() {
								update.push(("path", moved));
							}
						}
					}
					if update.is_empty() {
						next.push(object.clone());
						continue;
					}
					changed = true;
					let mut o = object.clone();
					for (k, v) in update {
						o.set(k, v);
					}
					next.push(o);
					continue;
				}
			}
			if !shifts {
				next.push(object.clone());
				continue;
			}
			let mut o = object.clone();
			let mut carried_delta = [0.0; 3];
			let mut any = false;
			for (k, axis) in ["x", "y", "z"].iter().enumerate() {
				if delta[k] == 0.0 {
					continue;
				}
				let cur = num(object, axis);
				let bounded = transform_limit(axis, cur + delta[k]).unwrap();
				if bounded == cur {
					continue;
				}
				o.set(axis, Value::Num(bounded));
				carried_delta[k] = bounded - cur;
				any = true;
			}
			if let Some(path) = nullish(object.get("path")) {
				if carried_delta.iter().any(|d| *d != 0.0) {
					o.set("path", translated_path(path, carried_delta));
					any = true;
				}
			}
			if any {
				changed = true;
			}
			next.push(if any { o } else { object.clone() });
			continue;
		}
		let mut o = object.clone();
		let mut any = false;
		for key in TRANSFORM_KEYS {
			let Some(v) = patch.get(key) else { continue };
			let value = super::js::to_number(v);
			if !value.is_finite() {
				continue;
			}
			let bounded = transform_limit(key, value).unwrap();
			if object.get(key) == Some(&Value::Num(bounded)) {
				continue;
			}
			o.set(key, Value::Num(bounded));
			any = true;
		}
		for key in ["name", "color"] {
			if let Some(Value::Str(v)) = patch.get(key) {
				if !v.is_empty() && object.get(key).and_then(Value::as_str) != Some(v) {
					o.set(key, Value::str(v.clone()));
					any = true;
				}
			}
		}
		if let Some(Value::Bool(h)) = patch.get("hidden") {
			if *h != (object.get("hidden") == Some(&Value::Bool(true))) {
				o.set("hidden", Value::Bool(*h));
				any = true;
			}
		}
		if let Some(v) = patch.get("opacity") {
			if super::js::to_number(v).is_finite() {
				let opacity = object_opacity(Some(v));
				if opacity != object_opacity(object.get("opacity")) {
					o.set("opacity", Value::Num(opacity));
					any = true;
				}
			}
		}
		if let Some(p) = patch.get("path") {
			let next_path = if p.is_null() { Value::Null } else { super::object_path::create_object_path(p).map_or(Value::Null, |q| path_value(&q)) };
			if next_path.to_json() != object.get("path").cloned().unwrap_or(Value::Null).to_json() {
				o.set("path", next_path);
				any = true;
			}
		} else if let Some(path) = nullish(object.get("path")) {
			if shifts {
				let moved = translated_path(path, delta);
				if moved.to_json() != path.to_json() {
					o.set("path", moved);
					any = true;
				}
			}
		}
		if renderer(object) == Some(CUTOUT_KIND) || renderer(object) == Some(MESH_KIND) {
			for key in ["assetId", "sourceAssetId", "matteAssetId", "matteScale", "height", "aspect", "width", "stretch", "clay"] {
				if patch.get(key).is_some() {
					return Err(format!("updateSceneObject: the {key} of a cutout or mesh record is not ported"));
				}
			}
		}
		if any {
			changed = true;
		}
		next.push(if any { o } else { object.clone() });
	}
	Ok(changed.then_some(next))
}

/// JS `setSceneObjectParent(objects, id, parentId)`: None when nothing changes or the parent is refused.
pub fn set_scene_object_parent(objects: &[Value], id: &str, parent_id: Option<&str>) -> Option<Vec<Value>> {
	if Some(id) == parent_id {
		return None;
	}
	if let Some(p) = parent_id {
		if !objects.iter().any(|o| id_of(o) == Some(p)) || descendants_of(objects, id).iter().any(|o| id_of(o) == Some(p)) {
			return None;
		}
	}
	let mut changed = false;
	let next: Vec<Value> = objects
		.iter()
		.map(|o| {
			if id_of(o) != Some(id) {
				return o.clone();
			}
			let parent = parent_id.map_or(Value::Null, Value::str);
			let clears_attach = parent_id.is_some() && nullish(o.get("attach")).is_some();
			if nullish(o.get("parent")).cloned().unwrap_or(Value::Null) == parent && !clears_attach {
				return o.clone();
			}
			changed = true;
			let mut n = o.clone();
			n.set("parent", parent);
			if clears_attach {
				n.set("attach", Value::Null);
			}
			n
		})
		.collect();
	changed.then_some(next)
}

/// JS `setSceneObjectAttach(objects, id, attach)`.
pub fn set_scene_object_attach(objects: &[Value], id: &str, attach: &Value) -> Option<Vec<Value>> {
	// normalizeSceneAttach
	let next_attach = match attach {
		Value::Null => Value::Null,
		Value::Obj(_) => {
			let character = attach.get("characterId").and_then(Value::as_str).filter(|c| !c.is_empty())?;
			match attach.get("bone") {
				None | Some(Value::Null) => Value::obj(vec![("characterId", Value::str(character)), ("bone", Value::Null)]),
				Some(Value::Str(b)) if SCENE_ATTACH_BONES.contains(&b.as_str()) => Value::obj(vec![("characterId", Value::str(character)), ("bone", Value::str(b.clone()))]),
				_ => return None,
			}
		}
		_ => return None,
	};
	if !objects.iter().any(|o| id_of(o) == Some(id)) {
		return None;
	}
	let mut changed = false;
	let mapped: Vec<Value> = objects
		.iter()
		.map(|o| {
			if id_of(o) != Some(id) {
				return o.clone();
			}
			let current = nullish(o.get("attach")).cloned().unwrap_or(Value::Null);
			let mut n = o.clone();
			if next_attach.is_null() {
				if current.is_null() {
					return o.clone();
				}
				changed = true;
				n.set("attach", Value::Null);
				return n;
			}
			let same = !current.is_null() && current.get("characterId") == next_attach.get("characterId") && nullish(current.get("bone")).cloned().unwrap_or(Value::Null) == next_attach.get("bone").cloned().unwrap_or(Value::Null);
			let clears_parent = nullish(o.get("parent")).is_some();
			if same && !clears_parent {
				return o.clone();
			}
			changed = true;
			n.set("attach", next_attach.clone());
			if clears_parent {
				n.set("parent", Value::Null);
			}
			n
		})
		.collect();
	changed.then_some(mapped)
}

/// JS `removeSceneObject(objects, id)`.
pub fn remove_scene_object(objects: &[Value], id: &str) -> Option<Vec<Value>> {
	let kept: Vec<&Value> = objects.iter().filter(|o| id_of(o) != Some(id)).collect();
	if kept.len() == objects.len() {
		return None;
	}
	Some(
		kept.into_iter()
			.map(|o| {
				if o.get("parent").and_then(Value::as_str) == Some(id) {
					let mut n = o.clone();
					n.set("parent", Value::Null);
					n
				} else {
					o.clone()
				}
			})
			.collect(),
	)
}

/// JS `objectFootprintBounds(object)`: (minX, maxX, minZ, maxZ, baseY, topY).
pub fn object_footprint_bounds(object: &Value) -> [f64; 6] {
	let size = super::js::object_size(object);
	let rot = num_or(object.get("rot"), 0.0) * DEG;
	let (c, s) = (math::cos(rot).abs(), math::sin(rot).abs());
	let half_w = (size[0] * c + size[2] * s) / 2.0;
	let half_d = (size[0] * s + size[2] * c) / 2.0;
	let (x, z, base) = (num_or(object.get("x"), 0.0), num_or(object.get("z"), 0.0), num_or(object.get("y"), 0.0));
	[x - half_w, x + half_w, z - half_d, z + half_d, base, base + size[1]]
}

/// JS `dropToSurfacePatch(object, others, characters)`: the new y, or None.
pub fn drop_to_surface_patch(object: &Value, others: &[Value], characters: &[Value]) -> Option<f64> {
	const EPS: f64 = 1e-4;
	if is_empty_object(object) {
		return None;
	}
	let me = object_footprint_bounds(object);
	let mut highest = 0.0;
	for other in others {
		if is_empty_object(other) || super::props::is_effectively_hidden(other, others, characters) {
			continue;
		}
		let b = object_footprint_bounds(other);
		if me[0] >= b[1] - EPS || b[0] >= me[1] - EPS || me[2] >= b[3] - EPS || b[2] >= me[3] - EPS || b[5] > me[4] + EPS {
			continue;
		}
		if b[5] > highest {
			highest = b[5];
		}
	}
	(highest != me[4]).then_some(highest)
}

/// JS `placementInFront(cameraPos, yaw, distance)`: (x, z).
pub fn placement_in_front(camera: [f64; 3], yaw: f64, distance: f64) -> (f64, f64) {
	let x = camera[0] - math::sin(yaw) * distance;
	let z = camera[2] - math::cos(yaw) * distance;
	(snap_to(transform_limit("x", x).unwrap(), TRANSLATE_SNAP), snap_to(transform_limit("z", z).unwrap(), TRANSLATE_SNAP))
}

/// JS `isEffectivelyHidden` (re-exported by scene-objects.js from object-hidden.js).
pub fn is_effectively_hidden(entity: &Value, objects: &[Value], characters: &[Value]) -> bool {
	super::props::is_effectively_hidden(entity, objects, characters)
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::oracle::{diff, read_json};

	/// Seeded transform patches on the corpus documents against the JS updateSceneObject (tools/update-ref.mjs in
	/// the lane notes), when the file is given.
	#[test]
	fn updates_as_the_js() {
		let Ok(path) = std::env::var("CC_VIEW_UPDATE_REF") else { return };
		let cases = read_json(std::path::Path::new(&path));
		let (mut n, mut same) = (0, 0);
		for c in cases.as_arr().unwrap() {
			let objects = c.get("objects").and_then(Value::as_arr).unwrap();
			let id = c.get("id").and_then(Value::as_str).unwrap();
			let got = update_scene_object(objects, id, c.get("patch").unwrap()).unwrap().map_or(Value::Null, Value::Arr);
			n += 1;
			match diff(c.get("next").unwrap(), &got, id, 1e-9) {
				None => same += 1,
				Some(d) => println!("{d:?}"),
			}
		}
		println!("updates: {same} of {n} the same");
		assert_eq!(same, n);
	}
}
