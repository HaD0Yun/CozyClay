//! engine-simple/legs.js (94 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion legs` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
pub const ROLL_MOST: f64 = 0.14835298641951802;
pub const STEP: f64 = 11.0;

/// `beyond(B)`. Traces: 16 calls reaching 2 of the 2 blocks the corpus reaches (3 in all).
pub fn beyond(b: &Body) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("legs.beyond").unwrap_or_else(|| todo!("legs.beyond"))
}

/// `legTiming(o, st, n)`. Traces: 16 calls reaching 12 of the 12 blocks the corpus reaches (12 in all).
pub fn leg_timing(o: &JsVal, st: &Gait, n: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("legs.legTiming").unwrap_or_else(|| todo!("legs.legTiming"))
}

/// `legsAt(u, t)`. Traces: 16 calls reaching 4 of the 4 blocks the corpus reaches (4 in all).
pub fn legs_at(u: f64, t: &JsVal) -> Res<Vec<f64>> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("legs.legsAt").unwrap_or_else(|| todo!("legs.legsAt"))
}

/// `rollAt(u, t, down)`. Traces: 16 calls reaching 4 of the 5 blocks the corpus reaches (5 in all).
pub fn roll_at(u: f64, t: &JsVal, down: bool) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("legs.rollAt").unwrap_or_else(|| todo!("legs.rollAt"))
}

/// `settled(st)`. Traces: 16 calls reaching 3 of the 3 blocks the corpus reaches (3 in all).
pub fn settled(st: &Gait) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("legs.settled").unwrap_or_else(|| todo!("legs.settled"))
}

/// `stepFeet(st, feet, lead, k)`. Traces: 16 calls reaching 30 of the 30 blocks the corpus reaches (31 in all).
pub fn step_feet(st: &Gait, feet: &JsVal, lead: f64, k: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("legs.stepFeet").unwrap_or_else(|| todo!("legs.stepFeet"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("beyond", |call: &mut Call| {
	let mut b: Body = call.arg(0);
	let result_ = beyond(&b);
	call.done(result_)
	}),
	("legTiming", |call: &mut Call| {
	let mut o: JsVal = call.arg(0);
	let mut st: Gait = call.arg(1);
	let mut n: f64 = call.arg(2);
	let result_ = leg_timing(&o, &st, n);
	call.done(result_)
	}),
	("legsAt", |call: &mut Call| {
	let mut u: f64 = call.arg(0);
	let mut t: JsVal = call.arg(1);
	let result_ = legs_at(u, &t);
	call.done(result_)
	}),
	("rollAt", |call: &mut Call| {
	let mut u: f64 = call.arg(0);
	let mut t: JsVal = call.arg(1);
	let mut down: bool = call.arg(2);
	let result_ = roll_at(u, &t, down);
	call.done(result_)
	}),
	("settled", |call: &mut Call| {
	let mut st: Gait = call.arg(0);
	let result_ = settled(&st);
	call.done(result_)
	}),
	("stepFeet", |call: &mut Call| {
	let mut st: Gait = call.arg(0);
	let mut feet: JsVal = call.arg(1);
	let mut lead: f64 = call.arg(2);
	let mut k: f64 = call.arg(3);
	let result_ = step_feet(&st, &feet, lead, k);
	call.done(result_)
	}),
	]
}
