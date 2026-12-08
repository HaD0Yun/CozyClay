//! engine-simple/take.js (71 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion take` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `inHand(p, c, f)`. Traces: 16 calls reaching 3 of the 3 blocks the corpus reaches (6 in all).
pub fn in_hand(p: &mut Prop, c: &mut Char, f: f64) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("take.inHand").unwrap_or_else(|| todo!("take.inHand"))
}

/// `settleHold(e, c, f, p)`. Traces: 16 calls reaching 21 of the 22 blocks the corpus reaches (26 in all).
pub fn settle_hold(e: &mut JsVal, c: &Char, f: f64, p: &Prop) -> Res<bool> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("take.settleHold").unwrap_or_else(|| todo!("take.settleHold"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("inHand", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let mut c: Char = call.arg(1);
	let mut f: f64 = call.arg(2);
	let result_ = in_hand(&mut p, &mut c, f);
	call.put(0, &p);
	call.put(1, &c);
	call.done(result_)
	}),
	("settleHold", |call: &mut Call| {
	let mut e: JsVal = call.arg(0);
	let mut c: Char = call.arg(1);
	let mut f: f64 = call.arg(2);
	let mut p: Prop = call.arg(3);
	let result_ = settle_hold(&mut e, &c, f, &p);
	call.put(0, &e);
	call.done(result_)
	}),
	]
}
