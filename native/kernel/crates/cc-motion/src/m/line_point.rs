//! engine-simple/line-point.js (17 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion line_point` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
// LINES: a symbol (the key the JS keeps a scene's lines under in props); the port keeps lines in its own field.

/// `lineMiddle(props, id)`. Traces: 16 calls reaching 4 of the 4 blocks the corpus reaches (4 in all).
pub fn line_middle(props: &Obj<Prop>, id: &JsVal) -> Res<Option<V3>> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line-point.lineMiddle").unwrap_or_else(|| todo!("line-point.lineMiddle"))
}

/// `linePoint(l, s)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (2 in all).
pub fn line_point(l: &Line, s: f64) -> Res<V3> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line-point.linePoint").unwrap_or_else(|| todo!("line-point.linePoint"))
}

/// `point3(x, i)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (1 in all).
pub fn point3(x: &JsVal, i: f64) -> Res<V3> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line-point.point3").unwrap_or_else(|| todo!("line-point.point3"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("lineMiddle", |call: &mut Call| {
	let mut props: Obj<Prop> = call.arg(0);
	let mut id: JsVal = call.arg(1);
	let result_ = line_middle(&props, &id);
	call.done(result_)
	}),
	("linePoint", |call: &mut Call| {
	let mut l: Line = call.arg(0);
	let mut s: f64 = call.arg(1);
	let result_ = line_point(&l, s);
	call.done(result_)
	}),
	("point3", |call: &mut Call| {
	let mut x: JsVal = call.arg(0);
	let mut i: f64 = call.arg(1);
	let result_ = point3(&x, i);
	call.done(result_)
	}),
	]
}
