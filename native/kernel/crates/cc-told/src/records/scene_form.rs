//! src/scene-form.js (25 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact records_scene_form
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Covers only lookForForm, the paths an install of a motion reaches.
#![allow(unused_variables, clippy::all)]
use crate::studio::scene::jsx::*;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// lookForForm(form): "slab" for the box form, else null.
pub fn look_for_form_v(form: &JsVal) -> JsVal {
	if form.str() == Some("box") { s("slab") } else { NULL }
}
/// normalizeCharacterLook(value).
pub fn normalize_character_look(v: &JsVal) -> JsVal {
	if v.str() == Some("slab") { s("slab") } else { NULL }
}
/// `lookForForm(form)`.
pub fn look_for_form(form: &JsVal) -> Res<JsVal> {
	Ok(look_for_form_v(form))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("lookForForm", |call: &mut Call| {
		let form: JsVal = call.arg(0);
		let result_ = look_for_form(&form);
		call.done(result_)
	})]
}
