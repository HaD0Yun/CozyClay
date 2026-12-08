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

/// `hypot3(a, b, c)`. Traces: 16 calls reaching 4 of the 4 blocks the corpus reaches (7 in all).
pub fn hypot3(a: f64, b: f64, c: f64) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line-push.hypot3").unwrap_or_else(|| todo!("line-push.hypot3"))
}

/// `nearOf(l, solids, lim, out)`. Traces: 16 calls reaching 22 of the 22 blocks the corpus reaches (22 in all).
pub fn near_of(l: &Line, solids: &JsVal, lim: &Vec<f64>, out: &mut JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line-push.nearOf").unwrap_or_else(|| todo!("line-push.nearOf"))
}

/// `pushOut(l, i, solids, rr, cand, box)`. Traces: 16 calls reaching 16 of the 18 blocks the corpus reaches (18 in all).
pub fn push_out(l: &mut Line, i: f64, solids: &JsVal, rr: &JsVal, cand: &JsVal, box_: &Vec<f64>) -> Res<bool> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line-push.pushOut").unwrap_or_else(|| todo!("line-push.pushOut"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("hypot3", |call: &mut Call| {
	let mut a: f64 = call.arg(0);
	let mut b: f64 = call.arg(1);
	let mut c: f64 = call.arg(2);
	let result_ = hypot3(a, b, c);
	call.done(result_)
	}),
	("nearOf", |call: &mut Call| {
	let mut l: Line = call.arg(0);
	let mut solids: JsVal = call.arg(1);
	let mut lim: Vec<f64> = call.arg(2);
	let mut out: JsVal = call.arg(3);
	let result_ = near_of(&l, &solids, &lim, &mut out);
	call.put(3, &out);
	call.done(result_)
	}),
	("pushOut", |call: &mut Call| {
	let mut l: Line = call.arg(0);
	let mut i: f64 = call.arg(1);
	let mut solids: JsVal = call.arg(2);
	let mut rr: JsVal = call.arg(3);
	let mut cand: JsVal = call.arg(4);
	let mut box_: Vec<f64> = call.arg(5);
	let result_ = push_out(&mut l, i, &solids, &rr, &cand, &box_);
	call.put(0, &l);
	call.done(result_)
	}),
	]
}
