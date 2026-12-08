//! engine-simple/held-reach.js (53 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion held_reach` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
pub const EASE: f64 = 6.0;

/// `lifted(L, B, yawQ, U, back, drop, mid)`. Traces: 16 calls reaching 4 of the 4 blocks the corpus reaches (10 in all).
pub fn lifted(l: &JsVal, b: &Body, yaw_q: Q, u: &Upper, back: f64, drop: f64, mid: V3) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("held-reach.lifted").unwrap_or_else(|| todo!("held-reach.lifted"))
}

/// `reached(ups, sh, R, fwd)`. Traces: 16 calls reaching 28 of the 28 blocks the corpus reaches (28 in all).
pub fn reached(ups: &JsVal, sh: &JsVal, r: f64, fwd: V3) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("held-reach.reached").unwrap_or_else(|| todo!("held-reach.reached"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("lifted", |call: &mut Call| {
	let mut l: JsVal = call.arg(0);
	let mut b: Body = call.arg(1);
	let mut yaw_q: Q = call.arg(2);
	let mut u: Upper = call.arg(3);
	let mut back: f64 = call.arg(4);
	let mut drop: f64 = call.arg(5);
	let mut mid: V3 = call.arg(6);
	let result_ = lifted(&l, &b, yaw_q, &u, back, drop, mid);
	call.done(result_)
	}),
	("reached", |call: &mut Call| {
	let mut ups: JsVal = call.arg(0);
	let mut sh: JsVal = call.arg(1);
	let mut r: f64 = call.arg(2);
	let mut fwd: V3 = call.arg(3);
	let result_ = reached(&ups, &sh, r, fwd);
	call.done(result_)
	}),
	]
}
