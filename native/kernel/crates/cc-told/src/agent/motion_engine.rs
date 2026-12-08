//! bin/agent/motion-engine.mjs (40 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_engine
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): HIDDEN_ACTIONS.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `motionOff(env = process.env)`.
pub fn motion_off(env: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-engine.motionOff")
}

/// `motionEngine(env = process.env)`.
pub fn motion_engine(env: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-engine.motionEngine")
}

/// `motionWriter(env = process.env)`.
pub fn motion_writer(env: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-engine.motionWriter")
}

/// `motionDirect(env = process.env)`.
pub fn motion_direct(env: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-engine.motionDirect")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("motionOff", |call: &mut Call| {
			let env: JsVal = call.arg(0);
			let result_ = motion_off(&env);
			call.done(result_)
		}),
		("motionEngine", |call: &mut Call| {
			let env: JsVal = call.arg(0);
			let result_ = motion_engine(&env);
			call.done(result_)
		}),
		("motionWriter", |call: &mut Call| {
			let env: JsVal = call.arg(0);
			let result_ = motion_writer(&env);
			call.done(result_)
		}),
		("motionDirect", |call: &mut Call| {
			let env: JsVal = call.arg(0);
			let result_ = motion_direct(&env);
			call.done(result_)
		}),
	]
}
