//! Port of `src/stage-canvas-rigs.jsx` (375 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Where each component's camera work lives: ShotRig's preset seed, MoveRig, FollowCamRig and ShotLookApplier in
//! `shot_camera.rs`; CameraGlide's end in `framing.rs` (`glide_end`); EditorCamSeed here. RenderLoopController and
//! ViewportLayoutInvalidator only ask R3F for another frame (`invalidate`, the frame loop); they move no camera and
//! are the session's frame schedule (screen-page).

use super::editor_view_frame::frame_editor_view;
use super::framing::body_scale;
use super::three_math::{clamp, Vector3};
use super::EditorEye;
use cc_doc::json::Value;

/// stage-startup-defaults.js `editorFrameForSubject(subject)`: the editor's first view of a character (target,
/// position); `scale` is the subject's scale as given (EditorCamSeed passes `bodyScale`).
pub fn editor_frame_for_subject(subject: Option<(&Value, f64)>) -> (Vector3, Vector3) {
	let scale = subject.map(|s| s.1).filter(|s| s.is_finite() && *s > 0.0).unwrap_or(1.0);
	let distance = clamp(3.5 / scale, 2.8, 4.8);
	// `subject?.x ?? 0`: a missing or null field is 0
	let coord = |k: &str| subject.and_then(|s| s.0.get(k)).and_then(Value::as_f64).unwrap_or(0.0);
	let (x, z) = (coord("x"), coord("z"));
	let target = Vector3::new(x, 1.05, z);
	(target, Vector3::new(x + distance * 0.62, target.y + distance * 0.34, z + distance * 0.78))
}

/// JS component `EditorCamSeed`: once, on the Studio's first effect, the editor eye on the active character
/// (`subject`, App's `activeChar`; none: the stage centre) as large as it stands (`bodyScale`).
pub fn editor_cam_seed(eye: &mut EditorEye, subject: Option<&Value>) {
	let (target, position) = editor_frame_for_subject(subject.map(|s| (s, body_scale(s))));
	frame_editor_view(eye, position, target);
}

