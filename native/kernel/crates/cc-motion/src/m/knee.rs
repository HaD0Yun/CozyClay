//! engine-simple/knee.js (108 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion knee` against the module's traces.
//!
//! The side a knee bends to (the JS header has the reasoning). Only solve.js calls it.
#![allow(clippy::all)]
use crate::js::JsVal;
use crate::m::solve::jx;
use crate::math::*;
use crate::rig::{j, rig};
use crate::trace::{Adapter, Call};
use crate::types::*;

const BAND: f64 = 0.25;
const SWING: f64 = 0.015;
const LEAP: f64 = 0.2;
const ZERO: V3 = [0.0, 0.0, 0.0];

fn mid() -> V3 {
	norm([0.0, -1.0, 1.0])
}
fn front() -> V3 {
	cross(mid(), X)
}
fn l1() -> f64 {
	len(rig().offset[j::LEFT_LEG])
}
fn l2() -> f64 {
	len(rig().offset[j::LEFT_FOOT])
}

/// v turned by the shortest turn that takes unit a to unit b; None where they point (nearly) opposite ways.
fn carry(v: V3, a: V3, b: V3) -> Option<V3> {
	let c = dot(a, b);
	let k = cross(a, b);
	if 1.0 + c > 1e-9 {
		Some(add(add(mul(v, c), cross(k, v)), mul(k, dot(k, v) / (1.0 + c))))
	} else {
		None
	}
}
fn across(v: V3, d: V3) -> V3 {
	norm_or(sub(v, mul(d, dot(v, d))), ZERO)
}

/// The frame before's knee { d, side, off } (pelvis frame).
#[derive(Clone, Debug)]
pub struct KneePrev {
	pub d: V3,
	pub side: V3,
	pub off: bool,
}
impl KneePrev {
	/// `U.knee?.[i]` where it is truthy.
	pub fn from_js(v: &JsVal) -> Option<KneePrev> {
		if !jx::truthy(v) {
			return None;
		}
		Some(KneePrev { d: jx::v3(v.get("d")), side: jx::v3(v.get("side")), off: jx::truthy(v.get("off")) })
	}
}
/// kneePole's result: { pole, d, side, off }.
#[derive(Clone, Debug)]
pub struct Knee {
	pub pole: V3,
	pub d: V3,
	pub side: V3,
	pub off: bool,
}
impl Knee {
	/// { d, side, off } as solve.js returns it (off only where true).
	pub fn out(&self) -> JsVal {
		let mut f = vec![("d", jx::p3(self.d)), ("side", jx::p3(self.side))];
		if self.off {
			f.push(("off", JsVal::Bool(true)));
		}
		jx::obj(f)
	}
	pub fn to_js(&self) -> JsVal {
		let mut f = vec![("pole", jx::p3(self.pole)), ("d", jx::p3(self.d)), ("side", jx::p3(self.side))];
		if self.off {
			f.push(("off", JsVal::Bool(true)));
		}
		jx::obj(f)
	}
}

/// The pole that bends a knee on a leg from `hip` to `ankle` under the pelvis turn qP.
pub fn knee_pole_x(qp: Q, hip: V3, ankle: V3, pole: V3, prev: Option<&KneePrev>, floor: f64) -> Knee {
	let inv = q_conj(qp);
	let v = sub(ankle, hip);
	let d = q_rotate(inv, norm_or(v, [0.0, -1.0, 0.0]));
	let out = chosen(inv, qp, d, pole);
	let side = across(q_rotate(inv, out), d);
	let was = match prev {
		Some(p) if dot(p.d, d) > cos(LEAP) => carry(p.side, p.d, d),
		_ => None,
	};
	let from = match was {
		Some(w) => across(w, d),
		None => ZERO,
	};
	let plain = Knee { pole: out, d, side, off: false };
	if !jx::tn(len(from)) || !jx::tn(len(side)) {
		return plain;
	}
	let prev = prev.unwrap();
	let at = |w: V3| atan2(dot(w, cross(d, from)), dot(w, from));
	let to = at(side);
	let far = carry(front(), mid(), d);
	let back = match far {
		Some(f) if len(cross(d, X)) > 1e-6 => Some(at(mul(norm_or(add(norm(cross(d, X)), f), ZERO), -1.0))),
		_ => None,
	};
	let passes = back.is_some_and(|b| b.abs() < to.abs() && sign(b) == sign(to));
	let turn = if passes { to - sign(to) * 2.0 * PI } else { to };
	let s = sign(turn);
	let (l1, l2) = (l1(), l2());
	let dist = min(max(len(v), (l1 - l2).abs() + 1e-4), (l1 + l2) * 0.9995);
	let a = (l1 * l1 - l2 * l2 + dist * dist) / (2.0 * dist);
	let h = sqrt(max(0.0, l1 * l1 - a * a));
	let most = (SWING + dist * acos(min(1.0, dot(prev.d, d)))) / max(h, 1e-9);
	if turn.abs() <= most + (if prev.off { 0.0 } else { SWING / max(h, 1e-9) }) {
		return plain;
	}
	let side_at = |k: f64| add(mul(from, cos(s * k)), mul(cross(d, from), sin(s * k)));
	let high = |w: V3| hip[1] + q_rotate(qp, add(mul(d, a), mul(w, h)))[1];
	let right = twist(d, side, a, h, dist) <= 90.0;
	let low = min_of(&[high(from), high(side), floor]);
	let wrong = |k: f64| right && twist(d, side_at(k), a, h, dist) > 89.0;
	let under = |k: f64| high(side_at(k)) < low;
	let bad = |k: f64| wrong(k) || under(k);
	let mut k = most;
	if !wrong(most) && under(most) {
		let (mut lo, mut hi) = (0.0, most);
		for _ in 0..20 {
			let m = (lo + hi) / 2.0;
			if under(m) {
				hi = m;
			} else {
				lo = m;
			}
		}
		k = lo;
	}
	if bad(k) {
		let at_ = turn.abs();
		let (mut lo, mut hi) = (most, at_);
		for n in 1..=24 {
			let m = most + (at_ - most) * n as f64 / 24.0;
			if !bad(m) {
				hi = m;
				break;
			}
			lo = m;
		}
		for _ in 0..20 {
			let m = (lo + hi) / 2.0;
			if bad(m) {
				lo = m;
			} else {
				hi = m;
			}
		}
		k = min(hi + 0.01, at_);
	}
	if k == turn.abs() {
		return plain;
	}
	let now = side_at(k);
	Knee { pole: q_rotate(qp, now), d, side: now, off: true }
}

/// How far (degrees) the hinge of a knee on `side` of a leg along d is from the nearest hinge an untwisted thigh can have.
fn twist(d: V3, side: V3, a: f64, h: f64, dist: f64) -> f64 {
	let t = norm(add(mul(d, a), mul(side, h)));
	let hinge = norm_or(cross(t, sub(mul(d, dist - a), mul(side, h))), ZERO);
	if !jx::tn(len(hinge)) || h < 1e-6 {
		return 0.0;
	}
	let off = dot(hinge, X);
	if off.abs() > cos(15.0 * PI / 180.0) {
		return if off < 0.0 { 180.0 } else { 0.0 };
	}
	let mut refs: Vec<Option<V3>> = vec![Some(sub(X, mul(t, t[0])))];
	for start in [[0.0, -1.0, 0.0], mid()] {
		if dot(start, t) > cos(168.0 * PI / 180.0) {
			refs.push(carry(X, start, t));
		}
	}
	let h2 = across(hinge, t);
	let seen: Vec<V3> = refs.into_iter().map(|r| r.unwrap_or([f64::NAN; 3])).filter(|r| len(*r) > sin(5.0 * PI / 180.0)).collect();
	if seen.is_empty() {
		0.0
	} else {
		min_of(&seen.iter().map(|r| acos(max(-1.0, min(1.0, dot(h2, norm(*r))))) * 180.0 / PI).collect::<Vec<_>>())
	}
}

/// The side chosen from this frame alone: the solver's pole, or its part along the knee's side mirrored.
fn chosen(inv: Q, qp: Q, d: V3, pole: V3) -> V3 {
	let g = add(cross(d, X), mul(carry(front(), mid(), d).unwrap_or(ZERO), d[0] * d[0]));
	let n = len(g);
	if n < 1e-9 {
		return pole;
	}
	let u = dot(q_rotate(inv, pole), g) / n;
	let goal = max(u.abs(), BAND);
	if u >= goal {
		pole
	} else {
		add(pole, q_rotate(qp, mul(g, (goal - u) / n)))
	}
}

/// `kneePole(qP, hip, ankle, pole, prev, floor)` on its JS values.
pub fn knee_pole(q_p: Q, hip: V3, ankle: V3, pole: V3, prev: &JsVal, floor: f64) -> Res<JsVal> {
	Ok(knee_pole_x(q_p, hip, ankle, pole, KneePrev::from_js(prev).as_ref(), floor).to_js())
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("kneePole", |call: &mut Call| {
		let q_p: Q = call.arg(0);
		let hip: V3 = call.arg(1);
		let ankle: V3 = call.arg(2);
		let pole: V3 = call.arg(3);
		let prev: JsVal = call.arg(4);
		let floor: f64 = call.arg(5);
		let result_ = knee_pole(q_p, hip, ankle, pole, &prev, floor);
		call.done(result_)
	})]
}
