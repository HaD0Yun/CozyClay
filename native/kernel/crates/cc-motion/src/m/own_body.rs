//! engine-simple/own-body.js (79 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion own_body` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `aimOf(c, f, U, t)`. Traces: 16 calls reaching 29 of the 36 blocks the corpus reaches (36 in all).
pub fn aim_of(c: &mut Char, f: f64, u: &mut Upper, t: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("own-body.aimOf").unwrap_or_else(|| todo!("own-body.aimOf"))
}

/// `elbowsOf(c, f, U, t)`. Traces: 16 calls reaching 13 of the 14 blocks the corpus reaches (14 in all).
pub fn elbows_of(c: &Char, f: f64, u: &mut Upper, t: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("own-body.elbowsOf").unwrap_or_else(|| todo!("own-body.elbowsOf"))
}

/// `ownPoint(c, to, f)`. Traces: 16 calls reaching 7 of the 8 blocks the corpus reaches (8 in all).
pub fn own_point(c: &Char, to: &JsVal, f: f64) -> Res<V3> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("own-body.ownPoint").unwrap_or_else(|| todo!("own-body.ownPoint"))
}

/// `ownReach(c, f, U, row, t)`. Traces: 16 calls reaching 21 of the 25 blocks the corpus reaches (27 in all).
pub fn own_reach(c: &Char, f: f64, u: &Upper, row: &mut JsVal, t: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("own-body.ownReach").unwrap_or_else(|| todo!("own-body.ownReach"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("aimOf", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut f: f64 = call.arg(1);
	let mut u: Upper = call.arg(2);
	let mut t: JsVal = call.arg(3);
	let result_ = aim_of(&mut c, f, &mut u, &t);
	call.put(0, &c);
	call.put(2, &u);
	call.done(result_)
	}),
	("elbowsOf", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut f: f64 = call.arg(1);
	let mut u: Upper = call.arg(2);
	let mut t: JsVal = call.arg(3);
	let result_ = elbows_of(&c, f, &mut u, &t);
	call.put(2, &u);
	call.done(result_)
	}),
	("ownPoint", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut to: JsVal = call.arg(1);
	let mut f: f64 = call.arg(2);
	let result_ = own_point(&c, &to, f);
	call.done(result_)
	}),
	("ownReach", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut f: f64 = call.arg(1);
	let mut u: Upper = call.arg(2);
	let mut row: JsVal = call.arg(3);
	let mut t: JsVal = call.arg(4);
	let result_ = own_reach(&c, f, &u, &mut row, &t);
	call.put(3, &row);
	call.done(result_)
	}),
	]
}
