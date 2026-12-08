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

/// `keptStep(step, key, l, pins, solids, damp, len)`. Traces: 16 calls reaching 6 of the 6 blocks the corpus reaches (7 in all).
pub fn kept_step(step: &mut Callback, key: &String, l: &mut Line, pins: &JsVal, solids: &JsVal, damp: f64, len: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line-memo.keptStep").unwrap_or_else(|| todo!("line-memo.keptStep"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("keptStep", |call: &mut Call| {
	let mut step = call.callback(0);
	let mut key: String = call.arg(1);
	let mut l: Line = call.arg(2);
	let mut pins: JsVal = call.arg(3);
	let mut solids: JsVal = call.arg(4);
	let mut damp: f64 = call.arg(5);
	let mut len: JsVal = call.arg(6);
	let result_ = kept_step(&mut step, &key, &mut l, &pins, &solids, damp, &len);
	call.put(2, &l);
	call.done(result_)
	}),
	]
}
