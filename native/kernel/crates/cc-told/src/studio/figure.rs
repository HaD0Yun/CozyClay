//! src/lowvis/studio/figure.js (91 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_figure
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): FIGURE.
//! Left to the host (not ported, PORT-told.md "Not ported"): workerName, lookClash, launchValue.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `standingHeight(character = { model: LOOK_RIG }, drawn = FIGURE)`.
pub fn standing_height(character: &JsVal, drawn: &JsVal) -> Res<JsVal> {
	todo!("studio/figure.standingHeight")
}

/// `scaleRoom({ min, max }, model, look = LAUNCHED)`.
pub fn scale_room(arg0: &JsVal, model: &JsVal, look: &JsVal) -> Res<JsVal> {
	todo!("studio/figure.scaleRoom")
}

/// `carriedOver(row, stored, look = LAUNCHED)`.
pub fn carried_over(row: &JsVal, stored: &JsVal, look: &JsVal) -> Res<JsVal> {
	todo!("studio/figure.carriedOver")
}

/// `oldMotionEngine(env)`.
pub fn old_motion_engine(env: &JsVal) -> Res<JsVal> {
	todo!("studio/figure.oldMotionEngine")
}

/// `figureOf(env = globalThis.process?.env)`.
pub fn figure_of(env: &JsVal) -> Res<JsVal> {
	todo!("studio/figure.figureOf")
}

/// `lookBody(look = LAUNCHED)`.
pub fn look_body(look: &JsVal) -> Res<JsVal> {
	todo!("studio/figure.lookBody")
}

/// `bodyScale(character, look = LAUNCHED)`.
pub fn body_scale(character: &JsVal, look: &JsVal) -> Res<JsVal> {
	todo!("studio/figure.bodyScale")
}

/// `scaleOf(size, body = 1)`.
pub fn scale_of(size: &JsVal, body: &JsVal) -> Res<JsVal> {
	todo!("studio/figure.scaleOf")
}

/// `takeScaleOf(source, model, look = LAUNCHED)`.
pub fn take_scale_of(source: &JsVal, model: &JsVal, look: &JsVal) -> Res<JsVal> {
	todo!("studio/figure.takeScaleOf")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("standingHeight", |call: &mut Call| {
			let character: JsVal = call.arg(0);
			let drawn: JsVal = call.arg(1);
			let result_ = standing_height(&character, &drawn);
			call.done(result_)
		}),
		("scaleRoom", |call: &mut Call| {
			let arg0: JsVal = call.arg(0);
			let model: JsVal = call.arg(1);
			let look: JsVal = call.arg(2);
			let result_ = scale_room(&arg0, &model, &look);
			call.done(result_)
		}),
		("carriedOver", |call: &mut Call| {
			let row: JsVal = call.arg(0);
			let stored: JsVal = call.arg(1);
			let look: JsVal = call.arg(2);
			let result_ = carried_over(&row, &stored, &look);
			call.done(result_)
		}),
		("oldMotionEngine", |call: &mut Call| {
			let env: JsVal = call.arg(0);
			let result_ = old_motion_engine(&env);
			call.done(result_)
		}),
		("figureOf", |call: &mut Call| {
			let env: JsVal = call.arg(0);
			let result_ = figure_of(&env);
			call.done(result_)
		}),
		("lookBody", |call: &mut Call| {
			let look: JsVal = call.arg(0);
			let result_ = look_body(&look);
			call.done(result_)
		}),
		("bodyScale", |call: &mut Call| {
			let character: JsVal = call.arg(0);
			let look: JsVal = call.arg(1);
			let result_ = body_scale(&character, &look);
			call.done(result_)
		}),
		("scaleOf", |call: &mut Call| {
			let size: JsVal = call.arg(0);
			let body: JsVal = call.arg(1);
			let result_ = scale_of(&size, &body);
			call.done(result_)
		}),
		("takeScaleOf", |call: &mut Call| {
			let source: JsVal = call.arg(0);
			let model: JsVal = call.arg(1);
			let look: JsVal = call.arg(2);
			let result_ = take_scale_of(&source, &model, &look);
			call.done(result_)
		}),
	]
}
