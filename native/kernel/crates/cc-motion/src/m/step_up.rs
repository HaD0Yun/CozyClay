//! engine-simple/step-up.js (202 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion step_up` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
/// A Set in the JS (membership is what it is read for).
pub const FOOTED: [&str; 6] = ["idle", "walk", "run", "push", "turn", "stand"];
pub const STEP_MOST: f64 = 0.49;

/// `levelAt(terrain, p, level, skip)`. Traces: 16 calls reaching 3 of the 3 blocks the corpus reaches (3 in all).
pub fn level_at(terrain: &mut Callback, p: &Vec<f64>, level: f64, skip: &JsVal) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("step-up.levelAt").unwrap_or_else(|| todo!("step-up.levelAt"))
}

/// `levelNow(out, mode, terrain, lift, skip)`. Traces: 16 calls reaching 3 of the 3 blocks the corpus reaches (3 in all).
pub fn level_now(out: &JsVal, mode: &Vec<f64>, terrain: &mut Callback, lift: &JsVal, skip: &Vec<String>) -> Res<f64> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("step-up.levelNow").unwrap_or_else(|| todo!("step-up.levelNow"))
}

/// `seatAhead(list, F, props)`. Traces: 16 calls reaching 16 of the 16 blocks the corpus reaches (16 in all).
pub fn seat_ahead(list: &JsVal, f: f64, props: &Obj<Prop>) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("step-up.seatAhead").unwrap_or_else(|| todo!("step-up.seatAhead"))
}

/// `standOnTops(out, mode, terrain, lift, skip, drawn)`. Traces: 16 calls reaching 155 of the 192 blocks the corpus reaches (193 in all).
pub fn stand_on_tops(out: &mut JsVal, mode: &Vec<f64>, terrain: &JsVal, lift: &JsVal, skip: &Vec<String>, drawn: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("step-up.standOnTops").unwrap_or_else(|| todo!("step-up.standOnTops"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("levelAt", |call: &mut Call| {
	let mut terrain = call.callback(0);
	let mut p: Vec<f64> = call.arg(1);
	let mut level: f64 = call.arg(2);
	let mut skip: JsVal = call.arg(3);
	let result_ = level_at(&mut terrain, &p, level, &skip);
	call.done(result_)
	}),
	("levelNow", |call: &mut Call| {
	let mut out: JsVal = call.arg(0);
	let mut mode: Vec<f64> = call.arg(1);
	let mut terrain = call.callback(2);
	let mut lift: JsVal = call.arg(3);
	let mut skip: Vec<String> = call.arg(4);
	let result_ = level_now(&out, &mode, &mut terrain, &lift, &skip);
	call.done(result_)
	}),
	("seatAhead", |call: &mut Call| {
	let mut list: JsVal = call.arg(0);
	let mut f: f64 = call.arg(1);
	let mut props: Obj<Prop> = call.arg(2);
	let result_ = seat_ahead(&list, f, &props);
	call.done(result_)
	}),
	("standOnTops", |call: &mut Call| {
	let mut out: JsVal = call.arg(0);
	let mut mode: Vec<f64> = call.arg(1);
	let mut terrain: JsVal = call.arg(2);
	let mut lift: JsVal = call.arg(3);
	let mut skip: Vec<String> = call.arg(4);
	let mut drawn: JsVal = call.arg(5);
	let result_ = stand_on_tops(&mut out, &mode, &terrain, &lift, &skip, &drawn);
	call.put(0, &out);
	call.done(result_)
	}),
	]
}
