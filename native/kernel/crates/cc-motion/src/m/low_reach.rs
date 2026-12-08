//! engine-simple/low-reach.js (252 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion low_reach` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `lowBalance(B, U, solveAt)`. Traces: 16 calls reaching 70 of the 76 blocks the corpus reaches (76 in all).
pub fn low_balance(b: &Body, u: &Upper, solve_at: &mut Callback) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("low-reach.lowBalance").unwrap_or_else(|| todo!("low-reach.lowBalance"))
}

/// `lowered(s)`. Traces: 16 calls reaching 34 of the 34 blocks the corpus reaches (34 in all).
pub fn lowered(s: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("low-reach.lowered").unwrap_or_else(|| todo!("low-reach.lowered"))
}

/// `pastStanding(B, t, i)`. Traces: 16 calls reaching 5 of the 5 blocks the corpus reaches (5 in all).
pub fn past_standing(b: &Body, t: &JsVal, i: f64) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("low-reach.pastStanding").unwrap_or_else(|| todo!("low-reach.pastStanding"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("lowBalance", |call: &mut Call| {
	let mut b: Body = call.arg(0);
	let mut u: Upper = call.arg(1);
	let mut solve_at = call.callback(2);
	let result_ = low_balance(&b, &u, &mut solve_at);
	call.done(result_)
	}),
	("lowered", |call: &mut Call| {
	let mut s: JsVal = call.arg(0);
	let result_ = lowered(&s);
	call.done(result_)
	}),
	("pastStanding", |call: &mut Call| {
	let mut b: Body = call.arg(0);
	let mut t: JsVal = call.arg(1);
	let mut i: f64 = call.arg(2);
	let result_ = past_standing(&b, &t, i);
	call.done(result_)
	}),
	]
}
