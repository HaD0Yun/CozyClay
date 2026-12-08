//! engine-simple/size.js (42 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion size` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `arcSized(a, b, w, sh, s)`. Traces: 16 calls reaching 3 of the 3 blocks the corpus reaches (3 in all).
pub fn arc_sized(a: V3, b: V3, w: f64, sh: V3, s: f64) -> Res<V3> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("size.arcSized").unwrap_or_else(|| todo!("size.arcSized"))
}

/// `buildBodySized(c, acts, F, ctx, s)`. Traces: 16 calls reaching 39 of the 40 blocks the corpus reaches (42 in all).
pub fn build_body_sized(c: &Char, acts: &JsVal, f: f64, ctx: &JsVal, s: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("size.buildBodySized").unwrap_or_else(|| todo!("size.buildBodySized"))
}

/// `solveSized(B, U, s)`. Traces: 16 calls reaching 31 of the 31 blocks the corpus reaches (31 in all).
pub fn solve_sized(b: &Body, u: &mut Upper, s: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("size.solveSized").unwrap_or_else(|| todo!("size.solveSized"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("arcSized", |call: &mut Call| {
	let mut a: V3 = call.arg(0);
	let mut b: V3 = call.arg(1);
	let mut w: f64 = call.arg(2);
	let mut sh: V3 = call.arg(3);
	let mut s: f64 = call.arg(4);
	let result_ = arc_sized(a, b, w, sh, s);
	call.done(result_)
	}),
	("buildBodySized", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut acts: JsVal = call.arg(1);
	let mut f: f64 = call.arg(2);
	let mut ctx: JsVal = call.arg(3);
	let mut s: f64 = call.arg(4);
	let result_ = build_body_sized(&c, &acts, f, &ctx, s);
	call.done(result_)
	}),
	("solveSized", |call: &mut Call| {
	let mut b: Body = call.arg(0);
	let mut u: Upper = call.arg(1);
	let mut s: f64 = call.arg(2);
	let result_ = solve_sized(&b, &mut u, s);
	call.put(1, &u);
	call.done(result_)
	}),
	]
}
