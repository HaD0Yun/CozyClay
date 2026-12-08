//! bin/agent/motion-fit.mjs (271 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_fit
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Async in the JS (no trace; checked by the whole oracle): installFit.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `rememberBoxes(key, scene, placed = {}, floor = [], motion = null)`.
pub fn remember_boxes(key: &JsVal, scene: &JsVal, placed: &JsVal, floor: &JsVal, motion: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-fit.rememberBoxes")
}

/// `installFit(key, hub)` (async in the JS).
pub fn install_fit(key: &JsVal, hub: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-fit.installFit")
}

/// `rememberBodies(key, list = [])`.
pub fn remember_bodies(key: &JsVal, list: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-fit.rememberBodies")
}

/// `bodyFitOf(body, row)`.
pub fn body_fit_of(body: &JsVal, row: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-fit.bodyFitOf")
}

/// `fitOf(box, row, floor = [])`.
pub fn fit_of(box_: &JsVal, row: &JsVal, floor: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-fit.fitOf")
}

/// `floorCells(clip)`.
pub fn floor_cells(clip: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-fit.floorCells")
}

/// `usedText(used, travel)`.
pub fn used_text(used: &JsVal, travel: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-fit.usedText")
}

/// `changedFit(ids, rows, used, floor)`.
pub fn changed_fit(ids: &JsVal, rows: &JsVal, used: &JsVal, floor: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-fit.changedFit")
}

/// `turnFitView({ value, env = process.env, hub })`.
pub fn turn_fit_view(arg0: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-fit.turnFitView")
}

/// `contactLines(key)`.
pub fn contact_lines(key: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-fit.contactLines")
}

/// `sideLines(key)`.
pub fn side_lines(key: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-fit.sideLines")
}

/// `bodiesOf(key)`.
pub fn bodies_of(key: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-fit.bodiesOf")
}

/// `boxesOf(key)`.
pub fn boxes_of(key: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-fit.boxesOf")
}

/// `floorOf(key)`.
pub fn floor_of(key: &JsVal) -> Res<JsVal> {
	todo!("agent/motion-fit.floorOf")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("rememberBoxes", |call: &mut Call| {
			let key: JsVal = call.arg(0);
			let scene: JsVal = call.arg(1);
			let placed: JsVal = call.arg(2);
			let floor: JsVal = call.arg(3);
			let motion: JsVal = call.arg(4);
			let result_ = remember_boxes(&key, &scene, &placed, &floor, &motion);
			call.done(result_)
		}),
		("rememberBodies", |call: &mut Call| {
			let key: JsVal = call.arg(0);
			let list: JsVal = call.arg(1);
			let result_ = remember_bodies(&key, &list);
			call.done(result_)
		}),
		("bodyFitOf", |call: &mut Call| {
			let body: JsVal = call.arg(0);
			let row: JsVal = call.arg(1);
			let result_ = body_fit_of(&body, &row);
			call.done(result_)
		}),
		("fitOf", |call: &mut Call| {
			let box_: JsVal = call.arg(0);
			let row: JsVal = call.arg(1);
			let floor: JsVal = call.arg(2);
			let result_ = fit_of(&box_, &row, &floor);
			call.done(result_)
		}),
		("floorCells", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let result_ = floor_cells(&clip);
			call.done(result_)
		}),
		("usedText", |call: &mut Call| {
			let used: JsVal = call.arg(0);
			let travel: JsVal = call.arg(1);
			let result_ = used_text(&used, &travel);
			call.done(result_)
		}),
		("changedFit", |call: &mut Call| {
			let ids: JsVal = call.arg(0);
			let rows: JsVal = call.arg(1);
			let used: JsVal = call.arg(2);
			let floor: JsVal = call.arg(3);
			let result_ = changed_fit(&ids, &rows, &used, &floor);
			call.done(result_)
		}),
		("turnFitView", |call: &mut Call| {
			let arg0: JsVal = call.arg(0);
			let result_ = turn_fit_view(&arg0);
			call.done(result_)
		}),
		("contactLines", |call: &mut Call| {
			let key: JsVal = call.arg(0);
			let result_ = contact_lines(&key);
			call.done(result_)
		}),
		("sideLines", |call: &mut Call| {
			let key: JsVal = call.arg(0);
			let result_ = side_lines(&key);
			call.done(result_)
		}),
		("bodiesOf", |call: &mut Call| {
			let key: JsVal = call.arg(0);
			let result_ = bodies_of(&key);
			call.done(result_)
		}),
		("boxesOf", |call: &mut Call| {
			let key: JsVal = call.arg(0);
			let result_ = boxes_of(&key);
			call.done(result_)
		}),
		("floorOf", |call: &mut Call| {
			let key: JsVal = call.arg(0);
			let result_ = floor_of(&key);
			call.done(result_)
		}),
	]
}
