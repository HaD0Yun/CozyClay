//! src/lowvis/pi/prompt.mjs (187 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_prompt
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): OFF, BODY_SCALE, VARIANTS.
//! Left to the host (not ported, PORT-told.md "Not ported"): specFormat, systemPrompt, sectionsOf.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `features(variant = "base", off = [])`.
pub fn features(variant: &JsVal, off: &JsVal) -> Res<JsVal> {
	todo!("pi/prompt.features")
}

/// `manualPart(name, variant = "base", off = [])`.
pub fn manual_part(name: &JsVal, variant: &JsVal, off: &JsVal) -> Res<JsVal> {
	todo!("pi/prompt.manualPart")
}

/// `seenFrames(fps = CLIP_FPS)`.
pub fn seen_frames(fps: &JsVal) -> Res<JsVal> {
	todo!("pi/prompt.seenFrames")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("features", |call: &mut Call| {
			let variant: JsVal = call.arg(0);
			let off: JsVal = call.arg(1);
			let result_ = features(&variant, &off);
			call.done(result_)
		}),
		("manualPart", |call: &mut Call| {
			let name: JsVal = call.arg(0);
			let variant: JsVal = call.arg(1);
			let off: JsVal = call.arg(2);
			let result_ = manual_part(&name, &variant, &off);
			call.done(result_)
		}),
		("seenFrames", |call: &mut Call| {
			let fps: JsVal = call.arg(0);
			let result_ = seen_frames(&fps);
			call.done(result_)
		}),
	]
}
