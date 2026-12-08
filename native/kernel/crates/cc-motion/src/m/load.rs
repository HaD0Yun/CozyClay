//! engine-simple/load.js (191 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion load` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
pub const BODY_MASS: f64 = 70.0;
pub const LIMIT: f64 = 5.75;

/// `balance(c, f, B, U, props, aux)`. Traces: 16 calls reaching 15 of the 16 blocks the corpus reaches (19 in all).
pub fn balance(c: &mut Char, f: f64, b: &Body, u: &mut Upper, props: &Obj<Prop>, aux: &mut Aux) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.balance").unwrap_or_else(|| todo!("load.balance"))
}

/// `carries(s, d)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn carries(s: &JsVal, d: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.carries").unwrap_or_else(|| todo!("load.carries"))
}

/// `carryNear(c, i, k, f, B, h, props, keepOf, U)`. Traces: 16 calls reaching 24 of the 25 blocks the corpus reaches (25 in all).
pub fn carry_near(c: &mut Char, i: f64, k: &Key, f: f64, b: &Body, h: &HandU, props: &Obj<Prop>, keep_of: &mut Callback, u: &Upper) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.carryNear").unwrap_or_else(|| todo!("load.carryNear"))
}

/// `dwellOf(m, s, fps)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn dwell_of(m: &JsVal, s: &JsVal, fps: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.dwellOf").unwrap_or_else(|| todo!("load.dwellOf"))
}

/// `free(bend)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (1 in all).
pub fn free(bend: f64) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.free").unwrap_or_else(|| todo!("load.free"))
}

/// `liftKey(c, k, prev, props, aux)`. Traces: 16 calls reaching 10 of the 11 blocks the corpus reaches (11 in all).
pub fn lift_key(c: &mut Char, k: &Key, prev: &JsVal, props: &Obj<Prop>, aux: &Aux) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.liftKey").unwrap_or_else(|| todo!("load.liftKey"))
}

/// `liftOff(c, k, f, h, U, extra, props)`. Traces: 16 calls reaching 15 of the 16 blocks the corpus reaches (16 in all).
pub fn lift_off(c: &mut Char, k: &Key, f: f64, h: &mut HandU, u: &Upper, extra: Option<V3>, props: &Obj<Prop>) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.liftOff").unwrap_or_else(|| todo!("load.liftOff"))
}

/// `liftU(k, f, prog)`. Traces: 16 calls reaching 2 of the 3 blocks the corpus reaches (3 in all).
pub fn lift_u(k: &Key, f: f64, prog: &mut Callback) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.liftU").unwrap_or_else(|| todo!("load.liftU"))
}

/// `massNotes(notes)`. Traces: 16 calls reaching 4 of the 4 blocks the corpus reaches (4 in all).
pub fn mass_notes(notes: &Vec<String>) -> Res<Vec<String>> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.massNotes").unwrap_or_else(|| todo!("load.massNotes"))
}

/// `massOf(p)`. Traces: 16 calls reaching 4 of the 4 blocks the corpus reaches (4 in all).
pub fn mass_of(p: &Prop) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.massOf").unwrap_or_else(|| todo!("load.massOf"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("balance", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut f: f64 = call.arg(1);
	let mut b: Body = call.arg(2);
	let mut u: Upper = call.arg(3);
	let mut props: Obj<Prop> = call.arg(4);
	let mut aux: Aux = call.arg(5);
	let result_ = balance(&mut c, f, &b, &mut u, &props, &mut aux);
	call.put(0, &c);
	call.put(3, &u);
	call.put(5, &aux);
	call.done(result_)
	}),
	("carryNear", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut i: f64 = call.arg(1);
	let mut k: Key = call.arg(2);
	let mut f: f64 = call.arg(3);
	let mut b: Body = call.arg(4);
	let mut h: HandU = call.arg(5);
	let mut props: Obj<Prop> = call.arg(6);
	let mut keep_of = call.callback(7);
	let mut u: Upper = call.arg(8);
	let result_ = carry_near(&mut c, i, &k, f, &b, &h, &props, &mut keep_of, &u);
	call.put(0, &c);
	call.done(result_)
	}),
	("free", |call: &mut Call| {
	let mut bend: f64 = call.arg(0);
	let result_ = free(bend);
	call.done(result_)
	}),
	("liftKey", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut k: Key = call.arg(1);
	let mut prev: JsVal = call.arg(2);
	let mut props: Obj<Prop> = call.arg(3);
	let mut aux: Aux = call.arg(4);
	let result_ = lift_key(&mut c, &k, &prev, &props, &aux);
	call.put(0, &c);
	call.done(result_)
	}),
	("liftOff", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut k: Key = call.arg(1);
	let mut f: f64 = call.arg(2);
	let mut h: HandU = call.arg(3);
	let mut u: Upper = call.arg(4);
	let mut extra: Option<V3> = call.arg(5);
	let mut props: Obj<Prop> = call.arg(6);
	let result_ = lift_off(&mut c, &k, f, &mut h, &u, extra, &props);
	call.put(0, &c);
	call.put(3, &h);
	call.done(result_)
	}),
	("liftU", |call: &mut Call| {
	let mut k: Key = call.arg(0);
	let mut f: f64 = call.arg(1);
	let mut prog = call.callback(2);
	let result_ = lift_u(&k, f, &mut prog);
	call.done(result_)
	}),
	("massNotes", |call: &mut Call| {
	let mut notes: Vec<String> = call.arg(0);
	let result_ = mass_notes(&notes);
	call.done(result_)
	}),
	("massOf", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let result_ = mass_of(&p);
	call.done(result_)
	}),
	]
}
