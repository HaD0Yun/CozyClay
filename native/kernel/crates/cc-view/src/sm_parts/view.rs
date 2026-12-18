//! The camera Sculpt mode's main pane is drawn and picked through in the JS original: sculpt-stage.jsx's
//! `fitVisiblePane` (priority 0) fits the turntable camera's lens to the part of the pane above the dock, then
//! dualview.jsx's `DualRender` (priority 1), whose editor slot the sculpt camera fills in Sculpt mode
//! (App.jsx `editorCamRef={sculptMode ? sculptCamRef : editorCamRef}`), runs `updateVisibleViewOffsets` on it: the
//! aspect and the view offset become the editor's (centred in the canvas no chrome covers), the widened fov stays.
//! TransformControls' rays and the part pick's ray are cast through that camera. A JS behaviour ported as it is.
use crate::camera::viewport_visible_rect::Chrome;
use crate::page::session::visible_offset;
use crate::types::{CamState, Setup};

/// `updateVisibleViewOffsets({ editorCam: camera, canvas, aspect: mainRect.w / mainRect.h })` on a copy of the
/// turntable camera `turntable` (as the session's editor eye holds it), with the page's chrome now.
pub fn dual_render_camera(turntable: &CamState, setup: &Setup, chrome: &Chrome) -> CamState {
	let mut cam = turntable.clone();
	visible_offset(&mut cam, setup, chrome);
	cam
}
