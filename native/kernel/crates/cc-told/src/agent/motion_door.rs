//! bin/agent/motion-door.mjs (302 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_door
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Covers only answerOf (the answer of a motion); the tool's plumbing (background jobs, turns, drafts) is the page's and the host's.
#![allow(unused_variables, clippy::all)]
use crate::studio::scene::jsx::*;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// answerOf(done): the motion tool's answer of a finished run (motion-door.mjs:42, the one function of it ported).
pub fn answer_of_v(done: &JsVal) -> JsVal {
	let mut ob = Ob::new().with("ok", b(true));
	if truthy(done.get("writer")) {
		ob.set("writer", done.get("writer").clone());
	}
	ob = ob
		.with("report", done.get("report").clone())
		.with("missing", done.get("missing").clone())
		.with("frames", done.get("frames").clone())
		.with("clipSeconds", done.get("clipSeconds").clone())
		.with("tookSeconds", done.get("tookSeconds").clone())
		.with("compiles", done.get("compiles").clone())
		.with("characters", done.get("characterIds").clone())
		.with("objects", done.get("objectIds").clone())
		.with("switched", done.get("switched").clone())
		.with("used", if done.get("used").is_nullish() { NULL } else { done.get("used").clone() });
	for k in ["lines", "carried", "attached", "propsSet", "earlierStandIns", "motionFit", "contacts", "sides", "gaps", "bodies", "bodiesSet", "kept", "keptNone", "notGiven"] {
		if truthy(done.get(k)) {
			ob.set(k, done.get(k).clone());
		}
	}
	if !matches!(done.get("installed"), JsVal::Undef) {
		ob.set("installed", done.get("installed").clone());
	}
	if truthy(done.get("undo")) {
		ob.set("undo", done.get("undo").clone());
	}
	if truthy(done.get("notInstalled")) {
		ob.set("notInstalled", done.get("notInstalled").clone());
	}
	ob.done()
}
/// `answerOf(done)`.
pub fn answer_of(done: &JsVal) -> Res<JsVal> {
	Ok(answer_of_v(done))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("answerOf", |call: &mut Call| {
		let done: JsVal = call.arg(0);
		let result_ = answer_of(&done);
		call.done(result_)
	})]
}
