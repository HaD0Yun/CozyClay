//! src/lowvis/studio/install.js (287 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_install
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): LOWVIS_ID.
//! Async in the JS (no trace; checked by the whole oracle): addStandIn, installClip.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `standInOf(prop)`.
pub fn stand_in_of(prop: &JsVal) -> Res<JsVal> {
	todo!("studio/install.standInOf")
}

/// `addStandIn(prop, run, motion = null)` (async in the JS).
pub fn add_stand_in(prop: &JsVal, run: &JsVal, motion: &JsVal) -> Res<JsVal> {
	todo!("studio/install.addStandIn")
}

/// `placeSetLater(before, id, known)`.
pub fn place_set_later(before: &JsVal, id: &JsVal, known: &JsVal) -> Res<JsVal> {
	todo!("studio/install.placeSetLater")
}

/// `installClip(clip, run, { label = "lowvis", remove = null, existing = null, turn: turned = false, drafted = null, body: look = 1, source = null } = {})` (async in the JS).
pub fn install_clip(clip: &JsVal, run: &JsVal, arg2: &JsVal) -> Res<JsVal> {
	todo!("studio/install.installClip")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("standInOf", |call: &mut Call| {
			let prop: JsVal = call.arg(0);
			let result_ = stand_in_of(&prop);
			call.done(result_)
		}),
		("placeSetLater", |call: &mut Call| {
			let before: JsVal = call.arg(0);
			let id: JsVal = call.arg(1);
			let known: JsVal = call.arg(2);
			let result_ = place_set_later(&before, &id, &known);
			call.done(result_)
		}),
	]
}
