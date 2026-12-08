//! Port of `src/stage-gizmo.js` (70 lines at 251d40bb), lane screen-handles. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `characterGizmoView`.
pub fn character_gizmo_view(_args: &[Value]) -> Value {
	todo!("screen-handles: src/stage-gizmo.js characterGizmoView")
}

/// JS `characterGizmoObject`.
pub fn character_gizmo_object(_args: &[Value]) -> Value {
	todo!("screen-handles: src/stage-gizmo.js characterGizmoObject")
}

/// JS `playbackSceneWithTrack`.
pub fn playback_scene_with_track(_args: &[Value]) -> Value {
	todo!("screen-handles: src/stage-gizmo.js playbackSceneWithTrack")
}

/// JS `followCameraActive`.
pub fn follow_camera_active(_args: &[Value]) -> Value {
	todo!("screen-handles: src/stage-gizmo.js followCameraActive")
}

/// JS `updateShotMetrics`.
pub fn update_shot_metrics(_args: &[Value]) -> Value {
	todo!("screen-handles: src/stage-gizmo.js updateShotMetrics")
}
