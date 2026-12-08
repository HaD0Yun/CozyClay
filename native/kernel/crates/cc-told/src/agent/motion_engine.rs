//! bin/agent/motion-engine.mjs (40 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_engine
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): HIDDEN_ACTIONS.
#![allow(unused_variables, clippy::all)]
use crate::studio::scene::jsx::*;
use crate::studio::scene::local;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// The editor actions the Studio agent does not see while the lowvis engine is on.
pub const HIDDEN_ACTIONS: [&str; 19] = [
	"motion.compile", "motion.describe", "motion.report", "motion.keyObject", "motion.fill", "motion.primitive", "motion.qa",
	"character.setIkKey", "character.removeIkKey", "character.clearIkKeys", "objects.batch", "character.setPose", "ik.applyPose",
	"motion.rangePin.apply", "motion.rangePin.remove", "ik.setKey", "ik.removeKey", "ik.clearKeys", "ik.moveKey",
];

/// motionOff(env): the engine steps listed in COZYCLAY_MOTION_OFF; Err on any other name.
pub fn motion_off_of(env: &JsVal) -> Result<Vec<String>, JsErr> {
	let raw = env.get("COZYCLAY_MOTION_OFF");
	let text = if raw.is_nullish() { String::new() } else { js_string(raw) };
	let list: Vec<String> = text.split(',').map(|x| crate::studio::scene::js_trim(x).to_string()).filter(|x| !x.is_empty()).collect();
	let bad: Vec<&String> = list.iter().filter(|x| !local::OFF.contains(&x.as_str())).collect();
	if !bad.is_empty() {
		return Err(JsErr::new(format!("COZYCLAY_MOTION_OFF: want any of {}, got {}", local::OFF.join(", "), bad.iter().map(|x| x.as_str()).collect::<Vec<_>>().join(", "))));
	}
	let mut out: Vec<String> = Vec::new();
	for x in list {
		if !out.contains(&x) {
			out.push(x);
		}
	}
	Ok(out)
}
/// `motionOff(env = process.env)`.
pub fn motion_off(env: &JsVal) -> Res<JsVal> {
	let env = if env.is_nullish() { local::process_env() } else { env.clone() };
	motion_off_of(&env).map(|v| strs(&v)).map_err(Into::into)
}
/// `motionEngine(env = process.env)`.
pub fn motion_engine(env: &JsVal) -> Res<JsVal> {
	let env = if env.is_nullish() { local::process_env() } else { env.clone() };
	Ok(s(if local::old_motion_engine(&env) { "old" } else { "lowvis" }))
}
/// `motionWriter(env = process.env)`.
pub fn motion_writer(env: &JsVal) -> Res<JsVal> {
	let env = if env.is_nullish() { local::process_env() } else { env.clone() };
	let pick = |k: &str, d: &str| if truthy(env.get(k)) { env.get(k).clone() } else { s(d) };
	Ok(o(vec![("model", pick("COZYCLAY_MOTION_MODEL", "claude-opus-5-5")), ("effort", pick("COZYCLAY_MOTION_EFFORT", "medium"))]))
}
/// `motionDirect(env = process.env)`.
pub fn motion_direct(env: &JsVal) -> Res<JsVal> {
	let env = if env.is_nullish() { local::process_env() } else { env.clone() };
	Ok(b(env.get("COZYCLAY_MOTION_DIRECT").str() == Some("on")))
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
