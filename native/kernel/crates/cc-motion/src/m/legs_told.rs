//! engine-simple/legs-told.js (33 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion legs_told` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `legLines(clip, aux)`. Traces: 16 calls reaching 34 of the 37 blocks the corpus reaches (38 in all).
pub fn leg_lines(clip: &JsVal, aux: &Aux) -> Res<Vec<String>> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("legs-told.legLines").unwrap_or_else(|| todo!("legs-told.legLines"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("legLines", |call: &mut Call| {
	let mut clip: JsVal = call.arg(0);
	let mut aux: Aux = call.arg(1);
	let result_ = leg_lines(&clip, &aux);
	call.done(result_)
	}),
	]
}
