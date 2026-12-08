//! engine-simple/held-swing.js (76 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion held_swing` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `heldSwing(c, i, k, w, f, B, props)`. Traces: 16 calls reaching 38 of the 44 blocks the corpus reaches (44 in all).
pub fn held_swing(c: &mut Char, i: f64, k: &Key, w: f64, f: f64, b: &Body, props: &Obj<Prop>) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("held-swing.heldSwing").unwrap_or_else(|| todo!("held-swing.heldSwing"))
}

/// `swungBefore(c, i, f)`. Traces: 16 calls reaching 6 of the 6 blocks the corpus reaches (8 in all).
pub fn swung_before(c: &Char, i: f64, f: f64) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("held-swing.swungBefore").unwrap_or_else(|| todo!("held-swing.swungBefore"))
}

/// `travelSpans(acts, F)`. Traces: 16 calls reaching 12 of the 12 blocks the corpus reaches (12 in all).
pub fn travel_spans(acts: &JsVal, f: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("held-swing.travelSpans").unwrap_or_else(|| todo!("held-swing.travelSpans"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("heldSwing", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut i: f64 = call.arg(1);
	let mut k: Key = call.arg(2);
	let mut w: f64 = call.arg(3);
	let mut f: f64 = call.arg(4);
	let mut b: Body = call.arg(5);
	let mut props: Obj<Prop> = call.arg(6);
	let result_ = held_swing(&mut c, i, &k, w, f, &b, &props);
	call.put(0, &c);
	call.done(result_)
	}),
	("swungBefore", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut i: f64 = call.arg(1);
	let mut f: f64 = call.arg(2);
	let result_ = swung_before(&c, i, f);
	call.done(result_)
	}),
	("travelSpans", |call: &mut Call| {
	let mut acts: JsVal = call.arg(0);
	let mut f: f64 = call.arg(1);
	let result_ = travel_spans(&acts, f);
	call.done(result_)
	}),
	]
}
