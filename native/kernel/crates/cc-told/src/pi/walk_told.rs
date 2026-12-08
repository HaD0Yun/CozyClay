//! src/lowvis/pi/walk-told.mjs (69 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_walk_told
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `fastWalks(c, body, a, b, F, fps, seen, moving)`.
pub fn fast_walks(c: &JsVal, body: &JsVal, a: &JsVal, b: &JsVal, f: &JsVal, fps: &JsVal, seen: &JsVal, moving: &JsVal) -> Res<JsVal> {
	todo!("pi/walk-told.fastWalks")
}

/// `raisedTold(c, raised, a, b)`.
pub fn raised_told(c: &JsVal, raised: &JsVal, a: &JsVal, b: &JsVal) -> Res<JsVal> {
	todo!("pi/walk-told.raisedTold")
}

/// `topsOf(c, raised, a, b)`.
pub fn tops_of(c: &JsVal, raised: &JsVal, a: &JsVal, b: &JsVal) -> Res<JsVal> {
	todo!("pi/walk-told.topsOf")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("fastWalks", |call: &mut Call| {
			let c: JsVal = call.arg(0);
			let body: JsVal = call.arg(1);
			let a: JsVal = call.arg(2);
			let b: JsVal = call.arg(3);
			let f: JsVal = call.arg(4);
			let fps: JsVal = call.arg(5);
			let seen: JsVal = call.arg(6);
			let moving: JsVal = call.arg(7);
			let result_ = fast_walks(&c, &body, &a, &b, &f, &fps, &seen, &moving);
			call.done(result_)
		}),
		("raisedTold", |call: &mut Call| {
			let c: JsVal = call.arg(0);
			let raised: JsVal = call.arg(1);
			let a: JsVal = call.arg(2);
			let b: JsVal = call.arg(3);
			let result_ = raised_told(&c, &raised, &a, &b);
			call.done(result_)
		}),
		("topsOf", |call: &mut Call| {
			let c: JsVal = call.arg(0);
			let raised: JsVal = call.arg(1);
			let a: JsVal = call.arg(2);
			let b: JsVal = call.arg(3);
			let result_ = tops_of(&c, &raised, &a, &b);
			call.done(result_)
		}),
	]
}
