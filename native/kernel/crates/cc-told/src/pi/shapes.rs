//! src/lowvis/pi/shapes.mjs (44 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_shapes
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `withShapes(scene, shapes)`.
pub fn with_shapes(scene: &JsVal, shapes: &JsVal) -> Res<JsVal> {
	todo!("pi/shapes.withShapes")
}

/// `shapeLines(def, shapes, said)`.
pub fn shape_lines(def: &JsVal, shapes: &JsVal, said: &JsVal) -> Res<JsVal> {
	todo!("pi/shapes.shapeLines")
}

/// `sceneShapes(scene)`.
pub fn scene_shapes(scene: &JsVal) -> Res<JsVal> {
	todo!("pi/shapes.sceneShapes")
}

/// `shapedIds(shapes)`.
pub fn shaped_ids(shapes: &JsVal) -> Res<JsVal> {
	todo!("pi/shapes.shapedIds")
}

/// `toldOf(shapes)`.
pub fn told_of(shapes: &JsVal) -> Res<JsVal> {
	todo!("pi/shapes.toldOf")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("withShapes", |call: &mut Call| {
			let scene: JsVal = call.arg(0);
			let shapes: JsVal = call.arg(1);
			let result_ = with_shapes(&scene, &shapes);
			call.done(result_)
		}),
		("shapeLines", |call: &mut Call| {
			let def: JsVal = call.arg(0);
			let shapes: JsVal = call.arg(1);
			let said: JsVal = call.arg(2);
			let result_ = shape_lines(&def, &shapes, &said);
			call.done(result_)
		}),
		("sceneShapes", |call: &mut Call| {
			let scene: JsVal = call.arg(0);
			let result_ = scene_shapes(&scene);
			call.done(result_)
		}),
		("shapedIds", |call: &mut Call| {
			let shapes: JsVal = call.arg(0);
			let result_ = shaped_ids(&shapes);
			call.done(result_)
		}),
		("toldOf", |call: &mut Call| {
			let shapes: JsVal = call.arg(0);
			let result_ = told_of(&shapes);
			call.done(result_)
		}),
	]
}
