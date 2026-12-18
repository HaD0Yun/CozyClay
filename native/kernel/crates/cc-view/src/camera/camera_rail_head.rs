//! Port of `src/camera-rail-head.js` (115 lines at 251d40bb), lane screen-camera: the rail head's stored angle and
//! the crane marks' turns as the track applies them; lane camera-rest added the hand-turn helpers the shot domain and
//! the panels call (`headFromLook`, `railHandTurn`, `railShownPitchDeg`, `toggleRailHeadFollow`) and the JSON forms
//! the page reads (cc-viewport page_camera.rs). The JS is the specification (PORT-screen.md). Not ported:
//! `railViewAt`, which no caller had.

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

/// A head as the JS stores it: null, or `{ follow: false?, yawDeg, pitchDeg }`.
pub fn head_value(head: Option<RailHead>) -> Value {
	match head {
		None => Value::Null,
		Some(h) => {
			let mut fields = Vec::new();
			if !h.follow {
				fields.push(("follow", Value::Bool(false)));
			}
			fields.push(("yawDeg", Value::Num(h.yaw_deg)));
			fields.push(("pitchDeg", Value::Num(h.pitch_deg)));
			Value::obj(fields)
		}
	}
}

/// JS `craneMarkTurn(point)` as it returns it: `{ yawDeg?, pitchDeg? }`, a zero left out.
pub fn crane_mark_turn_value(point: &Value) -> Value {
	let (yaw, pitch) = crane_mark_turn(point);
	let mut fields = Vec::new();
	if yaw != 0.0 {
		fields.push(("yawDeg", Value::Num(yaw)));
	}
	if pitch != 0.0 {
		fields.push(("pitchDeg", Value::Num(pitch)));
	}
	Value::obj(fields)
}

/// `value ?? 0` read as a number: 0 for null or missing, NaN for what is not a number.
fn or_zero(v: Option<&Value>) -> f64 {
	match v {
		None | Some(Value::Null) => 0.0,
		Some(Value::Num(n)) => *n,
		Some(_) => f64::NAN,
	}
}
fn number(v: Option<&Value>) -> f64 {
	v.and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}
fn follow_off(head: &Value) -> bool {
	head.get("follow") == Some(&Value::Bool(false))
}

/// JS `railTurnAt(crane, progress)` over a stored crane (`{ points: [{ t, yawDeg?, pitchDeg? }] }`): `{ yawDeg,
/// pitchDeg }`, or null when no mark turns.
pub fn rail_turn_at_value(crane: &Value, progress: f64) -> Value {
	let Some(points) = crane.get("points").and_then(Value::as_arr) else { return Value::Null };
	if !points.iter().any(|p| truthy(p.get("yawDeg")) || truthy(p.get("pitchDeg"))) {
		return Value::Null;
	}
	let p = super::three_math::js_max(0.0, super::three_math::js_min(progress, 1.0));
	let knots = |key: &str| points.iter().map(|m| (number(m.get("t")), or_zero(m.get(key)))).collect::<Vec<_>>();
	Value::obj(vec![("yawDeg", Value::Num(monotone_cubic_at(&knots("yawDeg"), p))), ("pitchDeg", Value::Num(monotone_cubic_at(&knots("pitchDeg"), p)))])
}

/// JS `headFromLook(head, sample, look)` on the sample's and the look's `(yaw, pitch)`.
pub fn head_from_look(head: &Value, sample: (f64, f64), look: (f64, f64)) -> Option<RailHead> {
	let mut fields = Vec::new();
	if follow_off(head) {
		fields.push(("follow", Value::Bool(false)));
	}
	fields.push(("yawDeg", Value::Num(or_zero(head.get("yawDeg")) + wrap_deg((look.0 - sample.0) / DEG))));
	fields.push(("pitchDeg", Value::Num(or_zero(head.get("pitchDeg")) + (look.1 - sample.1) / DEG)));
	clone_rail_head(&Value::obj(fields))
}

fn same_place(a: &Value, b: &Value) -> bool {
	["x", "y", "z"].iter().all(|k| (number(a.get(k)) - number(b.get(k))).abs() < 1e-3)
}

/// JS `railHandTurn(shown, position, look, left)`: `{ hold: false, head }`, `{ hold: true, head? }` or null (see the
/// JS: a turn where the rail put the camera, a hold where the last hand move left it, else a move).
pub fn rail_hand_turn(shown: &Value, position: &Value, look: &Value, left: &Value) -> Value {
	let camera = shown.get("camera").unwrap_or(&Value::Null);
	let head = shown.get("head").unwrap_or(&Value::Null);
	let sample = (number(camera.get("yaw")), number(camera.get("pitch")));
	let look = (number(look.get("yaw")), number(look.get("pitch")));
	if same_place(position, camera.get("pos").unwrap_or(&Value::Null)) {
		return Value::obj(vec![("hold", Value::Bool(false)), ("head", head_value(head_from_look(head, sample, look)))]);
	}
	if !truthy(Some(left)) || !same_place(position, left.get("position").unwrap_or(&Value::Null)) {
		return Value::Null;
	}
	let turned = (number(left.get("yaw")) - look.0).abs() > 1e-6 || (number(left.get("pitch")) - look.1).abs() > 1e-6;
	let mut fields = vec![("hold", Value::Bool(true))];
	if turned {
		fields.push(("head", head_value(head_from_look(head, sample, look))));
	}
	Value::obj(fields)
}

/// JS `railShownPitchDeg(camera, followPitchDeg)`: the head's own tilt with follow off (as stored), else its tilt
/// offset plus the follow pitch a rail with no aim carries.
pub fn rail_shown_pitch_deg(camera: &Value, follow_pitch_deg: f64) -> Value {
	let head = camera.get("head").unwrap_or(&Value::Null);
	if follow_off(head) {
		return head.get("pitchDeg").cloned().unwrap_or(Value::Null);
	}
	Value::Num(or_zero(head.get("pitchDeg")) + if truthy(camera.get("aim")) { 0.0 } else { follow_pitch_deg })
}

/// JS `toggleRailHeadFollow(head, shown)` on the shown `(yaw, pitch)`: follow on again (null), or the head that holds
/// the angle shown now.
pub fn toggle_rail_head_follow(head: &Value, shown: (f64, f64)) -> Option<RailHead> {
	if follow_off(head) {
		return None;
	}
	clone_rail_head(&Value::obj(vec![("follow", Value::Bool(false)), ("yawDeg", Value::Num(shown.0 / DEG)), ("pitchDeg", Value::Num(shown.1 / DEG))]))
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	fn v(text: &str) -> Value {
		parse(text).unwrap()
	}

	#[test]
	fn heads_and_turns_as_the_js_stores_them() {
		assert_eq!(head_value(clone_rail_head(&v(r#"{"yawDeg":370.04,"pitchDeg":0}"#))), v(r#"{"yawDeg":10,"pitchDeg":0}"#));
		assert_eq!(head_value(clone_rail_head(&v(r#"{"yawDeg":0,"pitchDeg":0}"#))), Value::Null);
		assert_eq!(head_value(clone_rail_head(&v(r#"{"follow":false,"pitchDeg":120}"#))), v(r#"{"follow":false,"yawDeg":0,"pitchDeg":85}"#));
		assert_eq!(crane_mark_turn_value(&v(r#"{"t":0.5,"yawDeg":12.34}"#)), v(r#"{"yawDeg":12.3}"#));
		assert_eq!(crane_mark_turn_value(&v(r#"{"t":0.5}"#)), v("{}"));
		assert_eq!(rail_turn_at_value(&v(r#"{"points":[{"t":0,"height":1},{"t":1,"height":1}]}"#), 0.5), Value::Null);
		let turn = rail_turn_at_value(&v(r#"{"points":[{"t":0,"height":1},{"t":1,"height":1,"yawDeg":20}]}"#), 0.5);
		assert_eq!(turn, v(r#"{"yawDeg":10,"pitchDeg":0}"#));
	}

	#[test]
	fn hand_turns() {
		let shown = v(r#"{"camera":{"pos":{"x":1,"y":1.5,"z":2},"yaw":0,"pitch":0},"head":null}"#);
		let at = v(r#"{"x":1,"y":1.5,"z":2}"#);
		let deg = |d: f64| Value::Num(d * DEG);
		let look = Value::obj(vec![("yaw", deg(30.0)), ("pitch", deg(-5.0))]);
		let turned = rail_hand_turn(&shown, &at, &look, &Value::Null);
		assert_eq!(turned, v(r#"{"hold":false,"head":{"yawDeg":30,"pitchDeg":-5}}"#));
		// back where the rail looks: the head is the default again, and still named
		let level = Value::obj(vec![("yaw", deg(0.0)), ("pitch", deg(0.0))]);
		assert_eq!(rail_hand_turn(&shown, &at, &level, &Value::Null), v(r#"{"hold":false,"head":null}"#));
		let moved = v(r#"{"x":3,"y":1.5,"z":2}"#);
		assert_eq!(rail_hand_turn(&shown, &moved, &look, &Value::Null), Value::Null);
		let left = Value::obj(vec![("position", moved.clone()), ("yaw", deg(30.0)), ("pitch", deg(-5.0))]);
		assert_eq!(rail_hand_turn(&shown, &moved, &look, &left), v(r#"{"hold":true}"#));
		assert_eq!(rail_hand_turn(&shown, &moved, &level, &left), v(r#"{"hold":true,"head":null}"#));
	}

	#[test]
	fn shown_pitch_and_follow_toggle() {
		assert_eq!(rail_shown_pitch_deg(&v(r#"{"head":{"follow":false,"yawDeg":0,"pitchDeg":-12}}"#), 7.0), Value::Num(-12.0));
		assert_eq!(rail_shown_pitch_deg(&v(r#"{"head":{"yawDeg":0,"pitchDeg":3}}"#), 7.0), Value::Num(10.0));
		assert_eq!(rail_shown_pitch_deg(&v(r#"{"head":{"yawDeg":0,"pitchDeg":3},"aim":{"x":0}}"#), 7.0), Value::Num(3.0));
		assert_eq!(rail_shown_pitch_deg(&Value::Null, 0.0), Value::Num(0.0));
		assert_eq!(toggle_rail_head_follow(&v(r#"{"follow":false,"yawDeg":1,"pitchDeg":2}"#), (0.0, 0.0)), None);
		assert_eq!(head_value(toggle_rail_head_follow(&Value::Null, (90.0 * DEG, -10.0 * DEG))), v(r#"{"follow":false,"yawDeg":90,"pitchDeg":-10}"#));
	}
}
