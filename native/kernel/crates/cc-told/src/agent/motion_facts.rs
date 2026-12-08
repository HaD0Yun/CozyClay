//! bin/agent/motion-facts.mjs (83 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_facts
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `factsOf({ clip, spec, told = [], ids = {} })`.
pub fn facts_of(arg0: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-facts.factsOf")
}

/// `factsAnswer(job, done = null, first = false)`.
pub fn facts_answer(job: &JsVal, done: &JsVal, first: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-facts.factsAnswer")
}

/// `stateOf(job)`.
pub fn state_of(job: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-facts.stateOf")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("factsOf", |call: &mut Call| {
			let arg0: JsVal = call.arg(0);
			let result_ = facts_of(&arg0);
			call.done(result_)
		}),
		("factsAnswer", |call: &mut Call| {
			let job: JsVal = call.arg(0);
			let done: JsVal = call.arg(1);
			let first: JsVal = call.arg(2);
			let result_ = facts_answer(&job, &done, &first);
			call.done(result_)
		}),
		("stateOf", |call: &mut Call| {
			let job: JsVal = call.arg(0);
			let result_ = state_of(&job);
			call.done(result_)
		}),
	]
}
