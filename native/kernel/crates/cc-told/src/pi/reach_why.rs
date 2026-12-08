//! src/lowvis/pi/reach-why.mjs (65 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_reach_why
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `reachWhy(list, f, slot, s = 1)`.
pub fn reach_why(list: &JsVal, f: &JsVal, slot: &JsVal, s: &JsVal) -> Res<JsVal> {
	todo!("pi/reach-why.reachWhy")
}

/// `settledBy(list, k, slot, s = 1)`.
pub fn settled_by(list: &JsVal, k: &JsVal, slot: &JsVal, s: &JsVal) -> Res<JsVal> {
	todo!("pi/reach-why.settledBy")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("reachWhy", |call: &mut Call| {
			let list: JsVal = call.arg(0);
			let f: JsVal = call.arg(1);
			let slot: JsVal = call.arg(2);
			let s: JsVal = call.arg(3);
			let result_ = reach_why(&list, &f, &slot, &s);
			call.done(result_)
		}),
		("settledBy", |call: &mut Call| {
			let list: JsVal = call.arg(0);
			let k: JsVal = call.arg(1);
			let slot: JsVal = call.arg(2);
			let s: JsVal = call.arg(3);
			let result_ = settled_by(&list, &k, &slot, &s);
			call.done(result_)
		}),
	]
}
