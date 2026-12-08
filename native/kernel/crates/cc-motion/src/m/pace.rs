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

/// `endSplit(lands, gait, longest, G, u, H, hip, tol)`. Traces: 3 calls reaching 16 of the 16 blocks the corpus reaches (25 in all).
pub fn end_split(lands: &JsVal, gait: &String, longest: f64, g: &JsVal, u: &Vec<f64>, h: &JsVal, hip: &Vec<f64>, tol: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("pace.endSplit").unwrap_or_else(|| todo!("pace.endSplit"))
}

/// `fitCount(L, steps, { sf, stepFrames, room, G, gait, how, longest, end })`. Traces: 4 calls reaching 20 of the 20 blocks the corpus reaches (24 in all).
pub fn fit_count(a0: f64, a1: f64, a2: &JsVal, a3: &JsVal, a4: &JsVal, a5: &JsVal, a6: &JsVal, a7: &JsVal, a8: &JsVal, a9: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("pace.fitCount").unwrap_or_else(|| todo!("pace.fitCount"))
}

/// `pace(Tm, stepT, { ease, burst }, G)`. Traces: 16 calls reaching 7 of the 10 blocks the corpus reaches (10 in all).
pub fn pace(a0: f64, a1: f64, a2: &JsVal, a3: &JsVal, a4: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("pace.pace").unwrap_or_else(|| todo!("pace.pace"))
}

/// `warp(N, d, vin, vout, pulse)`. Traces: 16 calls reaching 11 of the 11 blocks the corpus reaches (13 in all).
pub fn warp(n: f64, d: f64, vin: f64, vout: f64, pulse: &mut Callback) -> Res<Vec<f64>> {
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
	let out = end_split(&lands, &gait, longest, &g, &u, &h, &hip, &tol);
	call.done(out)
	}),
	("fitCount", |call: &mut Call| {
	let mut a0: f64 = call.arg(0);
	let mut a1: f64 = call.arg(1);
	let mut a2: JsVal = call.arg(2);
	let mut a3: JsVal = call.arg(3);
	let mut a4: JsVal = call.arg(4);
	let mut a5: JsVal = call.arg(5);
	let mut a6: JsVal = call.arg(6);
	let mut a7: JsVal = call.arg(7);
	let mut a8: JsVal = call.arg(8);
	let mut a9: JsVal = call.arg(9);
	let out = fit_count(a0, a1, &a2, &a3, &a4, &a5, &a6, &a7, &a8, &a9);
	call.done(out)
	}),
	("pace", |call: &mut Call| {
	let mut a0: f64 = call.arg(0);
	let mut a1: f64 = call.arg(1);
	let mut a2: JsVal = call.arg(2);
	let mut a3: JsVal = call.arg(3);
	let mut a4: JsVal = call.arg(4);
	let out = pace(a0, a1, &a2, &a3, &a4);
	call.done(out)
	}),
	("warp", |call: &mut Call| {
	let mut n: f64 = call.arg(0);
	let mut d: f64 = call.arg(1);
	let mut vin: f64 = call.arg(2);
	let mut vout: f64 = call.arg(3);
	let mut pulse = call.callback(4);
	let out = warp(n, d, vin, vout, &mut pulse);
	call.done(out)
	}),
	]
}
