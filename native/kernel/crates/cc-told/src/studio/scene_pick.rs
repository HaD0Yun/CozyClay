//! src/lowvis/studio/scene-pick.js (37 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_scene_pick
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `namer(texts)`.
pub fn namer(texts: &JsVal) -> Res<JsVal> {
	todo!("studio/scene-pick.namer")
}

/// `choose(candidates, { first, characters, max })`.
pub fn choose(candidates: &JsVal, arg1: &JsVal) -> Res<JsVal> {
	todo!("studio/scene-pick.choose")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("namer", |call: &mut Call| {
			let texts: JsVal = call.arg(0);
			let result_ = namer(&texts);
			call.done(result_)
		}),
		("choose", |call: &mut Call| {
			let candidates: JsVal = call.arg(0);
			let arg1: JsVal = call.arg(1);
			let result_ = choose(&candidates, &arg1);
			call.done(result_)
		}),
	]
}
