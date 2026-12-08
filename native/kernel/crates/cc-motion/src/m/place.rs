//! engine-simple/place.js (118 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion place` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `placeTarget(p, c, i, to, B, k, f)`. Traces: 16 calls reaching 14 of the 14 blocks the corpus reaches (15 in all).
pub fn place_target(p: &Prop, c: &mut Char, i: f64, to: &JsVal, b: &Body, k: f64, f: f64) -> Res<bool> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("place.placeTarget").unwrap_or_else(|| todo!("place.placeTarget"))
}

/// `placeWhy(p, c, at)`. Traces: 16 calls reaching 5 of the 5 blocks the corpus reaches (6 in all).
pub fn place_why(p: &Prop, c: &Char, at: V3) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("place.placeWhy").unwrap_or_else(|| todo!("place.placeWhy"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("placeTarget", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let mut c: Char = call.arg(1);
	let mut i: f64 = call.arg(2);
	let mut to: JsVal = call.arg(3);
	let mut b: Body = call.arg(4);
	let mut k: f64 = call.arg(5);
	let mut f: f64 = call.arg(6);
	let result_ = place_target(&p, &mut c, i, &to, &b, k, f);
	call.put(1, &c);
	call.done(result_)
	}),
	("placeWhy", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let mut c: Char = call.arg(1);
	let mut at: V3 = call.arg(2);
	let result_ = place_why(&p, &c, at);
	call.done(result_)
	}),
	]
}
