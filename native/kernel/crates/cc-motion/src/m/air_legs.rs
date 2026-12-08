//! engine-simple/air-legs.js (78 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion air_legs` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `pushFoot(B)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn push_foot(b: &Body) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("air-legs.pushFoot").unwrap_or_else(|| todo!("air-legs.pushFoot"))
}

/// `strideLegs(out, { a, b, push, fwd, lo, down, hi, s)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn stride_legs(a0: &JsVal, a1: &JsVal, a2: &JsVal, a3: &JsVal, a4: &JsVal, a5: &JsVal, a6: &JsVal, a7: &JsVal, a8: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("air-legs.strideLegs").unwrap_or_else(|| todo!("air-legs.strideLegs"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![

	]
}
