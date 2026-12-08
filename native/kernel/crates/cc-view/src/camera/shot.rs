//! Port of `src/shot.js` (297 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;
use cc_doc::math;

/// JS `shotAspectRatio(value)`: the delivered frame's width over height for a preset label.
pub fn shot_aspect_ratio(value: Option<&str>) -> f64 {
	match value {
		Some("16:9") => 16.0 / 9.0,
		Some("2.39:1") => 2.39,
		Some("9:16") => 9.0 / 16.0,
		Some("1:1") => 1.0,
		Some("4:3") => 4.0 / 3.0,
		Some("12:7") => 12.0 / 7.0,
		Some("fal 480P") => 832.0 / 480.0,
		_ => DEFAULT_ASPECT_RATIO,
	}
}

/// JS `usedSensorHeightMm(sensorId, aspectRatio)`: the vertical gate (mm) the output aspect leaves on the sensor.
pub fn used_sensor_height_mm(sensor_id: Option<&str>, aspect_ratio: Option<f64>) -> f64 {
	let sensor = sensor_format(sensor_id.unwrap_or(DEFAULT_SENSOR_FORMAT)).unwrap_or_else(|| sensor_format(DEFAULT_SENSOR_FORMAT).unwrap());
	let aspect = match aspect_ratio {
		Some(a) if a.is_finite() && a > 0.0 => a,
		_ => DEFAULT_ASPECT_RATIO,
	};
	sensor.height_mm.min(sensor.width_mm / aspect)
}

/// JS `fovToFocalMm(fovRad, sensorId, aspectRatio)`.
pub fn fov_to_focal_mm(fov_rad: f64, sensor_id: Option<&str>, aspect_ratio: Option<f64>) -> f64 {
	used_sensor_height_mm(sensor_id, aspect_ratio) / (2.0 * math::tan(fov_rad / 2.0))
}

/// JS `focalMmToFov(mm, sensorId, aspectRatio)` (radians).
pub fn focal_mm_to_fov(mm: f64, sensor_id: Option<&str>, aspect_ratio: Option<f64>) -> f64 {
	2.0 * math::atan(used_sensor_height_mm(sensor_id, aspect_ratio) / (2.0 * mm))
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

/// One entry of JS `SENSOR_FORMATS`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SensorFormat {
	pub id: &'static str,
	pub label: &'static str,
	pub width_mm: f64,
	pub height_mm: f64,
}

/// JS `SENSOR_FORMATS[id]` (`Object.hasOwn`), None for an unknown id.
pub fn sensor_format(id: &str) -> Option<SensorFormat> {
	let s = |id, label, width_mm, height_mm| Some(SensorFormat { id, label, width_mm, height_mm });
	match id {
		"super16" => s("super16", "Super 16", 12.52, 7.41),
		"super35" => s("super35", "Super 35", 24.89, 18.66),
		"fullFrame" => s("fullFrame", "Full Frame", 36.0, 24.0),
		"65mm" => s("65mm", "65mm", 52.63, 23.01),
		_ => None,
	}
}

/// JS `DEFAULT_SENSOR_FORMAT`.
pub const DEFAULT_SENSOR_FORMAT: &str = "fullFrame";

/// JS `DEFAULT_ASPECT_RATIO`.
pub const DEFAULT_ASPECT_RATIO: f64 = 16.0 / 9.0;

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
