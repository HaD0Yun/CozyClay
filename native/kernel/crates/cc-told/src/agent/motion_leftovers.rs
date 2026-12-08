//! bin/agent/motion-leftovers.mjs (66 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_leftovers
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Async in the JS (no trace; checked by the whole oracle): oldStandIns.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `plainStandIn(row)`.
pub fn plain_stand_in(row: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-leftovers.plainStandIn")
}

/// `rememberLeft(scene, rows, ids)`.
pub fn remember_left(scene: &JsVal, rows: &JsVal, ids: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-leftovers.rememberLeft")
}

/// `leftoversOf(objects, { name, playing, used, scene })`.
pub fn leftovers_of(objects: &JsVal, arg1: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-leftovers.leftoversOf")
}

/// `oldStandIns({ now, run, name, done, scene })` (async in the JS).
pub fn old_stand_ins(arg0: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-leftovers.oldStandIns")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("plainStandIn", |call: &mut Call| {
			let row: JsVal = call.arg(0);
			let result_ = plain_stand_in(&row);
			call.done(result_)
		}),
		("rememberLeft", |call: &mut Call| {
			let scene: JsVal = call.arg(0);
			let rows: JsVal = call.arg(1);
			let ids: JsVal = call.arg(2);
			let result_ = remember_left(&scene, &rows, &ids);
			call.done(result_)
		}),
		("leftoversOf", |call: &mut Call| {
			let objects: JsVal = call.arg(0);
			let arg1: JsVal = call.arg(1);
			let result_ = leftovers_of(&objects, &arg1);
			call.done(result_)
		}),
	]
}
