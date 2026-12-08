//! Port of `src/camera-move.js` (324 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use super::controls::aim_at;
use super::shot::{focal_mm_to_fov, fov_to_focal_mm, FRAMING_PIVOT_Y};
use super::three_math::{js_max, js_min, Vector3};
use cc_doc::json::Value;
use cc_doc::math;

/// JS `cameraPresetFraming`.
pub fn camera_preset_framing(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-move.js cameraPresetFraming")
}

/// JS `captureFraming`.
pub fn capture_framing(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-move.js captureFraming")
}

const TWO_PI: f64 = math::PI * 2.0;

/// JS `shortestArc(a, b)`: signed shortest angular distance a -> b, in (-PI, PI].
pub fn shortest_arc(a: f64, b: f64) -> f64 {
	let mut delta = (b - a) % TWO_PI;
	if delta > math::PI {
		delta -= TWO_PI;
	}
	if delta <= -math::PI {
		delta += TWO_PI;
	}
	delta
}

/// JS `easeInOut(t)`: slow out of A, slow into B.
pub fn ease_in_out(t: f64) -> f64 {
	if t < 0.5 {
		4.0 * t * t * t
	} else {
		1.0 - math::pow(-2.0 * t + 2.0, 3.0) / 2.0
	}
}

/// JS `EASES[name]` (`Object.hasOwn`), None for another name.
pub fn ease_named(name: Option<&str>) -> Option<fn(f64) -> f64> {
	match name? {
		"easeInOut" => Some(ease_in_out),
		"linear" => Some(|t| t),
		"easeIn" => Some(|t| t * t * t),
		"easeOut" => Some(|t| 1.0 - math::pow(1.0 - t, 3.0)),
		_ => None,
	}
}

/// A framing record (`captureFraming`; a document key's `framing`): what the JS reads of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Framing {
	pub pos: Vector3,
	pub yaw: f64,
	pub pitch: f64,
	/// NaN when the record has none.
	pub fov_deg: f64,
	/// `rollDeg` when the record has one (`?? 0` reads None as 0).
	pub roll_deg: Option<f64>,
	pub focal_mm: Option<f64>,
	pub sensor_id: Option<String>,
}

impl Framing {
	/// A document framing (`{ pos: { x, y, z }, yaw, pitch, fovDeg, rollDeg?, focalMm?, sensorId? }`).
	pub fn from_value(v: &Value) -> Option<Framing> {
		let pos = v.get("pos").filter(|p| !p.is_null())?;
		let n = |o: &Value, k: &str| o.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
		Some(Framing {
			pos: Vector3::new(n(pos, "x"), n(pos, "y"), n(pos, "z")),
			yaw: n(v, "yaw"),
			pitch: n(v, "pitch"),
			fov_deg: n(v, "fovDeg"),
			roll_deg: v.get("rollDeg").filter(|r| !r.is_null()).map(|r| r.as_f64().unwrap_or(f64::NAN)),
			focal_mm: v.get("focalMm").and_then(Value::as_f64),
			sensor_id: v.get("sensorId").and_then(Value::as_str).map(str::to_string),
		})
	}
}

/// The filmback a lens is measured on (`{ sensorId, aspectRatio }`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Filmback {
	pub sensor_id: Option<String>,
	pub aspect_ratio: Option<f64>,
}

struct Decomposed {
	r: f64,
	azimuth: f64,
	height: f64,
	aim: Vector3,
	focal_mm: f64,
}

fn forward(yaw: f64, pitch: f64) -> Vector3 {
	let cp = math::cos(pitch);
	Vector3::new(-math::sin(yaw) * cp, math::sin(pitch), -math::cos(yaw) * cp)
}

fn decompose(framing: &Framing, anchor: (f64, f64), filmback: &Filmback) -> Decomposed {
	let dx = framing.pos.x - anchor.0;
	let dz = framing.pos.z - anchor.1;
	let r = js_max(math::hypot(dx, dz), 1e-6);
	let azimuth = math::atan2(dx, dz);
	let range = js_max(math::hypot(r, framing.pos.y - FRAMING_PIVOT_Y), 1e-6);
	let dir = forward(framing.yaw, framing.pitch);
	let aim = Vector3::new(framing.pos.x + dir.x * range, framing.pos.y + dir.y * range, framing.pos.z + dir.z * range);
	Decomposed { r, azimuth, height: framing.pos.y, aim, focal_mm: fov_to_focal_mm((framing.fov_deg * math::PI) / 180.0, filmback.sensor_id.as_deref(), filmback.aspect_ratio) }
}

fn clamp01(t: f64) -> f64 {
	js_min(1.0, js_max(0.0, t))
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
	a + (b - a) * t
}

/// JS `interpolateFraming(a, b, anchor, t, ease, filmback)`; `anchor` is `(from, to)` (the same point twice for a
/// fixed subject).
pub fn interpolate_framing(a: &Framing, b: &Framing, anchor: ((f64, f64), (f64, f64)), t: f64, ease: fn(f64) -> f64, filmback: &Filmback) -> Framing {
	let k = ease(clamp01(t));
	let (from, to) = anchor;
	let da = decompose(a, from, filmback);
	let db = decompose(b, to, filmback);
	let r = lerp(da.r, db.r, k);
	let azimuth = da.azimuth + shortest_arc(da.azimuth, db.azimuth) * k;
	let height = lerp(da.height, db.height, k);
	let pos = Vector3::new(lerp(from.0, to.0, k) + r * math::sin(azimuth), height, lerp(from.1, to.1, k) + r * math::cos(azimuth));
	let aim = Vector3::new(lerp(da.aim.x, db.aim.x, k), lerp(da.aim.y, db.aim.y, k), lerp(da.aim.z, db.aim.z, k));
	let pole = math::cos(a.pitch).abs() < 1e-10 || math::cos(b.pitch).abs() < 1e-10;
	let (yaw, pitch) = if pole { (a.yaw + shortest_arc(a.yaw, b.yaw) * k, lerp(a.pitch, b.pitch, k)) } else { aim_at(pos, aim) };
	let focal_mm = lerp(da.focal_mm, db.focal_mm, k);
	let fov_deg = (focal_mm_to_fov(focal_mm, filmback.sensor_id.as_deref(), filmback.aspect_ratio) * 180.0) / math::PI;
	let roll = lerp(a.roll_deg.unwrap_or(0.0), b.roll_deg.unwrap_or(0.0), k);
	// `...(rollDeg ? { rollDeg } : {})`: 0 and NaN leave it out
	let roll_deg = if roll != 0.0 && !roll.is_nan() { Some(roll) } else { None };
	Framing { pos, yaw, pitch, fov_deg, roll_deg, focal_mm: None, sensor_id: None }
}

/// JS `classifyMove`.
pub fn classify_move(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-move.js classifyMove")
}

/// JS `moveSlate`.
pub fn move_slate(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-move.js moveSlate")
}

/// A key of a shot (`{ frame, framing, ease? }`).
#[derive(Debug, Clone, PartialEq)]
pub struct CameraKey {
	pub frame: f64,
	pub framing: Option<Framing>,
	pub ease: Option<String>,
}

impl CameraKey {
	pub fn from_value(v: &Value) -> CameraKey {
		CameraKey {
			frame: v.get("frame").and_then(Value::as_f64).unwrap_or(f64::NAN),
			framing: v.get("framing").and_then(Framing::from_value),
			ease: v.get("ease").and_then(Value::as_str).map(str::to_string),
		}
	}
}

/// The subject a move rides: one ground point, or where it stands at a frame (`subject` as a function, #1392).
pub enum MoveAnchor<'a> {
	Point(f64, f64),
	At(&'a dyn Fn(f64) -> (f64, f64)),
}

/// JS `cameraMoveAt(keys, subject, frame, filmback)`: an N-key move at a frame; None when there are no keys.
pub fn camera_move_at(keys: &[CameraKey], subject: &MoveAnchor, frame: f64, filmback: &Filmback) -> Option<Framing> {
	let first = keys.first()?;
	let last = keys.last()?;
	if frame <= first.frame {
		return first.framing.clone();
	}
	if frame >= last.frame {
		return last.framing.clone();
	}
	for i in 0..keys.len() - 1 {
		let a = &keys[i];
		let b = &keys[i + 1];
		if frame <= b.frame {
			let anchor = match subject {
				MoveAnchor::Point(x, z) => ((*x, *z), (*x, *z)),
				MoveAnchor::At(f) => (f(a.frame), f(b.frame)),
			};
			let ease = ease_named(a.ease.as_deref()).unwrap_or(ease_in_out);
			// a key without a framing throws in the JS (reading `pos` of undefined); here it gives no camera
			let (fa, fb) = (a.framing.as_ref()?, b.framing.as_ref()?);
			return Some(interpolate_framing(fa, fb, anchor, (frame - a.frame) / (b.frame - a.frame), ease, filmback));
		}
	}
	last.framing.clone()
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
