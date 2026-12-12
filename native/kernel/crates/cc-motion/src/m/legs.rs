//! engine-simple/legs.js (94 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion legs` against the module's traces
//! (each adapter below runs its function on a trace sample).
#![allow(clippy::all)]
use crate::js::{JsVal, ToJs};
use crate::math::*;
use crate::rig::{j, rig};
use crate::state::*;
use crate::trace::{Adapter, Call};
use crate::types::*;

use super::gait::{foot_js, jv, stand_b_js};
use super::solve::LEG_LEN;

// ---- the module's exported values, as the JS has them at load ----
pub const ROLL_MOST: f64 = 0.14835298641951802;
pub const STEP: f64 = 11.0;
const LAG: f64 = 0.12;
const LAG_MOST: f64 = 0.5;
const LIFT: f64 = 0.05;

fn roll() -> f64 {
	rad(2.9)
}
fn reach() -> f64 {
	0.99 * LEG_LEN
}
fn split() -> f64 {
	0.95 * LEG_LEN
}
const UPLEG: [usize; 2] = [j::LEFT_UP_LEG, j::RIGHT_UP_LEG];

fn share(u: f64, d: f64, dd: f64) -> f64 {
	smooth((u - d) / (1.0 - dd))
}
fn gap_at(dd: f64) -> f64 {
	let mut m = 0.0;
	for k in 0..=200 {
		let u = k as f64 / 200.0;
		m = max(m, share(u, 0.0, dd) - share(u, dd, dd));
	}
	m
}

/// A posture change's legs: { lead, D }.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
	pub lead: usize,
	pub d: f64,
}
impl Timing {
	pub fn from_js(t: &JsVal) -> Timing {
		Timing { lead: jv::num(t.get("lead")) as usize, d: jv::num(t.get("D")) }
	}
}

/// `legTiming(o, st, n)` on the JS state.
pub fn leg_timing_js(o: &JsVal, st: &JsVal, n: f64) -> JsVal {
	let yaw = jv::num(st.get("yaw"));
	let (sn, cs) = (sin(yaw), cos(yaw));
	let along: Vec<f64> = jv::list(st.get("feet")).iter().map(|f| jv::f(f.get("g"), 0) * sn + jv::f(f.get("g"), 1) * cs).collect();
	let al = |i: usize| along.get(i).copied().unwrap_or(f64::NAN);
	let lead = match o.get("lead").str() {
		Some("L") => 0.0,
		Some("R") => 1.0,
		_ => {
			if (al(0) - al(1)).abs() > 0.02 {
				if al(0) < al(1) {
					0.0
				} else {
					1.0
				}
			} else {
				1.0
			}
		}
	};
	let d = match o.get("lag") {
		JsVal::Undef | JsVal::Null => LAG,
		v => clamp(jv::num(v) / max(1.0, n), 0.0, LAG_MOST),
	};
	jv::obj(vec![("lead", jv::n(lead)), ("D", jv::n(d))])
}
/// `legTiming(o, st, n)`.
pub fn leg_timing(o: &JsVal, st: &Gait, n: f64) -> Res<JsVal> {
	Ok(leg_timing_js(o, &st.to_js(), n))
}

/// `legsAt(u, t)`: each leg's progress, [left, right].
pub fn legs_at_t(u: f64, t: Timing) -> [f64; 2] {
	[0, 1].map(|i| share(u, if i == t.lead { 0.0 } else { t.d }, t.d))
}
pub fn legs_at(u: f64, t: &JsVal) -> Res<Vec<f64>> {
	Ok(legs_at_t(u, Timing::from_js(t)).to_vec())
}

/// `rollAt(u, t, down)`.
pub fn roll_at_t(u: f64, t: Timing, down: bool) -> f64 {
	let e = legs_at_t(u, t);
	let gap = e[t.lead] - e[1 - t.lead];
	(if t.lead == 0 { -1.0 } else { 1.0 }) * (if down { 1.0 } else { -1.0 }) * min(ROLL_MOST, roll() * gap / gap_at(LAG))
}
pub fn roll_at(u: f64, t: &JsVal, down: bool) -> Res<f64> {
	Ok(roll_at_t(u, Timing::from_js(t), down))
}

fn hip_joint(q: Q, p: V3, i: usize) -> V3 {
	add(p, q_rotate(q, rig().offset[UPLEG[i]]))
}

/// `beyond(B)` on a JS body frame.
pub fn beyond_js(b: &JsVal) -> f64 {
	let q = jv::q4(b.get("q"));
	let p = jv::v3(b.get("p"));
	let v: Vec<f64> = jv::list(b.get("feet")).iter().enumerate().map(|(i, f)| if jv::truthy(f.get("planted")) { len(sub(jv::v3(f.get("a")), hip_joint(q, p, i))) - reach() } else { f64::NEG_INFINITY }).collect();
	max_of(&v)
}
/// `beyond(B)`.
pub fn beyond(b: &Body) -> Res<f64> {
	Ok(beyond_js(&b.to_js()))
}

/// `settled(st)` on the JS state.
pub fn settled_js(st: &JsVal) -> JsVal {
	let owed = st.get("owed");
	if !jv::truthy(owed) {
		return st.clone();
	}
	let p = st.get("p");
	jv::with(st, vec![("p", jv::nums(&[jv::f(p, 0) + jv::f(owed, 0), jv::f(p, 1) + jv::f(owed, 1)])), ("owed", JsVal::Undef)])
}
/// `settled(st)`.
pub fn settled(st: &Gait) -> Res<JsVal> {
	Ok(settled_js(&st.to_js()))
}

/// `stepFeet(st, feet, lead, k = 1)` on the JS state.
pub fn step_feet_js(st: &JsVal, feet: &JsVal, lead: f64, k: f64) -> JsVal {
	let mut frames: Vec<JsVal> = Vec::new();
	let mut asked: Vec<(String, JsVal)> = Vec::new();
	let order: Vec<usize> = (if lead == 0.0 { vec![0, 1] } else { vec![1, 0] }).into_iter().filter(|i| matches!(feet.get(if *i == 1 { "R" } else { "L" }), JsVal::Arr(_))).collect();
	let yaw = jv::num(st.get("yaw"));
	let (sn, cs) = (sin(yaw), cos(yaw));
	let standing = !jv::truthy(st.get("lastB"));
	let st_feet = st.get("feet").clone();
	let mut next = jv::with(st, vec![("p", st.get("p").clone()), ("feet", st_feet.clone())]);
	let mut b = if standing { stand_b_js(st) } else { st.get("lastB").clone() };
	let ankle = rig().ankle_height;
	for i in order {
		let key = if i == 1 { "R" } else { "L" };
		let fv = feet.get(key);
		let (x, z) = (jv::f(fv, 0), jv::f(fv, 1));
		let sf = jv::at(&st_feet, i);
		let h = jv::v2(sf.get("g"));
		let w = [x * cs + z * sn, -x * sn + z * cs];
		asked.push((key.to_string(), jv::nums(&[h[0] + w[0], h[1] + w[1]])));
		let flat = |v: V3| hypot2(v[0], v[2]);
		let bq = jv::q4(b.get("q"));
		let bp = jv::v3(b.get("p"));
		let other_a = jv::v3(jv::at(b.get("feet"), 1 - i).get("a"));
		let fits = |t: f64| {
			let a = [h[0] + w[0] * t, ankle, h[1] + w[1] * t];
			if !standing {
				return len(sub(a, hip_joint(bq, bp, i))) <= reach();
			}
			let p = add(bp, [w[0] * t / 2.0, 0.0, w[1] * t / 2.0]);
			flat(sub(a, hip_joint(bq, p, i))) <= split() && flat(sub(other_a, hip_joint(bq, p, 1 - i))) <= split()
		};
		let mut t = k;
		if !fits(t) {
			let mut lo = 0.0;
			for _ in 0..20 {
				let m = (lo + t) / 2.0;
				if fits(m) {
					lo = m;
				} else {
					t = m;
				}
			}
			t = lo;
		}
		let g = [h[0] + w[0] * t, h[1] + w[1] * t];
		let half = [w[0] * t / 2.0, 0.0, w[1] * t / 2.0];
		let from = jv::at(b.get("feet"), i);
		let fyaw = jv::num(sf.get("yaw"));
		let to = foot_js(g, 0.0, fyaw, 0.0, Some(true));
		let mv = if standing { half } else { [0.0, 0.0, 0.0] };
		let (fa, ta) = (jv::v3(from.get("a")), jv::v3(to.get("a")));
		let (fq, tq) = (jv::q4(from.get("q")), jv::q4(to.get("q")));
		let mut f = 1.0;
		while f <= STEP {
			let u = f / STEP;
			let e = smooth(u);
			let mut a = mix_v(fa, ta, e);
			a[1] += LIFT * sin(PI * u);
			let mut feet_now = b.get("feet").clone();
			jv::put(&mut feet_now, i, if f == STEP { to.clone() } else { jv::obj(vec![("a", JsVal::from_v3(a)), ("q", JsVal::from_q4(q_slerp(fq, tq, e))), ("planted", jv::b(false))]) });
			let bp = jv::v3(b.get("p"));
			frames.push(jv::with(&b, vec![("p", JsVal::from_v3(add(bp, mul(mv, e)))), ("feet", feet_now)]));
			f += 1.0;
		}
		b = frames.last().cloned().unwrap_or(b);
		let mut nf = next.get("feet").clone();
		jv::put(&mut nf, i, jv::obj(vec![("g", jv::nums(&g)), ("yaw", jv::n(fyaw))]));
		jv::set(&mut next, "feet", nf);
		if standing {
			let np = next.get("p").clone();
			jv::set(&mut next, "p", jv::nums(&[jv::f(&np, 0) + half[0], jv::f(&np, 1) + half[2]]));
		} else {
			let ow = next.get("owed").clone();
			let o0 = if ow.is_nullish() { 0.0 } else { jv::opt_num(&jv::at(&ow, 0)).unwrap_or(0.0) };
			let o1 = if ow.is_nullish() { 0.0 } else { jv::opt_num(&jv::at(&ow, 1)).unwrap_or(0.0) };
			jv::set(&mut next, "owed", jv::nums(&[o0 + half[0], o1 + half[2]]));
		}
	}
	if jv::truthy(next.get("lastB")) {
		jv::set(&mut next, "lastB", b);
	}
	jv::obj(vec![("frames", jv::arr(frames)), ("st", next), ("asked", JsVal::object(asked))])
}
/// `stepFeet(st, feet, lead, k = 1)`.
pub fn step_feet(st: &Gait, feet: &JsVal, lead: f64, k: f64) -> Res<JsVal> {
	Ok(step_feet_js(&st.to_js(), feet, lead, if k.is_nan() { 1.0 } else { k }))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("beyond", |call: &mut Call| {
			let b: JsVal = call.arg(0);
			call.done(Ok(beyond_js(&b)))
		}),
		("legTiming", |call: &mut Call| {
			let o: JsVal = call.arg(0);
			let st: JsVal = call.arg(1);
			let n: f64 = call.arg(2);
			call.done(Ok(leg_timing_js(&o, &st, n)))
		}),
		("legsAt", |call: &mut Call| {
			let u: f64 = call.arg(0);
			let t: JsVal = call.arg(1);
			call.done(legs_at(u, &t))
		}),
		("rollAt", |call: &mut Call| {
			let u: f64 = call.arg(0);
			let t: JsVal = call.arg(1);
			let down = jv::truthy(call.args.get(2).unwrap_or(&JsVal::Undef));
			call.done(roll_at(u, &t, down))
		}),
		("settled", |call: &mut Call| {
			let st: JsVal = call.arg(0);
			call.done(Ok(settled_js(&st)))
		}),
		("stepFeet", |call: &mut Call| {
			let st: JsVal = call.arg(0);
			let feet: JsVal = call.arg(1);
			let lead: f64 = call.arg(2);
			let k = match call.args.get(3) {
				None | Some(JsVal::Undef) => 1.0,
				Some(v) => jv::num(v),
			};
			call.done(Ok(step_feet_js(&st, &feet, lead, k)))
		}),
	]
}
