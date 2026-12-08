//! engine-simple/hand-hold.js (132 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion hand_hold` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `holdPalms(c, U, props, shapes, f, last, tilt)`. Traces: 16 calls reaching 28 of the 31 blocks the corpus reaches (34 in all).
pub fn hold_palms(c: &mut Char, u: &Upper, props: &Obj<Prop>, shapes: &JsVal, f: f64, last: &mut Callback, tilt: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-hold.holdPalms").unwrap_or_else(|| todo!("hand-hold.holdPalms"))
}

/// `holdRamps(c)`. Traces: 16 calls reaching 5 of the 5 blocks the corpus reaches (5 in all).
pub fn hold_ramps(c: &Char) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-hold.holdRamps").unwrap_or_else(|| todo!("hand-hold.holdRamps"))
}

/// `holdTurn(hand, fore, palm)`. Traces: 16 calls reaching 2 of the 2 blocks the corpus reaches (2 in all).
pub fn hold_turn(hand: Q, fore: Q, palm: &mut JsVal) -> Res<bool> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-hold.holdTurn").unwrap_or_else(|| todo!("hand-hold.holdTurn"))
}

/// `markHolds(holds, props, lines, f, F)`. Traces: 16 calls reaching 15 of the 20 blocks the corpus reaches (21 in all).
pub fn mark_holds(holds: &mut JsVal, props: &JsVal, lines: &JsVal, f: f64, f_: f64) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-hold.markHolds").unwrap_or_else(|| todo!("hand-hold.markHolds"))
}

/// `palmTurn(q, palm, j, fore)`. Traces: 16 calls reaching 2 of the 2 blocks the corpus reaches (2 in all).
pub fn palm_turn(q: Q, palm: &mut JsVal, j: f64, fore: Q) -> Res<Q> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-hold.palmTurn").unwrap_or_else(|| todo!("hand-hold.palmTurn"))
}

/// `planHolds(build)`. whole build: checked by the whole-engine oracle.
pub fn plan_holds(build: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-hold.planHolds").unwrap_or_else(|| todo!("hand-hold.planHolds"))
}

/// `rampHand(hand, fore, ramp)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (1 in all).
pub fn ramp_hand(hand: Q, fore: Q, ramp: &JsVal) -> Res<Q> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-hold.rampHand").unwrap_or_else(|| todo!("hand-hold.rampHand"))
}

/// `turnsOf(c)`. Traces: 16 calls reaching 2 of the 2 blocks the corpus reaches (4 in all).
pub fn turns_of(c: &Char) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-hold.turnsOf").unwrap_or_else(|| todo!("hand-hold.turnsOf"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("holdPalms", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut u: Upper = call.arg(1);
	let mut props: Obj<Prop> = call.arg(2);
	let mut shapes: JsVal = call.arg(3);
	let mut f: f64 = call.arg(4);
	let mut last = call.callback(5);
	let mut tilt: JsVal = call.arg(6);
	let result_ = hold_palms(&mut c, &u, &props, &shapes, f, &mut last, &tilt);
	call.put(0, &c);
	call.done(result_)
	}),
	("holdRamps", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let result_ = hold_ramps(&c);
	call.done(result_)
	}),
	("holdTurn", |call: &mut Call| {
	let mut hand: Q = call.arg(0);
	let mut fore: Q = call.arg(1);
	let mut palm: JsVal = call.arg(2);
	let result_ = hold_turn(hand, fore, &mut palm);
	call.put(2, &palm);
	call.done(result_)
	}),
	("markHolds", |call: &mut Call| {
	let mut holds: JsVal = call.arg(0);
	let mut props: JsVal = call.arg(1);
	let mut lines: JsVal = call.arg(2);
	let mut f: f64 = call.arg(3);
	let mut f_: f64 = call.arg(4);
	let result_ = mark_holds(&mut holds, &props, &lines, f, f_);
	call.put(0, &holds);
	call.done(result_)
	}),
	("palmTurn", |call: &mut Call| {
	let mut q: Q = call.arg(0);
	let mut palm: JsVal = call.arg(1);
	let mut j: f64 = call.arg(2);
	let mut fore: Q = call.arg(3);
	let result_ = palm_turn(q, &mut palm, j, fore);
	call.put(1, &palm);
	call.done(result_)
	}),
	("rampHand", |call: &mut Call| {
	let mut hand: Q = call.arg(0);
	let mut fore: Q = call.arg(1);
	let mut ramp: JsVal = call.arg(2);
	let result_ = ramp_hand(hand, fore, &ramp);
	call.done(result_)
	}),
	("turnsOf", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let result_ = turns_of(&c);
	call.done(result_)
	}),
	]
}
