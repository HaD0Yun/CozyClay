//! bin/agent/motion-run.mjs (308 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_run
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Async in the JS (no trace; checked by the whole oracle): runMotion.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `beforeOf(entry, studio)`.
pub fn before_of(entry: &JsVal, studio: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-run.beforeOf")
}

/// `runMotion({ words = null, wordsOf = "turn", note = null, images = [], memoryKey, hub, workspaceHandle, invoke, signal = null, env = process.env, onCompile = () => {}, onScene = () => {}, changed = () => [], onBodies = () => {}, exclusive = install => install(), drafting = null, onDraft = () => {}, onFacts = () => {}, inbox = null, writer = null, studioEdits = null, deps = null })` (async in the JS).
pub fn run_motion(arg0: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-run.runMotion")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("beforeOf", |call: &mut Call| {
			let entry: JsVal = call.arg(0);
			let studio: JsVal = call.arg(1);
			let result_ = before_of(&entry, &studio);
			call.done(result_)
		}),
	]
}
