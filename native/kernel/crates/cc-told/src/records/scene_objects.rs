//! src/scene-objects.js (1281 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact records_scene_objects
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Covers only createSculptObject, createSceneObject, updateSceneObject, setSceneObjectAttach, setSceneObjectParent, removeSceneObject, the paths an install of a motion reaches.
//! Exported values of the JS (constants and tables the port defines here): DEFAULT_SCENE_OBJECTS, SCENE_STORAGE_KEY, SCENE_QUARANTINE_KEY, SCENE_VERSION, OBJECT_LIBRARY, CUTOUT_KIND, CUTOUT_THICKNESS, CUTOUT_DEFAULT_HEIGHT, MESH_KIND, SCULPT_KIND, EMPTY_KIND, EMPTY_MARKER_SIZE, OBJECT_MENU_ENTRIES, SCENE_ATTACH_BONES.
//! Re-exports of the JS (the port uses the module that declares them): OBJECT_COLORS, normalizeObjectColor, rememberObjectColor, readStoredObjectColors, writeStoredObjectColors (from ./object-colors.js).
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

/// `createSceneObject(kind, existing = [], placement = {}, text = undefined)`.
pub fn create_scene_object(kind: &JsVal, existing: &JsVal, placement: &JsVal, text: &JsVal) -> Res<JsVal> {
	todo!("records/scene_objects.createSceneObject")
}

/// `createSculptObject({ recipe, name = "" } = {}, existing = [], placement = {})`.
pub fn create_sculpt_object(arg0: &JsVal, existing: &JsVal, placement: &JsVal) -> Res<JsVal> {
	todo!("records/scene_objects.createSculptObject")
}

/// `updateSceneObject(objects, id, patch)`.
pub fn update_scene_object(objects: &JsVal, id: &JsVal, patch: &JsVal) -> Res<JsVal> {
	todo!("records/scene_objects.updateSceneObject")
}

/// `setSceneObjectParent(objects, id, parentId)`.
pub fn set_scene_object_parent(objects: &JsVal, id: &JsVal, parent_id: &JsVal) -> Res<JsVal> {
	todo!("records/scene_objects.setSceneObjectParent")
}

/// `setSceneObjectAttach(objects, id, attach)`.
pub fn set_scene_object_attach(objects: &JsVal, id: &JsVal, attach: &JsVal) -> Res<JsVal> {
	todo!("records/scene_objects.setSceneObjectAttach")
}

/// `removeSceneObject(objects, id)`.
pub fn remove_scene_object(objects: &JsVal, id: &JsVal) -> Res<JsVal> {
	todo!("records/scene_objects.removeSceneObject")
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("createSceneObject", |call: &mut Call| {
			let kind: JsVal = call.arg(0);
			let existing: JsVal = call.arg(1);
			let placement: JsVal = call.arg(2);
			let text: JsVal = call.arg(3);
			let result_ = create_scene_object(&kind, &existing, &placement, &text);
			call.done(result_)
		}),
		("createSculptObject", |call: &mut Call| {
			let arg0: JsVal = call.arg(0);
			let existing: JsVal = call.arg(1);
			let placement: JsVal = call.arg(2);
			let result_ = create_sculpt_object(&arg0, &existing, &placement);
			call.done(result_)
		}),
		("updateSceneObject", |call: &mut Call| {
			let objects: JsVal = call.arg(0);
			let id: JsVal = call.arg(1);
			let patch: JsVal = call.arg(2);
			let result_ = update_scene_object(&objects, &id, &patch);
			call.done(result_)
		}),
		("setSceneObjectParent", |call: &mut Call| {
			let objects: JsVal = call.arg(0);
			let id: JsVal = call.arg(1);
			let parent_id: JsVal = call.arg(2);
			let result_ = set_scene_object_parent(&objects, &id, &parent_id);
			call.done(result_)
		}),
		("setSceneObjectAttach", |call: &mut Call| {
			let objects: JsVal = call.arg(0);
			let id: JsVal = call.arg(1);
			let attach: JsVal = call.arg(2);
			let result_ = set_scene_object_attach(&objects, &id, &attach);
			call.done(result_)
		}),
		("removeSceneObject", |call: &mut Call| {
			let objects: JsVal = call.arg(0);
			let id: JsVal = call.arg(1);
			let result_ = remove_scene_object(&objects, &id);
			call.done(result_)
		}),
	]
}
