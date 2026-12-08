//! bin/agent/human-kernel-motion.mjs (281 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_human_kernel_motion
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): KERNEL_SAYS, KERNEL_SAYS_INSTALLED.
//! Left to the host (not ported, PORT-told.md "Not ported"): kernelMotionOn, useKernelMotion, writerDeps.
//! Async in the JS (no trace; checked by the whole oracle): fulfilAsks.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `afterNote(env = process.env)`.
pub fn after_note(env: &JsVal) -> Res<JsVal> {
	todo!("agent/human-kernel-motion.afterNote")
}

/// `toldOf(answer)`.
pub fn told_of(answer: &JsVal) -> Res<JsVal> {
	todo!("agent/human-kernel-motion.toldOf")
}

/// `peopleOf(document, ids)`.
pub fn people_of(document: &JsVal, ids: &JsVal) -> Res<JsVal> {
	todo!("agent/human-kernel-motion.peopleOf")
}

/// `fulfilAsks({ kernel, session, words, figure, env = process.env, writer = null, memoryKey = null, signal = null, deps = null, onRun = () => {}, onAnswer = () => {} })` (async in the JS).
pub fn fulfil_asks(arg0: &JsVal) -> Res<JsVal> {
	todo!("agent/human-kernel-motion.fulfilAsks")
}

/// `framesSentence(frames)`.
pub fn frames_sentence(frames: &JsVal) -> Res<JsVal> {
	todo!("agent/human-kernel-motion.framesSentence")
}

/// `namesSentence(pairs)`.
pub fn names_sentence(pairs: &JsVal) -> Res<JsVal> {
	todo!("agent/human-kernel-motion.namesSentence")
}

/// `noteOf(ask, { timeline = null, names = [] } = {})`.
pub fn note_of(ask: &JsVal, arg1: &JsVal) -> Res<JsVal> {
	todo!("agent/human-kernel-motion.noteOf")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("afterNote", |call: &mut Call| {
			let env: JsVal = call.arg(0);
			let result_ = after_note(&env);
			call.done(result_)
		}),
		("toldOf", |call: &mut Call| {
			let answer: JsVal = call.arg(0);
			let result_ = told_of(&answer);
			call.done(result_)
		}),
		("peopleOf", |call: &mut Call| {
			let document: JsVal = call.arg(0);
			let ids: JsVal = call.arg(1);
			let result_ = people_of(&document, &ids);
			call.done(result_)
		}),
		("framesSentence", |call: &mut Call| {
			let frames: JsVal = call.arg(0);
			let result_ = frames_sentence(&frames);
			call.done(result_)
		}),
		("namesSentence", |call: &mut Call| {
			let pairs: JsVal = call.arg(0);
			let result_ = names_sentence(&pairs);
			call.done(result_)
		}),
		("noteOf", |call: &mut Call| {
			let ask: JsVal = call.arg(0);
			let arg1: JsVal = call.arg(1);
			let result_ = note_of(&ask, &arg1);
			call.done(result_)
		}),
	]
}
