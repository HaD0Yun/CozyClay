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

/// `lowBalance(B, U, solveAt)`. Traces: 1 calls reaching 41 of the 58 blocks the corpus reaches (63 in all).
pub fn low_balance(b: &Body, u: &Upper, solve_at: &mut Callback) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("low-reach.lowBalance").unwrap_or_else(|| todo!("low-reach.lowBalance"))
}

/// `lowered(s)`. Traces: 16 calls reaching 29 of the 33 blocks the corpus reaches (34 in all).
pub fn lowered(s: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("low-reach.lowered").unwrap_or_else(|| todo!("low-reach.lowered"))
}

/// `pastStanding(B, t, i)`. Traces: 16 calls reaching 3 of the 3 blocks the corpus reaches (4 in all).
pub fn past_standing(b: &Body, t: V3, i: f64) -> Res<f64> {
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
	let out = low_balance(&b, &u, &mut solve_at);
	call.done(out)
	}),
	("lowered", |call: &mut Call| {
	let mut s: JsVal = call.arg(0);
	let out = lowered(&s);
	call.done(out)
	}),
	("pastStanding", |call: &mut Call| {
	let mut b: Body = call.arg(0);
	let mut t: V3 = call.arg(1);
	let mut i: f64 = call.arg(2);
	let out = past_standing(&b, t, i);
	call.done(out)
	}),
	]
}
