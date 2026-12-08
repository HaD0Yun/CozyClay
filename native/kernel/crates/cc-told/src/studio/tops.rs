//! src/lowvis/studio/tops.js (130 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_tops
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Left to the host (not ported, PORT-told.md "Not ported"): drawn.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `objectTops(root, { grid = 9, band = 0.03, minArea = 0.02, max = 6 } = {})`.
pub fn object_tops(root: &JsVal, arg1: &JsVal) -> Res<JsVal> {
	todo!("studio/tops.objectTops")
}

/// `objectParts(root, max = MAX_PARTS)`.
pub fn object_parts(root: &JsVal, max: &JsVal) -> Res<JsVal> {
	todo!("studio/tops.objectParts")
}

/// `withTops(describe, sceneOf)`.
pub fn with_tops(describe: &JsVal, scene_of: &JsVal) -> Res<JsVal> {
	todo!("studio/tops.withTops")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("objectTops", |call: &mut Call| {
			let root: JsVal = call.arg(0);
			let arg1: JsVal = call.arg(1);
			let result_ = object_tops(&root, &arg1);
			call.done(result_)
		}),
		("objectParts", |call: &mut Call| {
			let root: JsVal = call.arg(0);
			let max: JsVal = call.arg(1);
			let result_ = object_parts(&root, &max);
			call.done(result_)
		}),
		("withTops", |call: &mut Call| {
			let describe: JsVal = call.arg(0);
			let scene_of: JsVal = call.arg(1);
			let result_ = with_tops(&describe, &scene_of);
			call.done(result_)
		}),
	]
}
