//! Port of `src/editor-view-frame.js` (15 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.

use super::controls::{aim_at, set_rotation};
use super::three_math::Vector3;
use super::EditorEye;

/// JS `frameEditorView(camera, look, position, target)`: moves the editor view and sets both the look angles and the
/// camera rotation (the projection is recomputed from unchanged parameters, so it stays as it is).
pub fn frame_editor_view(eye: &mut EditorEye, position: Vector3, target: Vector3) -> bool {
	let angles = aim_at(position, target);
	eye.yaw = angles.0;
	eye.pitch = angles.1;
	eye.cam.position = position.to_arr();
	set_rotation(&mut eye.cam, angles.1, angles.0, 0.0);
	true
}
