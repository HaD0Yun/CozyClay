//! src/scene-form.js (25 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact records_scene_form
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Covers only lookForForm, the paths an install of a motion reaches.
//! Exported values of the JS (constants and tables the port defines here): SCENE_FORMS, DEFAULT_SCENE_FORM, SLAB_LOOK, CHARACTER_LOOKS.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `lookForForm(form)`.
pub fn look_for_form(form: &JsVal) -> Res<JsVal> {
	todo!("records/scene_form.lookForForm")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("lookForForm", |call: &mut Call| {
			let form: JsVal = call.arg(0);
			let result_ = look_for_form(&form);
			call.done(result_)
		}),
	]
}
