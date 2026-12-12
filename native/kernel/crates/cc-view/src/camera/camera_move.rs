//! Port of `src/camera-move.js` (324 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Finished by lane bind-camera: presets, `captureFraming`, `classifyMove`, the slates and the phrase, and the JS-value
//! forms `view.camera` answers with. The slates and the phrase are text a model reads: byte for byte (rule 7).
//! `CAMERA_PRESETS` (`mocapLocomotion`, `mocapInteraction`) is per-preset data of the JS, ported as it is (rule 2).
#![allow(dead_code, unused_imports)]

use super::controls::aim_at;
use super::shot::{focal_mm_to_fov, fov_to_focal_mm, FRAMING_PIVOT_Y};
use super::three_math::{js_max, js_min, Vector3};
use cc_doc::json::Value;
use cc_doc::math;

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


// ---- Over JS values (lane bind-camera): what `view.camera` answers, key for key as the JS module.

use super::cuts::js_num;
use super::shot::{derive_shot, used_sensor_height_mm, DerivedShot, SUBJECT_HEIGHT_M};

fn num_at(v: Option<&Value>, k: &str) -> f64 {
	js_num(v.and_then(|o| o.get(k)))
}

/// A filmback argument (`{ sensorId, aspectRatio }`; a missing one is `{}`).
pub fn filmback_of(v: Option<&Value>) -> Filmback {
	Filmback { sensor_id: v.and_then(|f| f.get("sensorId")).and_then(Value::as_str).map(str::to_string), aspect_ratio: v.and_then(|f| f.get("aspectRatio")).and_then(Value::as_f64) }
}

fn num(x: f64) -> Value {
	Value::Num(x)
}

fn vec3_value(x: f64, y: f64, z: f64) -> Value {
	Value::obj(vec![("x", num(x)), ("y", num(y)), ("z", num(z))])
}

/// An interpolated framing as the JS writes it: `{ pos, yaw, pitch, fovDeg, rollDeg? }`.
pub fn framing_value(f: &Framing) -> Value {
	let mut o = Value::obj(vec![("pos", vec3_value(f.pos.x, f.pos.y, f.pos.z)), ("yaw", num(f.yaw)), ("pitch", num(f.pitch)), ("fovDeg", num(f.fov_deg))]);
	if let Some(r) = f.roll_deg {
		o.set("rollDeg", num(r));
	}
	o
}

/// `of undefined` / `of null`: how a JS TypeError names what it read from.
fn missing(v: Option<&Value>) -> &'static str {
	if matches!(v, Some(Value::Null)) { "null" } else { "undefined" }
}

fn framing_arg(v: Option<&Value>) -> Result<Framing, String> {
	let Some(f) = v.filter(|v| !v.is_null()) else { return Err(format!("Cannot read properties of {} (reading 'pos')", missing(v))) };
	Framing::from_value(f).ok_or_else(|| format!("Cannot read properties of {} (reading 'x')", missing(f.get("pos"))))
}

fn anchor_point(v: Option<&Value>) -> (f64, f64) {
	(num_at(v, "x"), num_at(v, "z"))
}

/// The anchor argument: `{ x, z }` or `{ from, to }` (`anchor.from ?? anchor`).
fn anchor_of(v: Option<&Value>) -> ((f64, f64), (f64, f64)) {
	let pick = |k: &str| match v.and_then(|a| a.get(k)) {
		Some(p) if !p.is_null() => anchor_point(Some(p)),
		_ => anchor_point(v),
	};
	(pick("from"), pick("to"))
}

/// JS `interpolateFraming(a, b, anchor, t, ease = easeInOut, filmback)` over JS values.
pub fn interpolate_framing_value(a: Option<&Value>, b: Option<&Value>, anchor: Option<&Value>, t: Option<&Value>, ease: Option<&str>, filmback: Option<&Value>) -> Result<Value, String> {
	let (fa, fb) = (framing_arg(a)?, framing_arg(b)?);
	let ease = ease_named(ease).unwrap_or(ease_in_out);
	Ok(framing_value(&interpolate_framing(&fa, &fb, anchor_of(anchor), js_num(t), ease, &filmback_of(filmback))))
}

/// JS `cameraMoveAt(keys, subject, frame, filmback)` over JS values (`subject` a ground point or `{ from, to }`): the
/// first or last key's framing as it is stored, otherwise the interpolated record; null without keys.
pub fn camera_move_at_value(keys: Option<&Value>, subject: Option<&Value>, frame: Option<&Value>, filmback: Option<&Value>) -> Result<Value, String> {
	let keys = keys.and_then(Value::as_arr).ok_or("Cannot read properties of undefined (reading 'length')")?;
	let (Some(first), Some(last)) = (keys.first(), keys.last()) else { return Ok(Value::Null) };
	let f = js_num(frame);
	let at = |k: &Value| js_num(k.get("frame"));
	let stored = |k: &Value| k.get("framing").cloned().unwrap_or(Value::Null);
	if f <= at(first) {
		return Ok(stored(first));
	}
	if f >= at(last) {
		return Ok(stored(last));
	}
	for pair in keys.windows(2) {
		let (a, b) = (&pair[0], &pair[1]);
		if f <= at(b) {
			let (fa, fb) = (framing_arg(a.get("framing"))?, framing_arg(b.get("framing"))?);
			let ease = ease_named(a.get("ease").and_then(Value::as_str)).unwrap_or(ease_in_out);
			let t = (f - at(a)) / (at(b) - at(a));
			return Ok(framing_value(&interpolate_framing(&fa, &fb, anchor_of(subject), t, ease, &filmback_of(filmback))));
		}
	}
	Ok(stored(last))
}

/// JS `CAMERA_PRESETS` (per-preset data of the JS, rule 2): id, label, azimuthDeg, height, focalMm, subjectFraction.
pub const CAMERA_PRESETS: [(&str, &str, f64, f64, f64, f64); 2] = [
	("mocapLocomotion", "Mocap: locomotion", 45.0, 2.4, 80.0, 0.55),
	("mocapInteraction", "Mocap: interaction", 45.0, 2.4, 38.0, 0.35),
];

/// JS `cameraPresetFraming(id, subject = {}, filmback = {})`: `{ id, pos, yaw, pitch, fovDeg, focalMm }` or null.
pub fn camera_preset_framing(id: Option<&Value>, subject: Option<&Value>, filmback: Option<&Value>) -> Result<Value, String> {
	let name = id.map(|v| super::cuts::js_string(Some(v)));
	// `CAMERA_PRESETS[id]` also finds what every JS object inherits (a function or the prototype, with none of a
	// preset's numbers: the answer is all NaN, as the JS gives it)
	let inherited = name.as_deref().is_some_and(|n| OBJECT_PROTOTYPE_NAMES.contains(&n));
	let preset = name.as_deref().and_then(|id| CAMERA_PRESETS.iter().find(|p| p.0 == id)).copied();
	let Some((_, _, azimuth_deg, height_m, focal_mm, fraction)) = preset.or(inherited.then_some(("", "", f64::NAN, f64::NAN, f64::NAN, f64::NAN))) else { return Ok(Value::Null) };
	let pid = name.unwrap_or_default();
	// `subject = {}` and `filmback = {}` fill an undefined argument only: a null one throws
	if matches!(subject, Some(Value::Null)) {
		return Err("Cannot read properties of null (reading 'x')".into());
	}
	if matches!(filmback, Some(Value::Null)) {
		return Err("Cannot read properties of null (reading 'sensorId')".into());
	}
	let finite = |k: &str| subject.and_then(|s| s.get(k)).and_then(Value::as_f64).filter(|v| v.is_finite());
	let x = finite("x").unwrap_or(0.0);
	let z = finite("z").unwrap_or(0.0);
	let height = finite("height").unwrap_or(SUBJECT_HEIGHT_M);
	let fb = filmback_of(filmback);
	let fov_deg = (focal_mm_to_fov(focal_mm, fb.sensor_id.as_deref(), fb.aspect_ratio) * 180.0) / math::PI;
	let distance = height / (2.0 * fraction * math::tan((fov_deg * math::PI) / 360.0));
	let az = (azimuth_deg * math::PI) / 180.0;
	let pos = Vector3::new(x + distance * math::sin(az), height_m, z + distance * math::cos(az));
	let (yaw, pitch) = aim_at(pos, Vector3::new(x, height * 0.52, z));
	if preset.is_none() {
		// `pos.y` and `focalMm` are undefined there: left out of the record
		return Ok(Value::obj(vec![("id", Value::Str(pid)), ("pos", Value::obj(vec![("x", num(pos.x)), ("z", num(pos.z))])), ("yaw", num(yaw)), ("pitch", num(pitch)), ("fovDeg", num(fov_deg))]));
	}
	Ok(Value::obj(vec![("id", Value::Str(pid)), ("pos", vec3_value(pos.x, pos.y, pos.z)), ("yaw", num(yaw)), ("pitch", num(pitch)), ("fovDeg", num(fov_deg)), ("focalMm", num(focal_mm))]))
}

/// The names every JS object inherits from `Object.prototype` (what `CAMERA_PRESETS[id]` finds besides a preset).
const OBJECT_PROTOTYPE_NAMES: [&str; 12] = [
	"constructor",
	"hasOwnProperty",
	"isPrototypeOf",
	"propertyIsEnumerable",
	"toLocaleString",
	"toString",
	"valueOf",
	"__proto__",
	"__defineGetter__",
	"__defineSetter__",
	"__lookupGetter__",
	"__lookupSetter__",
];

/// JS `captureFraming({ pos, yaw, pitch, fovDeg, rollDeg = 0 })`: the fields as given (an undefined one left out).
pub fn capture_framing(state: Option<&Value>) -> Result<Value, String> {
	let state = state.filter(|s| !s.is_null()).ok_or("Cannot destructure the framing: it is undefined")?;
	let pos = state.get("pos").filter(|p| !p.is_null()).ok_or("Cannot read properties of undefined (reading 'x')")?;
	let mut p = Value::obj::<&str>(vec![]);
	for k in ["x", "y", "z"] {
		if let Some(v) = pos.get(k) {
			p.set(k, v.clone());
		}
	}
	let mut out = Value::obj(vec![("pos", p)]);
	for k in ["yaw", "pitch", "fovDeg"] {
		if let Some(v) = state.get(k) {
			out.set(k, v.clone());
		}
	}
	if super::camera_block::truthy(state.get("rollDeg")) {
		out.set("rollDeg", state.get("rollDeg").unwrap().clone());
	}
	Ok(out)
}

/// `deriveShot`'s answer as the JS object.
pub fn derived_shot_value(s: &DerivedShot) -> Value {
	Value::obj(vec![
		("sizeLabel", Value::str(&s.size_label)),
		("sizeContext", Value::str(&s.size_context)),
		("levelLabel", Value::str(&s.level_label)),
		("levelPhrase", Value::str(&s.level_phrase)),
		("viewShort", Value::str(&s.view_short)),
		("viewPhrase", Value::str(&s.view_phrase)),
		("focalMm", num(s.focal_mm)),
		("exactFocalMm", num(s.exact_focal_mm)),
		("sensorId", Value::str(&s.sensor_id)),
		("usedSensorHeightMm", num(s.used_sensor_height_mm)),
		("distance", num(s.distance)),
		("screenFraction", num(s.screen_fraction)),
		("elevationDeg", num(s.elevation_deg)),
	])
}

const DEG: f64 = 180.0 / math::PI;
// Below these deltas the camera is, cinematically speaking, not doing that.
const STILL_POS_M: f64 = 0.12;
const STILL_ANGLE_DEG: f64 = 6.0;
const DOLLY_M: f64 = 0.3;
const CRANE_M: f64 = 0.4;
const ORBIT_DEG: f64 = 20.0;
const ZOOM_MM: f64 = 10.0;
const VERTIGO_MM: f64 = 8.0;
const VERTIGO_SIZE_DRIFT: f64 = 0.15;

fn js_sign(x: f64) -> f64 {
	if x > 0.0 {
		1.0
	} else if x < 0.0 {
		-1.0
	} else {
		x
	}
}

/// JS `classifyMove(a, b, subject, { durationS = 3, height = SUBJECT_HEIGHT_M, sensorId, aspectRatio } = {})`: the move
/// named from the geometry, `{ id, label, phrase, tempo, from, to, deltas }`. The phrase is text a model reads.
pub fn classify_move(a: Option<&Value>, b: Option<&Value>, subject: Option<&Value>, opts: Option<&Value>) -> Result<Value, String> {
	let (fa, fb) = (framing_arg(a)?, framing_arg(b)?);
	let opt = |k: &str| opts.and_then(|o| o.get(k));
	let duration_s = match opt("durationS") {
		None => 3.0,
		v => js_num(v),
	};
	let height = match opt("height") {
		None => SUBJECT_HEIGHT_M,
		v => js_num(v),
	};
	let sensor_id = opt("sensorId").and_then(Value::as_str).map(str::to_string);
	let aspect_ratio = opt("aspectRatio").and_then(Value::as_f64);
	let filmback = Filmback { sensor_id: sensor_id.clone(), aspect_ratio };
	let anchor = anchor_point(subject);
	let da = decompose(&fa, anchor, &filmback);
	let db = decompose(&fb, anchor, &filmback);
	let subject3 = (anchor.0, anchor.1, num_at(subject, "rot"));
	let derive = |f: &Framing| derive_shot([f.pos.x, f.pos.y, f.pos.z], subject3, (f.fov_deg * math::PI) / 180.0, height, sensor_id.as_deref(), aspect_ratio);
	let (shot_a, shot_b) = (derive(&fa), derive(&fb));

	let dr = db.r - da.r;
	let d_az_deg = shortest_arc(da.azimuth, db.azimuth) * DEG;
	let dh = db.height - da.height;
	let d_focal = db.focal_mm - da.focal_mm;
	let d_focal24 = (d_focal * 24.0) / used_sensor_height_mm(sensor_id.as_deref(), aspect_ratio);
	let d_yaw_deg = shortest_arc(fa.yaw, fb.yaw) * DEG;
	let d_pitch_deg = (fb.pitch - fa.pitch) * DEG;
	let pos_delta = math::hypot3(fb.pos.x - fa.pos.x, fb.pos.y - fa.pos.y, fb.pos.z - fa.pos.z);
	let size_drift = (shot_b.screen_fraction - shot_a.screen_fraction).abs() / js_max(shot_a.screen_fraction, 1e-6);

	let travel = math::hypot3(dr.abs(), (d_az_deg.abs() / DEG) * ((da.r + db.r) / 2.0), dh);
	let speed = travel / js_max(duration_s, 0.1);
	let tempo = if travel < STILL_POS_M {
		""
	} else if speed < 0.35 {
		"slow "
	} else if speed > 1.4 {
		"fast "
	} else {
		""
	};
	let still = pos_delta < STILL_POS_M;
	let sizes = format!("from a {} to a {}", shot_a.size_label, shot_b.size_label);
	let (id, label, phrase): (String, String, String);
	if still && d_yaw_deg.abs() < STILL_ANGLE_DEG && d_pitch_deg.abs() < STILL_ANGLE_DEG && d_focal24.abs() < ZOOM_MM {
		id = "static".into();
		label = "Static / locked-off".into();
		phrase = "static, locked-off shot".into();
	} else if still && d_focal24.abs() >= ZOOM_MM {
		id = if d_focal > 0.0 { "zoom-in" } else { "zoom-out" }.into();
		label = if d_focal > 0.0 { "Zoom in" } else { "Zoom out" }.into();
		phrase = format!("a {tempo}zoom {} {sizes}", if d_focal > 0.0 { "in, tightening" } else { "out, widening" });
	} else if still {
		// the tripod stays put; only the head moves
		if d_yaw_deg.abs() >= d_pitch_deg.abs() {
			let side = if d_yaw_deg > 0.0 { "left" } else { "right" };
			id = format!("pan-{side}");
			label = format!("Pan {side}");
			phrase = format!("a {tempo}pan to the {side}");
		} else {
			let way = if d_pitch_deg > 0.0 { "up" } else { "down" };
			id = format!("tilt-{way}");
			label = format!("Tilt {way}");
			phrase = format!("a {tempo}tilt {way}");
		}
	} else if dr.abs() >= DOLLY_M && d_focal24.abs() >= VERTIGO_MM && js_sign(d_focal) == js_sign(dr) && size_drift <= VERTIGO_SIZE_DRIFT {
		id = "dolly-zoom".into();
		label = "Dolly-zoom (vertigo)".into();
		phrase = format!(
			"a dolly-zoom (vertigo effect), the camera {} while the lens compensates to hold the subject's size, the background {}",
			if dr < 0.0 { "pushing in" } else { "pulling back" },
			if dr < 0.0 { "stretching away" } else { "compressing in" }
		);
	} else if d_az_deg.abs() >= ORBIT_DEG {
		id = "orbit".into();
		label = "Orbit / arc".into();
		let radial = if dr <= -DOLLY_M {
			", closing in as it circles"
		} else if dr >= DOLLY_M {
			", drifting wider as it circles"
		} else {
			""
		};
		phrase = format!("a {tempo}orbit around the subject, arcing {} degrees{radial}", cc_doc::json::fmt_number(math::round(d_az_deg.abs())));
	} else if dh.abs() >= CRANE_M && dh.abs() >= dr.abs() * 0.8 {
		let way = if dh > 0.0 { "up" } else { "down" };
		id = format!("crane-{way}");
		label = format!("Crane {way}");
		phrase = format!("a {tempo}crane {way}, the camera {} from {} to {}", if dh > 0.0 { "rising" } else { "sinking" }, shot_a.level_label, shot_b.level_label);
	} else if dr <= -DOLLY_M {
		id = "push-in".into();
		label = "Push-in (dolly in)".into();
		let crane = if dh.abs() >= CRANE_M { format!(", craning {} as it moves", if dh > 0.0 { "up" } else { "down" }) } else { String::new() };
		phrase = format!("a {tempo}push-in (dolly in) {sizes}{crane}");
	} else if dr >= DOLLY_M {
		id = "pull-out".into();
		label = "Pull-out (dolly out)".into();
		let crane = if dh.abs() >= CRANE_M { format!(", craning {} as it moves", if dh > 0.0 { "up" } else { "down" }) } else { String::new() };
		phrase = format!("a {tempo}pull-out (dolly out) {sizes}{crane}");
	} else {
		id = "tracking".into();
		label = "Tracking / follow".into();
		phrase = format!("a {tempo}tracking move");
	}
	Ok(Value::obj(vec![
		("id", Value::Str(id)),
		("label", Value::Str(label)),
		("phrase", Value::Str(phrase)),
		("tempo", Value::str(tempo.trim())),
		("from", derived_shot_value(&shot_a)),
		("to", derived_shot_value(&shot_b)),
		(
			"deltas",
			Value::obj(vec![
				("dr", num(dr)),
				("dAzDeg", num(d_az_deg)),
				("dh", num(dh)),
				("dFocal", num(d_focal)),
				("dFocal24mm", num(d_focal24)),
				("dYawDeg", num(d_yaw_deg)),
				("dPitchDeg", num(d_pitch_deg)),
				("posDelta", num(pos_delta)),
				("sizeDrift", num(size_drift)),
			]),
		),
	]))
}

fn label_part(shot: Option<&Value>) -> String {
	format!("{} {}mm", super::cuts::js_string(shot.and_then(|s| s.get("sizeLabel"))), super::cuts::js_string(shot.and_then(|s| s.get("focalMm")))).to_uppercase()
}

fn move_label(m: &Value) -> String {
	super::cuts::js_string(m.get("label")).to_uppercase()
}

/// JS `moveSlate(move)`: "MEDIUM SHOT 35MM → CLOSE-UP 85MM · PUSH-IN (DOLLY IN)" (text a model reads).
pub fn move_slate(m: &Value) -> String {
	format!("{} → {} · {}", label_part(m.get("from")), label_part(m.get("to")), move_label(m))
}

/// JS `moveSequenceSlate(segments)`.
pub fn move_sequence_slate(segments: &[Value]) -> String {
	match segments {
		[] => String::new(),
		[one] => move_slate(one),
		_ => {
			let mut parts = vec![label_part(segments[0].get("from"))];
			for seg in segments {
				parts.push(format!("{} → {}", move_label(seg), label_part(seg.get("to"))));
			}
			parts.join(" · ")
		}
	}
}

/// JS `moveSequencePhrase(segments)`: each segment's phrase, chained in time order (text a model reads).
pub fn move_sequence_phrase(segments: &[Value]) -> String {
	segments.iter().map(|s| super::cuts::js_string(s.get("phrase"))).collect::<Vec<_>>().join(", then ")
}
