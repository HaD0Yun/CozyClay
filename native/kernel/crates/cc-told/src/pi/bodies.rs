//! src/lowvis/pi/bodies.mjs (258 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_bodies
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `bodyRows(clip, aux, { def, spec, look })`.
pub fn body_rows(clip: &JsVal, aux: &JsVal, arg2: &JsVal) -> Res<JsVal> {
	todo!("pi/bodies.bodyRows")
}

/// `bodyText(look)`.
pub fn body_text(look: &JsVal) -> Res<JsVal> {
	todo!("pi/bodies.bodyText")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("bodyRows", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let arg2: JsVal = call.arg(2);
			let result_ = body_rows(&clip, &aux, &arg2);
			call.done(result_)
		}),
		("bodyText", |call: &mut Call| {
			let look: JsVal = call.arg(0);
			let result_ = body_text(&look);
			call.done(result_)
		}),
	]
}
