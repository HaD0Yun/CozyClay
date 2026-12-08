//! src/lowvis/studio/parts.js (77 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_parts
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): MAX_PARTS.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `mergeParts(parts, max = MAX_PARTS)`.
pub fn merge_parts(parts: &JsVal, max: &JsVal) -> Res<JsVal> {
	todo!("studio/parts.mergeParts")
}

/// `propParts(parts, { size, own = true, yaw = 0 })`.
pub fn prop_parts(parts: &JsVal, arg1: &JsVal) -> Res<JsVal> {
	todo!("studio/parts.propParts")
}

/// `atCentre(parts, h)`.
pub fn at_centre(parts: &JsVal, h: &JsVal) -> Res<JsVal> {
	todo!("studio/parts.atCentre")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("mergeParts", |call: &mut Call| {
			let parts: JsVal = call.arg(0);
			let max: JsVal = call.arg(1);
			let result_ = merge_parts(&parts, &max);
			call.done(result_)
		}),
		("propParts", |call: &mut Call| {
			let parts: JsVal = call.arg(0);
			let arg1: JsVal = call.arg(1);
			let result_ = prop_parts(&parts, &arg1);
			call.done(result_)
		}),
		("atCentre", |call: &mut Call| {
			let parts: JsVal = call.arg(0);
			let h: JsVal = call.arg(1);
			let result_ = at_centre(&parts, &h);
			call.done(result_)
		}),
	]
}
