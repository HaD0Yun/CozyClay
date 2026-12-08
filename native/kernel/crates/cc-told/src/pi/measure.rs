//! src/lowvis/pi/measure.mjs (302 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_measure
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Re-exports of the JS (the port uses the module that declares them): bodyText (from ./bodies.mjs); airLines (from ../engine-simple/air-told.js).
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `measure(clip, aux, { stretch = 0, inside = null, spec = null } = {})`.
pub fn measure(clip: &JsVal, aux: &JsVal, arg2: &JsVal) -> Res<JsVal> {
	todo!("pi/measure.measure")
}

/// `checkValue(key, c)`.
pub fn check_value(key: &JsVal, c: &JsVal) -> Res<JsVal> {
	todo!("pi/measure.checkValue")
}

/// `travel(clip, aux, spec)`.
pub fn travel(clip: &JsVal, aux: &JsVal, spec: &JsVal) -> Res<JsVal> {
	todo!("pi/measure.travel")
}

/// `badness(row)`.
pub fn badness(row: &JsVal) -> Res<JsVal> {
	todo!("pi/measure.badness")
}

/// `isSpike(row)`.
pub fn is_spike(row: &JsVal) -> Res<JsVal> {
	todo!("pi/measure.isSpike")
}

/// `rowId(r)`.
pub fn row_id(r: &JsVal) -> Res<JsVal> {
	todo!("pi/measure.rowId")
}

/// `inARow(rows, before)`.
pub fn in_a_row(rows: &JsVal, before: &JsVal) -> Res<JsVal> {
	todo!("pi/measure.inARow")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("measure", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let arg2: JsVal = call.arg(2);
			let result_ = measure(&clip, &aux, &arg2);
			call.done(result_)
		}),
		("checkValue", |call: &mut Call| {
			let key: JsVal = call.arg(0);
			let c: JsVal = call.arg(1);
			let result_ = check_value(&key, &c);
			call.done(result_)
		}),
		("travel", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let spec: JsVal = call.arg(2);
			let result_ = travel(&clip, &aux, &spec);
			call.done(result_)
		}),
		("badness", |call: &mut Call| {
			let row: JsVal = call.arg(0);
			let result_ = badness(&row);
			call.done(result_)
		}),
		("isSpike", |call: &mut Call| {
			let row: JsVal = call.arg(0);
			let result_ = is_spike(&row);
			call.done(result_)
		}),
		("rowId", |call: &mut Call| {
			let r: JsVal = call.arg(0);
			let result_ = row_id(&r);
			call.done(result_)
		}),
		("inARow", |call: &mut Call| {
			let rows: JsVal = call.arg(0);
			let before: JsVal = call.arg(1);
			let result_ = in_a_row(&rows, &before);
			call.done(result_)
		}),
	]
}
