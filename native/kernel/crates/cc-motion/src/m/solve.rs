//! engine-simple/solve.js (306 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion solve` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
pub const ARM_LEN: f64 = 0.5617035618790659;
pub const LEG_LEN: f64 = 0.8889923574165064;
pub const MAX_STEP: f64 = 0.12;
pub const SOLE: V3 = [0.0, -0.08729483932050527, 0.0];
pub const TOE: V3 = [-9.952709621730005e-8, -0.08729352632990911, 0.19988693606101998];

/// `arc(a, b, w, sh)`. Traces: 16 calls reaching 3 of the 3 blocks the corpus reaches (3 in all).
pub fn arc(a: V3, b: V3, w: f64, sh: V3) -> Res<V3> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("solve.arc").unwrap_or_else(|| todo!("solve.arc"))
}

/// `foreAt(i, sh, q2, w, s)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (1 in all).
pub fn fore_at(i: f64, sh: V3, q2: Q, w: V3, s: f64) -> Res<Q> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("solve.foreAt").unwrap_or_else(|| todo!("solve.foreAt"))
}

/// `solve(B, U)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (1 in all).
pub fn solve(b: &Body, u: &mut Upper) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("solve.solve").unwrap_or_else(|| todo!("solve.solve"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("arc", |call: &mut Call| {
	let mut a: V3 = call.arg(0);
	let mut b: V3 = call.arg(1);
	let mut w: f64 = call.arg(2);
	let mut sh: V3 = call.arg(3);
	let result_ = arc(a, b, w, sh);
	call.done(result_)
	}),
	("foreAt", |call: &mut Call| {
	let mut i: f64 = call.arg(0);
	let mut sh: V3 = call.arg(1);
	let mut q2: Q = call.arg(2);
	let mut w: V3 = call.arg(3);
	let mut s: f64 = call.arg(4);
	let result_ = fore_at(i, sh, q2, w, s);
	call.done(result_)
	}),
	("solve", |call: &mut Call| {
	let mut b: Body = call.arg(0);
	let mut u: Upper = call.arg(1);
	let result_ = solve(&b, &mut u);
	call.put(1, &u);
	call.done(result_)
	}),
	]
}
