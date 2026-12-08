//! src/lowvis/jumps.js (57 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact lowvis_jumps
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): JUMP, RIDE_TURN.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `jumpsOf(at, F, min = 0, a = 0, b = F)`.
pub fn jumps_of(at: &JsVal, f: &JsVal, min: &JsVal, a: &JsVal, b: &JsVal) -> Res<JsVal> {
	todo!("lowvis/jumps.jumpsOf")
}

/// `groupJumps(tracks, F, min, told = () => true)`.
pub fn group_jumps(tracks: &JsVal, f: &JsVal, min: &JsVal, told: &JsVal) -> Res<JsVal> {
	todo!("lowvis/jumps.groupJumps")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("jumpsOf", |call: &mut Call| {
			let at: JsVal = call.arg(0);
			let f: JsVal = call.arg(1);
			let min: JsVal = call.arg(2);
			let a: JsVal = call.arg(3);
			let b: JsVal = call.arg(4);
			let result_ = jumps_of(&at, &f, &min, &a, &b);
			call.done(result_)
		}),
		("groupJumps", |call: &mut Call| {
			let tracks: JsVal = call.arg(0);
			let f: JsVal = call.arg(1);
			let min: JsVal = call.arg(2);
			let told: JsVal = call.arg(3);
			let result_ = group_jumps(&tracks, &f, &min, &told);
			call.done(result_)
		}),
	]
}
