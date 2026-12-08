//! src/lowvis/pi/instances.mjs (37 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_instances
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `byAction(list, value, least)`.
pub fn by_action(list: &JsVal, value: &JsVal, least: &JsVal) -> Res<JsVal> {
	todo!("pi/instances.byAction")
}

/// `runsOf(values, gap = 1)`.
pub fn runs_of(values: &JsVal, gap: &JsVal) -> Res<JsVal> {
	todo!("pi/instances.runsOf")
}

/// `spanTag(r)`.
pub fn span_tag(r: &JsVal) -> Res<JsVal> {
	todo!("pi/instances.spanTag")
}

/// `overlaps(x, y)`.
pub fn overlaps(x: &JsVal, y: &JsVal) -> Res<JsVal> {
	todo!("pi/instances.overlaps")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("byAction", |call: &mut Call| {
			let list: JsVal = call.arg(0);
			let value: JsVal = call.arg(1);
			let least: JsVal = call.arg(2);
			let result_ = by_action(&list, &value, &least);
			call.done(result_)
		}),
		("runsOf", |call: &mut Call| {
			let values: JsVal = call.arg(0);
			let gap: JsVal = call.arg(1);
			let result_ = runs_of(&values, &gap);
			call.done(result_)
		}),
		("spanTag", |call: &mut Call| {
			let r: JsVal = call.arg(0);
			let result_ = span_tag(&r);
			call.done(result_)
		}),
		("overlaps", |call: &mut Call| {
			let x: JsVal = call.arg(0);
			let y: JsVal = call.arg(1);
			let result_ = overlaps(&x, &y);
			call.done(result_)
		}),
	]
}
