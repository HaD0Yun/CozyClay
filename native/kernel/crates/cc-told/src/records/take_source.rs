//! src/domains/motion/take-source.js (62 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact records_take_source
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Covers only takeSource, normalizeTakeSource, the paths an install of a motion reaches.
//! Re-exports of the JS (the port uses the module that declares them): renderTakeEdit (from ../../motion3/take-edit.js).
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `takeSource(take, sceneObjects = [])`.
pub fn take_source(take: &JsVal, scene_objects: &JsVal) -> Res<JsVal> {
	todo!("records/take_source.takeSource")
}

/// `normalizeTakeSource(value)`.
pub fn normalize_take_source(value: &JsVal) -> Res<JsVal> {
	todo!("records/take_source.normalizeTakeSource")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("takeSource", |call: &mut Call| {
			let take: JsVal = call.arg(0);
			let scene_objects: JsVal = call.arg(1);
			let result_ = take_source(&take, &scene_objects);
			call.done(result_)
		}),
		("normalizeTakeSource", |call: &mut Call| {
			let value: JsVal = call.arg(0);
			let result_ = normalize_take_source(&value);
			call.done(result_)
		}),
	]
}
