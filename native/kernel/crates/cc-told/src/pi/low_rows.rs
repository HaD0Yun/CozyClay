//! src/lowvis/pi/low-rows.mjs (60 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_low_rows
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `lowRows(clip, aux)`.
pub fn low_rows(clip: &JsVal, aux: &JsVal) -> Res<JsVal> {
	todo!("pi/low-rows.lowRows")
}

/// `besideRest(rows)`.
pub fn beside_rest(rows: &JsVal) -> Res<JsVal> {
	todo!("pi/low-rows.besideRest")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("lowRows", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let result_ = low_rows(&clip, &aux);
			call.done(result_)
		}),
		("besideRest", |call: &mut Call| {
			let rows: JsVal = call.arg(0);
			let result_ = beside_rest(&rows);
			call.done(result_)
		}),
	]
}
