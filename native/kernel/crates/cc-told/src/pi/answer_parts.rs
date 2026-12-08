//! src/lowvis/pi/answer-parts.mjs (35 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_answer_parts
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `stateTable(clip, frames)`.
pub fn state_table(clip: &JsVal, frames: &JsVal) -> Res<JsVal> {
	todo!("pi/answer-parts.stateTable")
}

/// `spikes(rows, F)`.
pub fn spikes(rows: &JsVal, f: &JsVal) -> Res<JsVal> {
	todo!("pi/answer-parts.spikes")
}

/// `travelLines(clip, aux, spec)`.
pub fn travel_lines(clip: &JsVal, aux: &JsVal, spec: &JsVal) -> Res<JsVal> {
	todo!("pi/answer-parts.travelLines")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("stateTable", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let frames: JsVal = call.arg(1);
			let result_ = state_table(&clip, &frames);
			call.done(result_)
		}),
		("spikes", |call: &mut Call| {
			let rows: JsVal = call.arg(0);
			let f: JsVal = call.arg(1);
			let result_ = spikes(&rows, &f);
			call.done(result_)
		}),
		("travelLines", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let spec: JsVal = call.arg(2);
			let result_ = travel_lines(&clip, &aux, &spec);
			call.done(result_)
		}),
	]
}
