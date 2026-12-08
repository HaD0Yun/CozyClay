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

/// `lineMiddle(props, id)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (3 in all).
pub fn line_middle(props: &Obj<Prop>, id: V3) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line-point.lineMiddle").unwrap_or_else(|| todo!("line-point.lineMiddle"))
}

/// `linePoint(l, s)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn line_point(l: &Line, s: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line-point.linePoint").unwrap_or_else(|| todo!("line-point.linePoint"))
}

/// `point3(x, i)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn point3(x: &JsVal, i: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line-point.point3").unwrap_or_else(|| todo!("line-point.point3"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("lineMiddle", |call: &mut Call| {
	let mut props: Obj<Prop> = call.arg(0);
	let mut id: V3 = call.arg(1);
	let out = line_middle(&props, id);
	call.done(out)
	}),
	]
}
