//! engine-simple/prop-frame.js (23 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion prop_frame` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
pub const PAD: f64 = 0.03;

/// `across(p)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (1 in all).
pub fn across(p: &Prop) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("prop-frame.across").unwrap_or_else(|| todo!("prop-frame.across"))
}

/// `grab(c, p, B, s, k, toward)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (2 in all).
pub fn grab(c: V3, p: &Prop, b: &Body, s: f64, k: f64, toward: &JsVal) -> Res<V3> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("prop-frame.grab").unwrap_or_else(|| todo!("prop-frame.grab"))
}

/// `offBox(o, pt)`. Traces: 16 calls reaching 2 of the 2 blocks the corpus reaches (2 in all).
pub fn off_box(o: &JsVal, pt: V3) -> Res<V3> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("prop-frame.offBox").unwrap_or_else(|| todo!("prop-frame.offBox"))
}

/// `toOwn(p, x, z)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (1 in all).
pub fn to_own(p: &Prop, x: f64, z: f64) -> Res<Vec<f64>> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("prop-frame.toOwn").unwrap_or_else(|| todo!("prop-frame.toOwn"))
}

/// `toWorld(p, x, z)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (1 in all).
pub fn to_world(p: &Prop, x: f64, z: f64) -> Res<Vec<f64>> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("prop-frame.toWorld").unwrap_or_else(|| todo!("prop-frame.toWorld"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("across", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let result_ = across(&p);
	call.done(result_)
	}),
	("grab", |call: &mut Call| {
	let mut c: V3 = call.arg(0);
	let mut p: Prop = call.arg(1);
	let mut b: Body = call.arg(2);
	let mut s: f64 = call.arg(3);
	let mut k: f64 = call.arg(4);
	let mut toward: JsVal = call.arg(5);
	let result_ = grab(c, &p, &b, s, k, &toward);
	call.done(result_)
	}),
	("offBox", |call: &mut Call| {
	let mut o: JsVal = call.arg(0);
	let mut pt: V3 = call.arg(1);
	let result_ = off_box(&o, pt);
	call.done(result_)
	}),
	("toOwn", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let mut x: f64 = call.arg(1);
	let mut z: f64 = call.arg(2);
	let result_ = to_own(&p, x, z);
	call.done(result_)
	}),
	("toWorld", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let mut x: f64 = call.arg(1);
	let mut z: f64 = call.arg(2);
	let result_ = to_world(&p, x, z);
	call.done(result_)
	}),
	]
}
