//! Port of `src/camera-move.js` (324 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `cameraPresetFraming`.
pub fn camera_preset_framing(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-move.js cameraPresetFraming")
}

/// JS `captureFraming`.
pub fn capture_framing(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-move.js captureFraming")
}

/// JS `shortestArc`.
pub fn shortest_arc(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-move.js shortestArc")
}

/// JS `easeInOut`.
pub fn ease_in_out(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-move.js easeInOut")
}

/// JS `interpolateFraming`.
pub fn interpolate_framing(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-move.js interpolateFraming")
}

/// JS `classifyMove`.
pub fn classify_move(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-move.js classifyMove")
}

/// JS `moveSlate`.
pub fn move_slate(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-move.js moveSlate")
}

/// JS `cameraMoveAt`.
pub fn camera_move_at(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-move.js cameraMoveAt")
}

/// JS `moveSequenceSlate`.
pub fn move_sequence_slate(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-move.js moveSequenceSlate")
}

/// JS `moveSequencePhrase`.
pub fn move_sequence_phrase(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-move.js moveSequencePhrase")
}

/// JS `CAMERA_PRESETS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn camera_presets() -> Value {
	todo!("screen-camera: src/camera-move.js CAMERA_PRESETS")
}

/// JS `EASES` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn eases() -> Value {
	todo!("screen-camera: src/camera-move.js EASES")
}
