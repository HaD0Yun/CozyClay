//! engine-simple/arm-turn.js (90 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion arm_turn` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `palmFor(n, j, F)`. Traces: 16 calls reaching 3 of the 4 blocks the corpus reaches (4 in all).
pub fn palm_for(n: V3, j: f64, f: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("arm-turn.palmFor").unwrap_or_else(|| todo!("arm-turn.palmFor"))
}

/// `pastRange(D, j)`. Traces: 16 calls reaching 3 of the 3 blocks the corpus reaches (3 in all).
pub fn past_range(d: Q, j: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("arm-turn.pastRange").unwrap_or_else(|| todo!("arm-turn.pastRange"))
}

/// `planTurn(samples, m, j, F)`. Traces: 16 calls reaching 14 of the 14 blocks the corpus reaches (14 in all).
pub fn plan_turn(samples: &JsVal, m: V3, j: f64, f: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("arm-turn.planTurn").unwrap_or_else(|| todo!("arm-turn.planTurn"))
}

/// `withinRange(D, j)`. Traces: 16 calls reaching 5 of the 5 blocks the corpus reaches (5 in all).
pub fn within_range(d: Q, j: f64) -> Res<Q> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("arm-turn.withinRange").unwrap_or_else(|| todo!("arm-turn.withinRange"))
}

/// `wristAngles(D, j)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn wrist_angles(d: &JsVal, j: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("arm-turn.wristAngles").unwrap_or_else(|| todo!("arm-turn.wristAngles"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("palmFor", |call: &mut Call| {
	let mut n: V3 = call.arg(0);
	let mut j: f64 = call.arg(1);
	let mut f: JsVal = call.arg(2);
	let result_ = palm_for(n, j, &f);
	call.done(result_)
	}),
	("pastRange", |call: &mut Call| {
	let mut d: Q = call.arg(0);
	let mut j: f64 = call.arg(1);
	let result_ = past_range(d, j);
	call.done(result_)
	}),
	("planTurn", |call: &mut Call| {
	let mut samples: JsVal = call.arg(0);
	let mut m: V3 = call.arg(1);
	let mut j: f64 = call.arg(2);
	let mut f: JsVal = call.arg(3);
	let result_ = plan_turn(&samples, m, j, &f);
	call.done(result_)
	}),
	("withinRange", |call: &mut Call| {
	let mut d: Q = call.arg(0);
	let mut j: f64 = call.arg(1);
	let result_ = within_range(d, j);
	call.done(result_)
	}),
	]
}
