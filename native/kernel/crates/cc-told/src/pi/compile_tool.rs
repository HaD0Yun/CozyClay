//! src/lowvis/pi/compile-tool.mjs (261 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_compile_tool
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `boundaryFrames(spec, F, max = SHEET, from = 0, to = F - 1)`.
pub fn boundary_frames(spec: &JsVal, f: &JsVal, max: &JsVal, from: &JsVal, to: &JsVal) -> Res<JsVal> {
	todo!("pi/compile-tool.boundaryFrames")
}

/// `createCompileTool({ name, outDir = runFiles(name, { prune: true }).outDir, clipFile = runFiles(name).clipFile, variant = "base", off = [], bodies = {}, figure = figureOf(), kept = null, shapes = null, partsSaid = [] })`.
pub fn create_compile_tool(arg0: &JsVal) -> Res<JsVal> {
	todo!("pi/compile-tool.createCompileTool")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("boundaryFrames", |call: &mut Call| {
			let spec: JsVal = call.arg(0);
			let f: JsVal = call.arg(1);
			let max: JsVal = call.arg(2);
			let from: JsVal = call.arg(3);
			let to: JsVal = call.arg(4);
			let result_ = boundary_frames(&spec, &f, &max, &from, &to);
			call.done(result_)
		}),
		("createCompileTool", |call: &mut Call| {
			let arg0: JsVal = call.arg(0);
			let result_ = create_compile_tool(&arg0);
			call.done(result_)
		}),
	]
}
