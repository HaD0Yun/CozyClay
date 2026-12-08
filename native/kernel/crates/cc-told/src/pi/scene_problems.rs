//! src/lowvis/pi/scene-problems.mjs (52 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_scene_problems
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `problems(scene, spec, { turn = false, body = false, hollow = false, parts = false } = {})`.
pub fn problems(scene: &JsVal, spec: &JsVal, arg2: &JsVal) -> Res<JsVal> {
	todo!("pi/scene-problems.problems")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("problems", |call: &mut Call| {
			let scene: JsVal = call.arg(0);
			let spec: JsVal = call.arg(1);
			let arg2: JsVal = call.arg(2);
			let result_ = problems(&scene, &spec, &arg2);
			call.done(result_)
		}),
	]
}
