//! App.jsx's framing moves (lines 1483-1518: `frameWorldTarget`, `wholeSceneFrame`, `frameAll`), the F key's
//! targets (App.jsx onKeyDown: the selected object through `frameSelection` of domains/objects.js:594, the key
//! light, a character), and where CameraGlide (stage-canvas-rigs.jsx) leaves the editor camera when its 260 ms
//! glide ends. With the shot camera shown (look-through) the JS cuts instead of gliding; the end state is the same
//! camera pose by another sum, ported below. Also the two helpers they read: object-hidden.js
//! `isEffectivelyHidden` and shot-subjects.js `shotSubjects`, and figure.js `bodyScale` of the launched look.

use super::controls::{aim_at, forward_from, set_rotation};
use super::three_math::{js_max, Vector3};
use super::EditorEye;
use cc_doc::json::Value;
use cc_doc::math;

/// figure.js `lookBody()` of the launched look (scene/figure.rs: the process's COZYCLAY_FIGURE, or what the page
/// handed over with `view.launch`): the cube look (DEFAULT_LOOK, what a launch naming no figure draws) is 0.943 of the
/// rig's body; every other look 1.
pub fn launched_look_body() -> f64 {
	crate::scene::figure::look_body(crate::scene::figure::launched().as_deref())
}

/// figure.js `bodyScale(character)`: the row's scale times the launched look's body for a character of the look rig
/// `x-bot-tpose` (per-model code in the JS, ported as it is: rules 1, 2), times 1 for any other model.
pub fn body_scale(character: &Value) -> f64 {
	body_scale_in(character, launched_look_body())
}

/// `bodyScale(character, look)` with the look's body given.
pub fn body_scale_in(character: &Value, look_body: f64) -> f64 {
	let scale = character.get("scale").and_then(Value::as_f64).filter(|s| s.is_finite()).unwrap_or(1.0);
	scale * if character.get("model").and_then(Value::as_str) == Some("x-bot-tpose") { look_body } else { 1.0 }
}

/// object-hidden.js `isEffectivelyHidden(entity, objects, characters)`.
pub fn is_effectively_hidden(entity: &Value, objects: &[Value], characters: &[Value]) -> bool {
	if !matches!(entity, Value::Obj(_)) {
		return false;
	}
	let by_id = |id: &str| objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id));
	let character_hidden = |id: &str| characters.iter().any(|c| c.get("id").and_then(Value::as_str) == Some(id) && c.get("hidden") == Some(&Value::Bool(true)));
	let mut seen: Vec<String> = Vec::new();
	let mut current = Some(entity);
	while let Some(mut cur) = current {
		if !matches!(cur, Value::Obj(_)) {
			break;
		}
		if let Some(id) = cur.get("id").and_then(Value::as_str) {
			if seen.iter().any(|s| s == id) {
				break;
			}
			seen.push(id.to_string());
			if let Some(o) = by_id(id) {
				cur = o;
			}
		}
		if cur.get("hidden") == Some(&Value::Bool(true)) {
			return true;
		}
		if let Some(cid) = cur.path(&["attach", "characterId"]).and_then(Value::as_str) {
			if character_hidden(cid) {
				return true;
			}
		}
		let Some(parent) = cur.get("parent").and_then(Value::as_str) else { break };
		current = by_id(parent);
	}
	false
}

/// shot-subjects.js `shotSubjects(shot, characters, activeId, objects)`: the named visible cast, each once.
pub fn shot_subjects<'a>(shot: Option<&Value>, characters: &'a [Value], active_id: Option<&str>, objects: &[Value]) -> Vec<&'a Value> {
	let visible: Vec<&Value> = characters.iter().filter(|c| !is_effectively_hidden(c, objects, characters)).collect();
	let named: Vec<String> = match shot.and_then(|s| s.get("subjectIds")).and_then(Value::as_arr).filter(|ids| !ids.is_empty()) {
		Some(ids) => ids.iter().map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_json())).collect(),
		None => active_id.map(|id| vec![id.to_string()]).unwrap_or_default(),
	};
	let mut unique: Vec<String> = Vec::new();
	for id in named {
		if !unique.contains(&id) {
			unique.push(id);
		}
	}
	unique.iter().filter_map(|id| visible.iter().find(|c| c.get("id").and_then(Value::as_str) == Some(id.as_str())).copied()).collect()
}

/// Where CameraGlide leaves the editor camera: the glide from the current pose to `position` aimed at `target`, at
/// its end (t = 1, eased = 1): position `from + (to - from) * 1`, yaw `from + dYaw` with dYaw wrapped into
/// [-PI, PI], pitch `from + dPitch`.
pub fn glide_end(eye: &mut EditorEye, position: Vector3, target: Vector3) {
	let from_pos = Vector3::from_arr(eye.cam.position);
	let (yaw, pitch) = aim_at(position, target);
	let (from_yaw, from_pitch) = (eye.yaw, eye.pitch);
	let mut d_yaw = yaw - from_yaw;
	while d_yaw > math::PI {
		d_yaw -= 2.0 * math::PI;
	}
	while d_yaw < -math::PI {
		d_yaw += 2.0 * math::PI;
	}
	let d_pitch = pitch - from_pitch;
	let eased = 1.0;
	eye.cam.position = Vector3::lerp_vectors(from_pos, position, eased).to_arr();
	eye.yaw = from_yaw + d_yaw * eased;
	eye.pitch = from_pitch + d_pitch * eased;
	set_rotation(&mut eye.cam, eye.pitch, eye.yaw, 0.0);
}

/// App.jsx `frameWorldTarget(target, reach)` on the editor view: the glide's goal, `reach * 2.4 + 0.6` back along
/// the view direction, at least 0.3 m up.
pub fn frame_world_target(eye: &mut EditorEye, target: Vector3, reach: f64) {
	let distance = reach * 2.4 + 0.6;
	let back = forward_from(eye.yaw, eye.pitch).multiply_scalar(-distance);
	let position = Vector3::new(target.x + back.x, js_max(target.y + back.y, 0.3), target.z + back.z);
	glide_end(eye, position, target);
}

fn num(v: &Value, k: &str) -> f64 {
	v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn num_or(v: &Value, k: &str, d: f64) -> f64 {
	match v.get(k) {
		None | Some(Value::Null) => d,
		Some(x) => x.as_f64().unwrap_or(f64::NAN),
	}
}

/// App.jsx `wholeSceneFrame()` without an installed motion clip: the middle of the cast and the visible objects and
/// a radius that holds them. (With a clip, `clipFrame(lowvis.clip)` frames the clip's bounds; the clip is not in the
/// document, so that branch needs the session's clip and is not taken here.)
pub fn whole_scene_frame(scene: &Value) -> (Vector3, f64) {
	let characters = scene.path(&["stage", "characters"]).and_then(Value::as_arr).unwrap_or(&[]);
	let objects = scene.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
	let mut rows: Vec<(f64, f64, f64, f64)> = Vec::new();
	for c in characters {
		let s = body_scale(c);
		rows.push((num(c, "x"), num_or(c, "y", 0.0) + 0.9 * s, num(c, "z"), s));
	}
	for o in objects.iter().filter(|o| !is_effectively_hidden(o, objects, characters)) {
		let height = num_or(o, "height", 1.0);
		let fp = o.get("footprint").filter(|f| !f.is_null());
		let width = fp.map_or(1.0, |f| num_or(f, "width", 1.0));
		let depth = fp.map_or(1.0, |f| num_or(f, "depth", 1.0));
		rows.push((num(o, "x"), num_or(o, "y", 0.0) + height / 2.0, num(o, "z"), js_max(js_max(height, width), depth) / 2.0));
	}
	if rows.is_empty() {
		return (Vector3::new(0.0, 1.0, 0.0), 2.0);
	}
	let n = rows.len() as f64;
	let mut t = Vector3::default();
	for r in &rows {
		t = Vector3::new(t.x + r.0 / n, t.y + r.1 / n, t.z + r.2 / n);
	}
	let mut radius = 1.0;
	for r in &rows {
		radius = js_max(radius, math::hypot3(r.0 - t.x, r.1 - t.y, r.2 - t.z) + r.3);
	}
	(t, radius)
}

/// What a framing move frames (`frame_to`'s `what`): `"all"` (Home: `frameAll`), a hierarchy id (F: `object:<id>`
/// through `frameSelection`, `light`, `character:<id>`), or `{ target: { x, y, z }, reach }` (`frameWorldTarget`).
pub fn frame_to(eye: &mut EditorEye, doc: &Value, what: &Value) {
	frame_to_with(eye, doc, what, &crate::scene::object_size)
}

/// `frame_to` with the object sizes from `size_of` (scene-objects.js `objectSize`).
pub fn frame_to_with(eye: &mut EditorEye, doc: &Value, what: &Value, size_of: &dyn Fn(&Value) -> Value) {
	let scene = doc.get("scene").unwrap_or(&Value::Null);
	if let Some(t) = what.get("target") {
		let target = Vector3::new(num(t, "x"), num(t, "y"), num(t, "z"));
		let reach = what.get("reach").or(what.get("distance")).and_then(Value::as_f64).unwrap_or(f64::NAN);
		return frame_world_target(eye, target, reach);
	}
	let Some(id) = what.as_str() else { return };
	if id == "all" {
		let (target, radius) = whole_scene_frame(scene);
		return frame_world_target(eye, target, radius);
	}
	if let Some(object_id) = id.strip_prefix("object:") {
		// domains/objects.js frameSelection: the object's middle, reach its largest side (at least 0.5)
		let objects = scene.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
		let Some(object) = objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(object_id)) else { return };
		let size = size_of(object);
		let (w, h, d) = (num(&size, "width"), num(&size, "height"), num(&size, "depth"));
		let target = Vector3::new(num(object, "x"), num_or(object, "y", 0.0) + h / 2.0, num(object, "z"));
		return frame_world_target(eye, target, js_max(js_max(js_max(w, h), d), 0.5));
	}
	if id == "light" {
		let Some(k) = scene.path(&["stage", "keyLight"]) else { return };
		return frame_world_target(eye, Vector3::new(num(k, "x"), num(k, "y"), num(k, "z")), 0.8);
	}
	if let Some(raw) = id.strip_prefix("character:") {
		let char_id = raw.replace("%2E", ".");
		let characters = scene.path(&["stage", "characters"]).and_then(Value::as_arr).unwrap_or(&[]);
		if let Some(c) = characters.iter().find(|c| c.get("id").and_then(Value::as_str) == Some(char_id.as_str())) {
			frame_world_target(eye, Vector3::new(num(c, "x"), 1.0, num(c, "z")), 1.8);
		}
	}
}
