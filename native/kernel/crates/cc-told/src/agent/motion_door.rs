//! bin/agent/motion-door.mjs (302 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_door
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Covers only answerOf (the answer of a motion); the tool's plumbing (background jobs, turns, drafts) is the page's and the host's.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `answerOf(done)`.
pub fn answer_of(done: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-door.answerOf")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("answerOf", |call: &mut Call| {
			let done: JsVal = call.arg(0);
			let result_ = answer_of(&done);
			call.done(result_)
		}),
	]
}
