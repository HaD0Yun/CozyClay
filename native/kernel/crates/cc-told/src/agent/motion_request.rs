//! bin/agent/motion-request.mjs (45 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_request
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `requestOf({ words, wordsOf, note }, pictures, studio, before, body = false, kinds = false)`.
pub fn request_of(arg0: &JsVal, pictures: &JsVal, studio: &JsVal, before: &JsVal, body: &JsVal, kinds: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-request.requestOf")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("requestOf", |call: &mut Call| {
			let arg0: JsVal = call.arg(0);
			let pictures: JsVal = call.arg(1);
			let studio: JsVal = call.arg(2);
			let before: JsVal = call.arg(3);
			let body: JsVal = call.arg(4);
			let kinds: JsVal = call.arg(5);
			let result_ = request_of(&arg0, &pictures, &studio, &before, &body, &kinds);
			call.done(result_)
		}),
	]
}
