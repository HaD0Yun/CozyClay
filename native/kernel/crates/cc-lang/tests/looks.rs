//! light(), set() and stage() (crate::run::look_words, crate::run::stage_word, crate::look_record,
//! crate::stage_record): the records they write, their refusals, where they are no words, and what inspect writes
//! back. The comparison with the page's own tools on generated scripts is the lane's measure (lang-span).

use cc_doc::model::{CharacterRecord, Document, Form, Posture};
use cc_doc::probe::{Aabb, Placement, Rest, SceneProbe};
use cc_doc::{ErrorCode, KernelError, KernelResult, Value};
use cc_lang::human::eval_prepared;
use cc_lang::{EvalOptions, EvalOutcome};

struct NoProbe;
impl SceneProbe for NoProbe {
	fn rest_height(&self, _: &Document, _: Posture, _: f64, _: f64, _: f64, _: f64) -> KernelResult<Rest> {
		Err(KernelError::new(ErrorCode::NotFound, "no rest"))
	}
	fn placement_at(&self, c: &CharacterRecord, _: f64) -> KernelResult<Placement> {
		Ok(Placement { x: c.x, y: c.y, z: c.z, heading: c.rot, posture: Posture::Stand })
	}
	fn person_bounds(&self, _: &CharacterRecord, _: f64) -> KernelResult<Aabb> {
		Err(KernelError::new(ErrorCode::NotFound, "no person"))
	}
}

fn run(doc: &mut Document, script: &str) -> KernelResult<EvalOutcome> {
	eval_prepared(doc, script, EvalOptions { strict: false, revision: 1 }, &NoProbe, &[])
}
fn row(doc: &Document, name: &str) -> Value {
	doc.scene().unwrap().get("objects").unwrap().as_arr().unwrap().iter().find(|o| o.get("name").and_then(Value::as_str) == Some(name)).cloned().unwrap()
}
fn json(text: &str) -> Value {
	cc_doc::json::parse(text).unwrap()
}

#[test]
fn a_light_is_stored_as_the_page_stores_it() {
	let mut doc = Document::new_project(Form::Human);
	run(&mut doc, "cup = box(0.1, 0.12, 0.1, at=(0.5, 0.8, 0))\nlamp = light(\"spot\", at=(1, 0), turn=(-60, 30, 15), intensity=60, angle=25, color=\"#ABC\", aim=cup)").unwrap();
	let want = json(r##"{"id":"light-k1","name":"lamp","renderer":"light","x":1,"y":3,"z":0,"rot":30,"rotX":-60,"rotZ":15,"scaleX":1,"scaleY":1,"scaleZ":1,"path":null,"color":"#ffe0b2","parent":null,"attach":null,"hidden":false,"footprint":{"width":0,"depth":0},"height":0,"supportY":0,"light":{"type":"spot","color":"#aabbcc","intensity":60,"range":0,"angle":25,"softness":0.3,"shadow":true,"flicker":0,"aim":{"id":"sculpt-k1"}}}"##);
	assert_eq!(row(&doc, "lamp").to_json(), want.to_json());
	// a directional light's intensity is clamped as the page clamps it, and said
	let out = run(&mut doc, "sun = light(\"directional\", intensity=9)").unwrap();
	assert_eq!(row(&doc, "sun").path(&["light", "intensity"]).and_then(Value::as_f64), Some(4.0));
	assert!(out.notes.iter().any(|n| n.starts_with("sun: a directional light's intensity is at most 4")));
}

#[test]
fn set_writes_the_look_of_any_record() {
	let mut doc = Document::new_project(Form::Human);
	run(&mut doc, "t = box(0.6, 0.4, 0.5) | set(opacity=0.4, glow=(\"#ff0000\", 6)) | set(glow=(None, 7, 2), hidden=true)\ne = effect(fire) | set(glow=\"orange\")").unwrap();
	let t = row(&doc, "t");
	assert_eq!(t.get("hidden").and_then(Value::as_bool), Some(true));
	assert_eq!(t.get("opacity").and_then(Value::as_f64), Some(0.4));
	assert_eq!(t.get("glow").unwrap().to_json(), r##"{"color":"#ff0000","intensity":7,"halo":2}"##);
	let keys: Vec<&str> = t.as_obj().unwrap().iter().map(|(k, _)| k.as_str()).collect();
	assert_eq!(&keys[keys.iter().position(|k| *k == "hidden").unwrap()..], ["hidden", "opacity", "recipe", "footprint", "height", "glow"]);
	let e = row(&doc, "e");
	let keys: Vec<&str> = e.as_obj().unwrap().iter().map(|(k, _)| k.as_str()).collect();
	assert_eq!(&keys[keys.len() - 2..], ["glow", "effect"]);
	// declared again without set: the record is solid, shown and plain again
	run(&mut doc, "t = box(0.6, 0.4, 0.5)").unwrap();
	let t = row(&doc, "t");
	assert_eq!((t.get("hidden").and_then(Value::as_bool), t.get("opacity"), t.get("glow")), (Some(false), None, None));
}

#[test]
fn the_stage_runs_the_recipe_then_the_fields() {
	let mut doc = Document::new_project(Form::Human);
	let out = run(&mut doc, "stage(preset=\"night\", keep=[\"keyLight.position\"], fog=0.3, floor=false)").unwrap();
	let stage = doc.scene().unwrap().get("stage").unwrap().clone();
	assert_eq!(stage.path(&["lighting", "preset"]).and_then(Value::as_str), Some("night"));
	assert_eq!(stage.path(&["lighting", "sky"]).and_then(Value::as_str), Some("#0b1426"));
	assert_eq!(stage.path(&["lighting", "fog"]).and_then(Value::as_f64), Some(0.3));
	assert_eq!(stage.path(&["keyLight", "x"]).and_then(Value::as_f64), Some(6.0));
	assert_eq!(stage.path(&["keyLight", "color"]).and_then(Value::as_str), Some("#9db6e6"));
	assert_eq!(stage.get("floor").and_then(Value::as_bool), Some(false));
	assert!(out.notes.iter().any(|n| n.starts_with("stage: lighting night;")));
	// an id the stage does not keep is said, as the page's dropped path
	let out = run(&mut doc, "stage(hdr=\"builtin:moon\")").unwrap();
	assert!(out.notes.iter().any(|n| n.starts_with("stage: lighting.hdr \"builtin:moon\" is not kept")));
}

#[test]
fn values_outside_the_page_s_ranges_are_refused_at_their_line() {
	for (script, says) in [
		("l = light(\"spot\", angle=90)", "a light's angle is 1 to 89"),
		("l = light(\"lamp\")", "a light's type is one of point, spot, directional"),
		("t = box(1, 1, 1) | set(opacity=0.04)", "opacity is 0.05"),
		("t = box(1, 1, 1) | set(glow=(None, 21))", "a glow's intensity is 0 to 20"),
		("stage(fog=1.5)", "the stage's fog is 0 to 1"),
		("stage(keyLight=(0, 0.2, 0))", "the key light's y is 0.5 to 30"),
		("stage(preset=\"sunset\")", "the stage's preset is one of"),
		("t = group(box(1, 1, 1) | set(hidden=true), box(1, 1, 1, at=(2, 0)))", "set() is of a whole thing's record"),
	] {
		let mut doc = Document::new_project(Form::Human);
		let e = run(&mut doc, script).unwrap_err();
		assert!(e.message.contains(says), "{script}: {}", e.message);
		assert_eq!(e.line, Some(1));
	}
}

#[test]
fn in_a_box_project_the_words_are_names() {
	let mut doc = Document::new_project(Form::Box);
	let out = eval_prepared(&mut doc, "light = box(1, 1, 1)\nset = box(1, 1, 1, at=(2, 0))\nstage = box(1, 1, 1, at=(4, 0))", EvalOptions { strict: false, revision: 1 }, &NoProbe, &[]).unwrap();
	assert_eq!(out.added, vec!["light", "set", "stage"]);
}

#[test]
fn the_listing_writes_the_lights_looks_and_stage_again() {
	let mut doc = Document::new_project(Form::Human);
	let script = "cup = box(0.1, 0.12, 0.1, at=(0.5, 0.8, 0)) | set(opacity=0.5, glow=(\"#ff0000\", 6))\nlamp = light(\"point\", at=(1, 2, 0), intensity=40, aim=cup) | set(hidden=true)\nstage(preset=\"dusk\", fog=0.7, sky=None, style=\"rainy\")";
	run(&mut doc, script).unwrap();
	let listing = cc_lang::scene_as_script(&doc).unwrap();
	let again: String = listing.lines().filter(|l| !l.starts_with('#') && !l.starts_with("timeline(")).map(|l| l.split("  #").next().unwrap_or("")).collect::<Vec<_>>().join("\n");
	let mut fresh = Document::new_project(Form::Human);
	run(&mut fresh, &again).unwrap();
	for name in ["cup", "lamp"] {
		assert_eq!(row(&fresh, name).to_json(), row(&doc, name).to_json(), "{listing}");
	}
	let fields = |d: &Document| cc_lang::stage_record::STAGE_FIELDS.iter().map(|k| d.scene().unwrap().path(&["stage", k]).map(Value::to_json).unwrap_or_default()).collect::<Vec<_>>();
	assert_eq!(fields(&fresh), fields(&doc), "{listing}");
}

/// A look the page gave a record (the outliner's hide, object.set glow or opacity) stays when the script writes the
/// record again without saying that field, as it stayed before the set word existed; a field the script says, or said
/// at the earlier eval, is the script's.
#[test]
fn a_look_the_page_gave_stays_unless_the_script_says_it() {
	for form in [Form::Human, Form::Box] {
		let mut doc = Document::new_project(form);
		run(&mut doc, "t = box(0.6, 0.4, 0.5, at=(1, 0))").unwrap();
		let objects = doc.scene_mut().unwrap().get_mut("objects").unwrap().as_arr_mut().unwrap();
		let t = objects.iter_mut().find(|o| o.get("name").and_then(Value::as_str) == Some("t")).unwrap();
		t.set("hidden", Value::Bool(true));
		t.set("glow", json(r##"{"color":"#ff0000","intensity":7,"halo":2}"##));
		run(&mut doc, "t = box(0.6, 0.4, 0.5, at=(2, 0))").unwrap();
		let t = row(&doc, "t");
		assert_eq!(t.get("x").and_then(Value::as_f64), Some(2.0));
		assert_eq!(t.get("hidden").and_then(Value::as_bool), Some(true), "{form:?}");
		assert_eq!(t.get("glow").unwrap().to_json(), r##"{"color":"#ff0000","intensity":7,"halo":2}"##);
	}
	let mut doc = Document::new_project(Form::Human);
	run(&mut doc, "t = box(0.6, 0.4, 0.5) | set(opacity=0.4)").unwrap();
	let objects = doc.scene_mut().unwrap().get_mut("objects").unwrap().as_arr_mut().unwrap();
	objects.iter_mut().find(|o| o.get("name").and_then(Value::as_str) == Some("t")).unwrap().set("hidden", Value::Bool(true));
	// the script now says a glow and no longer its opacity: hidden stays the page's, opacity goes, glow is written
	run(&mut doc, "t = box(0.6, 0.4, 0.5) | set(glow=\"#00ff00\")").unwrap();
	let t = row(&doc, "t");
	assert_eq!(t.get("hidden").and_then(Value::as_bool), Some(true));
	assert!(t.get("opacity").is_none());
	assert_eq!(t.path(&["glow", "color"]).and_then(Value::as_str), Some("#00ff00"));
	// a glow said over one the page gave merges over it, as object.set merges it
	let mut doc = Document::new_project(Form::Human);
	run(&mut doc, "t = box(0.6, 0.4, 0.5)").unwrap();
	let objects = doc.scene_mut().unwrap().get_mut("objects").unwrap().as_arr_mut().unwrap();
	objects.iter_mut().find(|o| o.get("name").and_then(Value::as_str) == Some("t")).unwrap().set("glow", json(r##"{"color":"#112233","intensity":5,"halo":1}"##));
	run(&mut doc, "t = box(0.6, 0.4, 0.5) | set(glow=\"#00ff00\")").unwrap();
	assert_eq!(row(&doc, "t").get("glow").unwrap().to_json(), r##"{"color":"#00ff00","intensity":5,"halo":1}"##);
}
