//! src/lowvis/studio/line-objects.js (53 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_line_objects
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `lineSegments(l, F)`.
pub fn line_segments(l: &JsVal, f: &JsVal) -> Res<JsVal> {
	todo!("studio/line-objects.lineSegments")
}

/// `lineBoxes(l, f, min = 0)`.
pub fn line_boxes(l: &JsVal, f: &JsVal, min: &JsVal) -> Res<JsVal> {
	todo!("studio/line-objects.lineBoxes")
}

/// `studioLines(rows, lines)`.
pub fn studio_lines(rows: &JsVal, lines: &JsVal) -> Res<JsVal> {
	todo!("studio/line-objects.studioLines")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("lineSegments", |call: &mut Call| {
			let l: JsVal = call.arg(0);
			let f: JsVal = call.arg(1);
			let result_ = line_segments(&l, &f);
			call.done(result_)
		}),
		("lineBoxes", |call: &mut Call| {
			let l: JsVal = call.arg(0);
			let f: JsVal = call.arg(1);
			let min: JsVal = call.arg(2);
			let result_ = line_boxes(&l, &f, &min);
			call.done(result_)
		}),
		("studioLines", |call: &mut Call| {
			let rows: JsVal = call.arg(0);
			let lines: JsVal = call.arg(1);
			let result_ = studio_lines(&rows, &lines);
			call.done(result_)
		}),
	]
}
