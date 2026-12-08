//! src/lowvis/pi/balance.mjs (195 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_balance
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): BALANCE, BALANCE_TEXT.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `withHeld(m, who, f, clip, aux, s)`.
pub fn with_held(m: &JsVal, who: &JsVal, f: &JsVal, clip: &JsVal, aux: &JsVal, s: &JsVal) -> Res<JsVal> {
	todo!("pi/balance.withHeld")
}

/// `balanceRows(clip, aux, spec, scene)`.
pub fn balance_rows(clip: &JsVal, aux: &JsVal, spec: &JsVal, scene: &JsVal) -> Res<JsVal> {
	todo!("pi/balance.balanceRows")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("withHeld", |call: &mut Call| {
			let m: JsVal = call.arg(0);
			let who: JsVal = call.arg(1);
			let f: JsVal = call.arg(2);
			let clip: JsVal = call.arg(3);
			let aux: JsVal = call.arg(4);
			let s: JsVal = call.arg(5);
			let result_ = with_held(&m, &who, &f, &clip, &aux, &s);
			call.done(result_)
		}),
		("balanceRows", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let spec: JsVal = call.arg(2);
			let scene: JsVal = call.arg(3);
			let result_ = balance_rows(&clip, &aux, &spec, &scene);
			call.done(result_)
		}),
	]
}
