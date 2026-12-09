//! qa/wrist-obs.js. Measured, not judged (output.observations.wrist, lane wrist): how far each wrist bends while its
//! hand holds something. A hand holds on the frames a fit's weight is on (reachGrip, any fit), a keyed carry leads it
//! (diag.hold_<k>), a grip turns it (diag.grip_<k>) or it carries a body. On those frames the hand's turn relative to
//! its forearm is read the way compiler/hold.js turns it (arm-orient.js wristNeed): flex (+ toward the palm), deviation
//! (+ toward the thumb, radial; - ulnar) and the twist the wrist joint shows (the forearm bone takes FOREARM_SHARE of a
//! turn, so the joint's comfortable twist is that share of the forearm's). Frames past the comfortable ranges
//! (arm-orient.js WRIST_COMFORT) and at the anatomical limits (WRIST_LIMITS) are counted.
//! Why: a hand drawn by keys bent 70 deg (the limit) with 33 deg of ulnar deviation for frames while QA stayed clean
//! (bench S6), and no answer said so. The shoulder too (lane elbow): a cup held at the mouth with the upper arm 130-160
//! deg up, the elbow 20 cm over the shoulder, in most bench cup takes.
use super::seam_b::{baked_at, cm, entries, ix, items, js_str, nn, num, obj, truthy, JsVal, Out, Pose, Sk, WristNeed};
use crate::math as jm;

const HOLD: f64 = 0.5;
const AT: f64 = 1.0;
const LEVEL: f64 = 90.0;
const AXES: [&str; 3] = ["flex", "dev", "twist"];

pub const WRIST_UNITS: &str = "wrist: deg on the frames a hand holds (a fit, a carry or a grip on); flex + toward the palm, dev + radial / - ulnar, twist at the wrist joint; [min, f, max, f], frames past the comfortable range and at the limit; grip: the grip a keyed carry of a thin body keeps (grip-choice.js), cost [it, today's] (comfort-priced wrist, reach and body over the keys); elevation [max deg, f] of the upper arm (90 level), raised: frames the elbow is over the shoulder";

/// True when the hand of side k holds something on frame i of out (absolute frame f); qa/wrist-checks.js reads it too.
pub fn holding(out: &dyn Out, k: &str, i: i64, f: i64) -> bool {
	let diag = &out.frames()[i as usize].diag;
	if nn(diag.get(&format!("hold_{}", k)).get("w"), 0.0) > HOLD || nn(diag.get(&format!("grip_{}", k)).get("w"), 0.0) > HOLD {
		return true;
	}
	let spec = out.spec();
	for fit in items(spec.get("fits")) {
		if fit.get("side").str() == Some(k) && nn(baked_at(out, &format!("w_{}_{}", js_str(fit.get("anchor")), k), f), 0.0) > HOLD {
			return true;
		}
	}
	entries(spec.get("objects")).iter().any(|(id, o)| truthy(o.get("prop")) && out.hand_of(id, f).as_deref() == Some(k))
}

/// The wrist need of hand S on pose s as the solved joints show it (arm-orient.js wristNeed on the hand's turn on its
/// forearm, from the rest pose's neutral).
pub fn joint_need(out: &dyn Out, sk: &dyn Sk, s: &Pose, side: &str) -> WristNeed {
	let (h, fa) = (ix(sk, &format!("{}Hand", side)), ix(sk, &format!("{}ForeArm", side)));
	let d = cm::sub(s.p[h], s.p[fa]);
	let ax_t = cm::scale(d, 1.0 / jm::max(1e-9, cm::len(d)));
	let neutral = cm::mul(s.r[fa], cm::mul(cm::T(sk.rest_world_rot(fa)), sk.rest_world_rot(h)));
	out.wrist_need(neutral, s.r[h], ax_t, cm::apply(cm::mul(neutral, cm::T(s.r[h])), out.palm_axes_l(sk, s, side)))
}

/// observeWrist(sk, out) -> { hand_l?, hand_r? } or None when no hand holds anything. Frames are absolute.
pub fn observe_wrist(sk: &dyn Sk, out: &dyn Out) -> Option<JsVal> {
	let f0 = out.f0();
	let share = out.forearm_share();
	let joint = |n: &str| if n == "twist" { 1.0 - share } else { 1.0 };
	let range = |n: &str, table: &[(String, f64, f64)]| table.iter().find(|(m, _, _)| m == n).map(|(_, lo, hi)| (lo * joint(n), hi * joint(n))).unwrap_or((f64::NAN, f64::NAN));
	let (limits, comfort) = (out.wrist_limits(), out.wrist_comfort());
	let mut res: Vec<(String, Vec<(String, JsVal)>)> = Vec::new();
	for (side, k) in [("Left", "l"), ("Right", "r")] {
		let (fa, a) = (ix(sk, &format!("{}ForeArm", side)), ix(sk, &format!("{}Arm", side)));
		let (mut frames, mut past, mut limit, mut raised) = (0, 0, 0, 0);
		let mut axes: [Option<[f64; 4]>; 3] = [None; 3];
		let mut elevation: Option<[f64; 2]> = None;
		for (i, fr) in out.frames().iter().enumerate() {
			let f = i as i64 + f0;
			if !holding(out, k, i as i64, f) {
				continue;
			}
			let s = &fr.s;
			let need = joint_need(out, sk, s, side);
			frames += 1;
			for (j, n) in AXES.iter().enumerate() {
				let v = jm::round(need.axis(n));
				let ff = f as f64;
				axes[j] = Some(match axes[j] {
					Some(cur) => [jm::min(cur[0], v), if v < cur[0] { ff } else { cur[1] }, jm::max(cur[2], v), if v > cur[2] { ff } else { cur[3] }],
					None => [v, ff, v, ff],
				});
			}
			// past the comfortable range by more than a degree; at a limit within a degree of it
			let outside = |table: &[(String, f64, f64)], by: f64| AXES.iter().any(|n| {
				let (lo, hi) = range(n, table);
				need.axis(n) < lo + by || need.axis(n) > hi - by
			});
			if outside(&comfort, -AT) {
				past += 1;
			}
			if outside(&limits, AT) {
				limit += 1;
			}
			// the shoulder (lane elbow): the upper arm's elevation from hanging down, and the frames the elbow is over the shoulder's level
			let up = cm::sub(s.p[fa], s.p[a]);
			let el = jm::round(jm::acos(jm::max(-1.0, jm::min(1.0, -up[1] / jm::max(1e-9, cm::len(up))))) * 180.0 / std::f64::consts::PI);
			if elevation.is_none_or(|e| el > e[0]) {
				elevation = Some([el, f as f64]);
			}
			if el > LEVEL {
				raised += 1;
			}
		}
		if frames > 0 {
			let mut row: Vec<(String, JsVal)> = vec![
				("frames".into(), num(frames as f64)),
				("past".into(), num(past as f64)),
				("limit".into(), num(limit as f64)),
				("raised".into(), num(raised as f64)),
			];
			for (j, n) in AXES.iter().enumerate() {
				if let Some(v) = axes[j] {
					row.push((n.to_string(), JsVal::array(v.iter().map(|x| num(*x)).collect())));
				}
			}
			if let Some(e) = elevation {
				row.push(("elevation".into(), JsVal::array(vec![num(e[0]), num(e[1])])));
			}
			res.push((format!("hand_{}", k), row));
		}
	}
	// the grip a keyed carry chose for where it goes (grip-choice.js): what the hand of that carry holds
	for g in out.hold_grips() {
		let key = format!("hand_{}", js_str(g.get("hand")));
		if let Some((_, row)) = res.iter_mut().find(|(k, _)| *k == key) {
			let grip = obj(vec![("object", g.get("id").clone()), ("chose", g.get("name").clone()), ("cost", JsVal::array(vec![g.get("cost").clone(), g.get("today").clone()]))]);
			match row.iter_mut().find(|(k, _)| k == "grip") {
				Some(slot) => slot.1 = grip,
				None => row.push(("grip".into(), grip)),
			}
		}
	}
	if res.is_empty() {
		None
	} else {
		Some(JsVal::object(res.into_iter().map(|(k, row)| (k, JsVal::object(row))).collect()))
	}
}
