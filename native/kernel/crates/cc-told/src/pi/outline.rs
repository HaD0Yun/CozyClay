//! src/lowvis/pi/outline.mjs (39 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_outline
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `propEdges(cell, cam, it, color, width)`.
pub fn prop_edges(cell: &JsVal, cam: &JsVal, it: &JsVal, color: &JsVal, width: &JsVal) -> Res<JsVal> {
	todo!("pi/outline.propEdges")
}

/// `jointPoints(clip, frames, focus)`.
pub fn joint_points(clip: &JsVal, frames: &JsVal, focus: &JsVal) -> Res<JsVal> {
	todo!("pi/outline.jointPoints")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("propEdges", |call: &mut Call| {
			let cell: JsVal = call.arg(0);
			let cam: JsVal = call.arg(1);
			let it: JsVal = call.arg(2);
			let color: JsVal = call.arg(3);
			let width: JsVal = call.arg(4);
			let result_ = prop_edges(&cell, &cam, &it, &color, &width);
			call.done(result_)
		}),
		("jointPoints", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let frames: JsVal = call.arg(1);
			let focus: JsVal = call.arg(2);
			let result_ = joint_points(&clip, &frames, &focus);
			call.done(result_)
		}),
	]
}
