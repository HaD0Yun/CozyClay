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

/// `hypot3(a, b, c)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn hypot3(a: &JsVal, b: &JsVal, c: &Char) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line-push.hypot3").unwrap_or_else(|| todo!("line-push.hypot3"))
}

/// `nearOf(l, solids, lim, out)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn near_of(l: &Line, solids: &JsVal, lim: &JsVal, out: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line-push.nearOf").unwrap_or_else(|| todo!("line-push.nearOf"))
}

/// `pushOut(l, i, solids, rr, cand, box)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn push_out(l: &Line, i: &JsVal, solids: &JsVal, rr: &JsVal, cand: &JsVal, box_: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line-push.pushOut").unwrap_or_else(|| todo!("line-push.pushOut"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![

	]
}
