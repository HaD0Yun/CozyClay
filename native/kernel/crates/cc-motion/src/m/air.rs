//! engine-simple/air.js (224 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion air` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
pub const PUSH: f64 = 9.3;

/// `fly(out, flights, s, lower)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn fly(out: &JsVal, flights: &JsVal, s: &JsVal, lower: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("air.fly").unwrap_or_else(|| todo!("air.fly"))
}

/// `launch(st, n, o, { out, before, s, f0, lo, was, up = 0, wait = 0, lift, lower })`. Traces: 16 calls reaching 37 of the 37 blocks the corpus reaches (43 in all).
pub fn launch(st: &Gait, n: f64, o: &JsVal, opts3: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("air.launch").unwrap_or_else(|| todo!("air.launch"))
}

/// `lowerOf(keys)`. Traces: 16 calls reaching 2 of the 3 blocks the corpus reaches (4 in all).
pub fn lower_of(keys: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("air.lowerOf").unwrap_or_else(|| todo!("air.lowerOf"))
}

/// `raised(B, d, sign)`. Traces: 16 calls reaching 5 of the 5 blocks the corpus reaches (5 in all).
pub fn raised(b: &Body, d: V3, sign: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("air.raised").unwrap_or_else(|| todo!("air.raised"))
}

/// `shiftOf(keys)`. Traces: 16 calls reaching 2 of the 3 blocks the corpus reaches (3 in all).
pub fn shift_of(keys: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("air.shiftOf").unwrap_or_else(|| todo!("air.shiftOf"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("launch", |call: &mut Call| {
	let mut st: Gait = call.arg(0);
	let mut n: f64 = call.arg(1);
	let mut o: JsVal = call.arg(2);
	let mut opts3: JsVal = call.arg(3);
	let result_ = launch(&st, n, &o, &opts3);
	call.done(result_)
	}),
	("lowerOf", |call: &mut Call| {
	let mut keys: JsVal = call.arg(0);
	let result_ = lower_of(&keys);
	call.done(result_)
	}),
	("raised", |call: &mut Call| {
	let mut b: Body = call.arg(0);
	let mut d: V3 = call.arg(1);
	let mut sign: f64 = call.arg(2);
	let result_ = raised(&b, d, sign);
	call.done(result_)
	}),
	("shiftOf", |call: &mut Call| {
	let mut keys: JsVal = call.arg(0);
	let result_ = shift_of(&keys);
	call.done(result_)
	}),
	]
}
