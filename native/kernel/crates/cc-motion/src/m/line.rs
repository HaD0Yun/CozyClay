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

/// `lineHold(id, verb, o, k, keys, events, l)`. Traces: 16 calls reaching 24 of the 24 blocks the corpus reaches (26 in all).
pub fn line_hold(id: &String, verb: &String, o: &JsVal, k: &Key, keys: &mut JsVal, events: &mut JsVal, l: &Line) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line.lineHold").unwrap_or_else(|| todo!("line.lineHold"))
}

/// `lineProblems(p, where)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn line_problems(p: &Prop, where_: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line.lineProblems").unwrap_or_else(|| todo!("line.lineProblems"))
}

/// `linesOut(props, hollow)`. Traces: 16 calls reaching 8 of the 8 blocks the corpus reaches (9 in all).
pub fn lines_out(props: &Obj<Prop>, hollow: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line.linesOut").unwrap_or_else(|| todo!("line.linesOut"))
}

/// `makeLines(lines, spec)`. Traces: 16 calls reaching 17 of the 17 blocks the corpus reaches (22 in all).
pub fn make_lines(lines: &JsVal, spec: &Spec) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line.makeLines").unwrap_or_else(|| todo!("line.makeLines"))
}

/// `solveLines(props, f, ctx)`. Traces: 16 calls reaching 25 of the 31 blocks the corpus reaches (31 in all).
pub fn solve_lines(props: &mut Obj<Prop>, f: f64, ctx: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line.solveLines").unwrap_or_else(|| todo!("line.solveLines"))
}

/// `splitLines(def)`. Traces: 16 calls reaching 4 of the 4 blocks the corpus reaches (4 in all).
pub fn split_lines(def: &Def) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("line.splitLines").unwrap_or_else(|| todo!("line.splitLines"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("lineHold", |call: &mut Call| {
	let mut id: String = call.arg(0);
	let mut verb: String = call.arg(1);
	let mut o: JsVal = call.arg(2);
	let mut k: Key = call.arg(3);
	let mut keys: JsVal = call.arg(4);
	let mut events: JsVal = call.arg(5);
	let mut l: Line = call.arg(6);
	let result_ = line_hold(&id, &verb, &o, &k, &mut keys, &mut events, &l);
	call.put(4, &keys);
	call.put(5, &events);
	call.done(result_)
	}),
	("linesOut", |call: &mut Call| {
	let mut props: Obj<Prop> = call.arg(0);
	let mut hollow: JsVal = call.arg(1);
	let result_ = lines_out(&props, &hollow);
	call.done(result_)
	}),
	("makeLines", |call: &mut Call| {
	let mut lines: JsVal = call.arg(0);
	let mut spec: Spec = call.arg(1);
	let result_ = make_lines(&lines, &spec);
	call.done(result_)
	}),
	("solveLines", |call: &mut Call| {
	let mut props: Obj<Prop> = call.arg(0);
	let mut f: f64 = call.arg(1);
	let mut ctx: JsVal = call.arg(2);
	let result_ = solve_lines(&mut props, f, &ctx);
	call.put(0, &props);
	call.done(result_)
	}),
	("splitLines", |call: &mut Call| {
	let mut def: Def = call.arg(0);
	let result_ = split_lines(&def);
	call.done(result_)
	}),
	]
}
