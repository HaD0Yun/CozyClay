//! bin/agent/motion-sides.mjs (57 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_sides
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `sidesOf(clip, prop, rows)`.
pub fn sides_of(clip: &JsVal, prop: &JsVal, rows: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-sides.sidesOf")
}

/// `sideLine(label, sides)`.
pub fn side_line(label: &JsVal, sides: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-sides.sideLine")
}

/// `travelsOf(clip)`.
pub fn travels_of(clip: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-sides.travelsOf")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("sidesOf", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let prop: JsVal = call.arg(1);
			let rows: JsVal = call.arg(2);
			let result_ = sides_of(&clip, &prop, &rows);
			call.done(result_)
		}),
		("sideLine", |call: &mut Call| {
			let label: JsVal = call.arg(0);
			let sides: JsVal = call.arg(1);
			let result_ = side_line(&label, &sides);
			call.done(result_)
		}),
		("travelsOf", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let result_ = travels_of(&clip);
			call.done(result_)
		}),
	]
}
