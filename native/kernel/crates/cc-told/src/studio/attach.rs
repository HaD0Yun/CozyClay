//! src/lowvis/studio/attach.js (98 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_attach
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): ATTACH_BONE_OF, STILL.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `eulerXYZ([x, y, z, w])`.
pub fn euler_xyz(arg0: &JsVal) -> Res<JsVal> {
	todo!("studio/attach.eulerXYZ")
}

/// `turnOnBone(c, bone, quat)`.
pub fn turn_on_bone(c: &JsVal, bone: &JsVal, quat: &JsVal) -> Res<JsVal> {
	todo!("studio/attach.turnOnBone")
}

/// `attachOf(clip, prop, poseAt)`.
pub fn attach_of(clip: &JsVal, prop: &JsVal, pose_at: &JsVal) -> Res<JsVal> {
	todo!("studio/attach.attachOf")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("eulerXYZ", |call: &mut Call| {
			let arg0: JsVal = call.arg(0);
			let result_ = euler_xyz(&arg0);
			call.done(result_)
		}),
		("turnOnBone", |call: &mut Call| {
			let c: JsVal = call.arg(0);
			let bone: JsVal = call.arg(1);
			let quat: JsVal = call.arg(2);
			let result_ = turn_on_bone(&c, &bone, &quat);
			call.done(result_)
		}),
		("attachOf", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let prop: JsVal = call.arg(1);
			let pose_at: JsVal = call.arg(2);
			let result_ = attach_of(&clip, &prop, &pose_at);
			call.done(result_)
		}),
	]
}
