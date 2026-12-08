//! engine-simple/hand-turn.js (52 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion hand_turn` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `handTurn(S, A, h, ramp)`. Traces: 16 calls reaching 20 of the 24 blocks the corpus reaches (24 in all).
pub fn hand_turn(s: &JsVal, a: &JsVal, h: &HandU, ramp: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-turn.handTurn").unwrap_or_else(|| todo!("hand-turn.handTurn"))
}

/// `nextWrist(st, nw, wrist, q)`. Traces: 16 calls reaching 11 of the 16 blocks the corpus reaches (16 in all).
pub fn next_wrist(st: &mut Wrist, nw: V3, wrist: V3, q: Q) -> Res<Option<V3>> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-turn.nextWrist").unwrap_or_else(|| todo!("hand-turn.nextWrist"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("handTurn", |call: &mut Call| {
	let mut s: JsVal = call.arg(0);
	let mut a: JsVal = call.arg(1);
	let mut h: HandU = call.arg(2);
	let mut ramp: JsVal = call.arg(3);
	let result_ = hand_turn(&s, &a, &h, &ramp);
	call.done(result_)
	}),
	("nextWrist", |call: &mut Call| {
	let mut st: Wrist = call.arg(0);
	let mut nw: V3 = call.arg(1);
	let mut wrist: V3 = call.arg(2);
	let mut q: Q = call.arg(3);
	let result_ = next_wrist(&mut st, nw, wrist, q);
	call.put(0, &st);
	call.done(result_)
	}),
	]
}
