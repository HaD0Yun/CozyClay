//! src/lowvis/pi/load-rows.mjs (56 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_load_rows
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `loadRows(clip, aux)`.
pub fn load_rows(clip: &JsVal, aux: &JsVal) -> Res<JsVal> {
	todo!("pi/load-rows.loadRows")
}

/// `liftRows(aux)`.
pub fn lift_rows(aux: &JsVal) -> Res<JsVal> {
	todo!("pi/load-rows.liftRows")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("loadRows", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let result_ = load_rows(&clip, &aux);
			call.done(result_)
		}),
		("liftRows", |call: &mut Call| {
			let aux: JsVal = call.arg(0);
			let result_ = lift_rows(&aux);
			call.done(result_)
		}),
	]
}
