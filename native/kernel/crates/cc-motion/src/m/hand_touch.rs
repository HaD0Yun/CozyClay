//! engine-simple/hand-touch.js (149 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion hand_touch` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `handTouch(c, i, k, h, f, rawOf)`. Traces: 16 calls reaching 8 of the 9 blocks the corpus reaches (12 in all).
pub fn hand_touch(c: &Char, i: f64, k: &Key, h: &mut HandU, f: f64, raw_of: &mut Callback) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-touch.handTouch").unwrap_or_else(|| todo!("hand-touch.handTouch"))
}

/// `keepPlace(c, i, t, x, pose)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn keep_place(c: &Char, i: &JsVal, t: &JsVal, x: &JsVal, pose: &Pose) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-touch.keepPlace").unwrap_or_else(|| todo!("hand-touch.keepPlace"))
}

/// `keyTouch(c, i, k, to, f, env, raw, keep)`. Traces: 16 calls reaching 31 of the 31 blocks the corpus reaches (50 in all).
pub fn key_touch(c: &Char, i: f64, k: &Key, to: &JsVal, f: f64, env: &JsVal, raw: &mut Callback, keep: bool) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-touch.keyTouch").unwrap_or_else(|| todo!("hand-touch.keyTouch"))
}

/// `meetPoints(c, U)`. Traces: 16 calls reaching 9 of the 9 blocks the corpus reaches (9 in all).
pub fn meet_points(c: &mut Char, u: &Upper) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-touch.meetPoints").unwrap_or_else(|| todo!("hand-touch.meetPoints"))
}

/// `toBody(T, p)`. Traces: 16 calls reaching 1 of the 1 blocks the corpus reaches (2 in all).
pub fn to_body(t: &JsVal, p: V3) -> Res<V3> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-touch.toBody").unwrap_or_else(|| todo!("hand-touch.toBody"))
}

/// `touchLog(c, f, aux)`. Traces: 14 calls reaching 8 of the 9 blocks the corpus reaches (10 in all).
pub fn touch_log(c: &Char, f: f64, aux: &mut Aux) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-touch.touchLog").unwrap_or_else(|| todo!("hand-touch.touchLog"))
}

/// `touchNotes(notes, aux)`. Traces: 14 calls reaching 6 of the 6 blocks the corpus reaches (6 in all).
pub fn touch_notes(notes: &Vec<String>, aux: &Aux) -> Res<Vec<String>> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-touch.touchNotes").unwrap_or_else(|| todo!("hand-touch.touchNotes"))
}

/// `touchReach(c, row, f, rawOf, entry)`. Traces: 16 calls reaching 3 of the 3 blocks the corpus reaches (8 in all).
pub fn touch_reach(c: &Char, row: &JsVal, f: f64, raw_of: &mut Callback, entry: &mut Callback) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("hand-touch.touchReach").unwrap_or_else(|| todo!("hand-touch.touchReach"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("handTouch", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut i: f64 = call.arg(1);
	let mut k: Key = call.arg(2);
	let mut h: HandU = call.arg(3);
	let mut f: f64 = call.arg(4);
	let mut raw_of = call.callback(5);
	let out = hand_touch(&c, i, &k, &mut h, f, &mut raw_of);
	call.put(3, &h);
	call.done(out)
	}),
	("keyTouch", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut i: f64 = call.arg(1);
	let mut k: Key = call.arg(2);
	let mut to: JsVal = call.arg(3);
	let mut f: f64 = call.arg(4);
	let mut env: JsVal = call.arg(5);
	let mut raw = call.callback(6);
	let mut keep: bool = call.arg(7);
	let out = key_touch(&c, i, &k, &to, f, &env, &mut raw, keep);
	call.done(out)
	}),
	("meetPoints", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut u: Upper = call.arg(1);
	let out = meet_points(&mut c, &u);
	call.put(0, &c);
	call.done(out)
	}),
	("toBody", |call: &mut Call| {
	let mut t: JsVal = call.arg(0);
	let mut p: V3 = call.arg(1);
	let out = to_body(&t, p);
	call.done(out)
	}),
	("touchLog", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut f: f64 = call.arg(1);
	let mut aux: Aux = call.arg(2);
	let out = touch_log(&c, f, &mut aux);
	call.put(2, &aux);
	call.done(out)
	}),
	("touchNotes", |call: &mut Call| {
	let mut notes: Vec<String> = call.arg(0);
	let mut aux: Aux = call.arg(1);
	let out = touch_notes(&notes, &aux);
	call.done(out)
	}),
	("touchReach", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut row: JsVal = call.arg(1);
	let mut f: f64 = call.arg(2);
	let mut raw_of = call.callback(3);
	let mut entry = call.callback(4);
	let out = touch_reach(&c, &row, f, &mut raw_of, &mut entry);
	call.done(out)
	}),
	]
}
