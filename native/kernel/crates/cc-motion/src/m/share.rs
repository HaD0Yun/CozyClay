//! engine-simple/share.js (239 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion share` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `afterFirstPass(props, chars, f)`. Traces: 16 calls reaching 10 of the 10 blocks the corpus reaches (15 in all).
pub fn after_first_pass(props: &mut Obj<Prop>, chars: &mut JsVal, f: f64) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("share.afterFirstPass").unwrap_or_else(|| todo!("share.afterFirstPass"))
}

/// `onPlaces(props, c, U, f, toBody)`. Traces: 16 calls reaching 2 of the 2 blocks the corpus reaches (3 in all).
pub fn on_places(props: &Obj<Prop>, c: &Char, u: &Upper, f: f64, to_body: &mut Callback) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("share.onPlaces").unwrap_or_else(|| todo!("share.onPlaces"))
}

/// `onPoint(props, to, final)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn on_point(props: &Obj<Prop>, to: &JsVal, final_: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("share.onPoint").unwrap_or_else(|| todo!("share.onPoint"))
}

/// `otherPoint(byId, to, f, final)`. No trace: called only inside its module (checked through its callers' traces) or by no corpus pair.
pub fn other_point(by_id: &Obj<Char>, to: &JsVal, f: &JsVal, final_: &JsVal) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("share.otherPoint").unwrap_or_else(|| todo!("share.otherPoint"))
}

/// `otherReach(c, row, byId, props, f, toBody, entry)`. Traces: 16 calls reaching 5 of the 5 blocks the corpus reaches (18 in all).
pub fn other_reach(c: &Char, row: &JsVal, by_id: &Obj<Char>, props: &Obj<Prop>, f: f64, to_body: &mut Callback, entry: &mut Callback) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("share.otherReach").unwrap_or_else(|| todo!("share.otherReach"))
}

/// `placed(list, p, c, e, f, why)`. Traces: 3 calls reaching 1 of the 1 blocks the corpus reaches (6 in all).
pub fn placed(list: &mut Vec<f64>, p: &Prop, c: &Char, e: &JsVal, f: f64, why: &Vec<f64>) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("share.placed").unwrap_or_else(|| todo!("share.placed"))
}

/// `shareEvent(p, c, e, f, byId)`. Traces: 15 calls reaching 9 of the 9 blocks the corpus reaches (18 in all).
pub fn share_event(p: &mut Prop, c: &Char, e: &JsVal, f: f64, by_id: &Obj<Char>) -> Res<bool> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("share.shareEvent").unwrap_or_else(|| todo!("share.shareEvent"))
}

/// `startFrame(props, f, byId)`. Traces: 16 calls reaching 2 of the 2 blocks the corpus reaches (2 in all).
pub fn start_frame(props: &mut Obj<Prop>, f: f64, by_id: &Obj<Char>) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("share.startFrame").unwrap_or_else(|| todo!("share.startFrame"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("afterFirstPass", |call: &mut Call| {
	let mut props: Obj<Prop> = call.arg(0);
	let mut chars: JsVal = call.arg(1);
	let mut f: f64 = call.arg(2);
	let out = after_first_pass(&mut props, &mut chars, f);
	call.put(0, &props);
	call.put(1, &chars);
	call.done(out)
	}),
	("onPlaces", |call: &mut Call| {
	let mut props: Obj<Prop> = call.arg(0);
	let mut c: Char = call.arg(1);
	let mut u: Upper = call.arg(2);
	let mut f: f64 = call.arg(3);
	let mut to_body = call.callback(4);
	let out = on_places(&props, &c, &u, f, &mut to_body);
	call.done(out)
	}),
	("otherReach", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut row: JsVal = call.arg(1);
	let mut by_id: Obj<Char> = call.arg(2);
	let mut props: Obj<Prop> = call.arg(3);
	let mut f: f64 = call.arg(4);
	let mut to_body = call.callback(5);
	let mut entry = call.callback(6);
	let out = other_reach(&c, &row, &by_id, &props, f, &mut to_body, &mut entry);
	call.done(out)
	}),
	("placed", |call: &mut Call| {
	let mut list: Vec<f64> = call.arg(0);
	let mut p: Prop = call.arg(1);
	let mut c: Char = call.arg(2);
	let mut e: JsVal = call.arg(3);
	let mut f: f64 = call.arg(4);
	let mut why: Vec<f64> = call.arg(5);
	let out = placed(&mut list, &p, &c, &e, f, &why);
	call.put(0, &list);
	call.done(out)
	}),
	("shareEvent", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let mut c: Char = call.arg(1);
	let mut e: JsVal = call.arg(2);
	let mut f: f64 = call.arg(3);
	let mut by_id: Obj<Char> = call.arg(4);
	let out = share_event(&mut p, &c, &e, f, &by_id);
	call.put(0, &p);
	call.done(out)
	}),
	("startFrame", |call: &mut Call| {
	let mut props: Obj<Prop> = call.arg(0);
	let mut f: f64 = call.arg(1);
	let mut by_id: Obj<Char> = call.arg(2);
	let out = start_frame(&mut props, f, &by_id);
	call.put(0, &props);
	call.done(out)
	}),
	]
}
