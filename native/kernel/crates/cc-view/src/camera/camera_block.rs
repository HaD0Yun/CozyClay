//! Port of `src/camera-block.js` (170 lines at 251d40bb), lane screen-camera: `createCameraBlock` (the complete
//! camera instruction a shot owns) and `cameraRoll`. The JS is the specification (PORT-screen.md). Lane bind-camera added
//! the block as the JS object it is (`create_camera_block_value`, `cloneCameraBlock`, `updateCameraBlock`) for the cuts
//! editors and the lens. Not ported: `removeCameraRail`.

use super::camera_rail_head::{clone_rail_head, crane_mark_turn, RailHead};
use super::speed_envelope::{create_timing, timing_is_flat, Timing};
use cc_doc::json::Value;

/// A shot's follow settings (`CAMERA_FOLLOW_DEFAULTS` overlaid with the stored `followCam`).
#[derive(Debug, Clone, PartialEq)]
pub struct FollowCam {
	pub distance: f64,
	pub height: f64,
	pub response: f64,
	pub lead: f64,
	pub rail_start_mode: String,
	pub pitch_offset_deg: f64,
	pub orbit_offset_deg: f64,
}

/// A rail's aim: up to 4 cast ids (their middle, at a height or their own) or one world point.
#[derive(Debug, Clone, PartialEq)]
pub enum RailAim {
	Cast { ids: Vec<String>, height: Option<f64>, picked: bool },
	Point(f64, f64, f64),
}

/// The per-frame aim a rail shot recorded (`aimTake`): yaw and pitch from `start_frame` of the shot.
#[derive(Debug, Clone, PartialEq)]
pub struct AimTake {
	pub start_frame: i64,
	pub samples: Vec<(f64, f64)>,
}

/// `createCameraBlock(input)`.
#[derive(Debug, Clone, PartialEq)]
pub struct CameraBlock {
	/// "keys", "follow" or "rail".
	pub mode: String,
	pub follow_cam: FollowCam,
	pub camera_rail: Option<Vec<(f64, f64)>>,
	/// The stored `railFollow` (`{ mode: "off" }`, `{ mode: "range", startFrame, endFrame }`), Null otherwise.
	pub rail_follow: Value,
	/// Crane marks `(t, height, yawDeg, pitchDeg)`.
	pub crane_height: Option<Vec<(f64, f64, f64, f64)>>,
	pub dolly_timing: Option<Timing>,
	pub aim: Option<RailAim>,
	pub head: Option<RailHead>,
	pub focal_mm: Option<f64>,
	pub roll_deg: f64,
	pub aim_take: Option<AimTake>,
}

fn n(v: &Value, k: &str) -> Option<f64> {
	v.get(k).and_then(Value::as_f64)
}

/// JS `cameraRoll(value)`: wrapped into -180..180 (the seam keeps the input's side); 0 for a non-number.
pub fn camera_roll(value: &Value) -> f64 {
	let Some(v) = value.as_f64().filter(|v| v.is_finite()) else { return 0.0 };
	let wrapped = ((((v + 180.0) % 360.0) + 360.0) % 360.0) - 180.0;
	if wrapped == -180.0 {
		return if v > 0.0 { 180.0 } else { -180.0 };
	}
	wrapped + 0.0
}

fn clone_crane_height(value: &Value) -> Option<Vec<(f64, f64, f64, f64)>> {
	if !matches!(value, Value::Obj(_)) {
		return None;
	}
	let raw: Vec<Value> = if let Some(points) = value.get("points").and_then(Value::as_arr) {
		points.to_vec()
	} else {
		match (n(value, "start").filter(|v| v.is_finite()), n(value, "end").filter(|v| v.is_finite())) {
			(Some(s), Some(e)) => vec![Value::obj(vec![("t", Value::Num(0.0)), ("height", Value::Num(s))]), Value::obj(vec![("t", Value::Num(1.0)), ("height", Value::Num(e))])],
			_ => return None,
		}
	};
	let mut cleaned: Vec<(f64, f64, f64, f64)> = raw
		.iter()
		.filter(|p| n(p, "t").is_some_and(f64::is_finite) && n(p, "height").is_some_and(f64::is_finite))
		.map(|p| {
			let (yaw, pitch) = crane_mark_turn(p);
			(0f64.max(1f64.min(n(p, "t").unwrap())), 0.1f64.max(n(p, "height").unwrap()), yaw, pitch)
		})
		.collect();
	// Array.prototype.sort is stable, as is sort_by
	cleaned.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
	let len = cleaned.len();
	let cleaned: Vec<_> = cleaned.iter().enumerate().filter(|(i, p)| *i == len - 1 || cleaned[i + 1].0 - p.0 > 1e-6).map(|(_, p)| *p).take(8).collect();
	if cleaned.len() < 2 {
		return None;
	}
	let mut cleaned = cleaned;
	cleaned[0].0 = 0.0;
	let last = cleaned.len() - 1;
	cleaned[last].0 = 1.0;
	Some(cleaned)
}

fn clone_rail_aim(value: &Value) -> Option<RailAim> {
	let ids: Vec<String> = value.get("ids").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(|v| v.as_str().filter(|s| !s.is_empty()).map(str::to_string)).take(4).collect();
	if !ids.is_empty() {
		return Some(RailAim::Cast { ids, height: n(value, "height").filter(|h| h.is_finite()), picked: value.get("picked") == Some(&Value::Bool(true)) });
	}
	let p = value.get("point")?;
	let (x, y, z) = (n(p, "x")?, n(p, "y")?, n(p, "z")?);
	(x.is_finite() && y.is_finite() && z.is_finite()).then_some(RailAim::Point(x, y, z))
}

fn clone_aim_take(value: &Value) -> Option<AimTake> {
	let start = n(value, "startFrame")?;
	if start.fract() != 0.0 || start < 0.0 {
		return None;
	}
	let samples = value.get("samples").and_then(Value::as_arr)?;
	if samples.is_empty() || start + samples.len() as f64 > 28800.0 {
		return None;
	}
	let parsed: Option<Vec<(f64, f64)>> = samples.iter().map(|s| Some((n(s, "yaw").filter(|v| v.is_finite())?, n(s, "pitch").filter(|v| v.is_finite())?))).collect();
	Some(AimTake { start_frame: start as i64, samples: parsed? })
}

/// JS `createCameraBlock(input)`.
pub fn create_camera_block(input: &Value) -> CameraBlock {
	let value = if matches!(input, Value::Obj(_)) { input.clone() } else { Value::obj::<&str>(vec![]) };
	let mode = value.get("mode").and_then(Value::as_str).filter(|m| matches!(*m, "keys" | "follow" | "rail")).unwrap_or("keys").to_string();
	let fc = value.get("followCam").filter(|f| matches!(f, Value::Obj(_)));
	let get = |k: &str, d: f64| fc.and_then(|f| f.get(k)).and_then(Value::as_f64).unwrap_or(d);
	let follow_cam = FollowCam {
		distance: get("distance", 3.0),
		height: get("height", 1.6),
		response: get("response", 0.7),
		lead: get("lead", 0.25),
		rail_start_mode: fc.and_then(|f| f.get("railStartMode")).and_then(Value::as_str).unwrap_or("head").to_string(),
		pitch_offset_deg: get("pitchOffsetDeg", 0.0),
		orbit_offset_deg: get("orbitOffsetDeg", 0.0),
	};
	let camera_rail: Option<Vec<(f64, f64)>> = value.get("cameraRail").and_then(Value::as_arr).map(|pts| pts.iter().map(|p| (n(p, "x").unwrap_or(f64::NAN), n(p, "z").unwrap_or(f64::NAN))).collect());
	let rail_follow = match value.get("railFollow") {
		Some(v @ Value::Obj(_)) => match v.get("mode").and_then(Value::as_str) {
			Some("off") => Value::obj(vec![("mode", Value::str("off"))]),
			Some("range") => Value::obj(vec![("mode", Value::str("range")), ("startFrame", v.get("startFrame").cloned().unwrap_or(Value::Null)), ("endFrame", v.get("endFrame").cloned().unwrap_or(Value::Null))]),
			_ => Value::Null,
		},
		_ => Value::Null,
	};
	let crane_height = value.get("craneHeight").and_then(clone_crane_height).or_else(|| {
		(mode == "rail" && camera_rail.is_some()).then(|| vec![(0.0, follow_cam.height, 0.0, 0.0), (1.0, follow_cam.height, 0.0, 0.0)])
	});
	let timing = value.get("dollyTiming").and_then(create_timing);
	let dolly_timing = if timing_is_flat(timing.as_ref()) { None } else { timing };
	let has_rail = camera_rail.is_some();
	CameraBlock {
		aim: if has_rail { value.get("aim").and_then(clone_rail_aim) } else { None },
		head: if has_rail { value.get("head").and_then(clone_rail_head) } else { None },
		focal_mm: if has_rail { n(&value, "focalMm").filter(|f| f.is_finite() && *f > 0.0) } else { None },
		roll_deg: if has_rail { camera_roll(value.get("rollDeg").unwrap_or(&Value::Null)) } else { 0.0 },
		aim_take: if has_rail { value.get("aimTake").and_then(clone_aim_take) } else { None },
		mode,
		follow_cam,
		camera_rail,
		rail_follow,
		crane_height,
		dolly_timing,
	}
}

// ---- The block as the JS value it is (lane bind-camera): the cuts editors and the lens write blocks back into the
// document, so they need `createCameraBlock`'s object, key for key, not the typed reading above.

/// JS truthiness of a JSON value (`undefined` is `None`).
pub fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}

fn timing_value(t: &Timing) -> Value {
	Value::obj(vec![
		("cuts", Value::Arr(t.cuts.iter().map(|(t, d)| Value::obj(vec![("t", Value::Num(*t)), ("d", Value::Num(*d))])).collect())),
		("envelopes", Value::Arr(t.envelopes.iter().map(|e| Value::Arr(e.iter().map(|v| Value::Num(*v)).collect())).collect())),
	])
}

const FOLLOW_DEFAULTS: [(&str, f64); 7] = [("distance", 3.0), ("height", 1.6), ("response", 0.7), ("lead", 0.25), ("railStartMode", f64::NAN), ("pitchOffsetDeg", 0.0), ("orbitOffsetDeg", 0.0)];

/// JS `createCameraBlock(input)` as the object it answers (`{ mode, followCam, cameraRail, railFollow, craneHeight,
/// dollyTiming, aim?, head?, focalMm?, rollDeg?, aimTake? }`).
pub fn create_camera_block_value(input: Option<&Value>) -> Value {
	let empty = Value::obj::<&str>(vec![]);
	let value = match input {
		Some(v @ Value::Obj(_)) => v,
		_ => &empty,
	};
	let mode = value.get("mode").and_then(Value::as_str).filter(|m| matches!(*m, "keys" | "follow" | "rail")).unwrap_or("keys");
	// `{ ...CAMERA_FOLLOW_DEFAULTS, ...(value.followCam ?? {}) }`
	let mut follow_cam = Value::obj(FOLLOW_DEFAULTS.iter().map(|(k, d)| (*k, if *k == "railStartMode" { Value::str("head") } else { Value::Num(*d) })).collect());
	if let Some(Value::Obj(fields)) = value.get("followCam") {
		for (k, v) in fields {
			follow_cam.set(k, v.clone());
		}
	}
	let follow_height = follow_cam.get("height").cloned().unwrap_or(Value::Null);
	// cloneRail: `points.map((point) => ({ x: point.x, z: point.z }))` (an undefined coordinate is left out)
	let camera_rail = match value.get("cameraRail") {
		Some(Value::Arr(points)) => Value::Arr(
			points
				.iter()
				.map(|p| {
					let mut o = Value::obj::<&str>(vec![]);
					for k in ["x", "z"] {
						if let Some(c) = p.get(k) {
							o.set(k, c.clone());
						}
					}
					o
				})
				.collect(),
		),
		_ => Value::Null,
	};
	let has_rail = !camera_rail.is_null();
	let rail_follow = match value.get("railFollow") {
		Some(v @ Value::Obj(_)) => match v.get("mode").and_then(Value::as_str) {
			Some("off") => Value::obj(vec![("mode", Value::str("off"))]),
			Some("range") => {
				let mut o = Value::obj(vec![("mode", Value::str("range"))]);
				for k in ["startFrame", "endFrame"] {
					if let Some(f) = v.get(k) {
						o.set(k, f.clone());
					}
				}
				o
			}
			_ => Value::Null,
		},
		_ => Value::Null,
	};
	let crane_height = match value.get("craneHeight").and_then(clone_crane_height) {
		Some(points) => Value::obj(vec![(
			"points",
			Value::Arr(
				points
					.iter()
					.map(|(t, h, yaw, pitch)| {
						let mut o = Value::obj(vec![("t", Value::Num(*t)), ("height", Value::Num(*h))]);
						if *yaw != 0.0 {
							o.set("yawDeg", Value::Num(*yaw));
						}
						if *pitch != 0.0 {
							o.set("pitchDeg", Value::Num(*pitch));
						}
						o
					})
					.collect(),
			),
		)]),
		None if mode == "rail" && has_rail => Value::obj(vec![(
			"points",
			Value::Arr(vec![Value::obj(vec![("t", Value::Num(0.0)), ("height", follow_height.clone())]), Value::obj(vec![("t", Value::Num(1.0)), ("height", follow_height)])]),
		)]),
		None => Value::Null,
	};
	let timing = value.get("dollyTiming").and_then(create_timing);
	let dolly_timing = match timing {
		Some(t) if !timing_is_flat(Some(&t)) => timing_value(&t),
		_ => Value::Null,
	};
	let mut out = Value::obj(vec![
		("mode", Value::str(mode)),
		("followCam", follow_cam),
		("cameraRail", camera_rail),
		("railFollow", rail_follow),
		("craneHeight", crane_height),
		("dollyTiming", dolly_timing),
	]);
	if has_rail {
		match value.get("aim").and_then(clone_rail_aim) {
			Some(RailAim::Cast { ids, height, picked }) => {
				let mut o = Value::obj(vec![("ids", Value::Arr(ids.into_iter().map(Value::Str).collect()))]);
				if let Some(h) = height {
					o.set("height", Value::Num(h));
				}
				if picked {
					o.set("picked", Value::Bool(true));
				}
				out.set("aim", o);
			}
			Some(RailAim::Point(x, y, z)) => out.set("aim", Value::obj(vec![("point", Value::obj(vec![("x", Value::Num(x)), ("y", Value::Num(y)), ("z", Value::Num(z))]))])),
			None => {}
		}
		if let Some(head) = value.get("head").and_then(clone_rail_head) {
			let mut o = Value::obj::<&str>(vec![]);
			if !head.follow {
				o.set("follow", Value::Bool(false));
			}
			o.set("yawDeg", Value::Num(head.yaw_deg));
			o.set("pitchDeg", Value::Num(head.pitch_deg));
			out.set("head", o);
		}
		if let Some(f) = n(value, "focalMm").filter(|f| f.is_finite() && *f > 0.0) {
			out.set("focalMm", Value::Num(f));
		}
		let roll = camera_roll(value.get("rollDeg").unwrap_or(&Value::Null));
		if roll != 0.0 {
			out.set("rollDeg", Value::Num(roll));
		}
		if let Some(take) = value.get("aimTake").and_then(clone_aim_take) {
			out.set(
				"aimTake",
				Value::obj(vec![
					("startFrame", Value::Num(take.start_frame as f64)),
					("samples", Value::Arr(take.samples.iter().map(|(y, p)| Value::obj(vec![("yaw", Value::Num(*y)), ("pitch", Value::Num(*p))])).collect())),
				]),
			);
		}
	}
	out
}

/// JS `cloneCameraBlock(camera)`.
pub fn clone_camera_block_value(camera: Option<&Value>) -> Value {
	create_camera_block_value(camera)
}

/// JS `updateCameraBlock(camera, patch)`.
pub fn update_camera_block_value(camera: Option<&Value>, patch: &Value) -> Value {
	let current = create_camera_block_value(camera);
	let empty = Value::obj::<&str>(vec![]);
	let change = if matches!(patch, Value::Obj(_)) { patch } else { &empty };
	let mut merged = current.clone();
	for (k, v) in change.as_obj().unwrap_or(&[]) {
		merged.set(k, v.clone());
	}
	let follow = match change.get("followCam") {
		Some(f) if truthy(Some(f)) => {
			let mut o = current.get("followCam").cloned().unwrap_or(Value::Null);
			if let Value::Obj(fields) = f {
				for (k, v) in fields {
					o.set(k, v.clone());
				}
			}
			o
		}
		_ => current.get("followCam").cloned().unwrap_or(Value::Null),
	};
	merged.set("followCam", follow);
	for k in ["cameraRail", "railFollow", "craneHeight", "dollyTiming"] {
		let v = change.get(k).or_else(|| current.get(k)).cloned().unwrap_or(Value::Null);
		merged.set(k, v);
	}
	create_camera_block_value(Some(&merged))
}
