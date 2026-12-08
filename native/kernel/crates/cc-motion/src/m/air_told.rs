//! engine-simple/air-told.js (74 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion air_told` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
/// The JS value as JSON (an object or list of objects): parse it, or type it, in this module's port.
pub const AIR_JSON: &str = r#"{"off":0.03,"rise":0.1,"jolt":1,"most":1.2}"#;

/// `airLines(clip, aux)`. Traces: 16 calls reaching 11 of the 12 blocks the corpus reaches (14 in all).
pub fn air_lines(clip: &JsVal, aux: &Aux) -> Res<Vec<String>> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("air-told.airLines").unwrap_or_else(|| todo!("air-told.airLines"))
}

/// `airStretches(clip, aux)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn air_stretches(clip: &JsVal, aux: &Aux) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("air-told.airStretches").unwrap_or_else(|| todo!("air-told.airStretches"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("airLines", |call: &mut Call| {
	let mut clip: JsVal = call.arg(0);
	let mut aux: Aux = call.arg(1);
	let result_ = air_lines(&clip, &aux);
	call.done(result_)
	}),
	]
}
