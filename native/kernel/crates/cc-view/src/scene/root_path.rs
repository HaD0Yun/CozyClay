//! Port of `src/root-path.js` (100 lines at 251d40bb), lane screen-scene: where a cast member stands at a frame
//! (its pins, `layer.waypoints`, for a proxy figure without a take). With `samplePlacement` of
//! `src/motion/placement-keys.js` (pose-mode placement keys; 0 rows carry them in the corpus).

use super::js::{finite, num_or};
use super::proxy_figure_shape::proxy_hip_lift;
use cc_doc::json::Value;
use cc_doc::math;

/// JS `PIN_TRANSITION_SECONDS`.
pub const PIN_TRANSITION_SECONDS: f64 = 0.5;

/// A placement: what root-path.js answers ({ x, y?, z, rot, posture, pose }).
#[derive(Debug, Clone)]
pub struct Placement {
	pub x: f64,
	pub y: Option<f64>,
	pub z: f64,
	pub rot: f64,
	pub posture: Value,
	pub pose: Value,
}

#[derive(Debug, Clone)]
struct Pin {
	frame: f64,
	x: f64,
	z: f64,
	travel: f64,
	heading: f64,
	posture: String,
	y: f64,
}

fn smooth(u: f64) -> f64 {
	if u <= 0.0 {
		0.0
	} else if u >= 1.0 {
		1.0
	} else {
		u * u * (3.0 - 2.0 * u)
	}
}
/// JS `%`: the sign of the dividend.
fn js_rem(a: f64, b: f64) -> f64 {
	a % b
}
fn turn(from: f64, to: f64, u: f64) -> f64 {
	if u >= 1.0 {
		to
	} else if u <= 0.0 {
		from
	} else {
		from + (js_rem(js_rem(to - from, 360.0) + 540.0, 360.0) - 180.0) * u
	}
}

fn sample_leg(from: &Pin, to: &Pin, frame: f64, fps: f64, scale: f64) -> (f64, f64, f64, String, f64) {
	let frames = to.frame - from.frame;
	let moving = (to.x - from.x) != 0.0 || (to.z - from.z) != 0.0;
	let weight = if frames > 0.0 { ((frame - from.frame) / frames).max(0.0).min(1.0) } else { 1.0 };
	let span = (PIN_TRANSITION_SECONDS * fps).min(frames.max(0.0));
	let left = to.frame - frame;
	let since = frame - from.frame;
	let heading = if moving {
		let turn_span = span.min(frames / 2.0);
		if turn_span > 0.0 && left < turn_span {
			turn(to.travel, to.heading, smooth(1.0 - left / turn_span))
		} else {
			turn(from.heading, to.travel, if turn_span > 0.0 { smooth(since / turn_span) } else { 1.0 })
		}
	} else {
		turn(from.heading, to.heading, if span > 0.0 { smooth(1.0 - left / span) } else { 1.0 })
	};
	let (posture, y);
	if moving && to.posture == from.posture {
		posture = to.posture.clone();
		y = from.y + (to.y - from.y) * weight;
	} else {
		let u = if span > 0.0 { (1.0 - left / span).max(0.0).min(1.0) } else { 1.0 };
		posture = if u >= 0.5 { to.posture.clone() } else { from.posture.clone() };
		let hips = |a: &Pin| a.y + proxy_hip_lift(&a.posture) * scale;
		y = hips(from) + (hips(to) - hips(from)) * smooth(u) - proxy_hip_lift(&posture) * scale;
	}
	(from.x + (to.x - from.x) * weight, from.z + (to.z - from.z) * weight, heading, posture, y)
}

/// JS `sampleRootPath(character, frame)`: (x, z, heading, posture, y), or None without pins.
pub fn sample_root_path(character: &Value, frame: f64) -> Option<(f64, f64, f64, String, f64)> {
	let fps = 24.0;
	let waypoints = character.get("layer").and_then(|l| l.get("waypoints")).and_then(Value::as_arr).unwrap_or(&[]);
	if waypoints.is_empty() {
		return None;
	}
	let scale = finite(character.get("scale")).filter(|s| *s > 0.0).unwrap_or(1.0);
	let posture0 = match character.get("posture").and_then(Value::as_str) {
		Some("sit") => "sit",
		Some("lie") => "lie",
		_ => "stand",
	};
	let num = |v: &Value, k: &str| super::js::to_number(v.get(k).unwrap_or(&Value::Null));
	let start = Pin {
		frame: 0.0,
		x: num(character, "x"),
		z: num(character, "z"),
		travel: 0.0,
		heading: finite(character.get("rot")).unwrap_or(0.0),
		posture: posture0.to_string(),
		y: finite(character.get("y")).unwrap_or(0.0),
	};
	if frame <= 0.0 {
		return Some((start.x, start.z, start.heading, start.posture, start.y));
	}
	let mut previous = start;
	for pin in waypoints {
		let (px, pz) = (num(pin, "x"), num(pin, "z"));
		let (dx, dz) = (px - previous.x, pz - previous.z);
		let travel = if dx != 0.0 || dz != 0.0 { math::atan2(dx, dz) * 180.0 / math::PI } else { previous.heading };
		let resolved = Pin {
			frame: num(pin, "frame"),
			x: px,
			z: pz,
			travel,
			heading: finite(pin.get("heading")).unwrap_or(travel),
			posture: match pin.get("posture").and_then(Value::as_str) {
				Some(p @ ("stand" | "sit" | "lie")) => p.to_string(),
				_ => previous.posture.clone(),
			},
			y: finite(pin.get("y")).unwrap_or(previous.y),
		};
		if frame <= resolved.frame {
			return Some(sample_leg(&previous, &resolved, frame, fps, scale));
		}
		previous = resolved;
	}
	Some((previous.x, previous.z, previous.heading, previous.posture, previous.y))
}

fn base(character: &Value) -> Placement {
	Placement {
		x: num_or(character.get("x"), f64::NAN),
		y: finite(character.get("y")),
		z: num_or(character.get("z"), f64::NAN),
		rot: num_or(character.get("rot"), f64::NAN),
		posture: character.get("posture").cloned().unwrap_or(Value::Null),
		pose: character.get("pose").cloned().unwrap_or(Value::Null),
	}
}

/// JS `resolveCharacterPlacement(character, frame)` without a take root.
pub fn resolve_character_placement(character: &Value, frame: f64) -> Placement {
	let mut out = base(character);
	if let Some((x, z, heading, posture, y)) = sample_root_path(character, frame) {
		out.x = x;
		out.z = z;
		out.rot = heading;
		out.posture = Value::Str(posture);
		out.y = Some(y);
	}
	out
}

/// placement-keys.js `samplePlacement(rows, frame)`.
pub fn sample_placement(rows: &[Value], frame: f64) -> Option<(f64, f64, f64)> {
	if rows.is_empty() {
		return None;
	}
	let n = |r: &Value, k: &str| super::js::to_number(r.get(k).unwrap_or(&Value::Null));
	let next = rows.iter().position(|r| n(r, "frame") >= frame);
	let pick = |r: &Value| (n(r, "x"), n(r, "z"), n(r, "rot"));
	match next {
		Some(0) => Some(pick(&rows[0])),
		_ if rows.len() == 1 => Some(pick(&rows[0])),
		None => Some(pick(&rows[rows.len() - 1])),
		Some(i) => {
			let (a, b) = (&rows[i - 1], &rows[i]);
			let tt = (frame - n(a, "frame")) / (n(b, "frame") - n(a, "frame"));
			// placement-keys.js wrap: the short way round in degrees
			let d = n(b, "rot") - n(a, "rot");
			let wrap = ((d % 360.0) + 540.0) % 360.0 - 180.0;
			Some((n(a, "x") + (n(b, "x") - n(a, "x")) * tt, n(a, "z") + (n(b, "z") - n(a, "z")) * tt, n(a, "rot") + wrap * tt))
		}
	}
}

/// Saved projects store a character's placement among the pose keys. Live cast
/// rows can already carry the decoded placementKeys. The pose crate supplies
/// the saved-key reader so playback uses the editor's interpolation rules.
pub type SavedPlacement = fn(&Value, f64) -> Option<(f64, f64, f64)>;

thread_local! {
	static SAVED: std::cell::Cell<Option<SavedPlacement>> = const { std::cell::Cell::new(None) };
}

pub fn set_saved_placement(reader: SavedPlacement) {
	SAVED.with(|r| r.set(Some(reader)));
}

/// JS `placementAt(character, frame)` without a take root (a take v3 has no root channel: sample-at.js rootAt
/// answers null for it, so the rigged characters of the corpus all come here).
pub fn placement_at(character: &Value, frame: f64) -> Placement {
	let keyed = match character.get("placementKeys").and_then(Value::as_arr) {
		Some(rows) => sample_placement(rows, frame),
		None => SAVED.with(|r| r.get().and_then(|read| read(character, frame))),
	};
	if let Some((x, z, rot)) = keyed {
		let mut p = base(character);
		p.x = x;
		p.z = z;
		p.rot = rot;
		return p;
	}
	if character.get("model").and_then(Value::as_str) == Some("proxy-figure") {
		return resolve_character_placement(character, frame);
	}
	base(character)
}
