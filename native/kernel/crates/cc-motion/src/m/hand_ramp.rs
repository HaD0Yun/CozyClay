//! engine-simple/hand-ramp.js (47 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion hand_ramp` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `rampPlan(out, palmed, s)`. Traces: 16 calls reaching 32 of the 32 blocks the corpus reaches (32 in all).
pub fn ramp_plan(out: &JsVal, palmed: &JsVal, s: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-ramp.rampPlan").unwrap_or_else(|| todo!("hand-ramp.rampPlan"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("rampPlan", |call: &mut Call| {
	let mut out: JsVal = call.arg(0);
	let mut palmed: JsVal = call.arg(1);
	let mut s: f64 = call.arg(2);
	let result_ = ramp_plan(&out, &palmed, s);
	call.done(result_)
	}),
	]
}
