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

/// `balance(c, f, B, U, props, aux)`. Traces: 16 calls reaching 2 of the 2 blocks the corpus reaches (11 in all).
pub fn balance(c: &Char, f: f64, b: &Body, u: &Upper, props: &Obj<Prop>, aux: &Aux) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.balance").unwrap_or_else(|| todo!("load.balance"))
}

/// `carries(s, d)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn carries(s: &JsVal, d: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.carries").unwrap_or_else(|| todo!("load.carries"))
}

/// `carryNear(c, i, k, f, B, h, props, keepOf, U)`. Traces: 10 calls reaching 1 of the 1 blocks the corpus reaches (5 in all).
pub fn carry_near(c: &mut Char, i: f64, k: &Key, f: f64, b: &Body, h: &HandU, props: &Obj<Prop>, keep_of: &mut Callback, u: &Upper) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.carryNear").unwrap_or_else(|| todo!("load.carryNear"))
}

/// `dwellOf(m, s, fps)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn dwell_of(m: &JsVal, s: &JsVal, fps: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.dwellOf").unwrap_or_else(|| todo!("load.dwellOf"))
}

/// `free(bend)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn free(bend: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.free").unwrap_or_else(|| todo!("load.free"))
}

/// `liftKey(c, k, prev, props, aux)`. Traces: 16 calls reaching 7 of the 7 blocks the corpus reaches (8 in all).
pub fn lift_key(c: &Char, k: &Key, prev: &JsVal, props: &Obj<Prop>, aux: &Aux) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.liftKey").unwrap_or_else(|| todo!("load.liftKey"))
}

/// `liftOff(c, k, f, h, U, extra, props)`. Traces: 10 calls reaching 1 of the 1 blocks the corpus reaches (5 in all).
pub fn lift_off(c: &Char, k: &Key, f: f64, h: &HandU, u: &Upper, extra: &JsVal, props: &Obj<Prop>) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.liftOff").unwrap_or_else(|| todo!("load.liftOff"))
}

/// `liftU(k, f, prog)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (2 in all).
pub fn lift_u(k: &Key, f: f64, prog: &mut Callback) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.liftU").unwrap_or_else(|| todo!("load.liftU"))
}

/// `massNotes(notes)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn mass_notes(notes: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("load.massNotes").unwrap_or_else(|| todo!("load.massNotes"))
}

/// `massOf(p)`. Traces: 16 calls reaching 1 of the 2 blocks the corpus reaches (3 in all).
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
	let out = balance(&c, f, &b, &u, &props, &aux);
	call.done(out)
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
	let out = carry_near(&mut c, i, &k, f, &b, &h, &props, &mut keep_of, &u);
	call.put(0, &c);
	call.done(out)
	}),
	("liftKey", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut k: Key = call.arg(1);
	let mut prev: JsVal = call.arg(2);
	let mut props: Obj<Prop> = call.arg(3);
	let mut aux: Aux = call.arg(4);
	let out = lift_key(&c, &k, &prev, &props, &aux);
	call.done(out)
	}),
	("liftOff", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut k: Key = call.arg(1);
	let mut f: f64 = call.arg(2);
	let mut h: HandU = call.arg(3);
	let mut u: Upper = call.arg(4);
	let mut extra: JsVal = call.arg(5);
	let mut props: Obj<Prop> = call.arg(6);
	let out = lift_off(&c, &k, f, &h, &u, &extra, &props);
	call.done(out)
	}),
	("liftU", |call: &mut Call| {
	let mut k: Key = call.arg(0);
	let mut f: f64 = call.arg(1);
	let mut prog = call.callback(2);
	let out = lift_u(&k, f, &mut prog);
	call.done(out)
	}),
	("massOf", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let out = mass_of(&p);
	call.done(out)
	}),
	]
}
