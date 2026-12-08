//! engine-simple/flow.js (131 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion flow` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `flowAdd(m0, m1, u, T, mj)`. Traces: 16 calls reaching 14 of the 14 blocks the corpus reaches (14 in all).
pub fn flow_add(m0: f64, m1: &JsVal, u: f64, t: f64, mj: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("flow.flowAdd").unwrap_or_else(|| todo!("flow.flowAdd"))
}

/// `handsMoved(c)`. Traces: 16 calls reaching 5 of the 5 blocks the corpus reaches (5 in all).
pub fn hands_moved(c: &mut Char) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("flow.handsMoved").unwrap_or_else(|| todo!("flow.handsMoved"))
}

/// `joinKeys(keys, marks)`. Traces: 16 calls reaching 37 of the 37 blocks the corpus reaches (38 in all).
pub fn join_keys(keys: &mut JsVal, marks: &Vec<f64>) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("flow.joinKeys").unwrap_or_else(|| todo!("flow.joinKeys"))
}

/// `startHand(list, k, prev, vel, cap, at, here, rest)`. Traces: 16 calls reaching 39 of the 39 blocks the corpus reaches (40 in all).
pub fn start_hand(list: &mut JsVal, k: &Key, prev: &JsVal, vel: V3, cap: f64, at: &mut Callback, here: &mut V3, rest: V3) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("flow.startHand").unwrap_or_else(|| todo!("flow.startHand"))
}

/// `startScalar(list, k, f, last, before, zero, mj)`. Traces: 16 calls reaching 15 of the 15 blocks the corpus reaches (15 in all).
pub fn start_scalar(list: &mut JsVal, k: &Key, f: f64, last: f64, before: f64, zero: &JsVal, mj: f64) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("flow.startScalar").unwrap_or_else(|| todo!("flow.startScalar"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("flowAdd", |call: &mut Call| {
	let mut m0: f64 = call.arg(0);
	let mut m1: JsVal = call.arg(1);
	let mut u: f64 = call.arg(2);
	let mut t: f64 = call.arg(3);
	let mut mj: f64 = call.arg(4);
	let result_ = flow_add(m0, &m1, u, t, mj);
	call.done(result_)
	}),
	("handsMoved", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let result_ = hands_moved(&mut c);
	call.put(0, &c);
	call.done(result_)
	}),
	("joinKeys", |call: &mut Call| {
	let mut keys: JsVal = call.arg(0);
	let mut marks: Vec<f64> = call.arg(1);
	let result_ = join_keys(&mut keys, &marks);
	call.put(0, &keys);
	call.done(result_)
	}),
	("startHand", |call: &mut Call| {
	let mut list: JsVal = call.arg(0);
	let mut k: Key = call.arg(1);
	let mut prev: JsVal = call.arg(2);
	let mut vel: V3 = call.arg(3);
	let mut cap: f64 = call.arg(4);
	let mut at = call.callback(5);
	let mut here: V3 = call.arg(6);
	let mut rest: V3 = call.arg(7);
	let result_ = start_hand(&mut list, &k, &prev, vel, cap, &mut at, &mut here, rest);
	call.put(0, &list);
	call.put(6, &here);
	call.done(result_)
	}),
	("startScalar", |call: &mut Call| {
	let mut list: JsVal = call.arg(0);
	let mut k: Key = call.arg(1);
	let mut f: f64 = call.arg(2);
	let mut last: f64 = call.arg(3);
	let mut before: f64 = call.arg(4);
	let mut zero: JsVal = call.arg(5);
	let mut mj: f64 = call.arg(6);
	let result_ = start_scalar(&mut list, &k, f, last, before, &zero, mj);
	call.put(0, &list);
	call.done(result_)
	}),
	]
}
