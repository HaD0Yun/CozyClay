//! The document edits the gestures and keys reach (about 600 lines of JS at 251d40bb), lane screen-handles:
//! - scene-objects.js `updateSceneObject` (with the group carry: `descendantsOf`, `rigidMotionBetween`,
//!   `carryPointByMotion`, `eulerNear`, `tidy`), `removeSceneObject`, `objectFootprintBounds`, `dropToSurfacePatch`,
//!   the cutout size rules, and the id and name a duplicate takes (`freshObjectId`, the create functions' naming);
//! - domains/objects.js `changeSceneObject`, `deleteSceneObject`, `dropSelectedSceneObject`,
//!   `duplicateSelectedSceneObject`; domains/cast.js `moveCharacter` (character.update, `createCharacterEntry`'s clamps);
//!   domains/stage.js `changeKeyLight` (createKeyLight's clamps);
//! - the page's history: every document owner (objects, cast, stage) keeps its own past and future of snapshots, and
//!   app-context.js keeps the order in which entries were made, which Ctrl+Z and Ctrl+Shift+Z step (`__sceneHistory`
//!   reports the objects owner's depths).
//!
//! The document is the oracle's `{ activeSceneId, scene }`.

use super::object_patch::*;
use super::three::*;
use cc_doc::json::Value;
use cc_doc::math;

// ---------------------------------------------------------------- reading the document

pub fn objects(doc: &Value) -> &[Value] {
	doc.path(&["scene", "objects"]).and_then(Value::as_arr).unwrap_or(&[])
}
pub fn characters(doc: &Value) -> &[Value] {
	doc.path(&["scene", "stage", "characters"]).and_then(Value::as_arr).unwrap_or(&[])
}
pub fn key_light(doc: &Value) -> Option<&Value> {
	doc.path(&["scene", "stage", "keyLight"])
}
fn scene_mut(doc: &mut Value) -> &mut Value {
	if doc.get("scene").is_none() {
		doc.set("scene", Value::obj::<&str>(vec![]));
	}
	doc.get_mut("scene").unwrap()
}
pub fn set_objects(doc: &mut Value, rows: Vec<Value>) {
	scene_mut(doc).set("objects", Value::Arr(rows));
}
pub fn set_characters(doc: &mut Value, rows: Vec<Value>) {
	let scene = scene_mut(doc);
	if scene.get("stage").is_none() {
		scene.set("stage", Value::obj::<&str>(vec![]));
	}
	scene.get_mut("stage").unwrap().set("characters", Value::Arr(rows));
}
pub fn set_key_light(doc: &mut Value, light: Value) {
	let scene = scene_mut(doc);
	if scene.get("stage").is_none() {
		scene.set("stage", Value::obj::<&str>(vec![]));
	}
	scene.get_mut("stage").unwrap().set("keyLight", light);
}
pub fn id_of(row: &Value) -> Option<&str> {
	row.get("id").and_then(Value::as_str)
}
pub fn num(row: &Value, key: &str) -> Option<f64> {
	row.get(key).and_then(Value::as_f64)
}
/// `row[key] ?? fallback` read as a number.
fn num_or(row: &Value, key: &str, fallback: f64) -> f64 {
	match row.get(key) {
		None | Some(Value::Null) => fallback,
		Some(Value::Num(n)) => *n,
		Some(_) => f64::NAN,
	}
}
fn str_of<'a>(row: &'a Value, key: &str) -> Option<&'a str> {
	row.get(key).and_then(Value::as_str)
}

/// `isEffectivelyHidden(entity, objects, characters)` (object-hidden.js).
pub fn is_effectively_hidden(entity: &Value, objects: &[Value], characters: &[Value]) -> bool {
	let by_id = |id: &str| objects.iter().find(|o| id_of(o) == Some(id));
	let character_hidden = |id: &str| characters.iter().any(|c| id_of(c) == Some(id) && c.get("hidden") == Some(&Value::Bool(true)));
	let mut seen: Vec<String> = Vec::new();
	let mut current = Some(entity);
	while let Some(cur) = current {
		let mut cur = cur;
		if let Some(id) = id_of(cur) {
			if seen.iter().any(|s| s == id) {
				break;
			}
			seen.push(id.to_string());
			if let Some(stored) = by_id(id) {
				cur = stored;
			}
		}
		if cur.get("hidden") == Some(&Value::Bool(true)) {
			return true;
		}
		if let Some(cid) = cur.get("attach").and_then(|a| a.get("characterId")).and_then(Value::as_str) {
			if character_hidden(cid) {
				return true;
			}
		}
		let Some(parent) = str_of(cur, "parent") else { break };
		current = by_id(parent);
	}
	false
}

// ---------------------------------------------------------------- updateSceneObject

/// `descendantsOf(objects, id)`.
pub fn descendants_of<'a>(objects: &'a [Value], id: &str) -> Vec<&'a Value> {
	let mut out = Vec::new();
	let mut seen: Vec<String> = vec![id.to_string()];
	let mut frontier: Vec<String> = vec![id.to_string()];
	while !frontier.is_empty() {
		let mut next = Vec::new();
		for object in objects {
			let (Some(parent), Some(oid)) = (str_of(object, "parent"), id_of(object)) else { continue };
			if !parent.is_empty() && frontier.iter().any(|f| f == parent) && !seen.iter().any(|s| s == oid) {
				seen.push(oid.to_string());
				out.push(object);
				next.push(oid.to_string());
			}
		}
		frontier = next;
	}
	out
}

/// `descendantsThatTurn(objects, id)`.
fn descendants_that_turn(objects: &[Value], id: &str) -> Vec<String> {
	let mut out: Vec<String> = Vec::new();
	let mut frontier = vec![id.to_string()];
	while !frontier.is_empty() {
		let mut next = Vec::new();
		for object in objects {
			let oid = id_of(object).unwrap_or("");
			let parent = match str_of(object, "parent") {
				Some(p) if !p.is_empty() => p,
				_ => continue,
			};
			let attached = !matches!(object.get("attach"), None | Some(Value::Null) | Some(Value::Bool(false)));
			if !frontier.iter().any(|f| f == parent) || oid == id || out.iter().any(|o| o == oid) || attached {
				continue;
			}
			out.push(oid.to_string());
			next.push(oid.to_string());
		}
		frontier = next;
	}
	out
}

/// `tidy(value)`.
fn tidy(value: f64) -> f64 {
	let rounded = math::round(value * 1e9) / 1e9;
	if rounded == 0.0 {
		0.0
	} else {
		rounded
	}
}
fn tidy_angle(deg: f64) -> f64 {
	tidy(wrap_angle(tidy(deg)))
}
const DEG: f64 = math::PI / 180.0;
fn orientation_of(r: &Value) -> Q {
	quat_from_euler([num_or(r, "rotX", 0.0) * DEG, num_or(r, "rot", 0.0) * DEG, num_or(r, "rotZ", 0.0) * DEG], "XYZ")
}
/// `eulerNear(quaternion, near)`.
fn euler_near(q: Q, near: &Value) -> [f64; 3] {
	let e = euler_xyz_from_quat(q);
	let here = [num_or(near, "rotX", 0.0), num_or(near, "rot", 0.0), num_or(near, "rotZ", 0.0)];
	let c0 = [e[0] / DEG, e[1] / DEG, e[2] / DEG].map(tidy_angle);
	let c1 = [e[0] / DEG + 180.0, 180.0 - e[1] / DEG, e[2] / DEG + 180.0].map(tidy_angle);
	let distance = |t: &[f64; 3]| (0..3).fold(0.0, |sum, i| sum + wrap_angle(t[i] - here[i]).abs());
	if distance(&c1) < distance(&c0) {
		c1
	} else {
		c0
	}
}

struct Motion {
	quaternion: Q,
	m: [f64; 9],
	from: V3,
	to: V3,
}
/// `rigidMotionBetween(before, after)` (only what the carry reads).
fn rigid_motion_between(before: &Value, after: &[(String, f64)]) -> Option<Motion> {
	let a = |k: &str| after.iter().find(|(key, _)| key == k).map(|(_, v)| *v).unwrap_or(0.0);
	if num_or(before, "rotX", 0.0) == a("rotX") && num_or(before, "rot", 0.0) == a("rot") && num_or(before, "rotZ", 0.0) == a("rotZ") {
		return None;
	}
	let after_q = quat_from_euler([a("rotX") * DEG, a("rot") * DEG, a("rotZ") * DEG], "XYZ");
	let mut q = quat_mul(after_q, quat_invert(orientation_of(before)));
	if q[3] < 0.0 {
		q = [-q[0], -q[1], -q[2], -q[3]];
	}
	if q[3] > 1.0 - 1e-15 {
		return None;
	}
	let [x, y, z, w] = q;
	Some(Motion {
		quaternion: q,
		m: [
			1.0 - 2.0 * (y * y + z * z),
			2.0 * (x * y - z * w),
			2.0 * (x * z + y * w),
			2.0 * (x * y + z * w),
			1.0 - 2.0 * (x * x + z * z),
			2.0 * (y * z - x * w),
			2.0 * (x * z - y * w),
			2.0 * (y * z + x * w),
			1.0 - 2.0 * (x * x + y * y),
		],
		from: [num_or(before, "x", 0.0), num_or(before, "y", 0.0), num_or(before, "z", 0.0)],
		to: [a("x"), a("y"), a("z")],
	})
}
fn carry_point(p: V3, motion: &Motion) -> V3 {
	let m = &motion.m;
	let (dx, dy, dz) = (p[0] - motion.from[0], p[1] - motion.from[1], p[2] - motion.from[2]);
	[
		tidy(motion.to[0] + m[0] * dx + m[1] * dy + m[2] * dz),
		tidy(motion.to[1] + m[3] * dx + m[4] * dy + m[5] * dz),
		tidy(motion.to[2] + m[6] * dx + m[7] * dy + m[8] * dz),
	]
}

fn with(row: &Value, update: &[(String, Value)]) -> Value {
	let mut out = row.clone();
	for (k, v) in update {
		out.set(k, v.clone());
	}
	out
}

/// The route of a moved record, moved too (object-path.js `translateObjectPath`, screen-scene's port).
fn translate_path(path: &Value, delta: V3) -> Value {
	crate::scene::object_path::translate_object_path(&[path.clone(), Value::obj(vec![("x", Value::Num(delta[0])), ("y", Value::Num(delta[1])), ("z", Value::Num(delta[2]))])])
}

const CUTOUT_HEIGHT_MIN: f64 = 0.05;
const CUTOUT_THICKNESS: f64 = 0.02;
fn cutout_height(v: f64) -> f64 {
	CUTOUT_HEIGHT_MIN.max(v)
}
fn cutout_aspect(v: f64) -> f64 {
	clamp(v, 0.02, 50.0)
}
fn cutout_stretch(v: Option<&Value>) -> f64 {
	let n = match v {
		None => f64::NAN,
		Some(Value::Null) => 0.0,
		Some(Value::Num(n)) => *n,
		Some(_) => f64::NAN,
	};
	if n.is_finite() {
		clamp(n, 0.1, 10.0)
	} else {
		1.0
	}
}

/// `updateSceneObject(objects, id, patch)` for the patches the handles send (transform channels, a cutout's
/// width and height). Returns None when nothing changed (the JS returns the same array).
pub fn update_scene_object(objects: &[Value], id: &str, patch: &Patch) -> Option<Vec<Value>> {
	let target = objects.iter().find(|o| id_of(o) == Some(id));
	let carried: Vec<&Value> = if target.is_some() { descendants_of(objects, id) } else { vec![] };
	let mut delta = [0.0f64; 3];
	if let Some(t) = target {
		for (i, axis) in ["x", "y", "z"].iter().enumerate() {
			let Some(value) = patch_get(patch, axis) else { continue };
			if !value.is_finite() {
				continue;
			}
			delta[i] = transform_limit(axis, value).unwrap() - num_or(t, axis, f64::NAN);
		}
	}
	let moving: Vec<&str> = carried.iter().filter_map(|o| id_of(o)).collect();
	// `delta.x || delta.y || delta.z`: 0 and NaN are falsy
	let truthy = |d: f64| d != 0.0 && !d.is_nan();
	let shifts = delta.iter().any(|d| truthy(*d));
	let mut turn: Option<Motion> = None;
	let mut turning: Vec<String> = vec![];
	if let Some(t) = target {
		let attached = !matches!(t.get("attach"), None | Some(Value::Null) | Some(Value::Bool(false)));
		if !attached && !carried.is_empty() {
			let mut after: Vec<(String, f64)> = vec![
				("x".into(), num_or(t, "x", 0.0) + delta[0]),
				("y".into(), num_or(t, "y", 0.0) + delta[1]),
				("z".into(), num_or(t, "z", 0.0) + delta[2]),
			];
			for key in ["rotX", "rot", "rotZ"] {
				let v = patch_get(patch, key).unwrap_or(f64::NAN);
				after.push((key.into(), if v.is_finite() { transform_limit(key, v).unwrap() } else { num_or(t, key, 0.0) }));
			}
			turn = rigid_motion_between(t, &after);
			if turn.is_some() {
				turning = descendants_that_turn(objects, id);
			}
		}
	}
	let mut changed = false;
	let next: Vec<Value> = objects
		.iter()
		.map(|object| {
			let oid = id_of(object).unwrap_or("");
			if oid != id {
				if (!shifts && turn.is_none()) || !moving.contains(&oid) {
					return object.clone();
				}
				if let Some(motion) = turn.as_ref().filter(|_| turning.iter().any(|t| t == oid)) {
					let mut update: Vec<(String, Value)> = vec![];
					let orbit = carry_point([num_or(object, "x", f64::NAN), num_or(object, "y", f64::NAN), num_or(object, "z", f64::NAN)], motion);
					for (i, axis) in ["x", "y", "z"].iter().enumerate() {
						let bounded = transform_limit(axis, orbit[i]).unwrap();
						if bounded != num_or(object, axis, 0.0) {
							update.push((axis.to_string(), Value::Num(bounded)));
						}
					}
					let orientation = quat_mul(motion.quaternion, orientation_of(object));
					let euler = euler_near(orientation, object);
					for (i, key) in ["rotX", "rot", "rotZ"].iter().enumerate() {
						if euler[i] != num_or(object, key, 0.0) {
							update.push((key.to_string(), Value::Num(euler[i])));
						}
					}
					if let Some(path) = object.get("path").filter(|p| !p.is_null()) {
						if shifts {
							let moved = translate_path(path, delta);
							if moved.to_json() != path.to_json() {
								update.push(("path".into(), moved));
							}
						}
					}
					if update.is_empty() {
						return object.clone();
					}
					changed = true;
					return with(object, &update);
				}
				if !shifts {
					return object.clone();
				}
				let mut update: Vec<(String, Value)> = vec![];
				let mut carried_delta = [0.0; 3];
				for (i, axis) in ["x", "y", "z"].iter().enumerate() {
					if !truthy(delta[i]) {
						continue;
					}
					let own = num_or(object, axis, f64::NAN);
					let bounded = transform_limit(axis, own + delta[i]).unwrap();
					if bounded == own {
						continue;
					}
					update.push((axis.to_string(), Value::Num(bounded)));
					carried_delta[i] = bounded - own;
				}
				if let Some(path) = object.get("path").filter(|p| !p.is_null()) {
					if carried_delta.iter().any(|d| truthy(*d)) {
						update.push(("path".into(), translate_path(path, carried_delta)));
					}
				}
				if update.is_empty() {
					return object.clone();
				}
				changed = true;
				return with(object, &update);
			}
			// the target itself
			let mut update: Vec<(String, Value)> = vec![];
			for key in TRANSFORM_KEYS {
				let Some(value) = patch_get(patch, key) else { continue };
				if !value.is_finite() {
					continue;
				}
				let bounded = transform_limit(key, value).unwrap();
				if Some(bounded) == num(object, key) {
					continue;
				}
				update.push((key.to_string(), Value::Num(bounded)));
			}
			if let Some(path) = object.get("path").filter(|p| !p.is_null()) {
				if shifts {
					let moved = translate_path(path, delta);
					if moved.to_json() != path.to_json() {
						update.push(("path".into(), moved));
					}
				}
			}
			if str_of(object, "renderer") == Some("cutout") {
				let own_height = num_or(object, "height", f64::NAN);
				let own_aspect = num_or(object, "aspect", f64::NAN);
				let patched_height = patch_get(patch, "height").map(cutout_height).unwrap_or(f64::NAN);
				let height = if patched_height.is_finite() { patched_height } else { own_height };
				let patched_aspect = patch_get(patch, "aspect").map(cutout_aspect).unwrap_or(f64::NAN);
				let aspect = if patched_aspect.is_finite() { patched_aspect } else { own_aspect };
				let previous = cutout_stretch(object.get("stretch"));
				let stretch = match patch_get(patch, "width").filter(|w| w.is_finite()) {
					Some(width) => cutout_stretch(Some(&Value::Num(width / (height * aspect)))),
					None => match patch_get(patch, "stretch") {
						None => previous,
						Some(s) => cutout_stretch(Some(&Value::Num(s))),
					},
				};
				if height != own_height || aspect != own_aspect || stretch != previous {
					update.push(("height".into(), Value::Num(height)));
					update.push(("aspect".into(), Value::Num(aspect)));
					update.push(("stretch".into(), Value::Num(stretch)));
					let width = cutout_height(height) * cutout_aspect(aspect) * cutout_stretch(Some(&Value::Num(stretch)));
					update.push(("footprint".into(), Value::obj(vec![("width", Value::Num(width)), ("depth", Value::Num(CUTOUT_THICKNESS))])));
				}
			}
			if update.is_empty() {
				return object.clone();
			}
			changed = true;
			with(object, &update)
		})
		.collect();
	changed.then_some(next)
}

/// `removeSceneObject(objects, id)`.
pub fn remove_scene_object(objects: &[Value], id: &str) -> Option<Vec<Value>> {
	let next: Vec<&Value> = objects.iter().filter(|o| id_of(o) != Some(id)).collect();
	if next.len() == objects.len() {
		return None;
	}
	Some(next.into_iter().map(|o| if str_of(o, "parent") == Some(id) { with(o, &[("parent".into(), Value::Null)]) } else { o.clone() }).collect())
}

// ---------------------------------------------------------------- drop to surface (End)

/// `objectSize(object)` (object-size.js).
pub fn object_size(o: &Value) -> [f64; 3] {
	let fp = o.get("footprint");
	let fw = fp.and_then(|f| f.get("width")).map(|v| v.as_f64().unwrap_or(f64::NAN)).unwrap_or(1.0);
	let fd = fp.and_then(|f| f.get("depth")).map(|v| v.as_f64().unwrap_or(f64::NAN)).unwrap_or(1.0);
	let nul = |k: &str, d: f64| match o.get(k) {
		None | Some(Value::Null) => d,
		Some(v) => v.as_f64().unwrap_or(f64::NAN),
	};
	[fw * nul("scaleX", 1.0), nul("height", 1.0) * nul("scaleY", 1.0), fd * nul("scaleZ", 1.0)]
}
fn is_empty_object(o: &Value) -> bool {
	matches!(str_of(o, "renderer"), Some("empty") | Some("light"))
}
struct Bounds {
	min_x: f64,
	max_x: f64,
	min_z: f64,
	max_z: f64,
	base_y: f64,
	top_y: f64,
}
/// `objectFootprintBounds(object)`.
fn footprint_bounds(o: &Value) -> Bounds {
	let size = object_size(o);
	let rot = num_or(o, "rot", 0.0) * DEG;
	let (c, s) = (math::cos(rot).abs(), math::sin(rot).abs());
	let half_w = (size[0] * c + size[2] * s) / 2.0;
	let half_d = (size[0] * s + size[2] * c) / 2.0;
	let (x, z, base_y) = (num_or(o, "x", 0.0), num_or(o, "z", 0.0), num_or(o, "y", 0.0));
	Bounds { min_x: x - half_w, max_x: x + half_w, min_z: z - half_d, max_z: z + half_d, base_y, top_y: base_y + size[1] }
}
/// `dropToSurfacePatch(object, others, characters)`: the y it lands at, or None when it already rests.
pub fn drop_to_surface(object: &Value, others: &[Value], characters: &[Value]) -> Option<f64> {
	const EPS: f64 = 1e-4;
	if is_empty_object(object) {
		return None;
	}
	let me = footprint_bounds(object);
	let mut highest = 0.0f64;
	for other in others {
		if is_empty_object(other) || is_effectively_hidden(other, others, characters) {
			continue;
		}
		let b = footprint_bounds(other);
		if me.min_x >= b.max_x - EPS || b.min_x >= me.max_x - EPS {
			continue;
		}
		if me.min_z >= b.max_z - EPS || b.min_z >= me.max_z - EPS {
			continue;
		}
		if b.top_y > me.base_y + EPS {
			continue;
		}
		if b.top_y > highest {
			highest = b.top_y;
		}
	}
	if highest == me.base_y {
		None
	} else {
		Some(highest)
	}
}

// ---------------------------------------------------------------- duplicate (Ctrl/Cmd+D)

/// `freshObjectId(base, existing)`: `base`, `base-2`, ... that no row has and the document never held.
pub fn fresh_object_id(base: &str, existing: &[Value], held: &[String]) -> String {
	let has = |id: &str| existing.iter().any(|r| id_of(r) == Some(id)) || held.iter().any(|h| h == id);
	let mut id = base.to_string();
	let mut n = 2;
	while has(&id) {
		id = format!("{base}-{n}");
		n += 1;
	}
	id
}
fn fresh_name(base: &str, existing: &[Value]) -> String {
	let has = |name: &str| existing.iter().any(|r| str_of(r, "name") == Some(name));
	let mut name = base.to_string();
	let mut n = 2;
	while has(&name) {
		name = format!("{base} {n}");
		n += 1;
	}
	name
}
/// The library label a catalogue kind is named after (OBJECT_MENU_ENTRIES), or None for a kind createSceneObject
/// refuses.
fn library_label(kind: &str) -> Option<&'static str> {
	Some(match kind {
		"cube" => "Cube",
		"sphere" => "Sphere",
		"capsule" => "Capsule",
		"cylinder" => "Cylinder",
		"cone" => "Cone",
		"plane" => "Plane",
		"empty" => "Empty",
		"effect" => "Effect",
		"text" => "Text",
		"light" => "Light",
		"point-light" => "Point light",
		"spot-light" => "Spot light",
		"directional-light" => "Directional light",
		_ => return None,
	})
}
/// `duplicateSelectedSceneObject(id)`: the copy's row (appended), or None when nothing is made.
pub fn duplicate(objects: &[Value], id: &str, held: &[String]) -> Option<Value> {
	let object = objects.iter().find(|o| id_of(o) == Some(id))?;
	let renderer = str_of(object, "renderer").unwrap_or("");
	let own_name = |fallback: &str| str_of(object, "name").map(str::trim).filter(|n| !n.is_empty()).unwrap_or(fallback).to_string();
	let (kind, base) = match renderer {
		"cutout" => {
			if str_of(object, "assetId").map_or(true, str::is_empty) {
				return None;
			}
			("cutout", own_name("Cutout"))
		}
		"mesh" => {
			if str_of(object, "assetId").map_or(true, str::is_empty) {
				return None;
			}
			("mesh", own_name("Model"))
		}
		// a sculpt whose recipe does not normalize is not copied (createSculptObject's error): the shapes group's
		// recipe check decides that; a stored sculpt has a recipe that normalized when it was made
		"sculpt" => ("sculpt", own_name("Sculpt")),
		other => (other, library_label(other)?.to_string()),
	};
	let copy_id = fresh_object_id(kind, objects, held);
	let name = fresh_name(&base, objects);
	let mut placed = object.clone();
	placed.remove("made");
	placed.remove("note");
	placed.set("id", Value::str(copy_id));
	placed.set("name", Value::str(name));
	placed.set("x", Value::Num(num_or(object, "x", f64::NAN) + 0.5));
	// stampWrite: the user's command made it
	placed.set("made", Value::obj(vec![("by", Value::str("user"))]));
	Some(placed)
}

// ---------------------------------------------------------------- characters (domains/cast.js)

/// `character.position` gizmo bounds and `character.scale` limits (studio-elements.js).
pub const CHARACTER_GIZMO_XZ: f64 = 4.0;
pub const CHARACTER_SCALE_MIN: f64 = 0.2;
pub const CHARACTER_SCALE_MAX: f64 = 3.0;

/// `moveCharacter(charId, next)` through character.update: the patch merged over the row, then
/// `createCharacterEntry`'s clamps on the fields a gizmo writes. Returns the new rows, or None when nothing changed.
pub fn move_character(rows: &[Value], char_id: &str, next: &[(String, f64)]) -> Option<Vec<Value>> {
	rows.iter().find(|r| id_of(r) == Some(char_id))?;
	if next.is_empty() {
		return None;
	}
	let mut changed = false;
	let out: Vec<Value> = rows
		.iter()
		.map(|row| {
			if id_of(row) != Some(char_id) {
				return row.clone();
			}
			let mut r = row.clone();
			for (k, v) in next {
				let v = match k.as_str() {
					"x" | "z" => clamp(finite_or(*v, 0.0), -POS_LIMIT, POS_LIMIT),
					"y" => clamp(finite_or(*v, 0.0), 0.0, POS_LIMIT),
					"rot" => wrap_angle(finite_or(*v, 0.0)),
					"scale" => {
						if v.is_finite() && *v > 0.0 {
							CHARACTER_SCALE_MIN.max(CHARACTER_SCALE_MAX.min(*v))
						} else {
							1.0
						}
					}
					_ => *v,
				};
				if r.get(k) != Some(&Value::Num(v)) {
					changed = true;
				}
				r.set(k, Value::Num(v));
			}
			r
		})
		.collect();
	changed.then_some(out)
}
fn finite_or(v: f64, d: f64) -> f64 {
	if v.is_finite() {
		v
	} else {
		d
	}
}

/// The active character's route mirrored into the shot document (domains/cast.js `syncLayer`, read back by the shot
/// owner's `waypoints`): a selection switch to `char_id` loads that character's layer. Returns true when the
/// document changed.
pub fn load_character_layer(doc: &mut Value, char_id: &str) -> bool {
	let Some(row) = characters(doc).iter().find(|r| id_of(r) == Some(char_id)) else { return false };
	let points: Vec<Value> = row
		.path(&["layer", "waypoints"])
		.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.map(|w| {
			let pick = |k: &str| w.get(k).cloned().unwrap_or(Value::Null);
			Value::obj(vec![("id", pick("id")), ("frame", pick("frame")), ("x", pick("x")), ("z", pick("z")), ("heading", pick("heading"))])
		})
		.collect();
	let Some(shot) = doc.get_mut("scene").and_then(|s| s.get_mut("shotDocument")) else { return false };
	let next = Value::Arr(points);
	if shot.get("waypoints") == Some(&next) {
		return false;
	}
	shot.set("waypoints", next);
	true
}

// ---------------------------------------------------------------- key light (domains/stage.js)

/// `stage.keyLight.*` limits (studio-elements.js) and createKeyLight's defaults.
fn key_light_field(axis: &str, v: Option<&Value>) -> f64 {
	let (min, max, d): (f64, f64, f64) = match axis {
		"x" => (-30.0, 30.0, 6.0),
		"y" => (0.5, 30.0, 9.0),
		"z" => (-30.0, 30.0, 4.0),
		"intensity" => (0.0, 4.0, 0.9),
		_ => (0.0, 1.0, 0.0),
	};
	match v {
		Some(Value::Num(n)) if n.is_finite() => min.max(max.min(*n)),
		_ => d,
	}
}
/// `changeKeyLight(gesture, patch)`: the key light with `patch` (x, y, z) over it, through createKeyLight's clamps.
pub fn change_key_light(doc: &mut Value, patch: &[(String, f64)]) -> bool {
	let current = key_light(doc).cloned().unwrap_or(Value::Null);
	let mut merged = current.clone();
	if merged.is_null() {
		merged = Value::obj::<&str>(vec![]);
	}
	for (k, v) in patch {
		merged.set(k, Value::Num(*v));
	}
	let mut next = Value::obj::<&str>(vec![]);
	for axis in ["x", "y", "z", "intensity", "warmth"] {
		next.set(axis, Value::Num(key_light_field(axis, merged.get(axis))));
	}
	next.set("color", match merged.get("color") {
		Some(Value::Str(s)) if s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()) => Value::Str(s.clone()),
		_ => Value::Null,
	});
	if next == current {
		return false;
	}
	set_key_light(doc, next);
	true
}

// ---------------------------------------------------------------- the page's history

/// A document owner with its own history (document-store.js): the objects, the cast, the stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
	Objects,
	Cast,
	Stage,
}

/// The snapshot an owner keeps of the document: its slice.
pub fn slice(doc: &Value, owner: Owner) -> Value {
	match owner {
		Owner::Objects => Value::Arr(objects(doc).to_vec()),
		Owner::Cast => Value::Arr(characters(doc).to_vec()),
		Owner::Stage => key_light(doc).cloned().unwrap_or(Value::Null),
	}
}
pub fn put_slice(doc: &mut Value, owner: Owner, value: Value) {
	match owner {
		Owner::Objects => set_objects(doc, value.as_arr().map(<[Value]>::to_vec).unwrap_or_default()),
		Owner::Cast => set_characters(doc, value.as_arr().map(<[Value]>::to_vec).unwrap_or_default()),
		Owner::Stage => set_key_light(doc, value),
	}
}

/// One owner's history: snapshots before the present (`past`) and after it (`future`). A `Value::Null` snapshot is
/// one a seeded state only counts (its document is not known).
#[derive(Debug, Clone, Default)]
pub struct OwnerHistory {
	pub past: Vec<Value>,
	pub future: Vec<Value>,
	/// The open transaction: the slice when it began.
	pub open: Option<Value>,
}
