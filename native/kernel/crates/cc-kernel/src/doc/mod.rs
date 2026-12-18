//! The document store's record functions, translated from the Studio's JS (one module per JS file, named after it):
//! `scene_objects` (src/scene-objects.js), `material_presets` (src/material-presets.js), `light_blockers`
//! (src/light-blockers.js), `kits` (src/kits/index.js with its data). Pure functions over JSON records; no session.
//!
//! Two requests reach them (lib.rs):
//! - `doc.constants` -> the exported tables and constants of those modules, by their JS names.
//! - `doc.call { fn, args, undefined?, held?, world? }` -> what the JS function of that name answers for `args`.
//!   `undefined` lists the argument indices the caller passed as undefined (JSON has no undefined; a JS default or
//!   an `=== undefined` test reads them). `held` is the ids the page's objects document has held (object-made.js
//!   ledger), which a fresh id skips. `world` is `{ position, scale }` of the page's world scale (world-scale.js).
//!   A function that answers "the same array" when nothing changed answers null; a list it answers holds a number
//!   `i` for input record `i` kept as it was and `{ of: i, set }` for `{ ...records[i], ...set }`, so the page keeps
//!   its references (src/kernel/doc-store.js). A number that is not finite comes as `{ number: "NaN" }` (the form
//!   cc-gpu's `js_number` reads), so a NaN the caller passed stays NaN.

pub mod kits;
pub mod light_blockers;
pub mod material_presets;
pub mod scene_objects;

use cc_doc::{ErrorCode, KernelError, KernelResult, Value};

use scene_objects as so;
use scene_objects::{Slot, Slots};

fn strs(items: &[&str]) -> Value {
	Value::Arr(items.iter().map(|s| Value::str(*s)).collect())
}

/// The constants and tables of the translated modules, by their JS export names.
pub fn constants() -> Value {
	let finish = Value::Obj(material_presets::FINISH_ROUGHNESS.iter().map(|(k, v)| (k.to_string(), Value::Num(*v))).collect());
	Value::obj(vec![
		("DEFAULT_SCENE_OBJECTS", Value::Arr(vec![])),
		("SCENE_STORAGE_KEY", Value::str(so::SCENE_STORAGE_KEY)),
		("SCENE_QUARANTINE_KEY", Value::str(so::SCENE_QUARANTINE_KEY)),
		("SCENE_VERSION", Value::Num(so::SCENE_VERSION)),
		("OBJECT_LIBRARY", Value::Arr(so::object_library())),
		("CUTOUT_KIND", Value::str(so::CUTOUT_KIND)),
		("CUTOUT_THICKNESS", Value::Num(so::CUTOUT_THICKNESS)),
		("CUTOUT_DEFAULT_HEIGHT", Value::Num(so::CUTOUT_DEFAULT_HEIGHT)),
		("MESH_KIND", Value::str(so::MESH_KIND)),
		("SCULPT_KIND", Value::str(so::SCULPT_KIND)),
		("EMPTY_KIND", Value::str(so::EMPTY_KIND)),
		("EMPTY_MARKER_SIZE", Value::Num(so::EMPTY_MARKER_SIZE)),
		("OBJECT_MENU_ENTRIES", Value::Arr(so::object_menu_entries())),
		("SCENE_ATTACH_BONES", strs(&so::SCENE_ATTACH_BONES)),
		("GLASS_PANE_OPACITY", Value::Num(material_presets::GLASS_PANE_OPACITY)),
		("MATERIAL_LOOKS", material_presets::material_looks()),
		("MATERIAL_PRESETS", strs(&material_presets::MATERIAL_PRESETS)),
		("FINISH_ROUGHNESS", finish),
		("MATERIAL_FINISHES", strs(&material_presets::MATERIAL_FINISHES)),
		("KIT_NAMES", Value::Arr(kits::kit_names().into_iter().map(Value::Str).collect())),
		("KIT_CATALOGUE", kits::kit_catalogue()),
	])
}

fn slots_value(slots: Option<Slots>) -> Value {
	match slots {
		None => Value::Null,
		Some(slots) => Value::Arr(
			slots
				.into_iter()
				.map(|s| match s {
					Slot::Same(i) => Value::Num(i as f64),
					Slot::New(v) => v,
					Slot::Edit(i, update) => Value::obj(vec![("of", Value::Num(i as f64)), ("set", update)]),
				})
				.collect(),
		),
	}
}
fn bool_value(b: bool) -> Value {
	Value::Bool(b)
}

/// `doc.call`: one JS function of the translated modules.
pub fn call(params: &Value) -> KernelResult<Value> {
	let name = params.get("fn").and_then(Value::as_str).ok_or_else(|| KernelError::new(ErrorCode::InvalidArgument, "doc.call needs \"fn\"").at_path("$.params.fn"))?;
	let given: &[Value] = params.get("args").and_then(Value::as_arr).unwrap_or(&[]);
	let undefined: Vec<usize> = params.get("undefined").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(Value::as_f64).map(|i| i as usize).collect();
	let arg = |i: usize| -> Option<&Value> { if undefined.contains(&i) { None } else { given.get(i) } };
	let list = |i: usize| -> &[Value] { arg(i).and_then(Value::as_arr).unwrap_or(&[]) };
	let null = Value::Null;
	let record = |i: usize| -> &Value { arg(i).unwrap_or(&null) };
	let held: Vec<String> = params.get("held").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(Value::as_str).map(str::to_string).collect();
	let world = params.get("world");
	let position = world.and_then(|w| w.get("position")).and_then(Value::as_finite).unwrap_or(240.0);
	let scale = world.and_then(|w| w.get("scale")).and_then(Value::as_finite).unwrap_or(100.0);
	so::set_world(position, scale);
	let num_arg = |i: usize, fallback: f64| arg(i).map_or(fallback, |v| so::num(Some(v)));
	Ok(match name {
		// scene-objects.js
		"wrapAngle" => Value::Num(so::wrap_angle(so::num(arg(0)))),
		"tidyAngle" => Value::Num(so::tidy_angle(so::num(arg(0)))),
		"isEmptyObject" => bool_value(arg(0).is_some_and(so::is_empty_object)),
		"supportHeightForObject" => Value::Num(so::support_height_for_object(record(0))),
		"cutoutFootprint" => so::cutout_footprint(so::num(arg(0)), so::num(arg(1)), num_arg(2, 1.0)),
		"sceneObjectHierarchyId" => Value::Str(so::scene_object_hierarchy_id(arg(0))),
		"sceneObjectIdFromHierarchy" => so::scene_object_id_from_hierarchy(arg(0)),
		"createSceneObject" => so::create_scene_object(arg(0), list(1), arg(2), arg(3), &held),
		"createCutoutObject" => so::create_cutout_object(arg(0), list(1), arg(2), &held),
		"duplicateCutoutOptions" => so::duplicate_cutout_options(arg(0)),
		"createMeshObject" => so::create_mesh_object(arg(0), list(1), arg(2), &held),
		"duplicateMeshOptions" => so::duplicate_mesh_options(arg(0)),
		"createSculptObject" => so::create_sculpt_object(arg(0), list(1), arg(2), &held),
		"duplicateSculptOptions" => so::duplicate_sculpt_options(arg(0)),
		"objectPatchFields" => strs(&so::object_patch_fields(arg(0))),
		"descendantsOf" => Value::Arr(so::descendants_of(list(0), arg(1)).into_iter().map(|i| Value::Num(i as f64)).collect()),
		"rigidMotionBetween" => so::rigid_motion_between(record(0), record(1)).map_or(Value::Null, |m| m.to_value()),
		"carryPointByMotion" => so::point_value(so::carry_point_by_motion(record(0), &so::RigidMotion::from_value(record(1)))),
		"updateSceneObject" => slots_value(so::update_scene_object(list(0), arg(1), record(2))),
		"setSceneObjectParent" => slots_value(so::set_scene_object_parent(list(0), arg(1), arg(2))),
		"setSceneObjectAttach" => slots_value(so::set_scene_object_attach(list(0), arg(1), arg(2))),
		"removeSceneObject" => slots_value(so::remove_scene_object(list(0), arg(1))),
		"groupUnderNewEmpty" => match so::group_under_new_empty(list(0), arg(1), &held) {
			None => Value::Null,
			Some((slots, id)) => Value::obj(vec![("objects", slots_value(Some(slots))), ("emptyId", Value::Str(id))]),
		},
		"normalizeSceneObject" => so::normalize_scene_object(arg(0)).unwrap_or(Value::Null),
		"serializeScene" => Value::Str(so::serialize_scene(record(0))),
		"loadScene" => so::load_scene(arg(0)),
		"translatePatch" => so::translate_patch(record(0), arg(1), arg(2), arg(3)),
		"rotatePatch" => so::rotate_patch(record(0), arg(1), arg(2), arg(3)),
		"scalePatch" => so::scale_patch(record(0), arg(1), arg(2), arg(3)),
		"screenRotatePatch" => so::screen_rotate_patch(record(0), arg(1), arg(2), arg(3)),
		"objectFootprintBounds" => so::bounds_value(so::object_footprint_bounds(record(0))),
		"dropToSurfacePatch" => so::drop_to_surface_patch(record(0), list(1), list(2)),
		"placementInFront" => so::placement_in_front(record(0), so::num(arg(1)), num_arg(2, 2.6)),
		// material-presets.js
		"lookTint" => material_presets::look_tint(arg(0), arg(1)),
		"objectMaterialKeys" => strs(&material_presets::object_material_keys(arg(0).and_then(Value::as_str))),
		"objectMaterialFields" => Value::Obj(material_presets::object_material_fields(record(0), arg(1).and_then(Value::as_str))),
		"objectMaterialPatch" => Value::Obj(material_presets::object_material_patch(record(0), record(1))),
		// light-blockers.js
		"blockedLights" => light_blockers::blocked(list(0)),
		"withLightWarnings" => light_blockers::with_light_warnings(record(0), list(1)).unwrap_or(Value::Null),
		// kits/index.js
		"buildKit" => kits::build_kit(arg(0), list(1), arg(2), &held),
		_ => return Err(KernelError::new(ErrorCode::InvalidArgument, format!("doc.call: no function {name}")).at_path("$.params.fn")),
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn a_call_answers_by_index() {
		let params = parse(r#"{"fn":"updateSceneObject","args":[[{"id":"a","x":0},{"id":"b","x":1}],"a",{"x":2}]}"#).unwrap();
		assert_eq!(call(&params).unwrap().to_json(), r#"[{"of":0,"set":{"x":2}},1]"#);
		let same = parse(r#"{"fn":"updateSceneObject","args":[[{"id":"a","x":0}],"a",{"x":0}]}"#).unwrap();
		assert!(call(&same).unwrap().is_null());
		let undefined = parse(r#"{"fn":"setSceneObjectParent","args":[[{"id":"a"},{"id":"b"}],"a",null],"undefined":[2]}"#).unwrap();
		assert!(call(&undefined).unwrap().is_null());
		let large = parse(r#"{"fn":"normalizeSceneObject","args":[{"id":"a","renderer":"cube","x":1000}],"world":{"position":3000,"scale":3000}}"#).unwrap();
		assert_eq!(call(&large).unwrap().get("x"), Some(&Value::Num(1000.0)));
		assert!(constants().get("OBJECT_MENU_ENTRIES").and_then(Value::as_arr).is_some_and(|e| e.len() == 12));
	}

	/// The JS's own answers for these inputs (js-expect.json: scene-objects.js, kits/index.js and light-blockers.js run
	/// once in Node), byte for byte.
	#[test]
	fn answers_as_the_js() {
		let js = parse(include_str!("js-expect.json")).unwrap();
		let p = |s: &str| parse(s).unwrap();
		let run = |f: &str, args: Value, held: &[&str]| {
			let mut params = Value::obj(vec![("fn", Value::str(f)), ("args", args)]);
			params.set("held", Value::Arr(held.iter().map(|h| Value::str(*h)).collect()));
			call(&params).unwrap()
		};
		let objs = p(r#"[{"id":"p","x":0,"y":0,"z":0,"rot":0,"rotX":0,"rotZ":0,"parent":null},{"id":"c","x":1,"y":0,"z":0,"rot":0,"rotX":0,"rotZ":0,"parent":"p"},{"id":"o","x":5,"y":0,"z":0}]"#);
		let rebuild = |objects: &Value, out: Value| Value::Arr(out.as_arr().unwrap().iter().map(|v| match v {
			Value::Num(i) => objects.as_arr().unwrap()[*i as usize].clone(),
			edit if edit.get("of").is_some() => {
				let mut out = objects.as_arr().unwrap()[edit.get("of").unwrap().as_f64().unwrap() as usize].clone();
				for (k, x) in edit.get("set").unwrap().as_obj().unwrap() {
					out.set(k, x.clone());
				}
				out
			}
			other => other.clone(),
		}).collect());
		let lamp = p(r#"[{"id":"lamp","name":"Lamp","renderer":"light","x":0,"y":0.5,"z":0,"light":{"type":"spot","shadow":true}},{"id":"box","name":"Box","renderer":"cube","x":0,"y":0,"z":0,"rot":0,"rotX":0,"rotZ":0,"scaleX":1,"scaleY":1,"scaleZ":1,"footprint":{"width":1,"depth":1},"height":1}]"#);
		let mesh = p(r#"[{"id":"m","renderer":"mesh","height":2,"footprint":{"width":1,"depth":3}}]"#);
		let cut = p(r#"[{"id":"c","renderer":"cutout","height":2,"aspect":0.5,"stretch":1}]"#);
		let cases: Vec<(&str, Value)> = vec![
			("cube", run("createSceneObject", p(r#"["cube",[{"id":"cube","name":"Cube"}],{"x":1.25,"z":"x"}]"#), &["cube-2"])),
			("spot", run("createSceneObject", p(r#"["spot-light",[]]"#), &[])),
			("text", run("createSceneObject", p(r#"["text",[],{},{"value":"Hi","size":1}]"#), &[])),
			("norm", run("normalizeSceneObject", p(r#"[{"id":"a","renderer":"chair","scale":2,"x":999,"rot":270,"opacity":0.3,"attach":{"characterId":"c","bone":"nose"},"made":{"by":" agent ","turn":2,"x":1},"note":"  "}]"#), &[])),
			("cutout", run("normalizeSceneObject", p(r#"[{"id":"c","renderer":"cutout","assetId":"pic","aspect":0.5,"height":2,"stretch":30}]"#), &[])),
			("grasp", run("normalizeSceneObject", p(r#"[{"id":"g","renderer":"cube","grasp":{"bad name":{"at":[0,0,0]},"h":{"at":[0.123456,0,11]},"k":{"at":[0,0.5,0],"axis":[0,0,2],"from":[0,0,0]}}}]"#), &[])),
			("turn", rebuild(&objs, run("updateSceneObject", Value::Arr(vec![objs.clone(), Value::str("p"), p(r#"{"rot":90}"#)]), &[]))),
			("mesh", rebuild(&mesh, run("updateSceneObject", Value::Arr(vec![mesh.clone(), Value::str("m"), p(r#"{"height":4}"#)]), &[]))),
			("cutw", rebuild(&cut, run("updateSceneObject", Value::Arr(vec![cut.clone(), Value::str("c"), p(r#"{"width":3}"#)]), &[]))),
			("spin", run("screenRotatePatch", p(r#"[{},{"x":0,"y":1,"z":0},31]"#), &[])),
			("spin2", run("screenRotatePatch", p(r#"[{"rotX":20,"rot":33,"rotZ":-10},{"x":0.3,"y":0.8,"z":0.52},47]"#), &[])),
			("rot", run("rotatePatch", p(r#"[{"rot":178},"y",4]"#), &[])),
			("lighter", run("buildKit", p(r#"["lighter",[],{"position":{"x":1,"z":2,"rot":90}}]"#), &[])),
			("cig", run("buildKit", p(r#"["cigarette",[],{"position":{"x":-3,"z":0.5,"rot":33,"y":1}}]"#), &[])),
			("warn", run("withLightWarnings", Value::Arr(vec![p(r#"{"ok":true,"affectedIds":["box"]}"#), lamp]), &[])),
		];
		let mut differ = vec![];
		for (key, got) in cases {
			let want = js.get(key).unwrap();
			if got.to_json() != want.to_json() {
				differ.push(format!("{key}:\n  js   {}\n  rust {}", want.to_json(), got.to_json()));
			}
		}
		assert!(differ.is_empty(), "{}", differ.join("\n"));
	}
}
