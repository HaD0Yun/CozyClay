//! Port of `src/sculpt-stage.jsx` (258 lines at 251d40bb), lane screen-camera: the sculpt turntable's lens over the
//! visible part of the main pane (`fitVisiblePane`) and where the camera is put when the target changes. The JS is
//! the specification (PORT-screen.md). Not ported: the orbit itself (the orbit controls component with damping and the
//! busy auto-spin), the click pick of a part (sculpt-pick.js, screen-handles), the layer tagging, the clay lump and
//! the part flash (the draw's: screen-scene and the picture group); `sculptFraming` is sculpt-mode.js (the shape
//! group's) and comes in as `position` and `target`.

use super::three_math::{camera_look_at_quaternion, perspective_projection, Vector3};
use crate::types::CamState;
use cc_doc::math;

pub const SCULPT_FOV: f64 = 35.0;

/// JS `fitVisiblePane(camera)`: the main pane (`pane`: width, height, bottom) and the dock over it (`dock`: left,
/// right, top; None when absent); the lens widened and shifted so the part above the dock spans SCULPT_FOV.
pub fn fit_visible_pane(camera: &mut CamState, pane: [f64; 4], dock: Option<[f64; 4]>) {
	let [p_left, p_top, width, height] = pane;
	if height < 2.0 || width < 2.0 {
		return;
	}
	let (p_right, p_bottom) = (p_left + width, p_top + height);
	let covered = match dock {
		Some([d_left, d_top, d_width, _]) if d_left < p_right && d_left + d_width > p_left && d_top < p_bottom => 0f64.max(p_bottom - d_top),
		_ => 0.0,
	};
	let visible = (height * 0.4).max(height - covered);
	if visible >= height - 1.0 {
		camera.view_offset = None;
		camera.fov = Some(SCULPT_FOV);
	} else {
		let full_height = 2.0 * height - visible;
		let full_width = (width * full_height) / height;
		camera.fov = Some((2.0 * math::atan(math::tan(((SCULPT_FOV / 2.0) * math::PI) / 180.0) * (full_height / visible)) * 180.0) / math::PI);
		// setViewOffset also sets aspect = fullWidth / fullHeight
		camera.aspect = Some(full_width / full_height);
		camera.view_offset = Some([full_width, full_height, (full_width - width) / 2.0, height - visible, width, height]);
	}
	if let (Some(fov), Some(aspect)) = (camera.fov, camera.aspect) {
		camera.projection = perspective_projection(fov, aspect, camera.near, camera.far, camera.zoom, camera.view_offset).e;
	}
}

/// The turntable camera put on a new target: `camera.position.set(...framing.position)`, the orbit's target set and
/// `controls.update()` (OrbitControls turns the camera to look at its target).
pub fn place_turntable(camera: &mut CamState, position: [f64; 3], target: [f64; 3]) {
	camera.position = position;
	camera.quaternion = camera_look_at_quaternion(Vector3::from_arr(position), Vector3::from_arr(target), Vector3::from_arr(camera.up)).to_arr();
	super::controls::update_world(camera);
}
