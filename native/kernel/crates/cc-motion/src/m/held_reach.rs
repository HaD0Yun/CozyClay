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

/// `lifted(L, B, yawQ, U, back, drop, mid)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn lifted(l: &JsVal, b: &Body, yaw_q: &JsVal, u: &Upper, back: &JsVal, drop: &JsVal, mid: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("held-reach.lifted").unwrap_or_else(|| todo!("held-reach.lifted"))
}

/// `reached(ups, sh, R, fwd)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn reached(ups: &JsVal, sh: &JsVal, r: &JsVal, fwd: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("held-reach.reached").unwrap_or_else(|| todo!("held-reach.reached"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![

	]
}
