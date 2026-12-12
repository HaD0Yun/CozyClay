//! Port of `src/camera-rail-schedule.js` (182 lines at 251d40bb), lane screen-camera: the read path (which frames a
//! rail owns, who owns the camera at a frame) and the range helpers the shot commands and panels call
//! (`defaultRailRange`, `railFollowForNewGeometry`, `clampRailRange`; lane camera-rest, the page's calls go through
//! cc-viewport page_camera.rs). The JS is the specification (PORT-screen.md). Not ported: `moveRailRange` and
//! `resizeRailRange`, which no caller had.

use cc_doc::json::Value;
use cc_doc::math;

pub const RAIL_FOLLOW_MIN_FRAMES: f64 = 10.0;

/// A rail's schedule (`resolveRailSchedule`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RailSchedule {
	None,
	TooShort,
	Off,
	Range { start_frame: f64, end_frame: f64 },
	Legacy { start_frame: f64, end_frame: f64 },
}

/// Who owns the shot camera at a frame (`railCameraOwner`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RailOwner {
	None,
	Rail,
	Keys,
}

/// JS `isRailUsable(cameraRail)`.
pub fn is_rail_usable(camera_rail: &Value) -> bool {
	camera_rail.as_arr().is_some_and(|pts| pts.len() >= 2 && pts.iter().all(|p| ["x", "z"].iter().all(|k| p.get(k).and_then(Value::as_f64).is_some_and(f64::is_finite))))
}

fn fit_range(start_frame: f64, end_frame: f64, frame_count: f64) -> Option<(f64, f64)> {
	if !start_frame.is_finite() || !end_frame.is_finite() || !frame_count.is_finite() {
		return None;
	}
	let last = math::floor(frame_count) - 1.0;
	if last < 0.0 {
		return None;
	}
	let mut start = 0f64.max(math::round(start_frame).min(last));
	let mut end = 0f64.max(math::round(end_frame).min(last));
	if start > end {
		return None;
	}
	let min_span = RAIL_FOLLOW_MIN_FRAMES - 1.0;
	if end - start < min_span {
		if frame_count < RAIL_FOLLOW_MIN_FRAMES {
			return None;
		}
		end = last.min(start + min_span);
		start = 0f64.max(end - min_span);
	}
	Some((start, end))
}

fn js_falsy(v: &Value) -> bool {
	match v {
		Value::Null => true,
		Value::Bool(b) => !b,
		Value::Num(n) => *n == 0.0 || n.is_nan(),
		Value::Str(s) => s.is_empty(),
		_ => false,
	}
}

/// JS `defaultRailRange(frameCount)`: `(startFrame, endFrame)`, the whole timeline, or None when it cannot hold a clip.
pub fn default_rail_range(frame_count: f64) -> Option<(f64, f64)> {
	if !frame_count.is_finite() || frame_count < RAIL_FOLLOW_MIN_FRAMES {
		return None;
	}
	Some((0.0, math::floor(frame_count) - 1.0))
}

/// JS `clampRailRange(range, frameCount)`: the range fitted into the timeline, never grown; None when it cannot be.
pub fn clamp_rail_range(range: &Value, frame_count: f64) -> Option<(f64, f64)> {
	if !matches!(range, Value::Obj(_)) {
		return None;
	}
	let n = |k: &str| range.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
	fit_range(n("startFrame"), n("endFrame"), frame_count)
}

/// JS `railFollowForNewGeometry(existing, frameCount)`: a redrawn rail keeps an authored range (the value itself),
/// never a stale off; else the default range as `{ startFrame, endFrame }`, or null.
pub fn rail_follow_for_new_geometry(existing: &Value, frame_count: f64) -> Value {
	if existing.get("mode").and_then(Value::as_str) == Some("range") {
		return existing.clone();
	}
	range_value(default_rail_range(frame_count))
}

/// A range as the JS returns it: `{ startFrame, endFrame }`, or null.
pub fn range_value(range: Option<(f64, f64)>) -> Value {
	range.map_or(Value::Null, |(s, e)| Value::obj(vec![("startFrame", Value::Num(s)), ("endFrame", Value::Num(e))]))
}

/// A resolved schedule as the JS returns it: `{ kind }`, with `startFrame` and `endFrame` for a range or legacy.
pub fn schedule_value(schedule: RailSchedule) -> Value {
	let (kind, span) = match schedule {
		RailSchedule::None => ("none", None),
		RailSchedule::TooShort => ("too-short", None),
		RailSchedule::Off => ("off", None),
		RailSchedule::Range { start_frame, end_frame } => ("range", Some((start_frame, end_frame))),
		RailSchedule::Legacy { start_frame, end_frame } => ("legacy", Some((start_frame, end_frame))),
	};
	let mut fields = vec![("kind", Value::str(kind))];
	if let Some((s, e)) = span {
		fields.push(("startFrame", Value::Num(s)));
		fields.push(("endFrame", Value::Num(e)));
	}
	Value::obj(fields)
}

/// A schedule as a caller hands it back (`{ kind, startFrame?, endFrame? }`); anything else reads as none, which no
/// question of the JS tells apart from a missing schedule.
pub fn schedule_from_value(v: &Value) -> RailSchedule {
	let n = |k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
	match v.get("kind").and_then(Value::as_str) {
		Some("range") => RailSchedule::Range { start_frame: n("startFrame"), end_frame: n("endFrame") },
		Some("legacy") => RailSchedule::Legacy { start_frame: n("startFrame"), end_frame: n("endFrame") },
		Some("too-short") => RailSchedule::TooShort,
		Some("off") => RailSchedule::Off,
		_ => RailSchedule::None,
	}
}

/// The owner as the JS names it.
pub fn owner_name(owner: RailOwner) -> &'static str {
	match owner {
		RailOwner::None => "none",
		RailOwner::Rail => "rail",
		RailOwner::Keys => "keys",
	}
}

/// JS `resolveRailSchedule({ railFollow, cameraRail, frameCount })`.
pub fn resolve_rail_schedule(rail_follow: &Value, camera_rail: &Value, frame_count: f64) -> RailSchedule {
	if !is_rail_usable(camera_rail) {
		return RailSchedule::None;
	}
	if !frame_count.is_finite() || frame_count < RAIL_FOLLOW_MIN_FRAMES {
		return RailSchedule::TooShort;
	}
	let last = math::floor(frame_count) - 1.0;
	// `!railFollow`: only a falsy value is the legacy payload; any other non-object reads as no known mode (off)
	if js_falsy(rail_follow) {
		return RailSchedule::Legacy { start_frame: 0.0, end_frame: last };
	}
	match rail_follow.get("mode").and_then(Value::as_str) {
		Some("range") => {
			let n = |k: &str| rail_follow.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
			match fit_range(n("startFrame"), n("endFrame"), frame_count) {
				Some((s, e)) => RailSchedule::Range { start_frame: s, end_frame: e },
				None => RailSchedule::Off,
			}
		}
		_ => RailSchedule::Off,
	}
}

/// JS `activeAt(schedule, frame)`.
pub fn active_at(schedule: RailSchedule, frame: f64) -> bool {
	if !frame.is_finite() {
		return false;
	}
	match schedule {
		RailSchedule::Range { start_frame, end_frame } | RailSchedule::Legacy { start_frame, end_frame } => frame >= start_frame && frame <= end_frame,
		_ => false,
	}
}

/// JS `railCameraOwner({ followEnabled, railUsable, schedule, frame })`.
pub fn rail_camera_owner(follow_enabled: bool, rail_usable: bool, schedule: RailSchedule, frame: f64) -> RailOwner {
	if !follow_enabled || !rail_usable {
		return RailOwner::None;
	}
	if active_at(schedule, frame) {
		return RailOwner::Rail;
	}
	if matches!(schedule, RailSchedule::Range { .. } | RailSchedule::Legacy { .. }) {
		return RailOwner::Keys;
	}
	RailOwner::None
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	fn v(text: &str) -> Value {
		parse(text).unwrap()
	}

	#[test]
	fn ranges_as_the_js_fits_them() {
		assert_eq!(default_rail_range(48.0), Some((0.0, 47.0)));
		assert_eq!(default_rail_range(9.0), None);
		assert_eq!(default_rail_range(f64::NAN), None);
		// a short clip is extended to 10 frames, never shrunk; an end past the timeline is clamped
		assert_eq!(clamp_rail_range(&v(r#"{"startFrame":5,"endFrame":7}"#), 48.0), Some((5.0, 14.0)));
		assert_eq!(clamp_rail_range(&v(r#"{"startFrame":30,"endFrame":90}"#), 48.0), Some((30.0, 47.0)));
		assert_eq!(clamp_rail_range(&v(r#"{"startFrame":40,"endFrame":90}"#), 48.0), Some((38.0, 47.0)));
		assert_eq!(clamp_rail_range(&v(r#"{"startFrame":45,"endFrame":46}"#), 48.0), Some((38.0, 47.0)));
		assert_eq!(clamp_rail_range(&v(r#"{"startFrame":0,"endFrame":3}"#), 6.0), None);
		assert_eq!(clamp_rail_range(&Value::Null, 48.0), None);
		let kept = v(r#"{"mode":"range","startFrame":3,"endFrame":20}"#);
		assert_eq!(rail_follow_for_new_geometry(&kept, 48.0), kept);
		assert_eq!(rail_follow_for_new_geometry(&v(r#"{"mode":"off"}"#), 48.0), v(r#"{"startFrame":0,"endFrame":47}"#));
		assert_eq!(rail_follow_for_new_geometry(&Value::Null, 4.0), Value::Null);
	}

	#[test]
	fn schedules_and_owners() {
		let rail = v(r#"[{"x":0,"z":0},{"x":1,"z":0}]"#);
		assert_eq!(resolve_rail_schedule(&Value::Null, &v("[]"), 48.0), RailSchedule::None);
		assert_eq!(resolve_rail_schedule(&Value::Null, &rail, 5.0), RailSchedule::TooShort);
		assert_eq!(resolve_rail_schedule(&Value::Null, &rail, 48.0), RailSchedule::Legacy { start_frame: 0.0, end_frame: 47.0 });
		assert_eq!(resolve_rail_schedule(&v(r#"{"mode":"off"}"#), &rail, 48.0), RailSchedule::Off);
		assert_eq!(resolve_rail_schedule(&v(r#"[1]"#), &rail, 48.0), RailSchedule::Off);
		let range = resolve_rail_schedule(&v(r#"{"mode":"range","startFrame":10,"endFrame":30}"#), &rail, 48.0);
		assert_eq!(schedule_value(range), v(r#"{"kind":"range","startFrame":10,"endFrame":30}"#));
		assert_eq!(schedule_from_value(&schedule_value(range)), range);
		assert!(active_at(range, 10.0) && active_at(range, 30.0) && !active_at(range, 31.0));
		assert_eq!(rail_camera_owner(true, true, range, 20.0), RailOwner::Rail);
		assert_eq!(rail_camera_owner(true, true, range, 40.0), RailOwner::Keys);
		assert_eq!(rail_camera_owner(true, false, range, 20.0), RailOwner::None);
		assert_eq!(rail_camera_owner(true, true, RailSchedule::Off, 20.0), RailOwner::None);
		assert_eq!(schedule_value(RailSchedule::TooShort), v(r#"{"kind":"too-short"}"#));
	}
}
