//! src/lowvis/pi/manual-parts.mjs (35 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_manual_parts
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `partsUsed({ scene = null, spec = null, bodies = {}, feature = {} })`.
pub fn parts_used(arg0: &JsVal) -> Res<JsVal> {
	todo!("pi/manual-parts.partsUsed")
}

/// `partLines(names, variant, off)`.
pub fn part_lines(names: &JsVal, variant: &JsVal, off: &JsVal) -> Res<JsVal> {
	todo!("pi/manual-parts.partLines")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("partsUsed", |call: &mut Call| {
			let arg0: JsVal = call.arg(0);
			let result_ = parts_used(&arg0);
			call.done(result_)
		}),
		("partLines", |call: &mut Call| {
			let names: JsVal = call.arg(0);
			let variant: JsVal = call.arg(1);
			let off: JsVal = call.arg(2);
			let result_ = part_lines(&names, &variant, &off);
			call.done(result_)
		}),
	]
}
