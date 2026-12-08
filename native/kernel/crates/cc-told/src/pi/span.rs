//! src/lowvis/pi/span.mjs (85 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_span
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `clipDiff(before, after)`.
pub fn clip_diff(before: &JsVal, after: &JsVal) -> Res<JsVal> {
	todo!("pi/span.clipDiff")
}

/// `allSame(diff, a, b, named = [])`.
pub fn all_same(diff: &JsVal, a: &JsVal, b: &JsVal, named: &JsVal) -> Res<JsVal> {
	todo!("pi/span.allSame")
}

/// `spanText(diff, against = "the previous compile")`.
pub fn span_text(diff: &JsVal, against: &JsVal) -> Res<JsVal> {
	todo!("pi/span.spanText")
}

/// `specDiff(before, after)`.
pub fn spec_diff(before: &JsVal, after: &JsVal) -> Res<JsVal> {
	todo!("pi/span.specDiff")
}

/// `resentLines(held, sent)`.
pub fn resent_lines(held: &JsVal, sent: &JsVal) -> Res<JsVal> {
	todo!("pi/span.resentLines")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("clipDiff", |call: &mut Call| {
			let before: JsVal = call.arg(0);
			let after: JsVal = call.arg(1);
			let result_ = clip_diff(&before, &after);
			call.done(result_)
		}),
		("allSame", |call: &mut Call| {
			let diff: JsVal = call.arg(0);
			let a: JsVal = call.arg(1);
			let b: JsVal = call.arg(2);
			let named: JsVal = call.arg(3);
			let result_ = all_same(&diff, &a, &b, &named);
			call.done(result_)
		}),
		("spanText", |call: &mut Call| {
			let diff: JsVal = call.arg(0);
			let against: JsVal = call.arg(1);
			let result_ = span_text(&diff, &against);
			call.done(result_)
		}),
		("specDiff", |call: &mut Call| {
			let before: JsVal = call.arg(0);
			let after: JsVal = call.arg(1);
			let result_ = spec_diff(&before, &after);
			call.done(result_)
		}),
		("resentLines", |call: &mut Call| {
			let held: JsVal = call.arg(0);
			let sent: JsVal = call.arg(1);
			let result_ = resent_lines(&held, &sent);
			call.done(result_)
		}),
	]
}
