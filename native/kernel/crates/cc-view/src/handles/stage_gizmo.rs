//! Port of `src/stage-gizmo.js` (70 lines at 251d40bb), lane screen-handles: where the selected cast member's gizmo
//! stands (`characterGizmoView`) and the object shape the gizmo is handed for it (`characterGizmoObject`). The JS is
//! the specification (PORT-screen.md). `playbackSceneWithTrack`, `followCameraActive` and `updateShotMetrics` are
//! the shot rig's (screen-camera) and React state plumbing; they are not part of the handles.

use super::edits::{id_of, num};
use cc_doc::json::Value;
use cc_doc::math;

/// The rig every look is drawn over (figure.js LOOK_RIG).
pub const LOOK_RIG: &str = "x-bot-tpose";
/// The launch look's body as a share of the rig's own (figure.js `lookBody()`): BODY.cube, the body of DEFAULT_LOOK
/// (a launch with no COZYCLAY_FIGURE, as the measure's). Any other look's body is 1 (BODY has only cube).
/// JOIN NOTE: a launch that names another look (or "block") is the page lane's to pass in; this is the default's.
pub const LOOK_BODY: f64 = 0.943;

/// figure.js `bodyScale(character)`.
pub fn body_scale(model: Option<&str>, scale: Option<f64>) -> f64 {
	let s = scale.filter(|s| s.is_finite()).unwrap_or(1.0);
	s * if model == Some(LOOK_RIG) { LOOK_BODY } else { 1.0 }
}

/// `characterGizmoView(...)`'s answer.
#[derive(Debug, Clone)]
pub struct GizmoView {
	pub position: [f64; 3],
	/// `rot` as the placement answers it (a number, or absent).
	pub rot: Option<f64>,
	pub offset: [f64; 2],
}

/// root-path.js `placementAt(character, frame, { takeRoot })`: through the scene bridge (screen-scene's port).
fn placement_at(entry: &Value, frame: u32, take_root: Option<Value>) -> Value {
	super::scene_bridge::placement_at(entry, frame, take_root.filter(|t| !t.is_null()))
}

/// `takeBodyOffset(clip, frame, rotDeg, scale)`.
fn take_body_offset(clip: &Value, frame: u32, rot_deg: f64, scale: f64) -> [f64; 2] {
	let n = clip.get("frames").and_then(Value::as_f64).filter(|f| f.is_finite()).unwrap_or(0.0);
	let Some(hips) = clip.get("hips").and_then(Value::as_arr) else { return [0.0, 0.0] };
	if n < 1.0 {
		return [0.0, 0.0];
	}
	let f = 0f64.max((n - 1.0).min(math::round(frame as f64))) as usize;
	let at = |i: usize| hips.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN);
	let (hx, hz, a) = (at(f * 3) * scale, at(f * 3 + 2) * scale, (rot_deg * math::PI) / 180.0);
	if !hx.is_finite() || !hz.is_finite() {
		return [0.0, 0.0];
	}
	[hx * math::cos(a) + hz * math::sin(a), -hx * math::sin(a) + hz * math::cos(a)]
}

/// `characterGizmoView({ selected, characters, activeId, motion, frame })`. `clip` is the active character's take
/// as the motion layer compiled it (`{ frames, hips, ... }`), None without one.
pub fn character_gizmo_view(selected: bool, characters: &[Value], active_id: &str, clip: Option<&Value>, frame: u32) -> Option<GizmoView> {
	if !selected {
		return None;
	}
	let entry = characters.iter().find(|c| id_of(c) == Some(active_id))?;
	if entry.get("hidden") == Some(&Value::Bool(true)) {
		return None;
	}
	let Some(clip) = clip else {
		let placement = placement_at(entry, frame, None);
		return Some(GizmoView {
			position: [num(&placement, "x").unwrap_or(f64::NAN), num(entry, "y").unwrap_or(0.0), num(&placement, "z").unwrap_or(f64::NAN)],
			rot: num(&placement, "rot"),
			offset: [0.0, 0.0],
		});
	};
	let at = placement_at(entry, frame, Some(super::scene_bridge::take_root(clip, frame)));
	let rot = num(&at, "rot");
	let body = take_body_offset(clip, frame, rot.unwrap_or(0.0), body_scale(entry.get("model").and_then(Value::as_str), num(entry, "scale")));
	let x = num(&at, "x").unwrap_or(f64::NAN) + body[0];
	let z = num(&at, "z").unwrap_or(f64::NAN) + body[1];
	Some(GizmoView {
		position: [x, num(entry, "y").unwrap_or(0.0), z],
		rot,
		offset: [x - num(entry, "x").unwrap_or(f64::NAN), z - num(entry, "z").unwrap_or(f64::NAN)],
	})
}

/// `characterGizmoObject(gizmoView, entry)`.
pub fn character_gizmo_object(view: &GizmoView, entry: Option<&Value>) -> Value {
	let unit = entry.map_or(1.0, |e| body_scale(e.get("model").and_then(Value::as_str), None));
	let scale = entry.and_then(|e| num(e, "scale")).unwrap_or(1.0);
	let rot_y = view.rot.or_else(|| entry.and_then(|e| num(e, "rot"))).unwrap_or(0.0);
	Value::obj(vec![
		("id", Value::str("__character__")),
		("x", Value::Num(view.position[0])),
		("y", Value::Num(view.position[1])),
		("z", Value::Num(view.position[2])),
		("height", Value::Num(1.15 * unit)),
		("footprint", Value::obj(vec![("width", Value::Num(0.6 * unit)), ("depth", Value::Num(0.6 * unit))])),
		("rotY", Value::Num(rot_y)),
		("scaleX", Value::Num(scale)),
		("scaleY", Value::Num(scale)),
		("scaleZ", Value::Num(scale)),
	])
}
