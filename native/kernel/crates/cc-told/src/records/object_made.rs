//! src/object-made.js (137 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact records_object_made
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Covers only madeArgs, the paths an install of a motion reaches.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `madeArgs(args)`.
pub fn made_args(args: &JsVal) -> Res<JsVal> {
	todo!("records/object_made.madeArgs")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("madeArgs", |call: &mut Call| {
			let args: JsVal = call.arg(0);
			let result_ = made_args(&args);
			call.done(result_)
		}),
	]
}
