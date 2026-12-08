//! engine-simple/balance.js (177 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion balance` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `balanceSolve(c, f, U, ctx)`. Traces: 16 calls reaching 4 of the 72 blocks the corpus reaches (81 in all).
pub fn balance_solve(c: &mut Char, f: f64, u: &Upper, ctx: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("balance.balanceSolve").unwrap_or_else(|| todo!("balance.balanceSolve"))
}

/// `switchedOn()`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn switched_on() -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("balance.switchedOn").unwrap_or_else(|| todo!("balance.switchedOn"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("balanceSolve", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut f: f64 = call.arg(1);
	let mut u: Upper = call.arg(2);
	let mut ctx: JsVal = call.arg(3);
	let result_ = balance_solve(&mut c, f, &u, &ctx);
	call.put(0, &c);
	call.done(result_)
	}),
	]
}
