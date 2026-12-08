//! engine-simple/posture.js (113 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion posture` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
pub const SEAT_UP: f64 = 0.13;

/// `kneel(st, N, ground, legs)`. Traces: 1 calls reaching 1 of the 1 blocks the corpus reaches (1 in all).
pub fn kneel(st: &Gait, n: f64, ground: &mut Callback, legs: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("posture.kneel").unwrap_or_else(|| todo!("posture.kneel"))
}

/// `lie(st, N, { at, head, floor })`. Traces: 1 calls reaching 6 of the 6 blocks the corpus reaches (7 in all).
pub fn lie(a0: &JsVal, a1: f64, a2: &JsVal, a3: &JsVal, a4: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("posture.lie").unwrap_or_else(|| todo!("posture.lie"))
}

/// `sit(st, N, seat, legs)`. Traces: 1 calls reaching 4 of the 4 blocks the corpus reaches (5 in all).
pub fn sit(st: &Gait, n: f64, seat: &JsVal, legs: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("posture.sit").unwrap_or_else(|| todo!("posture.sit"))
}

/// `stand(st, N, legs, ground)`. Traces: 1 calls reaching 2 of the 2 blocks the corpus reaches (10 in all).
pub fn stand(st: &Gait, n: f64, legs: &JsVal, ground: &mut Callback) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("posture.stand").unwrap_or_else(|| todo!("posture.stand"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("kneel", |call: &mut Call| {
	let mut st: Gait = call.arg(0);
	let mut n: f64 = call.arg(1);
	let mut ground = call.callback(2);
	let mut legs: JsVal = call.arg(3);
	let out = kneel(&st, n, &mut ground, &legs);
	call.done(out)
	}),
	("lie", |call: &mut Call| {
	let mut a0: JsVal = call.arg(0);
	let mut a1: f64 = call.arg(1);
	let mut a2: JsVal = call.arg(2);
	let mut a3: JsVal = call.arg(3);
	let mut a4: JsVal = call.arg(4);
	let out = lie(&a0, a1, &a2, &a3, &a4);
	call.done(out)
	}),
	("sit", |call: &mut Call| {
	let mut st: Gait = call.arg(0);
	let mut n: f64 = call.arg(1);
	let mut seat: JsVal = call.arg(2);
	let mut legs: JsVal = call.arg(3);
	let out = sit(&st, n, &seat, &legs);
	call.done(out)
	}),
	("stand", |call: &mut Call| {
	let mut st: Gait = call.arg(0);
	let mut n: f64 = call.arg(1);
	let mut legs: JsVal = call.arg(2);
	let mut ground = call.callback(3);
	let out = stand(&st, n, &legs, &mut ground);
	call.done(out)
	}),
	]
}
