//! src/lowvis/pi/offender.mjs (53 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_offender
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `compile(spec, def, name)`.
pub fn compile(spec: &JsVal, def: &JsVal, name: &JsVal) -> Res<JsVal> {
	todo!("pi/offender.compile")
}

/// `offender(spec, def, name, failed)`.
pub fn offender(spec: &JsVal, def: &JsVal, name: &JsVal, failed: &JsVal) -> Res<JsVal> {
	todo!("pi/offender.offender")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("compile", |call: &mut Call| {
			let spec: JsVal = call.arg(0);
			let def: JsVal = call.arg(1);
			let name: JsVal = call.arg(2);
			let result_ = compile(&spec, &def, &name);
			call.done(result_)
		}),
		("offender", |call: &mut Call| {
			let spec: JsVal = call.arg(0);
			let def: JsVal = call.arg(1);
			let name: JsVal = call.arg(2);
			let failed: JsVal = call.arg(3);
			let result_ = offender(&spec, &def, &name, &failed);
			call.done(result_)
		}),
	]
}
