//! Port of `src/camera-rail-head.js` (115 lines at 251d40bb), lane screen-camera: the rail head's stored angle and
//! the crane marks' turns as the track applies them. The JS is the specification (PORT-screen.md). Not ported: the
//! hand-turn helpers the viewport's rail recording and the panels call (`railViewAt`, `headFromLook`,
//! `railHandTurn`, `railShownPitchDeg`, `toggleRailHeadFollow`).

use super::monotone_cubic::monotone_cubic_at;
use cc_doc::json::Value;
use cc_doc::math;

const DEG: f64 = math::PI / 180.0;
const PITCH_LIMIT_DEG: f64 = 85.0;
const OFFSET_PITCH_LIMIT_DEG: f64 = 170.0;

fn clamp(v: f64, min: f64, max: f64) -> f64 {
	min.max(v.min(max))
}
/// `Math.round(value * 10) / 10 || 0`.
fn tenth(v: f64) -> f64 {
	let r = math::round(v * 10.0) / 10.0;
	if r == 0.0 || r.is_nan() {
		0.0
	} else {
		r
	}
}
fn wrap_deg(v: f64) -> f64 {
	let wrapped = ((((v + 180.0) % 360.0) + 360.0) % 360.0) - 180.0;
	if wrapped == -180.0 && v > 0.0 {
		180.0
	} else {
		wrapped
	}
}

/// A rail head: whether it follows its subject, and its angle on top (degrees).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RailHead {
	pub follow: bool,
	pub yaw_deg: f64,
	pub pitch_deg: f64,
}

/// JS `cloneRailHead(value)`.
pub fn clone_rail_head(value: &Value) -> Option<RailHead> {
	if !matches!(value, Value::Obj(_)) {
		return None;
	}
	let follow = value.get("follow") != Some(&Value::Bool(false));
	let num = |k: &str| value.get(k).and_then(Value::as_f64).filter(|v| v.is_finite());
	let yaw_deg = num("yawDeg").map_or(0.0, |v| tenth(wrap_deg(v)));
	let limit = if follow { OFFSET_PITCH_LIMIT_DEG } else { PITCH_LIMIT_DEG };
	let pitch_deg = num("pitchDeg").map_or(0.0, |v| tenth(clamp(v, -limit, limit)));
	if follow && yaw_deg == 0.0 && pitch_deg == 0.0 {
		return None;
	}
	Some(RailHead { follow, yaw_deg, pitch_deg })
}

/// JS `craneMarkTurn(point)`: `(yawDeg, pitchDeg)`, 0 where the mark has none.
pub fn crane_mark_turn(point: &Value) -> (f64, f64) {
	let num = |k: &str| point.get(k).and_then(Value::as_f64).filter(|v| v.is_finite());
	(num("yawDeg").map_or(0.0, |v| tenth(wrap_deg(v))), num("pitchDeg").map_or(0.0, |v| tenth(clamp(v, -PITCH_LIMIT_DEG, PITCH_LIMIT_DEG))))
}

/// JS `railTurnAt(crane, progress)` over crane marks `(t, yawDeg, pitchDeg)`: None when no mark turns.
pub fn rail_turn_at(marks: &[(f64, f64, f64)], progress: f64) -> Option<(f64, f64)> {
	if !marks.iter().any(|m| m.1 != 0.0 || m.2 != 0.0) {
		return None;
	}
	let p = clamp(progress, 0.0, 1.0);
	let yaw: Vec<(f64, f64)> = marks.iter().map(|m| (m.0, m.1)).collect();
	let pitch: Vec<(f64, f64)> = marks.iter().map(|m| (m.0, m.2)).collect();
	Some((monotone_cubic_at(&yaw, p), monotone_cubic_at(&pitch, p)))
}

/// JS `applyRailHead(sample, head, turn)` on `(yaw, pitch)`.
pub fn apply_rail_head(yaw: f64, pitch: f64, head: Option<RailHead>, turn: Option<(f64, f64)>) -> (f64, f64) {
	if head.is_none() && turn.is_none() {
		return (yaw, pitch);
	}
	let own = head.is_some_and(|h| !h.follow);
	let (hy, hp) = head.map_or((0.0, 0.0), |h| (h.yaw_deg, h.pitch_deg));
	let (ty, tp) = turn.unwrap_or((0.0, 0.0));
	let y = (if own { 0.0 } else { yaw }) + (hy + ty) * DEG;
	let p = (if own { 0.0 } else { pitch }) + (hp + tp) * DEG;
	(y, clamp(p, -PITCH_LIMIT_DEG * DEG, PITCH_LIMIT_DEG * DEG))
}
