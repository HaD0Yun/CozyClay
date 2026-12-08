//! bin/agent/motion-left.mjs (17 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_left
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `leftOf(record)`.
pub fn left_of(record: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-left.leftOf")
}

/// `leftText(left)`.
pub fn left_text(left: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-left.leftText")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("leftOf", |call: &mut Call| {
			let record: JsVal = call.arg(0);
			let result_ = left_of(&record);
			call.done(result_)
		}),
		("leftText", |call: &mut Call| {
			let left: JsVal = call.arg(0);
			let result_ = left_text(&left);
			call.done(result_)
		}),
	]
}
