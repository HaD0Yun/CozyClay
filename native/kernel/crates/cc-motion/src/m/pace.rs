//! engine-simple/pace.js (83 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion pace` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `endSplit(lands, gait, longest, G, u, H, hip, tol)`. Traces: 16 calls reaching 33 of the 33 blocks the corpus reaches (36 in all).
pub fn end_split(lands: &JsVal, gait: &String, longest: f64, g: &JsVal, u: &Vec<f64>, h: &JsVal, hip: &Vec<f64>, tol: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("pace.endSplit").unwrap_or_else(|| todo!("pace.endSplit"))
}

/// `fitCount(L, steps, { sf, stepFrames, room, G, gait, how = {}, longest, end })`. Traces: 16 calls reaching 28 of the 28 blocks the corpus reaches (28 in all).
pub fn fit_count(l: f64, steps: f64, opts2: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("pace.fitCount").unwrap_or_else(|| todo!("pace.fitCount"))
}

/// `pace(Tm, stepT, { ease, burst }, G)`. Traces: 16 calls reaching 7 of the 11 blocks the corpus reaches (11 in all).
pub fn pace(tm: f64, step_t: f64, opts2: &JsVal, g: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("pace.pace").unwrap_or_else(|| todo!("pace.pace"))
}

/// `warp(N, d, vin, vout, pulse, ta)`. Traces: 16 calls reaching 13 of the 13 blocks the corpus reaches (14 in all).
pub fn warp(n: f64, d: f64, vin: f64, vout: Option<f64>, pulse: &mut Callback, ta: &JsVal) -> Res<Vec<f64>> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("pace.warp").unwrap_or_else(|| todo!("pace.warp"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("endSplit", |call: &mut Call| {
	let mut lands: JsVal = call.arg(0);
	let mut gait: String = call.arg(1);
	let mut longest: f64 = call.arg(2);
	let mut g: JsVal = call.arg(3);
	let mut u: Vec<f64> = call.arg(4);
	let mut h: JsVal = call.arg(5);
	let mut hip: Vec<f64> = call.arg(6);
	let mut tol: JsVal = call.arg(7);
	let result_ = end_split(&lands, &gait, longest, &g, &u, &h, &hip, &tol);
	call.done(result_)
	}),
	("fitCount", |call: &mut Call| {
	let mut l: f64 = call.arg(0);
	let mut steps: f64 = call.arg(1);
	let mut opts2: JsVal = call.arg(2);
	let result_ = fit_count(l, steps, &opts2);
	call.done(result_)
	}),
	("pace", |call: &mut Call| {
	let mut tm: f64 = call.arg(0);
	let mut step_t: f64 = call.arg(1);
	let mut opts2: JsVal = call.arg(2);
	let mut g: JsVal = call.arg(3);
	let result_ = pace(tm, step_t, &opts2, &g);
	call.done(result_)
	}),
	("warp", |call: &mut Call| {
	let mut n: f64 = call.arg(0);
	let mut d: f64 = call.arg(1);
	let mut vin: f64 = call.arg(2);
	let mut vout: Option<f64> = call.arg(3);
	let mut pulse = call.callback(4);
	let mut ta: JsVal = call.arg(5);
	let result_ = warp(n, d, vin, vout, &mut pulse, &ta);
	call.done(result_)
	}),
	]
}
