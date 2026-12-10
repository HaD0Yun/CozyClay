//! native/kernel/crates/cc-motion/rigs/index.js (55 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact records_rigs
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Covers only skeletonFor, the paths an install of a motion reaches.
#![allow(unused_variables, clippy::all)]
use crate::studio::scene::jsx::*;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::{Res, Thrown};

/// skeletonFor(model): { model, names } of the X Bot (what a take's install reads of the skeleton), null for a model
/// with no shipped rig. The Y Bot's skeleton is not reached by a motion's install (its rig is TRACK_RIG) and is refused.
pub fn skeleton_for_v(model: &JsVal) -> Result<JsVal, Thrown> {
	match model.str() {
		Some("x-bot-tpose") => Ok(o(vec![("model", s("x-bot-tpose")), ("names", a(crate::studio::take::xbot().iter().map(|b| s(b.name.clone())).collect()))])),
		Some("y-bot-tpose") => Err(thrown("skeletonFor(\"y-bot-tpose\") is not ported: a motion's install reaches the X Bot only")),
		_ => Ok(NULL),
	}
}
/// `skeletonFor(model)`.
pub fn skeleton_for(model: &JsVal) -> Res<JsVal> {
	skeleton_for_v(model)
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("skeletonFor", |call: &mut Call| {
		let model: JsVal = call.arg(0);
		let result_ = skeleton_for(&model);
		call.done(result_)
	})]
}
