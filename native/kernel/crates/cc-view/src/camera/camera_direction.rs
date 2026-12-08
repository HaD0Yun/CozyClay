//! Port of `src/camera-direction.js` (211 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `buildShotCameraTracks`.
pub fn build_shot_camera_tracks(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-direction.js buildShotCameraTracks")
}

/// JS `createShotSubjectSampler`.
pub fn create_shot_subject_sampler(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-direction.js createShotSubjectSampler")
}

/// JS `createShotSubjectBodies`.
pub fn create_shot_subject_bodies(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-direction.js createShotSubjectBodies")
}

/// JS `shotSubjectTrack`.
pub fn shot_subject_track(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-direction.js shotSubjectTrack")
}

/// JS `castAimPoint`.
pub fn cast_aim_point(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-direction.js castAimPoint")
}

/// JS `castBodyPoints`.
pub fn cast_body_points(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-direction.js castBodyPoints")
}

/// JS `followSubjectTrack`.
pub fn follow_subject_track(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-direction.js followSubjectTrack")
}

/// JS `cameraKeyStops`.
pub fn camera_key_stops(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-direction.js cameraKeyStops")
}

/// JS `cameraKeyWarnings`.
pub fn camera_key_warnings(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-direction.js cameraKeyWarnings")
}
