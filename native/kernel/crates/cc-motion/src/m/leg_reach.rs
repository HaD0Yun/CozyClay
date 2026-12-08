//! engine-simple/leg-reach.js (48 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion leg_reach` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `reachAround({ set, t }, overOf, plain, highOf)`. Traces: 16 calls reaching 10 of the 10 blocks the corpus reaches (10 in all).
pub fn reach_around(a0: &mut JsVal, a1: &mut Callback, a2: bool, a3: &mut Callback, a4: &JsVal) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("leg-reach.reachAround").unwrap_or_else(|| todo!("leg-reach.reachAround"))
}

/// `reachMarked(frames)`. Traces: 16 calls reaching 2 of the 2 blocks the corpus reaches (2 in all).
pub fn reach_marked(frames: &mut JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("leg-reach.reachMarked").unwrap_or_else(|| todo!("leg-reach.reachMarked"))
}

/// `reachTogether(frames)`. Traces: 16 calls reaching 5 of the 5 blocks the corpus reaches (6 in all).
pub fn reach_together(frames: &mut JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("leg-reach.reachTogether").unwrap_or_else(|| todo!("leg-reach.reachTogether"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("reachAround", |call: &mut Call| {
	let mut a0: JsVal = call.arg(0);
	let mut a1 = call.callback(1);
	let mut a2: bool = call.arg(2);
	let mut a3 = call.callback(3);
	let mut a4: JsVal = call.arg(4);
	let out = reach_around(&mut a0, &mut a1, a2, &mut a3, &a4);
	call.put(0, &a0);
	call.done(out)
	}),
	("reachMarked", |call: &mut Call| {
	let mut frames: JsVal = call.arg(0);
	let out = reach_marked(&mut frames);
	call.put(0, &frames);
	call.done(out)
	}),
	("reachTogether", |call: &mut Call| {
	let mut frames: JsVal = call.arg(0);
	let out = reach_together(&mut frames);
	call.put(0, &frames);
	call.done(out)
	}),
	]
}
