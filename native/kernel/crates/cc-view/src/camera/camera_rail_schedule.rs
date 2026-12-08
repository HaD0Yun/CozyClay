//! Port of `src/camera-rail-schedule.js` (182 lines at 251d40bb), lane screen-camera: the read path (which frames a
//! rail owns, who owns the camera at a frame). The JS is the specification (PORT-screen.md). Not ported: the range
//! editing helpers the timeline panel calls (`defaultRailRange`, `railFollowForNewGeometry`, `clampRailRange`,
//! `moveRailRange`, `resizeRailRange`).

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

/// JS `resolveRailSchedule({ railFollow, cameraRail, frameCount })`.
pub fn resolve_rail_schedule(rail_follow: &Value, camera_rail: &Value, frame_count: f64) -> RailSchedule {
	if !is_rail_usable(camera_rail) {
		return RailSchedule::None;
	}
	if !frame_count.is_finite() || frame_count < RAIL_FOLLOW_MIN_FRAMES {
		return RailSchedule::TooShort;
	}
	let last = math::floor(frame_count) - 1.0;
	if !matches!(rail_follow, Value::Obj(_)) {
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
