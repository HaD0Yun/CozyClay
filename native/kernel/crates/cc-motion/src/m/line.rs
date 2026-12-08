//! engine-simple/line.js (231 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion line` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `isLine(p)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn is_line(p: &Prop) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line.isLine").unwrap_or_else(|| todo!("line.isLine"))
}

/// `lineHold(id, verb, o, k, keys, events, l)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn line_hold(id: &JsVal, verb: &JsVal, o: &JsVal, k: &Key, keys: &JsVal, events: &JsVal, l: &Line) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line.lineHold").unwrap_or_else(|| todo!("line.lineHold"))
}

/// `lineProblems(p, where)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn line_problems(p: &Prop, where_: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line.lineProblems").unwrap_or_else(|| todo!("line.lineProblems"))
}

/// `linesOut(props, hollow)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn lines_out(props: &Obj<Prop>, hollow: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line.linesOut").unwrap_or_else(|| todo!("line.linesOut"))
}

/// `makeLines(lines, spec)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn make_lines(lines: &JsVal, spec: &Spec) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line.makeLines").unwrap_or_else(|| todo!("line.makeLines"))
}

/// `solveLines(props, f, ctx)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (8 in all).
pub fn solve_lines(props: &Obj<Prop>, f: f64, ctx: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line.solveLines").unwrap_or_else(|| todo!("line.solveLines"))
}

/// `splitLines(def)`. Traces: 7 calls reaching 1 of the 1 blocks the corpus reaches (3 in all).
pub fn split_lines(def: &Def) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line.splitLines").unwrap_or_else(|| todo!("line.splitLines"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("solveLines", |call: &mut Call| {
	let mut props: Obj<Prop> = call.arg(0);
	let mut f: f64 = call.arg(1);
	let mut ctx: JsVal = call.arg(2);
	let out = solve_lines(&props, f, &ctx);
	call.done(out)
	}),
	("splitLines", |call: &mut Call| {
	let mut def: Def = call.arg(0);
	let out = split_lines(&def);
	call.done(out)
	}),
	]
}
