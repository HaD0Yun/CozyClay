//! sculpt() and edits() (CONTRACT-HUMAN.md 13): what the host is asked, what the record holds from the host's answer,
//! where the words are no words, and what inspect writes. The host's answer here is written by hand: the measure of
//! the objects lane runs the Studio's own functions on every recorded recipe.

use cc_doc::model::{CharacterRecord, Document, Form, Posture};
use cc_doc::probe::{Aabb, Placement, Rest, SceneProbe};
use cc_doc::{ErrorCode, KernelError, KernelResult, Value};
use cc_lang::human::{eval_prepared, needs_of, Prepared};
use cc_lang::{declarations_of, EvalOptions};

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

const RECIPE: &str = r#"{"parts":[{"id":"seat","shape":"box","size":[0.5,0.05,0.5],"position":[0,0.45,0]},{"id":"leg","shape":"cylinder","size":[0.04,0.43,0.04],"position":[0.2,0.215,0.2],"mirror":true}]}"#;

/// What a host answers for a need: a stored recipe standing in for the Studio's, a footprint and a height.
fn answer(need: &Value, width: f64) -> Value {
	let recipe = cc_doc::json::parse(r##"{"version":1,"parts":[{"id":"seat","shape":"box","size":[0.5,0.05,0.5],"position":[0,0.45,0],"rotation":[0,0,0],"color":"#c2c6c8","roundness":0.1}]}"##).unwrap();
	Value::obj(vec![
		("key", need.get("key").unwrap().clone()),
		("recipe", recipe),
		("footprint", Value::obj(vec![("width", Value::num(width)), ("depth", Value::num(0.5))])),
		("height", Value::num(0.475)),
		("said", Value::str("Sculpted: 3 parts. Box check: none.")),
	])
}

fn run(doc: &mut Document, script: &str, width: f64) -> KernelResult<cc_lang::EvalOutcome> {
	let needs = needs_of(script, &declarations_of(doc))?;
	let prepared: Vec<Prepared> = needs.iter().map(|n| Prepared { name: n.name.clone(), answer: answer(&n.recipe, width) }).collect();
	eval_prepared(doc, script, EvalOptions { strict: false, revision: 1 }, &NoProbe, &prepared)
}

fn objects(doc: &Document) -> Vec<Value> {
	doc.scene().unwrap().get("objects").unwrap().as_arr().unwrap().to_vec()
}

#[test]
fn a_sculpt_asks_the_host_and_writes_its_answer() {
	let mut doc = Document::new_project(Form::Human);
	let script = format!("chair = sculpt('{RECIPE}', at=(1.234567, 2), turn=30.5, scale=1.5)");
	let needs = needs_of(&script, &declarations_of(&doc)).unwrap();
	assert_eq!(needs.len(), 1);
	assert_eq!(needs[0].recipe.get("sculpt").and_then(Value::as_str), Some(RECIPE));
	let out = run(&mut doc, &script, 0.5).unwrap();
	assert!(out.notes.iter().any(|n| n == "chair: Sculpted: 3 parts. Box check: none."), "{:?}", out.notes);
	let row = &objects(&doc)[0];
	// placed as given (the Studio's tool does not round), its scale written, the host's recipe and size stored
	assert_eq!(row.get("x").and_then(Value::as_f64), Some(1.234567));
	assert_eq!(row.get("rot").and_then(Value::as_f64), Some(30.5));
	assert_eq!(row.get("scaleY").and_then(Value::as_f64), Some(1.5));
	assert_eq!(row.path(&["footprint", "width"]).and_then(Value::as_f64), Some(0.5));
	assert_eq!(row.path(&["recipe", "parts"]).and_then(Value::as_arr).map(|p| p.len()), Some(1));
	// in the script it is the answered box times its scale: a thing on it stands on its top
	run(&mut doc, "cup = box(0.1, 0.1, 0.1) | on(chair)", 0.5).unwrap();
	let cup = objects(&doc).into_iter().find(|r| r.get("name").and_then(Value::as_str) == Some("cup")).unwrap();
	assert_eq!(cup.get("y").and_then(Value::as_f64), Some(0.71));
}

#[test]
fn copies_edits_and_refusals() {
	let mut doc = Document::new_project(Form::Human);
	run(&mut doc, &format!("chair = sculpt('{RECIPE}', at=(1, 2))"), 0.5).unwrap();
	// a copy keeps the recipe and multiplies the scale; edits add to the source the host is asked for
	run(&mut doc, "c2 = sculpt(chair, at=(3, 2), turn=90, scale=(2, 1, 1))\nchair = chair | edits('[{\"remove\": \"leg\"}]')", 0.5).unwrap();
	let rows = objects(&doc);
	assert_eq!(rows.len(), 2);
	assert_eq!(rows[1].get("scaleX").and_then(Value::as_f64), Some(2.0));
	let needs = needs_of("chair = chair | edits('[{\"remove\": \"seat\"}]')", &declarations_of(&doc)).unwrap();
	assert_eq!(needs[0].recipe.get("edits").and_then(Value::as_arr).map(|e| e.len()), Some(2));
	// inspect writes the whole recipe and every edits, not the statement alone
	let listing = cc_lang::scene_as_script(&doc).unwrap();
	assert!(listing.contains(&format!("chair = sculpt('{RECIPE}', at=(1, 0, 2)) | edits('[{{\"remove\": \"leg\"}}]')")), "{listing}");
	for (script, says) in [
		("g = group(chair, box(1, 1, 1))", "a group or a list does not hold it"),
		("g = [sculpt(chair, at=(i, 0)) for i in range(2)]", "give each sculpt or copy its own name"),
		("chair = chair | color(red)", "a sculpt's colours are its parts' colours"),
		("x = sculpt(box(1, 1, 1))", "sculpt() takes the recipe as a text"),
		("x = sculpt(chair, scale=1000)", "a sculpt's scale is 0.01 to 100"),
		("x = box(1, 1, 1) | edits('[]')", "edits() goes on a sculpt"),
	] {
		let e = run(&mut doc, script, 0.5).unwrap_err();
		assert!(e.message.contains(says), "{script}: {}", e.message);
	}
	// a host's refusal is the thing's error at its line
	let needs = needs_of("bad = sculpt('{}')", &declarations_of(&doc)).unwrap();
	let refused = vec![Prepared { name: "bad".into(), answer: Value::obj(vec![("key", needs[0].recipe.get("key").unwrap().clone()), ("error", Value::str("Recipe refused at recipe.parts"))]) }];
	let e = eval_prepared(&mut doc, "bad = sculpt('{}')", EvalOptions { strict: false, revision: 2 }, &NoProbe, &refused).unwrap_err();
	assert_eq!((e.code, e.line), (ErrorCode::Script, Some(1)));
}

#[test]
fn a_listing_writes_a_copy_of_the_same_recipe_as_a_copy() {
	let mut doc = Document::new_project(Form::Human);
	run(&mut doc, &format!("tree = sculpt('{RECIPE}', at=(1, 2))\nt2 = sculpt(tree, at=(3, 4), turn=45, scale=1.2)\nt3 = sculpt('{RECIPE}', at=(5, 6))"), 0.5).unwrap();
	let listing = cc_lang::scene_as_script(&doc).unwrap();
	assert_eq!(listing.matches(RECIPE).count(), 1, "{listing}");
	assert!(listing.contains("t2 = sculpt(tree, at=(3, 0, 4), turn=45, scale=(1.2, 1.2, 1.2))"), "{listing}");
	assert!(listing.contains("t3 = sculpt(tree, at=(5, 0, 6), turn=0)"), "{listing}");
	// the listing run again makes the same records
	let rows = objects(&doc);
	let mut again = Document::new_project(Form::Human);
	let script: String = listing.lines().filter(|l| l.contains("sculpt(")).map(|l| l.split("  # ").next().unwrap()).collect::<Vec<_>>().join("\n");
	run(&mut again, &script, 0.5).unwrap();
	for (a, b) in rows.iter().zip(objects(&again).iter()) {
		for k in ["x", "z", "rot", "scaleX", "scaleY", "scaleZ", "recipe"] {
			assert_eq!(a.get(k), b.get(k), "{k}");
		}
	}
	// an edited source is no longer the copy's: the copy holds its own recipe again
	run(&mut doc, "tree = tree | edits('[{\"remove\": \"leg\"}]')", 0.5).unwrap();
	let listing = cc_lang::scene_as_script(&doc).unwrap();
	assert!(listing.contains(&format!("t2 = sculpt('{RECIPE}'")), "{listing}");
	assert!(listing.contains("t3 = sculpt(t2, at=(5, 0, 6), turn=0)") == false, "{listing}");
}

#[test]
fn in_a_box_project_the_words_are_no_words() {
	let doc = Document::new_project(Form::Box);
	let e = cc_lang::declare("x = sculpt('{}')", &declarations_of(&doc)).unwrap_err();
	assert!(e.message.contains("sculpt is no function here"), "{}", e.message);
}
