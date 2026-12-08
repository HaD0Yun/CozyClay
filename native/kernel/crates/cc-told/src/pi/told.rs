//! src/lowvis/pi/told.mjs (153 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_told
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `toldRows(rows, feature, said = new Map(), frames = PER)`.
pub fn told_rows(rows: &JsVal, feature: &JsVal, said: &JsVal, frames: &JsVal) -> Res<JsVal> {
	todo!("pi/told.toldRows")
}

/// `streakOf(told, before)`.
pub fn streak_of(told: &JsVal, before: &JsVal) -> Res<JsVal> {
	todo!("pi/told.streakOf")
}

/// `checkLines(told, prevTold, counts, at = {})`.
pub fn check_lines(told: &JsVal, prev_told: &JsVal, counts: &JsVal, at: &JsVal) -> Res<JsVal> {
	todo!("pi/told.checkLines")
}

/// `rowBound(F = PER)`.
pub fn row_bound(f: &JsVal) -> Res<JsVal> {
	todo!("pi/told.rowBound")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("toldRows", |call: &mut Call| {
			let rows: JsVal = call.arg(0);
			let feature: JsVal = call.arg(1);
			let said: JsVal = call.arg(2);
			let frames: JsVal = call.arg(3);
			let result_ = told_rows(&rows, &feature, &said, &frames);
			call.done(result_)
		}),
		("streakOf", |call: &mut Call| {
			let told: JsVal = call.arg(0);
			let before: JsVal = call.arg(1);
			let result_ = streak_of(&told, &before);
			call.done(result_)
		}),
		("checkLines", |call: &mut Call| {
			let told: JsVal = call.arg(0);
			let prev_told: JsVal = call.arg(1);
			let counts: JsVal = call.arg(2);
			let at: JsVal = call.arg(3);
			let result_ = check_lines(&told, &prev_told, &counts, &at);
			call.done(result_)
		}),
		("rowBound", |call: &mut Call| {
			let f: JsVal = call.arg(0);
			let result_ = row_bound(&f);
			call.done(result_)
		}),
	]
}
