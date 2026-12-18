//! Port of `src/motion/waypoints.js` (77 lines at 11051587), lane page-math: whether a root-path pin a hand drops
//! makes a leg a person could walk. The JS answered its messages in the page's language; here the verdict carries
//! each message's kind and the numbers it shows, written as the JS wrote them (`toFixed`, `Math.round`, a number's
//! own text), and the page's glue (`src/kernel/page-math.js`) puts them in the page's words.

use crate::handles::object_patch::to_fixed_text;
use cc_doc::json::{fmt_number, Value};
use cc_doc::math;

const SPEED_MIN_MPS: f64 = 0.5;
const SPEED_MAX_MPS: f64 = 3.0;
const HOLD_EPS_M: f64 = 0.05;
const MIN_PIN_GAP_FRAMES: f64 = 8.0;
const SPEED_RATIO_WARN: f64 = 2.0;
const TURN_RATE_WARN_DEG_PER_S: f64 = 120.0;
const NATURAL_WALK_MPS: f64 = 1.4;

/// A pin: its frame and its spot on the floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pin {
	pub frame: f64,
	pub x: f64,
	pub z: f64,
}

/// One message of a verdict: its kind and the numbers it shows, as text.
#[derive(Debug, Clone, PartialEq)]
pub struct Note {
	pub kind: &'static str,
	pub values: Vec<(&'static str, String)>,
}

/// `{ ok, error?, warnings }`.
#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
	pub ok: bool,
	pub error: Option<Note>,
	pub warnings: Vec<Note>,
}

/// `x.toFixed(digits)` as JS writes it, a value that is not finite included.
fn fixed(x: f64, digits: usize) -> String {
	if x.is_nan() {
		"NaN".into()
	} else if x.is_infinite() {
		if x > 0.0 { "Infinity".into() } else { "-Infinity".into() }
	} else if x.abs() >= 1e21 {
		number(x)
	} else {
		to_fixed_text(x, digits)
	}
}

/// A number in a template literal (`${x}`), as JS writes it.
fn number(x: f64) -> String {
	if x.is_nan() {
		"NaN".into()
	} else if x.is_infinite() {
		if x > 0.0 { "Infinity".into() } else { "-Infinity".into() }
	} else {
		fmt_number(x)
	}
}

fn refuse(kind: &'static str, values: Vec<(&'static str, String)>) -> Verdict {
	Verdict { ok: false, error: Some(Note { kind, values }), warnings: Vec::new() }
}

/// JS `judgeNextWaypoint(last, candidate, fps, prev, { slowLegs })`. Kinds: "gap" (minFrames, seconds, frame),
/// "fast" (speed, max, frame), "slow" (speed, min, frame, distance), and the warnings "ratio" (ratio) and "turn"
/// (degrees, seconds).
pub fn judge_next_waypoint(last: Pin, candidate: Pin, fps: f64, prev: Option<Pin>, slow_legs: bool) -> Verdict {
	let gap = candidate.frame - last.frame;
	if gap < MIN_PIN_GAP_FRAMES {
		return refuse("gap", vec![("minFrames", number(MIN_PIN_GAP_FRAMES)), ("seconds", fixed(MIN_PIN_GAP_FRAMES / fps, 1)), ("frame", number(last.frame + MIN_PIN_GAP_FRAMES))]);
	}
	let dist = math::hypot(candidate.x - last.x, candidate.z - last.z);
	if dist <= HOLD_EPS_M {
		return Verdict { ok: true, error: None, warnings: Vec::new() };
	}
	let dt = gap / fps;
	let speed = dist / dt;
	if speed > SPEED_MAX_MPS {
		let needed = math::ceil((dist / SPEED_MAX_MPS) * fps);
		return refuse("fast", vec![("speed", fixed(speed, 1)), ("max", number(SPEED_MAX_MPS)), ("frame", number(last.frame + needed))]);
	}
	if speed < SPEED_MIN_MPS && !slow_legs {
		let walk_frame = last.frame + MIN_PIN_GAP_FRAMES.max(math::round((dist / NATURAL_WALK_MPS) * fps));
		return refuse("slow", vec![("speed", fixed(speed, 2)), ("min", number(SPEED_MIN_MPS)), ("frame", number(walk_frame)), ("distance", fixed(SPEED_MIN_MPS * dt, 1))]);
	}
	let mut warnings = Vec::new();
	if let Some(prev) = prev {
		let prev_dist = math::hypot(last.x - prev.x, last.z - prev.z);
		if prev_dist > HOLD_EPS_M {
			let prev_speed = prev_dist / ((last.frame - prev.frame) / fps);
			let ratio = speed.max(prev_speed) / speed.min(prev_speed).max(1e-6);
			if ratio > SPEED_RATIO_WARN {
				warnings.push(Note { kind: "ratio", values: vec![("ratio", fixed(ratio, 1))] });
			}
			let before = math::atan2(last.x - prev.x, last.z - prev.z);
			let after = math::atan2(candidate.x - last.x, candidate.z - last.z);
			let mut turn = (after - before).abs();
			if turn > math::PI {
				turn = 2.0 * math::PI - turn;
			}
			let turn_rate = (turn * 180.0) / math::PI / dt;
			if turn_rate > TURN_RATE_WARN_DEG_PER_S {
				warnings.push(Note { kind: "turn", values: vec![("degrees", number(math::round((turn * 180.0) / math::PI))), ("seconds", fixed(dt, 1))] });
			}
		}
	}
	Verdict { ok: true, error: None, warnings }
}

/// A note as `{ kind, ...values }`.
pub fn note_value(note: &Note) -> Value {
	let mut fields = vec![("kind", Value::Str(note.kind.into()))];
	fields.extend(note.values.iter().map(|(k, v)| (*k, Value::Str(v.clone()))));
	Value::obj(fields)
}

/// A verdict as `{ ok, error?, warnings }`.
pub fn verdict_value(v: &Verdict) -> Value {
	let mut fields = vec![("ok", Value::Bool(v.ok))];
	if let Some(e) = &v.error {
		fields.push(("error", note_value(e)));
	}
	fields.push(("warnings", Value::Arr(v.warnings.iter().map(note_value).collect())));
	Value::obj(fields)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn pin(frame: f64, x: f64, z: f64) -> Pin {
		Pin { frame, x, z }
	}
	fn get<'a>(n: &'a Note, k: &str) -> &'a str {
		&n.values.iter().find(|(key, _)| *key == k).unwrap().1
	}

	#[test]
	fn refuses_a_short_gap_and_a_sprint() {
		let v = judge_next_waypoint(pin(10.0, 0.0, 0.0), pin(14.0, 1.0, 0.0), 24.0, None, false);
		let e = v.error.unwrap();
		assert_eq!((e.kind, get(&e, "seconds"), get(&e, "frame")), ("gap", "0.3", "18"));
		let v = judge_next_waypoint(pin(0.0, 0.0, 0.0), pin(24.0, 5.0, 0.0), 24.0, None, false);
		let e = v.error.unwrap();
		assert_eq!((e.kind, get(&e, "speed"), get(&e, "frame")), ("fast", "5.0", "40"));
	}

	#[test]
	fn slow_legs_and_holds() {
		let slow = judge_next_waypoint(pin(0.0, 0.0, 0.0), pin(48.0, 0.5, 0.0), 24.0, None, false);
		let e = slow.error.unwrap();
		// 0.25 m/s; a walk takes round(0.5 / 1.4 * 24) = 9 frames
		assert_eq!((e.kind, get(&e, "speed"), get(&e, "frame"), get(&e, "distance")), ("slow", "0.25", "9", "1.0"));
		assert!(judge_next_waypoint(pin(0.0, 0.0, 0.0), pin(48.0, 0.5, 0.0), 24.0, None, true).ok);
		assert!(judge_next_waypoint(pin(0.0, 0.0, 0.0), pin(480.0, 0.01, 0.0), 24.0, None, false).ok);
	}

	#[test]
	fn warns_of_a_turn_and_a_change_of_pace() {
		// 0.7 m/s, then 2.1 m/s after a quarter turn in a third of a second
		let v = judge_next_waypoint(pin(48.0, 0.0, 1.4), pin(56.0, 0.7, 1.4), 24.0, Some(pin(0.0, 0.0, 0.0)), false);
		assert!(v.ok);
		let kinds: Vec<&str> = v.warnings.iter().map(|w| w.kind).collect();
		assert_eq!(kinds, vec!["ratio", "turn"]);
		assert_eq!(get(&v.warnings[0], "ratio"), "3.0");
		assert_eq!(get(&v.warnings[1], "degrees"), "90");
	}
}
