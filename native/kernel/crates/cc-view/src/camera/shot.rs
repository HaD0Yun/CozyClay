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

/// JS `PRIME_SET`.
pub const PRIME_SET: [f64; 9] = [14.0, 18.0, 24.0, 28.0, 35.0, 50.0, 85.0, 100.0, 135.0];

/// JS `nearestPrime(fovRad, sensorId, aspectRatio)`: the prime of the set nearest the exact focal length (the first
/// of two equally near).
pub fn nearest_prime(fov_rad: f64, sensor_id: Option<&str>, aspect_ratio: Option<f64>) -> f64 {
	let exact = fov_to_focal_mm(fov_rad, sensor_id, aspect_ratio);
	PRIME_SET.iter().skip(1).fold(PRIME_SET[0], |best, mm| if (mm - exact).abs() < (best - exact).abs() { *mm } else { best })
}

const SIZE_TABLE: [(f64, &str, &str); 7] = [
	(2.8, "extreme close-up", "ultra-realistic skin texture with visible pores and micro-detail, tack-sharp eyes, shallow depth of field"),
	(1.6, "close-up", "ultra-realistic skin texture and fine facial detail, soft background blur, shallow depth of field"),
	(1.15, "medium close-up", "natural skin and fabric texture, clear facial detail, shallow depth of field"),
	(0.8, "medium shot", "balanced detail on the subject and the surrounding space, moderate depth of field"),
	(0.52, "medium-wide shot", "the full figure with the environment clearly visible, deep focus"),
	(0.3, "wide shot", "full body in a richly detailed environment, deep focus"),
	(0.0, "extreme wide shot", "a small figure within a vast, highly detailed environment, epic sense of scale, deep focus"),
];

const LEVEL_TABLE: [(f64, &str, &str); 7] = [
	(2.5, "overhead", "a directly overhead bird's-eye view looking down at the subject"),
	(1.8, "high angle", "a high angle looking down at the subject"),
	(1.5, "eye level", "eye level"),
	(1.25, "chest level", "chest level"),
	(0.95, "hip level", "a low hip-level angle"),
	(0.45, "knee level", "a low knee-level angle looking up at the subject"),
	(f64::NEG_INFINITY, "ground level", "a dramatic ground-level angle looking up at the subject"),
];

fn pick(table: &[(f64, &'static str, &'static str); 7], value: f64) -> (&'static str, &'static str) {
	let row = table.iter().find(|(threshold, _, _)| value >= *threshold).unwrap_or(&table[6]);
	(row.1, row.2)
}

/// What `deriveShot` answers: film vocabulary for a camera and a subject.
#[derive(Debug, Clone, PartialEq)]
pub struct DerivedShot {
	pub size_label: String,
	pub size_context: String,
	pub level_label: String,
	pub level_phrase: String,
	pub view_short: String,
	pub view_phrase: String,
	pub focal_mm: f64,
	pub exact_focal_mm: f64,
	pub sensor_id: String,
	pub used_sensor_height_mm: f64,
	pub distance: f64,
	pub screen_fraction: f64,
	pub elevation_deg: f64,
}

/// JS `deriveShot(cameraPos, subject, fovRad, height, filmback)`; `subject` is (x, z, rot degrees).
pub fn derive_shot(camera_pos: [f64; 3], subject: (f64, f64, f64), fov_rad: f64, height: f64, sensor_id: Option<&str>, aspect_ratio: Option<f64>) -> DerivedShot {
	let sensor_id = sensor_id.unwrap_or(DEFAULT_SENSOR_FORMAT);
	let aspect_ratio = aspect_ratio.unwrap_or(DEFAULT_ASPECT_RATIO);
	let dx = camera_pos[0] - subject.0;
	let dz = camera_pos[2] - subject.1;
	let dy = camera_pos[1] - FRAMING_PIVOT_Y;
	let horizontal = math::hypot(dx, dz);
	let distance = super::three_math::js_max(math::hypot(horizontal, dy), 1e-6);
	let screen_fraction = height / (2.0 * distance * math::tan(fov_rad / 2.0));
	let (size_label, size_context) = pick(&SIZE_TABLE, screen_fraction);
	let (level_label, level_phrase) = pick(&LEVEL_TABLE, camera_pos[1]);
	let elevation_deg = (math::atan2(camera_pos[1] - height * 0.94, super::three_math::js_max(horizontal, 1e-6)) * 180.0) / math::PI;
	let facing_rad = (subject.2 * math::PI) / 180.0;
	let facing = (math::sin(facing_rad), math::cos(facing_rad));
	let to_camera = (dx / super::three_math::js_max(horizontal, 1e-6), dz / super::three_math::js_max(horizontal, 1e-6));
	let alignment = facing.0 * to_camera.0 + facing.1 * to_camera.1;
	let side = if facing.0 * to_camera.1 - facing.1 * to_camera.0 >= 0.0 { "right" } else { "left" };
	let initial = if side == "right" { "R" } else { "L" };
	let (view_short, view_phrase) = if alignment > 0.85 {
		("front".to_string(), "seen from the front, the face toward the camera".to_string())
	} else if alignment < -0.85 {
		("back".to_string(), "seen from directly behind, the back of the head toward the camera".to_string())
	} else if alignment > 0.34 {
		(format!("front ¾ {initial}"), format!("a three-quarter front view from the {side}"))
	} else if alignment < -0.34 {
		(format!("rear ¾ {initial}"), format!("a three-quarter rear view from the {side}"))
	} else {
		(format!("{side} profile"), format!("a {side}-side profile view"))
	};
	DerivedShot {
		size_label: size_label.into(),
		size_context: size_context.into(),
		level_label: level_label.into(),
		level_phrase: level_phrase.into(),
		view_short,
		view_phrase,
		focal_mm: nearest_prime(fov_rad, Some(sensor_id), Some(aspect_ratio)),
		exact_focal_mm: fov_to_focal_mm(fov_rad, Some(sensor_id), Some(aspect_ratio)),
		sensor_id: sensor_format(sensor_id).map_or(DEFAULT_SENSOR_FORMAT, |f| f.id).to_string(),
		used_sensor_height_mm: used_sensor_height_mm(Some(sensor_id), Some(aspect_ratio)),
		distance,
		screen_fraction,
		elevation_deg,
	}
}

/// JS `slateLine(shot)`: "MEDIUM SHOT · FRONT · EYE LEVEL · 45MM".
pub fn slate_line(shot: &DerivedShot) -> String {
	[shot.size_label.clone(), shot.view_short.clone(), shot.level_label.clone(), format!("{}mm", super::cuts::js_number_text(shot.focal_mm))].iter().map(|p| p.to_uppercase()).collect::<Vec<_>>().join(" · ")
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
