//! engine-simple/ride.js (130 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion ride` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// `carriersOf(p)`. Traces: 16 calls reaching 11 of the 11 blocks the corpus reaches (11 in all).
pub fn carriers_of(p: &Prop) -> Res<Vec<String>> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("ride.carriersOf").unwrap_or_else(|| todo!("ride.carriersOf"))
}

/// `jointFrame(o, j, f, final)`. Traces: 16 calls reaching 8 of the 8 blocks the corpus reaches (8 in all).
pub fn joint_frame(o: &JsVal, j: f64, f: f64, final_: bool) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("ride.jointFrame").unwrap_or_else(|| todo!("ride.jointFrame"))
}

/// `moveRiders(props, f, byId, final)`. Traces: 16 calls reaching 45 of the 54 blocks the corpus reaches (56 in all).
pub fn move_riders(props: &mut Obj<Prop>, f: f64, by_id: &Obj<Char>, final_: bool) -> Res<()> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("ride.moveRiders").unwrap_or_else(|| todo!("ride.moveRiders"))
}

/// `propKey(p, f)`. Traces: 16 calls reaching 25 of the 31 blocks the corpus reaches (32 in all).
pub fn prop_key(p: &mut Prop, f: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("ride.propKey").unwrap_or_else(|| todo!("ride.propKey"))
}

/// `ridesOf(props, byId)`. Traces: 16 calls reaching 15 of the 15 blocks the corpus reaches (17 in all).
pub fn rides_of(props: &mut Obj<Prop>, by_id: &Obj<Char>) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("ride.ridesOf").unwrap_or_else(|| todo!("ride.ridesOf"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("carriersOf", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let result_ = carriers_of(&p);
	call.done(result_)
	}),
	("jointFrame", |call: &mut Call| {
	let mut o: JsVal = call.arg(0);
	let mut j: f64 = call.arg(1);
	let mut f: f64 = call.arg(2);
	let mut final_: bool = call.arg(3);
	let result_ = joint_frame(&o, j, f, final_);
	call.done(result_)
	}),
	("moveRiders", |call: &mut Call| {
	let mut props: Obj<Prop> = call.arg(0);
	let mut f: f64 = call.arg(1);
	let mut by_id: Obj<Char> = call.arg(2);
	let mut final_: bool = call.arg(3);
	let result_ = move_riders(&mut props, f, &by_id, final_);
	call.put(0, &props);
	call.done(result_)
	}),
	("propKey", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let mut f: f64 = call.arg(1);
	let result_ = prop_key(&mut p, f);
	call.put(0, &p);
	call.done(result_)
	}),
	("ridesOf", |call: &mut Call| {
	let mut props: Obj<Prop> = call.arg(0);
	let mut by_id: Obj<Char> = call.arg(1);
	let result_ = rides_of(&mut props, &by_id);
	call.put(0, &props);
	call.done(result_)
	}),
	]
}
