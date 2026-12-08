//! bin/agent/human-kernel-install.mjs (235 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_human_kernel_install
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Async in the JS (no trace; checked by the whole oracle): kernelEditor.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `drawnParts(row, { buildSculptGroup, objectParts, Group, material })`.
pub fn drawn_parts(row: &JsVal, arg1: &JsVal) -> Res<JsVal> {
	todo!("agent/human-kernel-install.drawnParts")
}

/// `drawnGroups(objects, S)`.
pub fn drawn_groups(objects: &JsVal, s: &JsVal) -> Res<JsVal> {
	todo!("agent/human-kernel-install.drawnGroups")
}

/// `kernelEditor({ document, ask, figure })` (async in the JS).
pub fn kernel_editor(arg0: &JsVal) -> Res<JsVal> {
	todo!("agent/human-kernel-install.kernelEditor")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("drawnParts", |call: &mut Call| {
			let row: JsVal = call.arg(0);
			let arg1: JsVal = call.arg(1);
			let result_ = drawn_parts(&row, &arg1);
			call.done(result_)
		}),
		("drawnGroups", |call: &mut Call| {
			let objects: JsVal = call.arg(0);
			let s: JsVal = call.arg(1);
			let result_ = drawn_groups(&objects, &s);
			call.done(result_)
		}),
	]
}
