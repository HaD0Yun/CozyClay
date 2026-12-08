//! engine-simple/walk-top.js (19 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion walk_top` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
pub const WALK_STRIDE: f64 = 0.75;
pub const WALK_TOP: f64 = 1.625;

/// `turnOnSpot(s, L, Nt)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (1 in all).
pub fn turn_on_spot(s: &JsVal, l: f64, nt: f64) -> Res<bool> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("walk-top.turnOnSpot").unwrap_or_else(|| todo!("walk-top.turnOnSpot"))
}

/// `walkFrames(L)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn walk_frames(l: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("walk-top.walkFrames").unwrap_or_else(|| todo!("walk-top.walkFrames"))
}

/// `walkStep(v, max)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (1 in all).
pub fn walk_step(v: f64, max: f64) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("walk-top.walkStep").unwrap_or_else(|| todo!("walk-top.walkStep"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("turnOnSpot", |call: &mut Call| {
	let mut s: JsVal = call.arg(0);
	let mut l: f64 = call.arg(1);
	let mut nt: f64 = call.arg(2);
	let result_ = turn_on_spot(&s, l, nt);
	call.done(result_)
	}),
	("walkStep", |call: &mut Call| {
	let mut v: f64 = call.arg(0);
	let mut max: f64 = call.arg(1);
	let result_ = walk_step(v, max);
	call.done(result_)
	}),
	]
}
