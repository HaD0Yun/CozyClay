//! bin/agent/motion-kept.mjs (72 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_kept
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `keptTakes(read)`.
pub fn kept_takes(read: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-kept.keptTakes")
}

/// `keptMotion(kept, ids, prefer = null)`.
pub fn kept_motion(kept: &JsVal, ids: &JsVal, prefer: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-kept.keptMotion")
}

/// `attachedBefore({ kept = {}, bare = [] } = {})`.
pub fn attached_before(arg0: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-kept.attachedBefore")
}

/// `playingMotions(kept, ids)`.
pub fn playing_motions(kept: &JsVal, ids: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-kept.playingMotions")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("keptTakes", |call: &mut Call| {
			let read: JsVal = call.arg(0);
			let result_ = kept_takes(&read);
			call.done(result_)
		}),
		("keptMotion", |call: &mut Call| {
			let kept: JsVal = call.arg(0);
			let ids: JsVal = call.arg(1);
			let prefer: JsVal = call.arg(2);
			let result_ = kept_motion(&kept, &ids, &prefer);
			call.done(result_)
		}),
		("attachedBefore", |call: &mut Call| {
			let arg0: JsVal = call.arg(0);
			let result_ = attached_before(&arg0);
			call.done(result_)
		}),
		("playingMotions", |call: &mut Call| {
			let kept: JsVal = call.arg(0);
			let ids: JsVal = call.arg(1);
			let result_ = playing_motions(&kept, &ids);
			call.done(result_)
		}),
	]
}
