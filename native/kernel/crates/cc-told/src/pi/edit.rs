//! src/lowvis/pi/edit.mjs (75 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_edit
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `applyEdit(spec, edit, scene = null)`.
pub fn apply_edit(spec: &JsVal, edit: &JsVal, scene: &JsVal) -> Res<JsVal> {
	todo!("pi/edit.applyEdit")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("applyEdit", |call: &mut Call| {
			let spec: JsVal = call.arg(0);
			let edit: JsVal = call.arg(1);
			let scene: JsVal = call.arg(2);
			let result_ = apply_edit(&spec, &edit, &scene);
			call.done(result_)
		}),
	]
}
