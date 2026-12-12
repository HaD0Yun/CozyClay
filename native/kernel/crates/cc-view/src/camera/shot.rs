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

/// JS `slateLine(shot)` over the JS object a caller holds (`sizeLabel`, `viewShort`, `levelLabel`, `focalMm`).
pub fn slate_line_of(shot: &Value) -> String {
	[js_text(shot.get("sizeLabel")), js_text(shot.get("viewShort")), js_text(shot.get("levelLabel")), format!("{}mm", js_text(shot.get("focalMm")))]
		.iter()
		.map(|p| p.to_uppercase())
		.collect::<Vec<_>>()
		.join(" · ")
}

/// JS truthiness of a value read from an object (missing is `undefined`).
fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}

/// JS `${value}` of a value read from an object.
fn js_text(v: Option<&Value>) -> String {
	match v {
		None => "undefined".into(),
		Some(Value::Null) => "null".into(),
		Some(Value::Bool(b)) => b.to_string(),
		Some(Value::Num(n)) => super::cuts::js_number_text(*n),
		Some(Value::Str(s)) => s.clone(),
		Some(Value::Arr(a)) => a.iter().map(|x| if x.is_null() { String::new() } else { js_text(Some(x)) }).collect::<Vec<_>>().join(","),
		Some(Value::Obj(_)) => "[object Object]".into(),
	}
}

/// The characters JS `trim` removes: its white space and line terminators (Rust's set without U+0085, plus U+FEFF).
fn js_space(c: char) -> bool {
	(c.is_whitespace() && c != '\u{85}') || c == '\u{feff}'
}

/// `value?.trim()` of a text: the trimmed text, None for anything that is not a text (JS whitespace set).
fn trimmed(v: Option<&Value>) -> Option<&str> {
	v.and_then(Value::as_str).map(|s| s.trim_matches(|c: char| js_space(c)))
}

/// The subject count spelled out up to ten ("Two subjects."), then written in digits (JS `COUNT_WORDS`).
const COUNT_WORDS: [&str; 11] = ["Zero", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten"];

/// JS `SHOT_ASPECT_PIXELS`: what the prompt says for an output whose preset label is not a ratio.
fn shot_aspect_pixels(aspect: &str) -> Option<&'static str> {
	(aspect == "fal 480P").then_some("832x480")
}

/// `/^\d+(\.\d+)?:\d+$/`.
fn is_ratio(text: &str) -> bool {
	let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
	let Some((left, right)) = text.split_once(':') else { return false };
	let left_ok = match left.split_once('.') {
		Some((whole, part)) => digits(whole) && digits(part),
		None => digits(left),
	};
	left_ok && digits(right)
}

/// The first character upper-cased (`s[0].toUpperCase() + s.slice(1)`).
fn capitalized(s: &str) -> String {
	let mut chars = s.chars();
	match chars.next() {
		Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
		None => "undefined".into(),
	}
}

/// JS `composePrompt({ mode, model, shot, subjects, environment, style, cameraMove, customMove, hasCharSheet,
/// hasEnvSheet, aspect })`: the final prompt. `args` is the JS argument object; `model` and `shot` are read as the
/// JS reads them (`model.numericLens`, `model.flavor`, `model.audio`, `model.capabilities.audio`; `shot.focalMm`,
/// `shot.sizeLabel`, `shot.levelPhrase`, `shot.viewPhrase`, `shot.sizeContext`).
pub fn compose_prompt(args: &Value) -> String {
	let get = |key: &str| args.get(key).filter(|v| !v.is_null());
	let video = get("mode").and_then(Value::as_str) == Some("video");
	let model = get("model");
	let model_field = |key: &str| model.and_then(|m| m.get(key));
	let shot = args.get("shot").cloned().unwrap_or(Value::Null);
	let sf = |key: &str| js_text(shot.get(key));
	let lens = if truthy(model_field("numericLens")) { format!("{}mm lens at f/2.2", sf("focalMm")) } else { format!("{}mm lens", sf("focalMm")) };
	let opening = if video {
		format!("Cinematic {} at {lens}, {}, {}.", sf("sizeLabel"), sf("levelPhrase"), sf("viewPhrase"))
	} else {
		format!("Photorealistic cinematic film still, {} at {lens}, {}, {}.", sf("sizeLabel"), sf("levelPhrase"), sf("viewPhrase"))
	};
	let with_pose = |entry: &Value| {
		if truthy(entry.get("posePhrase")) {
			format!("{}, {}", js_text(entry.get("description")), js_text(entry.get("posePhrase")))
		} else {
			js_text(entry.get("description"))
		}
	};
	// An empty list is never sent by a caller; it reads as one neutral subject.
	let given = get("subjects").and_then(Value::as_arr).unwrap_or(&[]);
	let neutral = [Value::obj(vec![("description", Value::str("a person")), ("posePhrase", Value::str(""))])];
	let cast: &[Value] = if given.is_empty() { &neutral } else { given };
	let cast_line = if truthy(get("hasCharSheet")) {
		if cast.len() == 1 {
			"The subject is the character from the attached character sheet, exactly matching the body pose and placement shown in the blocking frame.".to_string()
		} else {
			format!("{} subjects are the characters from the attached character sheet. Each one exactly matches their own body pose and placement shown in the blocking frame.", if cast.len() == 2 { "Both" } else { "All" })
		}
	} else if cast.len() == 1 {
		format!("Subject: {}, exactly matching the body pose and placement shown in the blocking frame.", with_pose(&cast[0]))
	} else {
		let listed = cast.iter().enumerate().map(|(i, entry)| format!("Subject {}: {}.", i + 1, with_pose(entry))).collect::<Vec<_>>().join(" ");
		let count = COUNT_WORDS.get(cast.len()).map_or_else(|| cast.len().to_string(), |w| w.to_string());
		format!("{count} subjects. {listed} Each subject exactly matches their own body pose and placement shown in the blocking frame.")
	};
	// An empty environment or style leaves its words out instead of inventing some.
	let place = if truthy(get("hasEnvSheet")) {
		Some("The setting is the location from the attached environment sheet.".to_string())
	} else if trimmed(get("environment")).is_some_and(|t| !t.is_empty()) {
		Some(format!("Environment: {}.", js_text(get("environment"))))
	} else {
		None
	};
	let look = if trimmed(get("style")).is_some_and(|t| !t.is_empty()) {
		format!("{}, {}.", js_text(get("style")), sf("sizeContext"))
	} else {
		format!("{}.", capitalized(shot.get("sizeContext").and_then(Value::as_str).unwrap_or("")))
	};
	// cameraMove defaults to the first move only when it is not given (a JS default parameter)
	let camera_move = match args.get("cameraMove") {
		None => "Static / locked-off".to_string(),
		some => js_text(some),
	};
	let custom = args.get("customMove").and_then(Value::as_str).unwrap_or("");
	let movement = if camera_move == CUSTOM_MOVE_TEXT {
		let t = custom.trim_matches(|c: char| js_space(c));
		if t.is_empty() { "static, locked-off shot".to_string() } else { t.to_string() }
	} else {
		camera_move.to_lowercase()
	};
	let guide = "Use the attached blocking frame ONLY as a camera and staging guide — it fixes the exact framing, this camera angle, the lens, and the subject placement. Its floor grid is a measuring aid that encodes distance and scale: read the subject's depth and size from it, but do NOT draw the grid itself. Replace the entire setting with the described environment and render real people; do NOT reproduce its grey mannequins, grey box set, measurement grid, or flat lighting.";
	let flavor = model_field("flavor").filter(|f| truthy(Some(f))).map(|f| js_text(Some(f)));
	let audio = video && (truthy(model_field("audio")) || truthy(model_field("capabilities").and_then(|c| c.get("audio"))));
	let aspect = match get("aspect") {
		None => String::new(),
		some => js_text(some),
	};
	let aspect_part = if is_ratio(&aspect) {
		Some(format!("{aspect}."))
	} else {
		shot_aspect_pixels(&aspect).map(|p| format!("{p}."))
	};
	let parts = [
		Some(opening),
		Some(cast_line),
		place,
		Some(look),
		video.then(|| format!("Camera move: {movement}.")),
		Some(guide.to_string()),
		flavor,
		audio.then(|| "Include natural ambient sound.".to_string()),
		aspect_part,
	];
	parts.into_iter().flatten().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" ")
}

/// JS `CUSTOM_MOVE`.
pub const CUSTOM_MOVE_TEXT: &str = "Custom…";

/// A `deriveShot` answer as the JS object (its keys).
pub fn derived_value(shot: &DerivedShot) -> Value {
	let n = Value::Num;
	Value::obj(vec![
		("sizeLabel", Value::str(&shot.size_label)),
		("sizeContext", Value::str(&shot.size_context)),
		("levelLabel", Value::str(&shot.level_label)),
		("levelPhrase", Value::str(&shot.level_phrase)),
		("viewShort", Value::str(&shot.view_short)),
		("viewPhrase", Value::str(&shot.view_phrase)),
		("focalMm", n(shot.focal_mm)),
		("exactFocalMm", n(shot.exact_focal_mm)),
		("sensorId", Value::str(&shot.sensor_id)),
		("usedSensorHeightMm", n(shot.used_sensor_height_mm)),
		("distance", n(shot.distance)),
		("screenFraction", n(shot.screen_fraction)),
		("elevationDeg", n(shot.elevation_deg)),
	])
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

#[cfg(test)]
mod tests {
	use super::*;

	/// Cases the JS answered (src/shot.js run once in Node): a derived shot, its slate and five prompts.
	const CASES: &str = include_str!("shot_cases.json");

	#[test]
	fn the_prompts_and_the_slate_are_the_js_ones() {
		let cases = cc_doc::json::parse(CASES).unwrap();
		let shot = cases.get("shot").unwrap();
		assert_eq!(slate_line_of(shot), cases.get("slate").and_then(Value::as_str).unwrap());
		let asked = cases.get("cases").and_then(Value::as_arr).unwrap();
		let prompts = cases.get("prompts").and_then(Value::as_arr).unwrap();
		for (args, prompt) in asked.iter().zip(prompts) {
			assert_eq!(compose_prompt(args), prompt.as_str().unwrap());
		}
	}

	#[test]
	fn the_derived_shot_is_the_js_one() {
		let cases = cc_doc::json::parse(CASES).unwrap();
		let d = cases.get("derive").unwrap();
		let n = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap();
		let pos = d.get("cameraPos").unwrap();
		let subject = d.get("subject").unwrap();
		let shot = derive_shot([n(pos, "x"), n(pos, "y"), n(pos, "z")], (n(subject, "x"), n(subject, "z"), n(subject, "rot")), n(d, "fovRad"), SUBJECT_HEIGHT_M, None, None);
		assert_eq!(derived_value(&shot).to_json(), cases.get("shot").unwrap().to_json());
		assert_eq!(slate_line(&shot), slate_line_of(&derived_value(&shot)));
	}

	#[test]
	fn a_ratio_is_digits_colon_digits() {
		assert!(is_ratio("16:9") && is_ratio("2.39:1"));
		assert!(!is_ratio("fal 480P") && !is_ratio("2.:1") && !is_ratio(":9") && !is_ratio("16:9 "));
	}
}
