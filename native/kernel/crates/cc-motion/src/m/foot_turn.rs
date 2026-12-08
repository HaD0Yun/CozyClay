//! engine-simple/foot-turn.js (36 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion foot_turn` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `footTurn(yawAt, T, pivot)`. Traces: 16 calls reaching 1 of the 21 blocks the corpus reaches (21 in all).
pub fn foot_turn(yaw_at: &mut Callback, t: f64, pivot: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("foot-turn.footTurn").unwrap_or_else(|| todo!("foot-turn.footTurn"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("footTurn", |call: &mut Call| {
	let mut yaw_at = call.callback(0);
	let mut t: f64 = call.arg(1);
	let mut pivot: f64 = call.arg(2);
	let result_ = foot_turn(&mut yaw_at, t, pivot);
	call.done(result_)
	}),
	]
}
