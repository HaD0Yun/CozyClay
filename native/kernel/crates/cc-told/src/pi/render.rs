//! src/lowvis/pi/render.mjs (271 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_render
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): VIEWS.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `encodePng(rgba, width, height)`.
pub fn encode_png(rgba: &JsVal, width: &JsVal, height: &JsVal) -> Res<JsVal> {
	todo!("pi/render.encodePng")
}

/// `drawSheet(clip, { frames, view = "three", focus, cols, cell = [384, 320], label, props = "solid" } = {})`.
pub fn draw_sheet(clip: &JsVal, arg1: &JsVal) -> Res<JsVal> {
	todo!("pi/render.drawSheet")
}

/// `stackSheets(sheets)`.
pub fn stack_sheets(sheets: &JsVal) -> Res<JsVal> {
	todo!("pi/render.stackSheets")
}

/// `renderSheet(clip, options)`.
pub fn render_sheet(clip: &JsVal, options: &JsVal) -> Res<JsVal> {
	todo!("pi/render.renderSheet")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("encodePng", |call: &mut Call| {
			let rgba: JsVal = call.arg(0);
			let width: JsVal = call.arg(1);
			let height: JsVal = call.arg(2);
			let result_ = encode_png(&rgba, &width, &height);
			call.done(result_)
		}),
		("drawSheet", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let arg1: JsVal = call.arg(1);
			let result_ = draw_sheet(&clip, &arg1);
			call.done(result_)
		}),
		("stackSheets", |call: &mut Call| {
			let sheets: JsVal = call.arg(0);
			let result_ = stack_sheets(&sheets);
			call.done(result_)
		}),
		("renderSheet", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let options: JsVal = call.arg(1);
			let result_ = render_sheet(&clip, &options);
			call.done(result_)
		}),
	]
}
