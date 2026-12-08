//! src/lowvis/pi/placed.mjs (40 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_placed
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `placedText(n, scene, report, said = "")`.
pub fn placed_text(n: &JsVal, scene: &JsVal, report: &JsVal, said: &JsVal) -> Res<JsVal> {
	todo!("pi/placed.placedText")
}

/// `fieldsOf(words, reported, text)`.
pub fn fields_of(words: &JsVal, reported: &JsVal, text: &JsVal) -> Res<JsVal> {
	todo!("pi/placed.fieldsOf")
}

/// `reportTaken(report, seen, told, prevRows)`.
pub fn report_taken(report: &JsVal, seen: &JsVal, told: &JsVal, prev_rows: &JsVal) -> Res<JsVal> {
	todo!("pi/placed.reportTaken")
}

/// `hasMissingLine(text)`.
pub fn has_missing_line(text: &JsVal) -> Res<JsVal> {
	todo!("pi/placed.hasMissingLine")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("placedText", |call: &mut Call| {
			let n: JsVal = call.arg(0);
			let scene: JsVal = call.arg(1);
			let report: JsVal = call.arg(2);
			let said: JsVal = call.arg(3);
			let result_ = placed_text(&n, &scene, &report, &said);
			call.done(result_)
		}),
		("fieldsOf", |call: &mut Call| {
			let words: JsVal = call.arg(0);
			let reported: JsVal = call.arg(1);
			let text: JsVal = call.arg(2);
			let result_ = fields_of(&words, &reported, &text);
			call.done(result_)
		}),
		("reportTaken", |call: &mut Call| {
			let report: JsVal = call.arg(0);
			let seen: JsVal = call.arg(1);
			let told: JsVal = call.arg(2);
			let prev_rows: JsVal = call.arg(3);
			let result_ = report_taken(&report, &seen, &told, &prev_rows);
			call.done(result_)
		}),
		("hasMissingLine", |call: &mut Call| {
			let text: JsVal = call.arg(0);
			let result_ = has_missing_line(&text);
			call.done(result_)
		}),
	]
}
