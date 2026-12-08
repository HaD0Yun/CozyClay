//! engine-simple/carry.js (96 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion carry` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `carriedBuild(written, def, build, ids)`. whole build: checked by the whole-engine oracle.
pub fn carried_build(written: &Spec, def: &Def, build: &JsVal, ids: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("carry.carriedBuild").unwrap_or_else(|| todo!("carry.carriedBuild"))
}

/// `carriedFrames(out, carrier)`. Traces: 16 calls reaching 2 of the 2 blocks the corpus reaches (2 in all).
pub fn carried_frames(out: &JsVal, carrier: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("carry.carriedFrames").unwrap_or_else(|| todo!("carry.carriedFrames"))
}

/// `carryState(st, carrier, from, to, f, rest)`. Traces: 16 calls reaching 8 of the 8 blocks the corpus reaches (8 in all).
pub fn carry_state(st: &Gait, carrier: &JsVal, from: &Option<String>, to: &Option<String>, f: f64, rest: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("carry.carryState").unwrap_or_else(|| todo!("carry.carryState"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("carriedFrames", |call: &mut Call| {
	let mut out: JsVal = call.arg(0);
	let mut carrier: JsVal = call.arg(1);
	let result_ = carried_frames(&out, &carrier);
	call.done(result_)
	}),
	("carryState", |call: &mut Call| {
	let mut st: Gait = call.arg(0);
	let mut carrier: JsVal = call.arg(1);
	let mut from: Option<String> = call.arg(2);
	let mut to: Option<String> = call.arg(3);
	let mut f: f64 = call.arg(4);
	let mut rest: JsVal = call.arg(5);
	let result_ = carry_state(&st, &carrier, &from, &to, f, &rest);
	call.done(result_)
	}),
	]
}
