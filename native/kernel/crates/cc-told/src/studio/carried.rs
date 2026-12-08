//! src/lowvis/studio/carried.js (42 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_carried
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `partSolids(look, joint)`.
pub fn part_solids(look: &JsVal, joint: &JsVal) -> Res<JsVal> {
	todo!("studio/carried.partSolids")
}

/// `posed(solids, c, joint, f)`.
pub fn posed(solids: &JsVal, c: &JsVal, joint: &JsVal, f: &JsVal) -> Res<JsVal> {
	todo!("studio/carried.posed")
}

/// `drawnPart(solids, c, joint, frames, local, turnOf)`.
pub fn drawn_part(solids: &JsVal, c: &JsVal, joint: &JsVal, frames: &JsVal, local: &JsVal, turn_of: &JsVal) -> Res<JsVal> {
	todo!("studio/carried.drawnPart")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("partSolids", |call: &mut Call| {
			let look: JsVal = call.arg(0);
			let joint: JsVal = call.arg(1);
			let result_ = part_solids(&look, &joint);
			call.done(result_)
		}),
		("posed", |call: &mut Call| {
			let solids: JsVal = call.arg(0);
			let c: JsVal = call.arg(1);
			let joint: JsVal = call.arg(2);
			let f: JsVal = call.arg(3);
			let result_ = posed(&solids, &c, &joint, &f);
			call.done(result_)
		}),
		("drawnPart", |call: &mut Call| {
			let solids: JsVal = call.arg(0);
			let c: JsVal = call.arg(1);
			let joint: JsVal = call.arg(2);
			let frames: JsVal = call.arg(3);
			let local: JsVal = call.arg(4);
			let turn_of: JsVal = call.arg(5);
			let result_ = drawn_part(&solids, &c, &joint, &frames, &local, &turn_of);
			call.done(result_)
		}),
	]
}
