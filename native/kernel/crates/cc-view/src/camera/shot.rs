//! Port of `src/shot.js` (297 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `shotAspectRatio`.
pub fn shot_aspect_ratio(_args: &[Value]) -> Value {
	todo!("screen-camera: src/shot.js shotAspectRatio")
}

/// JS `usedSensorHeightMm`.
pub fn used_sensor_height_mm(_args: &[Value]) -> Value {
	todo!("screen-camera: src/shot.js usedSensorHeightMm")
}

/// JS `fovToFocalMm`.
pub fn fov_to_focal_mm(_args: &[Value]) -> Value {
	todo!("screen-camera: src/shot.js fovToFocalMm")
}

/// JS `focalMmToFov`.
pub fn focal_mm_to_fov(_args: &[Value]) -> Value {
	todo!("screen-camera: src/shot.js focalMmToFov")
}

/// JS `nearestPrime`.
pub fn nearest_prime(_args: &[Value]) -> Value {
	todo!("screen-camera: src/shot.js nearestPrime")
}

/// JS `deriveShot`.
pub fn derive_shot(_args: &[Value]) -> Value {
	todo!("screen-camera: src/shot.js deriveShot")
}

/// JS `slateLine`.
pub fn slate_line(_args: &[Value]) -> Value {
	todo!("screen-camera: src/shot.js slateLine")
}

/// JS `composePrompt`.
pub fn compose_prompt(_args: &[Value]) -> Value {
	todo!("screen-camera: src/shot.js composePrompt")
}

/// JS `SUBJECT_HEIGHT_M`.
pub const SUBJECT_HEIGHT_M: f64 = 1.8;

/// JS `FRAMING_PIVOT_Y`.
pub const FRAMING_PIVOT_Y: f64 = 1.3;

/// JS `SENSOR_FORMATS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn sensor_formats() -> Value {
	todo!("screen-camera: src/shot.js SENSOR_FORMATS")
}

/// JS `DEFAULT_SENSOR_FORMAT` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn default_sensor_format() -> Value {
	todo!("screen-camera: src/shot.js DEFAULT_SENSOR_FORMAT")
}

/// JS `DEFAULT_ASPECT_RATIO` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn default_aspect_ratio() -> Value {
	todo!("screen-camera: src/shot.js DEFAULT_ASPECT_RATIO")
}

/// JS `SHOT_ASPECT_RATIOS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn shot_aspect_ratios() -> Value {
	todo!("screen-camera: src/shot.js SHOT_ASPECT_RATIOS")
}

/// JS `PRIME_SET` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn prime_set() -> Value {
	todo!("screen-camera: src/shot.js PRIME_SET")
}

/// JS `IMAGE_MODELS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn image_models() -> Value {
	todo!("screen-camera: src/shot.js IMAGE_MODELS")
}

/// JS `VIDEO_MODELS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn video_models() -> Value {
	todo!("screen-camera: src/shot.js VIDEO_MODELS")
}

/// JS `CUSTOM_MOVE` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn custom_move() -> Value {
	todo!("screen-camera: src/shot.js CUSTOM_MOVE")
}

/// JS `CAMERA_MOVES` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn camera_moves() -> Value {
	todo!("screen-camera: src/shot.js CAMERA_MOVES")
}
