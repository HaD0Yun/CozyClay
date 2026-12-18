//! engine-simple/hand-turn.js (52 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion hand_turn` against the module's traces.
//!
//! A hand's turn on its forearm, for solve.js, and the rounds in which solve.js moves a wrist until the point of the
//! hand that meets a place lies on it. Only solve.js calls these: they take its parsed hand (`solve::Hand`) and limb.
#![allow(clippy::all)]
use crate::js::JsVal;
use crate::m::solve::{jx, Hand, Limb};
use crate::m::{hand_hold, touch};
use crate::math::*;
use crate::rig::rig;
use crate::trace::{Adapter, Call};
use crate::types::*;

/// The hand turn that sends each [hand axis, direction] pair of `list` that way.
fn aim_turn(list: &[(V3, V3)], fore: V3, long: V3) -> Q {
	let (a1, d1) = list.first().copied().unwrap_or(([f64::NAN; 3], [f64::NAN; 3]));
	let (a2, d2) = match list.get(1) {
		Some(p) => *p,
		None => {
			if dot(a1, norm(long)).abs() > 0.9 {
				(Y, q_rotate(q_frame(fore, Y), Y))
			} else {
				(long, fore)
			}
		}
	};
	q_mul(q_frame(d1, d2), q_conj(q_frame(a1, a2)))
}
fn pairs(v: &JsVal) -> Vec<(V3, V3)> {
	jx::items(v).iter().map(|p| (jx::v3(jx::at(p, 0)), jx::v3(jx::at(p, 1)))).collect()
}

/// The world turn of hand joint `hand` on arm `a` with h its U.hands entry and ramp its ramp next to a hold:
/// (q, D: the hand's turn on a surface, touch.js touchTurn; null on none).
pub fn hand_turn_x(hand: usize, a: &Limb, h: Option<&Hand>, ramp: &JsVal) -> Res<(Q, JsVal)> {
	let raw = h.map(|h| h.raw.clone()).unwrap_or(JsVal::Undef);
	let up = jx::or(raw.get("up"), 0.0);
	let dir = norm(mix_v(norm(sub(a.end, a.mid)), Y, up));
	let palm = h.and_then(|h| h.palm.clone());
	let tch = raw.get("touch").clone();
	let ofs = rig().offset[hand];
	let mut q = q_mul(q_frame(dir, a.perp), rest_frame(ofs, [0.0, 0.0, -1.0]));
	let mut d = JsVal::Null;
	if let Some(p) = &palm {
		q = hand_hold::palm_turn(q, &mut p.borrow_mut(), hand as f64, a.ql)?;
	} else if jx::truthy(&tch) {
		let r = touch::touch_turn(q, a.ql, &tch, hand as f64)?;
		q = jx::q4(r.get("q"));
		d = r.get("D").clone();
	}
	let aim_w = jx::num(raw.get("aimW"));
	if aim_w > 0.0 && !jx::truthy(raw.get("axes")) {
		q = q_slerp(q, q_mul(q_frame(jx::v3(raw.get("aim")), sub(a.end, a.mid)), rest_frame(Z, ofs)), aim_w);
	} else if aim_w > 0.0 {
		let fore = norm(sub(a.end, a.mid));
		let x = raw.get("axes");
		let c = palm.as_ref().and_then(|p| {
			let cv = p.borrow().get("slot").get("C").clone();
			if jx::truthy(&cv) {
				Some(jx::q4(&cv))
			} else {
				None
			}
		});
		let own = |list: Vec<(V3, V3)>| match c {
			Some(cq) => list.into_iter().map(|(ax, dd)| (q_rotate(cq, ax), dd)).collect(),
			None => list,
		};
		let with_c = |r: Q| match c {
			Some(cq) => q_mul(r, cq),
			None => r,
		};
		let ta = aim_turn(&own(pairs(x.get("a"))), fore, ofs);
		let tb = aim_turn(&own(pairs(x.get("b"))), fore, ofs);
		q = q_slerp(q, with_c(q_slerp(ta, tb, jx::num(x.get("w")))), aim_w);
	}
	if palm.is_none() && jx::truthy(ramp) {
		q = hand_hold::ramp_hand(q, a.ql, ramp)?;
	}
	Ok((q, d))
}

/// handTurn(S, A, h, ramp) on its JS values.
pub fn hand_turn(s: &JsVal, a: &JsVal, h: &JsVal, ramp: &JsVal) -> Res<JsVal> {
	let hand = jx::num(s.get("hand")) as usize;
	let l = Limb { mid: jx::v3(a.get("mid")), end: jx::v3(a.get("end")), perp: jx::v3(a.get("perp")), qu: jx::q4(a.get("qU")), ql: jx::q4(a.get("qL")) };
	let hh = if h.is_nullish() { None } else { Some(Hand::from_js(h)) };
	let (q, d) = hand_turn_x(hand, &l, hh.as_ref(), ramp)?;
	Ok(jx::obj(vec![("q", jx::pq(q)), ("D", d)]))
}

/// The rounds' state (st of nextWrist): { n, first, best, last, q }.
#[derive(Clone, Debug, Default)]
pub struct WristSt {
	pub n: f64,
	pub first: Option<(V3, Q)>,
	pub best: Option<(f64, V3)>,
	pub last: bool,
	pub q: Option<Q>,
}

/// The wrist of the next round, or None once it moves under 0.01 mm (hand-turn.js nextWrist).
pub fn next_wrist_x(st: &mut WristSt, nw: V3, wrist: V3, q: Q) -> Option<V3> {
	let err = len(sub(nw, wrist));
	let n = st.n;
	st.n += 1.0;
	if err < 1e-5 {
		return None;
	}
	if n == 0.0 {
		st.first = Some((nw, q));
	}
	// b.wrist === wrist: the best is this round's (a wrist the solve passes is a new array every round)
	let mut this = false;
	if st.best.is_none_or(|b| err < b.0) {
		st.best = Some((err, wrist));
		this = true;
	}
	if n < 7.0 {
		return Some(if n < 2.0 { nw } else { mix_v(wrist, nw, 0.5) });
	}
	st.last = true;
	let b = st.best.unwrap();
	if b.0 < 1e-3 {
		return if this { None } else { Some(b.1) };
	}
	let f = st.first.unwrap_or(([f64::NAN; 3], [f64::NAN; 4]));
	st.q = Some(f.1);
	Some(f.0)
}

fn wrist_of(v: &JsVal) -> WristSt {
	let first = if jx::truthy(v.get("first")) { Some((jx::v3(v.get("first").get("nw")), jx::q4(v.get("first").get("q")))) } else { None };
	let best = if jx::truthy(v.get("best")) { Some((jx::num(v.get("best").get("err")), jx::v3(v.get("best").get("wrist")))) } else { None };
	WristSt { n: jx::num(v.get("n")), first, best, last: jx::truthy(v.get("last")), q: jx::oq4(v.get("q")) }
}
fn wrist_js(st: &WristSt, was: &JsVal) -> JsVal {
	let mut o = jx::with(was, vec![("n", jx::n(st.n))]);
	if let Some((nw, q)) = st.first {
		jx::set(&mut o, "first", jx::obj(vec![("nw", jx::p3(nw)), ("q", jx::pq(q))]));
	}
	if let Some((err, w)) = st.best {
		jx::set(&mut o, "best", jx::obj(vec![("err", jx::n(err)), ("wrist", jx::p3(w))]));
	}
	if st.last {
		jx::set(&mut o, "last", JsVal::Bool(true));
	}
	if let Some(q) = st.q {
		jx::set(&mut o, "q", jx::pq(q));
	}
	o
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("handTurn", |call: &mut Call| {
			let s: JsVal = call.arg(0);
			let a: JsVal = call.arg(1);
			let h: JsVal = call.arg(2);
			let ramp: JsVal = call.arg(3);
			let result_ = hand_turn(&s, &a, &h, &ramp);
			call.done(result_)
		}),
		("nextWrist", |call: &mut Call| {
			let was: JsVal = call.arg(0);
			let mut st = wrist_of(&was);
			let nw: V3 = call.arg(1);
			let wrist: V3 = call.arg(2);
			let q: Q = call.arg(3);
			let r = next_wrist_x(&mut st, nw, wrist, q);
			call.put(0, &wrist_js(&st, &was));
			call.done(Ok(r.map(jx::p3).unwrap_or(JsVal::Null)))
		}),
	]
}
