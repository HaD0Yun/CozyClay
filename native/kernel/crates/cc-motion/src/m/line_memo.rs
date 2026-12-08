//! engine-simple/line-memo.js (34 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion line_memo` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `keepSteps(build)`. whole build: checked by the whole-engine oracle.
pub fn keep_steps(build: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line-memo.keepSteps").unwrap_or_else(|| todo!("line-memo.keepSteps"))
}

/// `keptStep(step, key, l, pins, solids, damp, len)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn kept_step(step: &JsVal, key: &JsVal, l: &Line, pins: &JsVal, solids: &JsVal, damp: &JsVal, len: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line-memo.keptStep").unwrap_or_else(|| todo!("line-memo.keptStep"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![

	]
}
