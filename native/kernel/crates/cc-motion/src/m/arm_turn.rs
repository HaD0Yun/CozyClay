//! engine-simple/arm-turn.js (90 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion arm_turn` against the module's traces.
//!
//! How a holding hand's turn is taken at the one joint of the arm that turns for it (the JS header has the ranges).
#![allow(clippy::all)]
use crate::js::JsVal;
use crate::m::solve::jx;
use crate::math::*;
use crate::rig::{j, rig};
use crate::trace::{Adapter, Call};
use crate::types::*;

const DEG: f64 = PI / 180.0;
fn flex() -> f64 {
	40.0 * DEG
}
fn dev() -> f64 {
	20.0 * DEG
}
fn twist_max() -> f64 {
	85.0 * DEG
}
fn forearm() -> f64 {
	50.0 * DEG
}
const PALM: V3 = [0.0, -1.0, 0.0];
// the joint's range (deg): RANGE
const PALMAR: f64 = 80.0;
const DORSAL: f64 = 70.0;
const RADIAL: f64 = 20.0;
const ULNAR: f64 = 30.0;
fn range_twist() -> f64 {
	twist_max() / DEG
}
const TILTS: [f64; 5] = [15.0, 30.0, 50.0, 70.0, 90.0];
const PAST: f64 = 1000.0;
const NONE: Q = [0.0, 0.0, 0.0, 1.0];

/// The hand's own axes { L: its long axis, P: the palm, K = L x P } (worked out once per hand in the JS).
fn axes(jn: usize) -> (V3, V3, V3) {
	let name = if jn == j::LEFT_HAND { "LeftHand" } else { "RightHand" };
	let l = norm(sub(rig().tip(name), rig().rest[jn]));
	let p = norm(sub(PALM, mul(l, dot(PALM, l))));
	(l, p, cross(l, p))
}
fn norm4(q: Q) -> Q {
	let l = hypot(&q);
	if l > 1e-12 {
		[q[0] / l, q[1] / l, q[2] / l, q[3] / l]
	} else {
		[0.0, 0.0, 0.0, 1.0]
	}
}
fn wrap_pi(a: f64) -> f64 {
	atan2(sin(a), cos(a))
}

/// The hand joint's turn D against its forearm as (twist, flex, dev) (rad).
pub fn wrist_angles_x(d: Q, jn: usize) -> (f64, f64, f64) {
	let (l, p, k) = axes(jn);
	let v = [d[0], d[1], d[2]];
	let a = dot(v, l);
	let t = norm4([l[0] * a, l[1] * a, l[2] * a, d[3]]);
	let s = q_rotate(q_mul(q_conj(t), d), l);
	(2.0 * atan2(dot([t[0], t[1], t[2]], l), t[3]), atan2(dot(s, p), dot(s, l)), atan2(dot(s, k), dot(s, l)))
}

/// The turn D against the forearm that sends the palm (or face F) of hand joint j toward n -> (D, left).
pub fn palm_for_x(n: V3, jn: usize, f: Option<V3>) -> (Q, f64) {
	let (l, p0, _) = axes(jn);
	let p = f.unwrap_or(p0);
	let k = cross(l, p);
	let t = clamp(atan2(dot(n, k), dot(n, p)), -twist_max(), twist_max());
	let rt = q_axis_angle(l, t);
	let k1 = cross(l, q_rotate(rt, p));
	let lim = if dot(p, p0).abs() > 0.5 { flex() } else { dev() };
	let b = clamp(asin(clamp(dot(n, l), -1.0, 1.0)), -lim, lim);
	let d = q_mul(q_axis_angle(norm(k1), -b), rt);
	(d, acos(clamp(dot(q_rotate(d, p), n), -1.0, 1.0)))
}
/// `palmFor(n, j, F)`: { D, left }.
pub fn palm_for(n: V3, j: f64, f: &JsVal) -> Res<JsVal> {
	let (d, left) = palm_for_x(n, j as usize, jx::ov3(f));
	Ok(jx::obj(vec![("D", jx::pq(d)), ("left", jx::n(left))]))
}

/// How far past the joint's range a turn D of hand joint j is: (past, tw, fl, ul, cost).
pub fn past_range_x(d: Q, jn: usize) -> (f64, f64, f64, f64, f64) {
	let (twist, flex, dev) = wrist_angles_x(d, jn);
	let tw = wrap_pi(twist).abs() / DEG;
	let fl = flex / DEG;
	let ul = (if jn == j::LEFT_HAND { dev } else { -dev }) / DEG;
	let past = max(0.0, tw - range_twist()) + max(0.0, fl - PALMAR) + max(0.0, -fl - DORSAL) + max(0.0, ul - ULNAR) + max(0.0, -ul - RADIAL);
	(past, tw, fl, ul, 1000.0 * past + tw + fl.abs() + 1.5 * ul.abs())
}
/// `pastRange(D, j)`: { past, tw, fl, ul, cost }.
pub fn past_range(d: Q, j: f64) -> Res<JsVal> {
	let (past, tw, fl, ul, cost) = past_range_x(d, j as usize);
	Ok(jx::obj(vec![("past", jx::n(past)), ("tw", jx::n(tw)), ("fl", jx::n(fl)), ("ul", jx::n(ul)), ("cost", jx::n(cost))]))
}
/// The turn D of hand joint j held within the joint's range.
pub fn within_range_x(d: Q, jn: usize) -> Q {
	if !jx::tn(past_range_x(d, jn).0) {
		return d;
	}
	let (l, p, k) = axes(jn);
	let (twist, flex, dev) = wrist_angles_x(d, jn);
	let sg = if jn == j::LEFT_HAND { 1.0 } else { -1.0 };
	let tw = clamp(wrap_pi(twist), -twist_max(), twist_max());
	let fl = clamp(flex, -DORSAL * DEG, PALMAR * DEG);
	let dv = sg * clamp(sg * dev, -RADIAL * DEG, ULNAR * DEG);
	q_mul(q_axis_angle(l, tw), between(l, norm(add(add(l, mul(p, tan(fl))), mul(k, tan(dv))))))
}
pub fn within_range(d: Q, j: f64) -> Res<Q> {
	Ok(within_range_x(d, j as usize))
}
fn wrist_cost(d: Q, jn: usize) -> f64 {
	let (past, tw, fl, ul, _) = past_range_x(d, jn);
	1000.0 * past + 0.2 * tw + 2.0 * max(0.0, tw - forearm() / DEG) + fl.abs() + 1.5 * ul.abs()
}

/// The hand's own turn C for a whole hold: samples (each { q, fore }), m the held face's inward normal in the hand's
/// frame, F the face of the hand that meets it -> (C, left: deg the palm is off the face).
pub fn plan_turn_x(samples: &[(Q, Q)], m: V3, jn: usize, f: V3) -> (Q, f64) {
	let n = samples.len();
	let cnt = n.min(16);
	let pick: Vec<(Q, Q)> = (0..cnt)
		.map(|k| {
			let at = round((k * (n.max(1) - 1)) as f64 / max(1.0, cnt as f64 - 1.0)) as usize;
			samples.get(at).copied().unwrap_or(([f64::NAN; 4], [f64::NAN; 4]))
		})
		.collect();
	let back: Vec<Q> = pick.iter().map(|x| q_conj(x.1)).collect();
	let wrists = |c: Q| {
		let (mut worst, mut sum) = (0.0, 0.0);
		for (k, x) in pick.iter().enumerate() {
			let b = wrist_cost(q_mul(back[k], q_mul(x.0, c)), jn);
			worst = max(worst, b);
			sum += b;
		}
		worst + 0.2 * sum / pick.len() as f64
	};
	let mut best: Option<(Q, f64, f64)> = None;
	let try_to = |mt: V3, off: f64, best: &mut Option<(Q, f64, f64)>| {
		let r0 = between(f, mt);
		for s in 0..36 {
			let c = q_mul(q_axis_angle(mt, s as f64 * 10.0 * DEG), r0);
			let cost = wrists(c) + 5.0 * off;
			if best.is_none() || cost < best.unwrap().1 - 1e-9 {
				*best = Some((c, cost, off));
			}
		}
	};
	try_to(m, 0.0, &mut best);
	let u = perp(m);
	let v = cross(m, u);
	if best.unwrap().1 >= PAST {
		for t in TILTS {
			for k in 0..8 {
				let a = k as f64 * PI / 4.0;
				let ax = add(mul(u, cos(a)), mul(v, sin(a)));
				try_to(q_rotate(q_axis_angle(ax, t * DEG), m), t, &mut best);
			}
		}
	}
	let b = best.unwrap();
	if b.1 >= PAST && wrists(NONE) < b.1 {
		return (NONE, acos(clamp(dot(f, m), -1.0, 1.0)) / DEG);
	}
	(b.0, b.2)
}
/// `planTurn(samples, m, j, F = PALM)`: { C, left }.
pub fn plan_turn(samples: &JsVal, m: V3, j: f64, f: &JsVal) -> Res<JsVal> {
	let list: Vec<(Q, Q)> = jx::items(samples).iter().map(|x| (jx::q4(x.get("q")), jx::q4(x.get("fore")))).collect();
	let face = if matches!(f, JsVal::Undef) { PALM } else { jx::v3(f) };
	let (c, left) = plan_turn_x(&list, m, j as usize, face);
	Ok(jx::obj(vec![("C", jx::pq(c)), ("left", jx::n(left))]))
}
fn perp(v: V3) -> V3 {
	norm(if v[0].abs() < 0.9 { cross(v, [1.0, 0.0, 0.0]) } else { cross(v, [0.0, 1.0, 0.0]) })
}
/// The shortest turn taking unit direction a to unit direction b.
fn between(a: V3, b: V3) -> Q {
	let c = dot(a, b);
	if c < -0.999999 {
		return q_axis_angle(perp(a), PI);
	}
	let ax = cross(a, b);
	let l = hypot(&ax);
	if l < 1e-12 {
		[0.0, 0.0, 0.0, 1.0]
	} else {
		q_axis_angle(mul(ax, 1.0 / l), atan2(l, c))
	}
}

/// `wristAngles(D, j)`: { twist, flex, dev }.
pub fn wrist_angles(d: &JsVal, j: &JsVal) -> Res<JsVal> {
	let (twist, flex, dev) = wrist_angles_x(jx::q4(d), jx::num(j) as usize);
	Ok(jx::obj(vec![("twist", jx::n(twist)), ("flex", jx::n(flex)), ("dev", jx::n(dev))]))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("palmFor", |call: &mut Call| {
			let n: V3 = call.arg(0);
			let j: f64 = call.arg(1);
			let f: JsVal = call.arg(2);
			let result_ = palm_for(n, j, &f);
			call.done(result_)
		}),
		("pastRange", |call: &mut Call| {
			let d: Q = call.arg(0);
			let j: f64 = call.arg(1);
			let result_ = past_range(d, j);
			call.done(result_)
		}),
		("planTurn", |call: &mut Call| {
			let samples: JsVal = call.arg(0);
			let m: V3 = call.arg(1);
			let j: f64 = call.arg(2);
			let f: JsVal = call.arg(3);
			let result_ = plan_turn(&samples, m, j, &f);
			call.done(result_)
		}),
		("withinRange", |call: &mut Call| {
			let d: Q = call.arg(0);
			let j: f64 = call.arg(1);
			let result_ = within_range(d, j);
			call.done(result_)
		}),
	]
}
