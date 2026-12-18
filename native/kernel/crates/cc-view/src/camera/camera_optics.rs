//! Port of `src/camera-optics.js` (40 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use super::three_math::perspective_projection;
use crate::types::CamState;
use cc_doc::json::Value;

/// Shot optics: a crop shift as fractions of the gate, and a focus target.
#[derive(Debug, Clone, PartialEq)]
pub struct Optics {
	pub shift_x: f64,
	pub shift_y: f64,
	pub focus_target_id: Option<String>,
}

/// JS `repairOptics(value)`.
pub fn repair_optics(value: &Value) -> Option<Optics> {
	if !matches!(value, Value::Obj(_)) {
		return None;
	}
	let shift = |k: &str| value.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).map_or(0.0, |v| (-0.5f64).max(0.5f64.min(v)));
	let shift_x = shift("shiftX");
	let shift_y = shift("shiftY");
	let focus_target_id = value.get("focusTargetId").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
	if shift_x != 0.0 || shift_y != 0.0 || focus_target_id.is_some() {
		Some(Optics { shift_x, shift_y, focus_target_id })
	} else {
		None
	}
}

/// JS `applyCameraOptics(camera, optics)`: the view offset of a 1000 px virtual gate shifted by the optics (none
/// without a shift), the aspect kept, the projection recomputed.
pub fn apply_camera_optics(camera: &mut CamState, optics: Option<&Optics>) {
	let aspect = camera.aspect;
	camera.view_offset = None;
	if let Some(o) = optics.filter(|o| o.shift_x != 0.0 || o.shift_y != 0.0) {
		let gate = 1000.0;
		camera.view_offset = Some([gate, gate, -o.shift_x * gate, o.shift_y * gate, gate, gate]);
	}
	camera.aspect = aspect;
	if let (Some(fov), Some(a)) = (camera.fov, camera.aspect) {
		camera.projection = perspective_projection(fov, a, camera.near, camera.far, camera.zoom, camera.view_offset).e;
	}
}

/// JS `focusDistance(cameraPosition, target)`.
pub fn focus_distance(camera_position: Option<[f64; 3]>, target: Option<[f64; 3]>) -> Option<f64> {
	let (c, t) = (camera_position?, target?);
	let d = cc_doc::math::hypot3(c[0] - t[0], c[1] - t[1], c[2] - t[2]);
	d.is_finite().then_some(d)
}
