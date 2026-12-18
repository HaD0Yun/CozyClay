//! src/lowvis/pi/shapes.mjs (44 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_shapes
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;
use crate::studio::parts::at_centre;

fn height_of(p: &JsVal) -> JsVal {
	let size = get(p, "size");
	if same(&get(p, "shape"), &s("sphere")) {
		jsv::at(&size, 0)
	} else {
		jsv::at(&size, 1)
	}
}
fn known(shapes: &JsVal, p: &JsVal) -> bool {
	let sh = get(shapes, &text(&get(p, "id")));
	matches!(get(&sh, "parts"), JsVal::Arr(a) if !a.is_empty()) && is_finite(&height_of(p))
}
/// withShapes(scene, shapes).
pub fn with_shapes_r(scene: &JsVal, shapes: &JsVal) -> Res<JsVal> {
	let props = items(&get(scene, "props"));
	if !truthy(shapes) || !props.iter().any(|p| get(p, "parts") != JsVal::Undef || known(shapes, p)) {
		return Ok(scene.clone());
	}
	let mut list = Vec::new();
	for p in props {
		let mut q = p.clone();
		jsv::del(&mut q, "parts");
		if known(shapes, &p) {
			let parts = get(&get(shapes, &text(&get(&p, "id"))), "parts");
			jsv::set(&mut q, "parts", at_centre(&parts, &height_of(&p))?);
		}
		list.push(q);
	}
	Ok(spread(scene, vec![("props", arr(list))]))
}
/// shapedIds(shapes).
pub fn shaped_ids_r(shapes: &JsVal) -> Vec<String> {
	entries(&or(shapes, obj(vec![]))).into_iter().filter(|(_, s_)| matches!(get(s_, "parts"), JsVal::Arr(a) if !a.is_empty())).map(|(id, _)| id).collect()
}
/// toldOf(shapes): { <id>: JSON of parts }.
pub fn told_of_r(shapes: &JsVal) -> Res<JsVal> {
	let mut o = obj(vec![]);
	for id in shaped_ids_r(shapes) {
		let sh = get(shapes, &id);
		jsv::set(&mut o, &id, s(json(&at_centre(&get(&sh, "parts"), &get(&sh, "h"))?)));
	}
	Ok(o)
}
/// shapeLines(def, shapes, said): said kept up to date here.
pub fn shape_lines_r(def: &JsVal, shapes: &JsVal, said: &mut JsVal) -> Vec<String> {
	let mut lines = Vec::new();
	for p in items(&get(def, "props")) {
		let id = text(&get(&p, "id"));
		if !known(shapes, &p) {
			if get(said, &id) != JsVal::Undef {
				jsv::del(said, &id);
				lines.push(format!("parts of {id}: none now (the Studio draws it as its box)"));
			}
			continue;
		}
		let t = json(&get(&p, "parts"));
		if same(&get(said, &id), &s(t.clone())) {
			continue;
		}
		jsv::set(said, &id, s(t.clone()));
		lines.push(format!("parts of {id} (the shape the Studio draws for it now, from the centre of the box you give it, in its own frame; set on your scene by the tool): {t}"));
	}
	lines
}

/// `withShapes(scene, shapes)`.
pub fn with_shapes(scene: &JsVal, shapes: &JsVal) -> Res<JsVal> {
	with_shapes_r(scene, shapes)
}

/// `shapeLines(def, shapes, said)`.
pub fn shape_lines(def: &JsVal, shapes: &JsVal, said: &JsVal) -> Res<JsVal> {
	let mut sd = said.clone();
	Ok(strs(&shape_lines_r(def, shapes, &mut sd)))
}

/// `sceneShapes(scene)`.
pub fn scene_shapes(scene: &JsVal) -> Res<JsVal> {
	let mut o = obj(vec![]);
	for p in items(&get(scene, "props")) {
		let h = height_of(&p);
		if matches!(get(&p, "parts"), JsVal::Arr(a) if !a.is_empty()) && is_finite(&h) {
			jsv::set(&mut o, &text(&get(&p, "id")), obj(vec![("h", h.clone()), ("parts", at_centre(&get(&p, "parts"), &n(-num(&h)))?)]));
		}
	}
	Ok(o)
}

/// `shapedIds(shapes)`.
pub fn shaped_ids(shapes: &JsVal) -> Res<JsVal> {
	Ok(strs(&shaped_ids_r(shapes)))
}

/// `toldOf(shapes)`.
pub fn told_of(shapes: &JsVal) -> Res<JsVal> {
	told_of_r(shapes)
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
			let mut said: JsVal = call.arg(2);
			let result_ = Ok(strs(&shape_lines_r(&def, &shapes, &mut said)));
			call.put(2, &said);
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
