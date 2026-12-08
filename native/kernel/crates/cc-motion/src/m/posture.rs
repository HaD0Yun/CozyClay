//! engine-simple/posture.js (113 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion posture` against the module's traces
//! (each adapter below runs its function on a trace sample).
#![allow(clippy::all)]
use crate::js::{JsVal, ToJs};
use crate::math::*;
use crate::rig::{j, rig};
use crate::state::*;
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

use super::gait::{foot_js, foot_pose_t, hang_t, jv, stand_b_js, STAND_Y};
use super::legs::{legs_at_t, roll_at_t, settled_js, Timing, ROLL_MOST};

// ---- the module's exported values, as the JS has them at load ----
pub const SEAT_UP: f64 = 0.13;

fn thigh(s: f64) -> V3 {
	[s * 0.1, 0.05, 0.27]
}

fn sit_b(st: &JsVal, seat: &JsVal, g: f64, gy: f64, bend: f64, h: f64, dy: f64, roll: f64) -> JsVal {
	let mut b = stand_b_js(st);
	let yaw = jv::num(st.get("yaw"));
	let (sn, cs) = (sin(yaw), cos(yaw));
	let bp = jv::v3(b.get("p"));
	let back = jv::num(seat.get("back"));
	jv::set(&mut b, "p", JsVal::from_v3([bp[0] - sn * back * g, mix(STAND_Y, jv::num(seat.get("y")) + SEAT_UP, gy) + dy, bp[2] - cs * back * g]));
	jv::set(&mut b, "q", JsVal::from_q4(q_mul(q_y(yaw), q_mul(q_z(roll), q_x(0.45 * bend)))));
	jv::set(&mut b, "lean", jv::n(0.55 * bend));
	jv::set(&mut b, "hands", jv::arr([1.0, -1.0].iter().map(|s| JsVal::from_v3(mix_v(hang_t(*s), thigh(*s), h))).collect()));
	b
}

fn timing(legs: &JsVal) -> Option<Timing> {
	if jv::truthy(legs) {
		Some(Timing::from_js(legs))
	} else {
		None
	}
}

/// `sit(st, N, seat, legs)` on the JS state.
pub fn sit_js(st: &JsVal, n: f64, seat: &JsVal, legs: &JsVal) -> JsVal {
	let t = timing(legs);
	let count = if n > 0.0 { n as usize } else { 0 };
	let frames: Vec<JsVal> = (0..count)
		.map(|i| {
			let u = (i as f64 + 1.0) / n;
			sit_b(st, seat, smooth(u / 0.8), smooth((u - 0.1) / 0.72), 0.6 * sin(PI * clamp01(u / 0.92)), smooth((u - 0.3) / 0.6), if u > 0.82 { -0.012 * sin(PI * (u - 0.82) / 0.18) } else { 0.0 }, t.map_or(0.0, |t| roll_at_t(u, t, true)))
		})
		.collect();
	let last = frames.last().cloned().unwrap_or(JsVal::Undef);
	jv::obj(vec![("frames", jv::arr(frames)), ("st", jv::with(st, vec![("seat", seat.clone()), ("lastB", last), ("knelt", JsVal::Undef)]))])
}
/// `sit(st, N, seat, legs)`.
pub fn sit(st: &Gait, n: f64, seat: &JsVal, legs: &JsVal) -> Res<JsVal> {
	Ok(sit_js(&st.to_js(), n, seat, legs))
}

fn hipw() -> f64 {
	2.0 * rig().offset[j::LEFT_UP_LEG][0].abs()
}
fn pitch_of(q: Q) -> f64 {
	let v = q_rotate(q, [0.0, 0.0, 1.0]);
	atan2(-v[1], hypot2(v[0], v[2]))
}

/// `stand(st, N, legs, ground)` on the JS state.
pub fn stand_js(st: &JsVal, n: f64, legs: &JsVal, ground: &mut Callback) -> Res<JsVal> {
	let own = settled_js(st);
	let st_out = || jv::obj(vec![("p", own.get("p").clone()), ("yaw", st.get("yaw").clone()), ("feet", st.get("feet").clone())]);
	if jv::truthy(st.get("knelt")) {
		let lt = Timing::from_js(legs);
		let back = kneel_frames(&jv::with(&own, vec![("lastB", JsVal::Undef), ("knelt", JsVal::Undef)]), n, ground, Timing { lead: 1 - lt.lead, d: lt.d });
		let nn = back.len() as i64;
		let mut frames: Vec<JsVal> = (0..nn).map(|i| { let k = n as i64 - 2 - i; if k >= 0 && k < nn { back[k as usize].clone() } else { stand_b_js(&own) } }).collect();
		let e = back.last().cloned().unwrap_or(JsVal::Undef);
		let l = st.get("lastB").clone();
		let off = |a: V3, b: V3| len(sub(a, b)) > 1e-9;
		if jv::truthy(&l) {
			let (lp, ep) = (jv::v3(l.get("p")), jv::v3(e.get("p")));
			let moved = off(lp, ep) || jv::list(l.get("feet")).iter().enumerate().any(|(jj, f)| off(jv::v3(f.get("a")), jv::v3(jv::at(e.get("feet"), jj).get("a"))));
			if moved {
				let (eq, lq) = (jv::q4(e.get("q")), jv::q4(l.get("q")));
				for i in 0..frames.len() {
					let w = 1.0 - smooth((i as f64 + 1.0) / min(n, 12.0));
					let turned = |q: Q, from: Q, to: Q| q_slerp(q, q_mul(q_mul(to, q_conj(from)), q), w);
					if w > 0.0 {
						let bb = frames[i].clone();
						let feet: Vec<JsVal> = jv::list(bb.get("feet"))
							.iter()
							.enumerate()
							.map(|(jj, f)| {
								let (ef, lf) = (jv::at(e.get("feet"), jj), jv::at(l.get("feet"), jj));
								jv::with(f, vec![("a", JsVal::from_v3(add(jv::v3(f.get("a")), mul(sub(jv::v3(lf.get("a")), jv::v3(ef.get("a"))), w)))), ("q", JsVal::from_q4(turned(jv::q4(f.get("q")), jv::q4(ef.get("q")), jv::q4(lf.get("q")))))])
							})
							.collect();
						frames[i] = jv::with(&bb, vec![("p", JsVal::from_v3(add(jv::v3(bb.get("p")), mul(sub(lp, ep), w)))), ("q", JsVal::from_q4(turned(jv::q4(bb.get("q")), eq, lq))), ("feet", jv::arr(feet))]);
					}
				}
			}
		}
		return Ok(jv::obj(vec![("frames", jv::arr(frames)), ("st", st_out())]));
	}
	let seat = st.get("seat");
	if !jv::truthy(seat) {
		return Ok(JsVal::Null);
	}
	let t = timing(legs);
	let owed = jv::truthy(st.get("owed"));
	let (sp, op) = (jv::v2(st.get("p")), jv::v2(own.get("p")));
	let count = if n > 0.0 { n as usize } else { 0 };
	let frames: Vec<JsVal> = (0..count)
		.map(|i| {
			let u = (i as f64 + 1.0) / n;
			let g = 1.0 - smooth((u - 0.25) / 0.7);
			let mut b = sit_b(&own, seat, g, 1.0 - smooth((u - 0.28) / 0.65), 0.65 * sin(PI * pow(clamp01(u / 0.9), 0.7)), 1.0 - smooth((u - 0.2) / 0.6), 0.0, t.map_or(0.0, |t| roll_at_t(u, t, false)));
			if owed {
				let mut p = jv::v3(b.get("p"));
				p[0] += (sp[0] - op[0]) * g;
				p[2] += (sp[1] - op[1]) * g;
				jv::set(&mut b, "p", JsVal::from_v3(p));
			}
			b
		})
		.collect();
	Ok(jv::obj(vec![("frames", jv::arr(frames)), ("st", st_out())]))
}
/// `stand(st, N, legs, ground)`.
pub fn stand(st: &Gait, n: f64, legs: &JsVal, ground: &mut Callback) -> Res<JsVal> {
	stand_js(&st.to_js(), n, legs, ground)
}

/// `kneel(st, N, ground, legs)` on the JS state.
pub fn kneel_js(st: &JsVal, n: f64, ground: &mut Callback, legs: &JsVal) -> JsVal {
	let t = Timing::from_js(legs);
	let frames = kneel_frames(st, n, ground, t);
	let last = frames.last().cloned().unwrap_or(JsVal::Undef);
	jv::obj(vec![("frames", jv::arr(frames)), ("st", jv::with(st, vec![("lastB", last), ("knelt", jv::obj(vec![("lead", legs.get("lead").clone())]))]))])
}
/// `kneel(st, N, ground, legs)`.
pub fn kneel(st: &Gait, n: f64, ground: &mut Callback, legs: &JsVal) -> Res<JsVal> {
	Ok(kneel_js(&st.to_js(), n, ground, legs))
}

fn kneel_frames(st: &JsVal, n: f64, ground: &mut Callback, legs: Timing) -> Vec<JsVal> {
	const PITCH: f64 = 1.35;
	let r = rig();
	let (l1, l2) = (len(r.offset[j::LEFT_LEG]), len(r.offset[j::LEFT_FOOT]));
	let yaw = jv::num(st.get("yaw"));
	let (sn, cs) = (sin(yaw), cos(yaw));
	let st_feet: Vec<JsVal> = jv::list(st.get("feet")).to_vec();
	let knees: Vec<V3> = st_feet
		.iter()
		.map(|f| {
			let a = foot_pose_t(jv::v2(f.get("g")), 0.0, jv::num(f.get("yaw")), PITCH).0;
			let y = jv::num(&ground(&[jv::n(a[0] + sn * 0.42), jv::n(a[2] + cs * 0.42)])) + 0.07;
			let hz = sqrt(max(0.0, l2 * l2 - pow(a[1] - y, 2.0)));
			[a[0] + sn * hz, y, a[2] + cs * hz]
		})
		.collect();
	let ahead = |a: &[f64], b: &[f64]| (a[0] - b[0]) * sn + (a[a.len() - 1] - b[b.len() - 1]) * cs;
	let up: Vec<bool> = (0..2).map(|i| ahead(&jv::v2(st_feet[i].get("g")), &knees[1 - i]) > 0.0).collect();
	let d = up.iter().position(|x| *x);
	let k = match d {
		None => mix_v(knees[0], knees[1], 0.5),
		Some(d) => {
			let kd = knees[1 - d];
			let m = mix_v(knees[0], knees[1], 0.5);
			let across = (m[0] - kd[0]) * cs - (m[2] - kd[2]) * sn;
			[kd[0] + across * cs, kd[1], kd[2] - across * sn]
		}
	};
	let apart = if d.is_none() { ahead(&knees[0], &knees[1]).abs() / 2.0 } else { 0.0 };
	let high = if apart > 1e-6 { sqrt(max(0.0, pow(l1 * 0.99, 2.0) - pow(apart, 2.0))) } else { l1 * 0.99 };
	let b0 = if jv::truthy(st.get("knelt")) && jv::truthy(st.get("lastB")) { st.get("lastB").clone() } else { stand_b_js(st) };
	let pk = [k[0] + sn * 0.016, k[1] + high - r.offset[j::LEFT_UP_LEG][1], k[2] + cs * 0.016];
	let from: Vec<f64> = jv::list(b0.get("feet")).iter().map(|f| pitch_of(jv::q4(f.get("q")))).collect();
	let b0p = jv::v3(b0.get("p"));
	let hw = hipw();
	let count = if n > 0.0 { n as usize } else { 0 };
	(0..count)
		.map(|i| {
			let u = (i as f64 + 1.0) / n;
			let e = legs_at_t(u, legs);
			let lead = e[legs.lead];
			let mid = (e[0] + e[1]) / 2.0;
			let bend = 0.4 * sin(PI * u);
			let rr = max(0.0, min(ROLL_MOST, atan((b0p[1] - pk[1]) * (lead - e[1 - legs.lead]) / hw)));
			let roll = (if legs.lead == 0 { -1.0 } else { 1.0 }) * rr;
			let feet: Vec<JsVal> = st_feet
				.iter()
				.enumerate()
				.map(|(jj, f)| {
					let w = smooth(clamp01((u - if jj == legs.lead { 0.0 } else { legs.d }) / (1.0 - legs.d)) / 0.85);
					foot_js(jv::v2(f.get("g")), 0.0, jv::num(f.get("yaw")), mix(from.get(jj).copied().unwrap_or(f64::NAN), if up[jj] { 0.0 } else { PITCH }, w), Some(true))
				})
				.collect();
			jv::with(&b0, vec![
				("p", JsVal::from_v3([mix(b0p[0], pk[0], mid), mix(b0p[1], pk[1], lead) + hw / 2.0 * sin(rr), mix(b0p[2], pk[2], mid)])),
				("q", JsVal::from_q4(q_mul(q_y(yaw), q_mul(q_z(roll), q_x(0.4 * bend))))),
				("lean", jv::n(0.6 * bend)),
				("feet", jv::arr(feet)),
			])
		})
		.collect()
}

/// `lie(st, N, { at, head, floor })` on the JS state.
pub fn lie_js(st: &JsVal, n: f64, o: &JsVal) -> JsVal {
	let at = o.get("at").clone();
	let head = jv::num(o.get("head"));
	let floor = jv::num(o.get("floor"));
	let b0 = if st.get("lastB").is_nullish() { stand_b_js(st) } else { st.get("lastB").clone() };
	let q1 = q_mul(q_y(head + PI), q_x(-PI / 2.0));
	let p1 = [jv::f(&at, 0), floor + 0.115, jv::f(&at, 1)];
	let (b0q, b0p) = (jv::q4(b0.get("q")), jv::v3(b0.get("p")));
	let inv = q_conj(b0q);
	let feet0: Vec<(V3, Q)> = jv::list(b0.get("feet")).iter().map(|f| (q_rotate(inv, sub(jv::v3(f.get("a")), b0p)), q_mul(inv, jv::q4(f.get("q"))))).collect();
	let r = rig();
	let feet1 = [j::LEFT_FOOT, j::RIGHT_FOOT].map(|jj| sub(r.rest[jj], r.rest[j::HIPS]));
	let count = if n > 0.0 { n as usize } else { 0 };
	let frames: Vec<JsVal> = (0..count)
		.map(|i| {
			let u = (i as f64 + 1.0) / n;
			let e = smooth(u);
			let q = q_slerp(b0q, q1, e);
			let bump = sin(PI * u);
			let p = [mix(b0p[0], p1[0], e), mix(b0p[1], p1[1], smooth(u / 0.7)), mix(b0p[2], p1[2], e)];
			let feet: Vec<JsVal> = feet0
				.iter()
				.enumerate()
				.map(|(k, (fa, fq))| jv::obj(vec![("a", JsVal::from_v3(add(p, q_rotate(q, mix_v(*fa, feet1[k.min(1)], e))))), ("q", JsVal::from_q4(q_mul(q, q_slerp(*fq, [0.0, 0.0, 0.0, 1.0], e)))), ("planted", jv::b(false)), ("floor", jv::n(mix(0.0, floor, e)))]))
				.collect();
			let hands: Vec<JsVal> = [1.0, -1.0].iter().map(|s| JsVal::from_v3(add(mix_v(hang_t(*s), [s * 0.26, -0.1, 0.0], e), [0.0, 0.15 * bump, 0.25 * bump]))).collect();
			jv::obj(vec![("p", JsVal::from_v3(p)), ("q", JsVal::from_q4(q)), ("yaw", b0.get("yaw").clone()), ("lean", jv::n(0.3 * bump)), ("twist", jv::n(0.0)), ("feet", jv::arr(feet)), ("hands", jv::arr(hands))])
		})
		.collect();
	let last = frames.last().cloned().unwrap_or(JsVal::Undef);
	jv::obj(vec![("frames", jv::arr(frames)), ("st", jv::with(st, vec![("p", at), ("lastB", last), ("knelt", JsVal::Undef), ("owed", JsVal::Undef)]))])
}
/// `lie(st, N, { at, head, floor })`.
pub fn lie(st: &Gait, n: f64, opts2: &JsVal) -> Res<JsVal> {
	Ok(lie_js(&st.to_js(), n, opts2))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("kneel", |call: &mut Call| {
			let st: JsVal = call.arg(0);
			let n: f64 = call.arg(1);
			let mut ground = call.callback(2);
			let legs: JsVal = call.arg(3);
			call.done(Ok(kneel_js(&st, n, &mut ground, &legs)))
		}),
		("lie", |call: &mut Call| {
			let st: JsVal = call.arg(0);
			let n: f64 = call.arg(1);
			let o: JsVal = call.arg(2);
			call.done(Ok(lie_js(&st, n, &o)))
		}),
		("sit", |call: &mut Call| {
			let st: JsVal = call.arg(0);
			let n: f64 = call.arg(1);
			let seat: JsVal = call.arg(2);
			let legs: JsVal = call.arg(3);
			call.done(Ok(sit_js(&st, n, &seat, &legs)))
		}),
		("stand", |call: &mut Call| {
			let st: JsVal = call.arg(0);
			let n: f64 = call.arg(1);
			let legs: JsVal = call.arg(2);
			let mut ground = call.callback(3);
			call.done(stand_js(&st, n, &legs, &mut ground))
		}),
	]
}
