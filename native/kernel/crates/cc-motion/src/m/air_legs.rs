//! engine-simple/air-legs.js (78 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion air_legs` against the module's traces
//! (each adapter below runs its function on a trace sample).
#![allow(clippy::all)]
use crate::js::{JsVal, ToJs};
use crate::math::*;
use crate::rig::{j, rig};
use crate::state::*;
use crate::trace::{Adapter, Call};
use crate::types::*;

use super::air_data::{FLIGHT, LEAD, LEAD_AIR, LEAD_BEFORE, PUSH_AIR, SECOND_DOWN};
use super::gait::jv;
use super::solve::{LEG_LEN, SOLE, TOE};

const MOST_BEFORE: f64 = 12.0;
const UPLEG: [usize; 2] = [j::LEFT_UP_LEG, j::RIGHT_UP_LEG];

fn leg() -> f64 {
	LEG_LEN + rig().ankle_height
}

/// A row of samples at even shares, at share u.
fn at(rows: &[[f64; 4]], u: f64) -> [f64; 4] {
	let x = clamp01(u) * (rows.len() as f64 - 1.0);
	let i = min(rows.len() as f64 - 2.0, floor(x));
	let k = i as usize;
	let (a, b) = (rows[k], rows[k + 1]);
	let t = x - i;
	[0, 1, 2, 3].map(|n| a[n] + (b[n] - a[n]) * t)
}

/// `pushFoot(B)` on a JS body frame: the foot that stands while the other does not (strict ===), else null.
pub fn push_foot_js(b: &JsVal) -> Option<usize> {
	let f = b.get("feet");
	let (p0, p1) = (jv::at(f, 0).get("planted").clone(), jv::at(f, 1).get("planted").clone());
	if p0 != p1 {
		Some(if jv::truthy(&p0) { 0 } else { 1 })
	} else {
		None
	}
}
/// `pushFoot(B)`.
pub fn push_foot(b: &Body) -> Res<Option<f64>> {
	Ok(push_foot_js(&b.to_js()).map(|x| x as f64))
}

/// The ankle and foot rotation of foot i on body frame B for the row value r along fwd.
fn place(b: &JsVal, i: usize, r: [f64; 4], fwd: V3) -> (V3, Q) {
	let yaw = jv::num(b.get("yaw"));
	let hip = add(jv::v3(b.get("p")), q_rotate(q_y(yaw), rig().offset[UPLEG[i]]));
	let side = if i == 1 { -1.0 } else { 1.0 };
	let left = [fwd[2], 0.0, -fwd[0]];
	let l = leg();
	let a = [0, 1, 2].map(|k| hip[k] + l * (r[0] * side * left[k] + (if k == 1 { r[1] } else { 0.0 }) + r[2] * fwd[k]));
	(a, q_mul(q_y(yaw), q_x(r[3])))
}

/// A foot { a, q } raised as far as its toe tip or heel is under y.
fn above(f: (V3, Q), y: f64) -> (V3, Q) {
	let (a, q) = f;
	let low = min(a[1] + q_rotate(q, TOE)[1], a[1] + q_rotate(q, SOLE)[1]);
	let d = y - low;
	if d > 0.0 {
		([a[0], a[1] + d, a[2]], q)
	} else {
		(a, q)
	}
}

fn foot_of(out: &JsVal, k: usize, i: usize) -> JsVal {
	jv::at(jv::at(out, k).get("feet"), i)
}

/// `set(k, i, f)`: out[k] with foot i { ...ft, a, q, planted: false }.
fn set(out: &mut JsVal, k: usize, i: usize, f: (V3, Q)) {
	let b = jv::at(out, k);
	let feet: Vec<JsVal> = jv::list(b.get("feet")).iter().enumerate().map(|(n, ft)| if n == i { jv::with(ft, vec![("a", JsVal::from_v3(f.0)), ("q", JsVal::from_q4(f.1)), ("planted", jv::b(false))]) } else { ft.clone() }).collect();
	jv::put(out, k, jv::with(&b, vec![("feet", jv::arr(feet))]));
}

fn aq(f: &JsVal) -> (V3, Q) {
	(jv::v3(f.get("a")), jv::q4(f.get("q")))
}

/// part(own, f, w): share w of the way from the foot the frame has to f.
fn part(own: (V3, Q), f: (V3, Q), w: f64) -> (V3, Q) {
	if w < 1.0 {
		(mix_v(own.0, f.0, w), q_slerp(own.1, f.1, w))
	} else {
		f
	}
}

/// strideLegs' options: { a, b, push, fwd, lo, down, hi, s = 1 }.
#[derive(Clone, Copy, Debug)]
pub struct Stride {
	pub a: f64,
	pub b: f64,
	pub push: Option<usize>,
	pub fwd: V3,
	pub lo: f64,
	pub down: f64,
	pub hi: f64,
	pub s: f64,
}

/// `strideLegs(out, { a, b, push, fwd, lo, down, hi, s = 1 })`: out (an array of body frames) changed in place.
pub fn stride_legs_t(out: &mut JsVal, o: Stride) {
	let Some(push) = o.push else { return };
	let lead = 1 - push;
	let (a, b) = (o.a, o.b);
	let tt = b - a;
	let ff = jv::len(out) as f64;
	let size = sqrt(o.s);
	let few = clamp01(tt / (FLIGHT * size));
	let ankle = rig().ankle_height;
	let ground = |out: &JsVal, ks: [f64; 4]| {
		let mut ys = Vec::new();
		for k in ks {
			if k >= 0.0 && k < ff {
				for ft in jv::list(jv::at(out, k as usize).get("feet")) {
					ys.push(jv::f(ft.get("a"), 1));
				}
			}
		}
		min_of(&ys) - ankle
	};
	let ya = ground(out, [a - 6.0, a - 4.0, a - 2.0, a]);
	let yb = if b < ff { ground(out, [b, b + 2.0, b + 4.0, b + 6.0]) } else { ya };
	let mut l0 = a;
	while l0 > o.lo && !jv::truthy(foot_of(out, l0 as usize, lead).get("planted")) {
		l0 -= 1.0;
	}
	l0 = max(l0, a - MOST_BEFORE);
	let early = clamp01((a - l0) / (LEAD * size));
	let mut k = l0 + 1.0;
	while k <= a {
		let c = (k - l0) / (a - l0);
		let bk = jv::at(out, k as usize);
		let own = aq(&foot_of(out, k as usize, lead));
		let r = above(place(&bk, lead, at(&LEAD_BEFORE, c), o.fwd), ya);
		let w = smooth(c) * early * few;
		set(out, k as usize, lead, (mix_v(own.0, r.0, w), q_slerp(own.1, r.1, w)));
		k += 1.0;
	}
	let fa = jv::at(out, a as usize);
	let bf = jv::at(out, min(b, ff - 1.0) as usize);
	let land = aq(&jv::at(bf.get("feet"), lead));
	let bfp = jv::v3(bf.get("p"));
	let land_off = [0, 1, 2].map(|k| land.0[k] - bfp[k]);
	let ap = jv::v3(fa.get("p"));
	let pa = aq(&jv::at(fa.get("feet"), push));
	let mut k = a + 1.0;
	while k < b && k < ff {
		let u = (k - a) / tt;
		let y = if u < 0.5 { ya } else { yb };
		let bk = jv::at(out, k as usize);
		let bp = jv::v3(bk.get("p"));
		let own_push = aq(&jv::at(bk.get("feet"), push));
		let own_lead = aq(&jv::at(bk.get("feet"), lead));
		let p = place(&bk, push, at(&PUSH_AIR, u), o.fwd);
		let w0 = smooth((k - a) / min(3.0, tt));
		set(out, k as usize, push, above(part(own_push, (mix_v(add(bp, [0, 1, 2].map(|n| pa.0[n] - ap[n])), p.0, w0), q_slerp(pa.1, p.1, w0)), few), y));
		let l = place(&bk, lead, at(&LEAD_AIR, u), o.fwd);
		let w1 = smooth((u - 0.6) / 0.4);
		set(out, k as usize, lead, above(part(own_lead, (mix_v(l.0, add(bp, land_off), w1), q_slerp(l.1, land.1, w1)), few * mix(early, 1.0, smooth((k - a) / (LEAD * size)))), y));
		k += 1.0;
	}
	let reaches = |bb: &JsVal| {
		let p = jv::v3(bb.get("p"));
		let h = add(p, q_rotate(q_y(jv::num(bb.get("yaw"))), rig().offset[UPLEG[lead]]));
		let fa = jv::v3(jv::at(bb.get("feet"), lead).get("a"));
		hypot3(h[0] - fa[0], h[1] - fa[1], h[2] - fa[2]) <= 0.99 * LEG_LEN
	};
	let mut t = b;
	while t < min(o.hi, ff - 1.0) && !(jv::truthy(foot_of(out, t as usize, lead).get("planted")) && reaches(&jv::at(out, t as usize))) {
		t += 1.0;
	}
	let g = min_of(&[round(few * (t - b + max(1.0, round(o.down)))), o.hi - b, ff - 1.0 - b]);
	if !(g >= 1.0) {
		return;
	}
	let last = PUSH_AIR[PUSH_AIR.len() - 1];
	let d0 = [0, 1, 2, 3].map(|n| last[n] - SECOND_DOWN[0][n]);
	let bg = jv::at(out, (b + g) as usize);
	let stand = aq(&jv::at(bg.get("feet"), push));
	let e = place(&bg, push, SECOND_DOWN[SECOND_DOWN.len() - 1], o.fwd);
	let mut k = b;
	while k < b + g {
		let c = (k - b) / g;
		let r0 = at(&SECOND_DOWN, c);
		let r = [0, 1, 2, 3].map(|n| r0[n] + d0[n] * (1.0 - c));
		let bk = jv::at(out, k as usize);
		let p = place(&bk, push, r, o.fwd);
		let w = smooth(c);
		let own = aq(&jv::at(bk.get("feet"), push));
		set(out, k as usize, push, above(part(own, ([0, 1, 2].map(|n| p.0[n] + (stand.0[n] - e.0[n]) * w), q_slerp(p.1, stand.1, w * w)), few), yb));
		k += 1.0;
	}
}

/// `strideLegs(out, opts)` on JS values (out changed in place).
pub fn stride_legs(out: &mut JsVal, opts1: &JsVal) -> Res<()> {
	let push = opts1.get("push");
	let o = Stride {
		a: jv::num(opts1.get("a")),
		b: jv::num(opts1.get("b")),
		push: if push.is_nullish() { None } else { Some(jv::num(push) as usize) },
		fwd: jv::v3(opts1.get("fwd")),
		lo: jv::num(opts1.get("lo")),
		down: jv::num(opts1.get("down")),
		hi: jv::num(opts1.get("hi")),
		s: match opts1.get("s") {
			JsVal::Undef => 1.0,
			v => jv::num(v),
		},
	};
	stride_legs_t(out, o);
	Ok(())
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("pushFoot", |call: &mut Call| {
			let b: JsVal = call.arg(0);
			call.done(Ok(push_foot_js(&b).map(|x| x as f64)))
		}),
		("strideLegs", |call: &mut Call| {
			let mut out: JsVal = call.arg(0);
			let opts1: JsVal = call.arg(1);
			let r = stride_legs(&mut out, &opts1);
			if !call.args.is_empty() {
				call.args[0] = out;
			}
			call.done(r)
		}),
	]
}
