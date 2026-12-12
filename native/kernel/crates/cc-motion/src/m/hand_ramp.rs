//! engine-simple/hand-ramp.js (47 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion hand_ramp` against the module's traces.
//!
//! A holding hand's turn comes and goes with the reach: rampPlan reads a clip built without the ramps and gives each
//! frame its share (the JS header has the rule).
#![allow(clippy::all)]
use crate::js::JsVal;
use crate::m::solve::jx;
use crate::math::*;
use crate::rig::j;
use crate::trace::{Adapter, Call};
use crate::types::*;

const SIDES: [[usize; 3]; 2] = [[j::LEFT_ARM, j::LEFT_FORE_ARM, j::LEFT_HAND], [j::RIGHT_ARM, j::RIGHT_FORE_ARM, j::RIGHT_HAND]];
const RATE: f64 = 10.0;
const REACH: i64 = 36;
const MOVING: f64 = 0.0015;
fn angle(a: Q, b: Q) -> f64 {
	2.0 * acos(min(1.0, (a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]).abs())) * 180.0 / PI
}
fn values(v: &JsVal) -> Vec<f64> {
	match v {
		JsVal::Typed(_, a) => a.clone(),
		_ => jx::items(v).iter().map(jx::num).collect(),
	}
}

struct Run {
	t: i64,
	e: i64,
	inn: f64,
	out: f64,
}

/// The ramps of clip character `out` (pos, quat: built without them) next to each hold of a hand. palmed[f]: [L, R].
/// -> [L, R], each a Map frame -> { D, w }.
pub fn ramp_plan(out: &JsVal, palmed: &JsVal, s: f64) -> Res<JsVal> {
	let pal = jx::items(palmed);
	let f_n = pal.len() as i64;
	let pos = values(out.get("pos"));
	let quat = values(out.get("quat"));
	let n = pos.len() as f64 / f_n as f64 / 3.0;
	let p = |f: i64, jn: usize| -> V3 {
		let at = ((f as f64 * n + jn as f64) * 3.0) as i64;
		[0, 1, 2].map(|k| if at >= 0 { pos.get(at as usize + k).copied().unwrap_or(f64::NAN) } else { f64::NAN })
	};
	let q = |f: i64, jn: usize| -> Q {
		let at = ((f as f64 * n + jn as f64) * 4.0) as i64;
		[0, 1, 2, 3].map(|k| if at >= 0 { quat.get(at as usize + k).copied().unwrap_or(f64::NAN) } else { f64::NAN })
	};
	let mut sides = Vec::new();
	for (i, [ja, jf, jh]) in SIDES.iter().copied().enumerate() {
		let mut ramp: Vec<(f64, JsVal)> = Vec::new();
		let mut runs: Vec<Run> = Vec::new();
		for f in 0..f_n {
			if jx::truthy(jx::at(&pal[f as usize], i)) {
				match runs.last_mut() {
					Some(r) if r.e == f - 1 => r.e = f,
					_ => runs.push(Run { t: f, e: f, inn: 0.0, out: 0.0 }),
				}
			}
		}
		let d = |f: i64| q_mul(q_conj(q(f, jf)), q(f, jh));
		let moving = |f: i64| len(sub(sub(p(f, jh), p(f, ja)), sub(p(f - 1, jh), p(f - 1, ja)))) > MOVING * s;
		let need = |a: Q, b: Q| ceil(1.5 * angle(a, b) / RATE);
		for r in runs.iter_mut() {
			r.inn = if r.t > 0 { need(d(r.t - 1), d(r.t)) } else { 0.0 };
			if jx::tn(r.inn) {
				let mut k = 0i64;
				while k < REACH && r.t - 1 - k > 0 && moving(r.t - 1 - k) {
					k += 1;
				}
				r.inn = max(r.inn, k as f64);
			}
			r.out = if r.e < f_n - 1 { need(d(r.e), d(r.e + 1)) } else { 0.0 };
		}
		let count = runs.len();
		for k in 0..count {
			let from = if k > 0 { runs[k - 1].e + 1 } else { 0 };
			let gap = (runs[k].t - from) as f64;
			let before = if k > 0 { runs[k - 1].out } else { 0.0 };
			if runs[k].inn + before > gap {
				let a = round(gap * runs[k].inn / (runs[k].inn + before));
				runs[k].inn = a;
				if k > 0 {
					runs[k - 1].out = gap - a;
				}
			}
			if k == count - 1 {
				runs[k].out = min(runs[k].out, (f_n - 1 - runs[k].e) as f64);
			}
		}
		let mut set = |key: f64, v: JsVal| match ramp.iter_mut().find(|(x, _)| *x == key) {
			Some(slot) => slot.1 = v,
			None => ramp.push((key, v)),
		};
		for r in &runs {
			let mut nn = 1.0;
			while nn <= r.inn {
				set((r.t as f64) - nn, jx::obj(vec![("D", jx::pq(d(r.t))), ("w", jx::n(smooth(1.0 - nn / (r.inn + 1.0))))]));
				nn += 1.0;
			}
			let mut nn = 1.0;
			while nn <= r.out {
				set((r.e as f64) + nn, jx::obj(vec![("D", jx::pq(d(r.e))), ("w", jx::n(smooth(1.0 - nn / (r.out + 1.0))))]));
				nn += 1.0;
			}
		}
		sides.push(JsVal::map(ramp.into_iter().map(|(k, v)| (jx::n(k), v)).collect()));
	}
	Ok(jx::arr(sides))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("rampPlan", |call: &mut Call| {
		let out: JsVal = call.arg(0);
		let palmed: JsVal = call.arg(1);
		let s: f64 = call.arg(2);
		call.done(ramp_plan(&out, &palmed, s))
	})]
}
