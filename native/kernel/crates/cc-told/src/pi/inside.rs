//! src/lowvis/pi/inside.mjs (264 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_inside
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): LIMIT.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `insideRows(clip, aux, { def, spec, look })`.
pub fn inside_rows(clip: &JsVal, aux: &JsVal, arg2: &JsVal) -> Res<JsVal> {
	todo!("pi/inside.insideRows")
}

/// `insideText(look, fps = CLIP_FPS)`.
pub fn inside_text(look: &JsVal, fps: &JsVal) -> Res<JsVal> {
	todo!("pi/inside.insideText")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("insideRows", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let arg2: JsVal = call.arg(2);
			let result_ = inside_rows(&clip, &aux, &arg2);
			call.done(result_)
		}),
		("insideText", |call: &mut Call| {
			let look: JsVal = call.arg(0);
			let fps: JsVal = call.arg(1);
			let result_ = inside_text(&look, &fps);
			call.done(result_)
		}),
	]
}
