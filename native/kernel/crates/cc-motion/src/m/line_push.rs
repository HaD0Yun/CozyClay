//! engine-simple/line-push.js (87 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion line_push` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
pub const RUN: f64 = 4.0;

const SLACK: f64 = 0.05;
const RUN_N: usize = 4;

/// A solid a line meets (line.js solidsAt): centre, turn, inverse turn, half sizes, radius.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Solid {
	pub c: V3,
	pub q: Q,
	pub iq: Q,
	pub h: V3,
	pub r: f64,
}
impl Solid {
	pub fn from_js(v: &JsVal) -> Solid {
		use super::prop_frame::{js_n, js_q, js_v3};
		Solid { c: js_v3(v.get("c")), q: js_q(v.get("q")), iq: js_q(v.get("iq")), h: js_v3(v.get("h")), r: js_n(v.get("r")) }
	}
	pub fn to_js(&self) -> JsVal {
		JsVal::object(vec![("c".into(), JsVal::from_v3(self.c)), ("q".into(), JsVal::from_q4(self.q)), ("iq".into(), JsVal::from_q4(self.iq)), ("h".into(), JsVal::from_v3(self.h)), ("r".into(), JsVal::Num(self.r))])
	}
}
/// What nearOf keeps between the passes of a step: per run of RUN points the solids it may meet and the box that list
/// was made for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Near {
	pub lists: Vec<Vec<usize>>,
	pub boxes: Vec<[f64; 6]>,
}
impl Near {
	pub fn from_js(v: &JsVal) -> Near {
		use super::prop_frame::js_n;
		let lists = v.get("lists").arr().map(|a| a.iter().map(|l| l.arr().unwrap_or(&[]).iter().map(|x| js_n(x) as usize).collect()).collect()).unwrap_or_default();
		let boxes = v.get("box").arr().map(|a| a.iter().map(|b| { let mut o = [0.0; 6]; for k in 0..6 { o[k] = super::prop_frame::js_at(b, k); } o }).collect()).unwrap_or_default();
		Near { lists, boxes }
	}
	pub fn to_js(&self) -> JsVal {
		JsVal::object(vec![
			("lists".into(), JsVal::array(self.lists.iter().map(|l| JsVal::array(l.iter().map(|x| JsVal::Num(*x as f64)).collect())).collect())),
			("box".into(), JsVal::array(self.boxes.iter().map(|b| JsVal::array(b.iter().map(|x| JsVal::Num(*x)).collect())).collect())),
		])
	}
}

/// `hypot3(a, b, c)`: Math.hypot of three as the JS engine computes it.
pub fn hypot3(a: f64, b: f64, c: f64) -> Res<f64> {
	Ok(hyp3(a, b, c))
}
#[inline]
pub fn hyp3(a: f64, b: f64, c: f64) -> f64 {
	let (a, b, c) = (a.abs(), b.abs(), c.abs());
	let mut m = 0.0;
	if a > m {
		m = a;
	}
	if b > m {
		m = b;
	}
	if c > m {
		m = c;
	}
	if m == f64::INFINITY {
		return f64::INFINITY;
	}
	if a.is_nan() || b.is_nan() || c.is_nan() {
		return f64::NAN;
	}
	if m == 0.0 {
		return 0.0;
	}
	let (mut sum, mut comp) = (0.0f64, 0.0f64);
	let n = a / m;
	let t = n * n - comp;
	let p = sum + t;
	comp = (p - sum) - t;
	sum = p;
	let n = b / m;
	let t = n * n - comp;
	let p = sum + t;
	comp = (p - sum) - t;
	sum = p;
	let n = c / m;
	let t = n * n - comp;
	let p = sum + t;
	sum = p;
	sqrt(sum) * m
}

/// `nearOf(l, solids, lim, out)` on a line's points x (radius r, n + 1 points).
pub fn near_into(x: &[f64], r: f64, n: usize, solids: &[Solid], lim: &[f64], out: &mut Near) {
	let mut a = 0usize;
	let mut k = 0usize;
	while a <= n {
		let (mut x0, mut y0, mut z0, mut x1, mut y1, mut z1) = (f64::INFINITY, f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
		let e = n.min(a + RUN_N - 1);
		for i in a..=e {
			let o = i * 3;
			let y = if x[o + 1] < r { r } else { x[o + 1] };
			if x[o] < x0 {
				x0 = x[o];
			}
			if x[o] > x1 {
				x1 = x[o];
			}
			if y < y0 {
				y0 = y;
			}
			if y > y1 {
				y1 = y;
			}
			if x[o + 2] < z0 {
				z0 = x[o + 2];
			}
			if x[o + 2] > z1 {
				z1 = x[o + 2];
			}
		}
		let keep = out.boxes.get(k).is_some_and(|b| x0 >= b[0] && y0 >= b[1] && z0 >= b[2] && x1 <= b[3] && y1 <= b[4] && z1 <= b[5]);
		if !keep {
			let g = [x0 - SLACK, y0 - SLACK, z0 - SLACK, x1 + SLACK, y1 + SLACK, z1 + SLACK];
			if out.boxes.len() <= k {
				out.boxes.resize(k + 1, [0.0; 6]);
			}
			out.boxes[k] = g;
			if out.lists.len() <= k {
				out.lists.resize(k + 1, Vec::new());
			}
			let list = &mut out.lists[k];
			list.clear();
			for (j, s) in solids.iter().enumerate() {
				let c = s.c;
				let ex = max(max(g[0] - c[0], 0.0), c[0] - g[3]);
				let ey = max(max(g[1] - c[1], 0.0), c[1] - g[4]);
				let ez = max(max(g[2] - c[2], 0.0), c[2] - g[5]);
				if ex * ex + ey * ey + ez * ez <= lim[j] {
					list.push(j);
				}
			}
		}
		a += RUN_N;
		k += 1;
	}
}

/// `nearOf(l, solids, lim, out)`.
pub fn near_of(l: &Line, solids: &JsVal, lim: &Vec<f64>, out: &mut JsVal) -> Res<JsVal> {
	let solids: Vec<Solid> = solids.arr().unwrap_or(&[]).iter().map(Solid::from_js).collect();
	let mut near = Near::from_js(out);
	let n = l.n.unwrap_or(0.0) as usize;
	near_into(super::line_point::xs(l), l.r.unwrap_or(f64::NAN), n, &solids, lim, &mut near);
	*out = near.to_js();
	Ok(out.clone())
}

/// `pushOut` on a line's points x (radius r): pushes point i out of the floor and the solids; true when it rests on a top.
pub fn push_into(x: &mut [f64], r: f64, i: usize, solids: &[Solid], rr: &[f64], cand: &[usize], bx: Option<&[f64; 6]>) -> bool {
	let o = i * 3;
	let mut top = false;
	if x[o + 1] < r {
		x[o + 1] = r;
		top = true;
	}
	for &j in cand {
		let hit = push_from(x, o, r, &solids[j], rr[j]);
		if hit == 0 {
			continue;
		}
		if hit == 2 {
			top = true;
		}
		if let Some(b) = bx {
			if x[o] >= b[0] && x[o + 1] >= b[1] && x[o + 2] >= b[2] && x[o] <= b[3] && x[o + 1] <= b[4] && x[o + 2] <= b[5] {
				continue;
			}
		}
		for m in j + 1..solids.len() {
			if push_from(x, o, r, &solids[m], rr[m]) == 2 {
				top = true;
			}
		}
		break;
	}
	if x[o + 1] < r {
		x[o + 1] = r;
		top = true;
	}
	top
}
#[inline]
fn push_from(x: &mut [f64], o: usize, r: f64, s: &Solid, rr: f64) -> u8 {
	let (dx, dy, dz) = (x[o] - s.c[0], x[o + 1] - s.c[1], x[o + 2] - s.c[2]);
	if dx * dx + dy * dy + dz * dz > rr {
		return 0;
	}
	let mut lo = rot(s.iq, dx, dy, dz);
	let h = s.h;
	let (p0, p1, p2) = (h[0] + r - lo[0].abs(), h[1] + r - lo[1].abs(), h[2] + r - lo[2].abs());
	if p0 <= 0.0 || p1 <= 0.0 || p2 <= 0.0 {
		return 0;
	}
	let k = if p0 < p1 { if p0 < p2 { 0 } else { 2 } } else if p1 < p2 { 1 } else { 2 };
	lo[k] = (if lo[k] < 0.0 { -1.0 } else { 1.0 }) * (h[k] + r);
	let w = rot(s.q, lo[0], lo[1], lo[2]);
	let (w0, w1, w2) = (s.c[0] + w[0], s.c[1] + w[1], s.c[2] + w[2]);
	let up = w1 > x[o + 1] + 1e-9 && k == 1;
	x[o] = w0;
	x[o + 1] = w1;
	x[o + 2] = w2;
	if up { 2 } else { 1 }
}
#[inline]
fn rot(q: Q, v0: f64, v1: f64, v2: f64) -> V3 {
	let (a0, a1, a2, a3) = (q[0], q[1], q[2], q[3]);
	let t0 = a3 * v0 + a0 * 0.0 + a1 * v2 - a2 * v1;
	let t1 = a3 * v1 - a0 * v2 + a1 * 0.0 + a2 * v0;
	let t2 = a3 * v2 + a0 * v1 - a1 * v0 + a2 * 0.0;
	let t3 = a3 * 0.0 - a0 * v0 - a1 * v1 - a2 * v2;
	let (c0, c1, c2, c3) = (-a0, -a1, -a2, a3);
	[t3 * c0 + t0 * c3 + t1 * c2 - t2 * c1, t3 * c1 - t0 * c2 + t1 * c3 + t2 * c0, t3 * c2 + t0 * c1 - t1 * c0 + t2 * c3]
}

/// `pushOut(l, i, solids, rr, cand, box)`.
pub fn push_out(l: &mut Line, i: f64, solids: &JsVal, rr: &JsVal, cand: &JsVal, box_: &JsVal) -> Res<bool> {
	use super::prop_frame::js_n;
	let solids: Vec<Solid> = solids.arr().unwrap_or(&[]).iter().map(Solid::from_js).collect();
	let rr: Vec<f64> = rr.arr().unwrap_or(&[]).iter().map(js_n).collect();
	let cand: Vec<usize> = cand.arr().unwrap_or(&[]).iter().map(|x| js_n(x) as usize).collect();
	let bx = box_.arr().map(|b| { let mut o = [f64::NAN; 6]; for k in 0..6 { o[k] = b.get(k).map(js_n).unwrap_or(f64::NAN); } o });
	let r = l.r.unwrap_or(f64::NAN);
	Ok(push_into(super::line_point::xs_mut(l), r, i as usize, &solids, &rr, &cand, bx.as_ref()))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("hypot3", |call: &mut Call| {
	let a: f64 = call.arg(0);
	let b: f64 = call.arg(1);
	let c: f64 = call.arg(2);
	call.done(hypot3(a, b, c))
	}),
	("nearOf", |call: &mut Call| {
	let l: Line = call.arg(0);
	let solids: JsVal = call.arg(1);
	let lim: Vec<f64> = call.arg(2);
	let mut out: JsVal = call.arg(3);
	let result_ = near_of(&l, &solids, &lim, &mut out);
	call.args[3] = out;
	call.done(result_)
	}),
	("pushOut", |call: &mut Call| {
	let mut l: Line = call.arg(0);
	let i: f64 = call.arg(1);
	let solids: JsVal = call.arg(2);
	let rr: JsVal = call.arg(3);
	let cand: JsVal = call.arg(4);
	let box_: JsVal = call.arg(5);
	let result_ = push_out(&mut l, i, &solids, &rr, &cand, &box_);
	call.put(0, &l);
	call.done(result_)
	}),
	]
}
