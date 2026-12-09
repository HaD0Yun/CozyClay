//! effect() (crate::run::effects, crate::effect_record): the record it writes, its refusals, where it is no word, what
//! inspect writes back, and the preset table against crate cc-gpu's copy. The comparison with the page's own tools on
//! generated scripts is the lane's measure (every kind and option, both ends of each range).

use cc_doc::model::{CharacterRecord, Document, Form, Posture};
use cc_doc::probe::{Aabb, Placement, Rest, SceneProbe};
use cc_doc::{ErrorCode, KernelError, KernelResult, Value};
use cc_lang::effect_record::{preset_value, stored_effect, KINDS};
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

fn effects(doc: &Document) -> Vec<Value> {
	doc.scene().unwrap().get("objects").unwrap().as_arr().unwrap().iter().filter(|o| o.get("renderer").and_then(Value::as_str) == Some("effect")).cloned().collect()
}

fn json(text: &str) -> Value {
	cc_doc::json::parse(text).unwrap()
}

#[test]
fn an_effect_is_stored_as_the_page_stores_it() {
	let mut doc = Document::new_project(Form::Human);
	let out = run(&mut doc, "cup = box(0.1, 0.12, 0.1, at=(0.5, 0.8, 0))\nsteam = effect(steam, at=cup, turn=(90, 30, -200), rate=40, wind=(0.1, 0, 0), color=\"#ABC\")").unwrap();
	assert_eq!(out.added, vec!["cup", "steam"]);
	let row = &effects(&doc)[0];
	let want = json(r##"{"id":"effect-k1","name":"steam","renderer":"effect","x":0.5,"y":0.92,"z":0,"rot":30,"rotX":90,"rotZ":160,"scaleX":1,"scaleY":1,"scaleZ":1,"path":null,"color":"#7fd4f0","parent":null,"attach":null,"hidden":false,"footprint":{"width":0,"depth":0},"height":0,"supportY":0,"effect":{"preset":"steam","rate":40,"life":2,"size":0.03,"grow":4,"speed":0.1,"spread":0.2,"gravity":-0.45,"opacity":0.2,"width":0,"wind":{"x":0.1,"y":0,"z":0},"area":{"x":0.07,"y":0,"z":0.07},"color":"#aabbcc","additive":false,"seed":1}}"##);
	assert_eq!(row.to_json(), want.to_json());
	// declared again: the same record id, the new numbers; declared again unchanged: nothing written
	let out = run(&mut doc, "steam = effect(fire, at=(1, 0), seed=7)").unwrap();
	assert_eq!(out.changed, vec!["steam"]);
	let row = &effects(&doc)[0];
	assert_eq!(row.get("id").and_then(Value::as_str), Some("effect-k1"));
	assert_eq!(row.get("effect").unwrap().to_json(), stored_effect(&json(r#"{"preset":"fire","seed":7}"#)).to_json());
	assert_eq!(run(&mut doc, "steam = effect(fire, at=(1, 0), seed=7)").unwrap().same, vec!["steam"]);
}

#[test]
fn a_new_kind_loads_its_defaults_and_keeps_the_seed() {
	// effectPresetSet: a new preset is written out in full first, the seed of the record kept (1 on a new one)
	let fire = stored_effect(&json(r#"{"preset":"fire","rate":40}"#));
	assert_eq!(fire.get("rate").and_then(Value::as_f64), Some(40.0));
	assert_eq!(fire.get("additive").and_then(Value::as_bool), Some(true));
	assert_eq!(fire.get("seed").and_then(Value::as_f64), Some(1.0));
	assert_eq!(fire.get("area").unwrap().to_json(), r#"{"x":0.22,"y":0,"z":0.22}"#);
}

#[test]
fn values_outside_the_page_s_ranges_are_refused_at_their_line() {
	for (script, part) in [
		("e = effect(fire, rate=2000.5)", "rate is 0 to 2000"),
		("e = effect(fire, life=0.01)", "life is 0.05 to 12"),
		("e = effect(fire, wind=(0, 21, 0))", "wind (x, y, z) is -20 to 20"),
		("e = effect(fire, area=(-1, 0, 0))", "area (x, y, z) is 0 to 100"),
		("e = effect(fire, seed=1.5)", "seed is a whole number"),
		("e = effect(fire, additive=2)", "additive is true or false"),
		("e = effect(flame)", "kind is one of smoke, exhale"),
		("e = effect(fire, sparkle=1)", "effect() takes"),
		("e = [effect(fire), box(1, 1, 1)]", "an effect is a whole thing"),
		("e = color(effect(fire), red)", "an effect's colour is its color="),
	] {
		let mut doc = Document::new_project(Form::Human);
		let e = run(&mut doc, &format!("a = box(1, 1, 1)\n{script}")).unwrap_err();
		assert!(e.message.contains(part), "{script}: {}", e.message);
		assert_eq!(e.line, Some(2), "{script}");
		assert!(effects(&doc).is_empty());
	}
}

#[test]
fn in_a_box_project_effect_is_no_word() {
	let mut doc = Document::new_project(Form::Box);
	let e = cc_lang::eval(&mut doc, "e = effect(fire)", EvalOptions { strict: false, revision: 1 }, &NoProbe).unwrap_err();
	assert!(e.message.contains("effect is no function here"), "{}", e.message);
}

#[test]
fn the_listing_writes_the_whole_effect_and_writes_it_again() {
	let mut doc = Document::new_project(Form::Human);
	run(&mut doc, "e = effect(snow, at=(1, 2, 3), turn=45, area=(4, 1, 4), additive=true)\ne = e | move(1, 0)").unwrap();
	let listing = cc_lang::scene_as_script(&doc).unwrap();
	let line = listing.lines().find(|l| l.starts_with("e = ")).unwrap();
	assert!(line.starts_with("e = effect(\"snow\", at=(2, 2, 3), turn=45, area=(4, 1, 4), additive=true)"), "{line}");
	let before = effects(&doc)[0].clone();
	let mut again = Document::new_project(Form::Human);
	run(&mut again, line.split("  #").next().unwrap()).unwrap();
	let after = &effects(&again)[0];
	assert_eq!(after.get("effect").unwrap().to_json(), before.get("effect").unwrap().to_json());
	assert_eq!([after.get("x"), after.get("y"), after.get("z"), after.get("rot")].map(|v| v.unwrap().to_json()), [before.get("x"), before.get("y"), before.get("z"), before.get("rot")].map(|v| v.unwrap().to_json()));
}

/// crate cc-gpu holds the same preset table for the drawing (src/effects.rs `EFFECT_PRESETS`): read from its source,
/// each preset's numbers, colour and additive equal this crate's.
#[test]
fn the_preset_table_is_cc_gpu_s() {
	let source = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../cc-gpu/src/effects.rs")).unwrap();
	for kind in KINDS {
		let line = source.lines().find(|l| l.contains(&format!("Preset {{ name: \"{kind}\""))).unwrap_or_else(|| panic!("{kind} in cc-gpu"));
		let p = preset_value(kind).unwrap();
		for key in ["rate", "life", "size", "grow", "speed", "spread", "gravity", "opacity", "width"] {
			let n = p.get(key).and_then(Value::as_f64).unwrap();
			let text = line.split(&format!(" {key}: ")).nth(1).unwrap().split(',').next().unwrap().trim().trim_end_matches('}').trim();
			assert_eq!(text.parse::<f64>().unwrap(), n, "{kind}.{key}");
		}
		for key in ["wind", "area"] {
			let v = p.get(key).unwrap();
			let text = line.split(&format!(" {key}: ")).nth(1).unwrap();
			let want = if text.starts_with("ZERO") { [0.0; 3] } else {
				let inner = text.trim_start_matches("vec(").split(')').next().unwrap();
				let n: Vec<f64> = inner.split(',').map(|x| x.trim().parse().unwrap()).collect();
				[n[0], n[1], n[2]]
			};
			assert_eq!([v.get("x"), v.get("y"), v.get("z")].map(|a| a.and_then(Value::as_f64).unwrap()), want, "{kind}.{key}");
		}
		assert!(line.contains(&format!("color: \"{}\"", p.get("color").and_then(Value::as_str).unwrap())), "{kind}.color");
		assert!(line.contains(&format!("additive: {}", p.get("additive").and_then(Value::as_bool).unwrap())), "{kind}.additive");
	}
}

#[test]
fn a_name_that_turns_from_a_thing_to_an_effect_gets_a_new_record() {
	// an effect's row and a sculpt's row hold different fields: a name declared as the other kind is made again
	let mut doc = Document::new_project(Form::Human);
	run(&mut doc, "e = box(0.2, 0.2, 0.2, at=(1, 0))").unwrap();
	assert_eq!(run(&mut doc, "e = effect(fire, at=(1, 0.2, 0))").unwrap().added, vec!["e"]);
	let rows = doc.scene().unwrap().get("objects").unwrap().as_arr().unwrap().clone();
	assert_eq!(rows.len(), 1);
	assert_eq!(rows[0].get("renderer").and_then(Value::as_str), Some("effect"));
	assert!(rows[0].get("recipe").is_none());
	assert_eq!(run(&mut doc, "e = box(0.2, 0.2, 0.2, at=(1, 0))").unwrap().added, vec!["e"]);
	let rows = doc.scene().unwrap().get("objects").unwrap().as_arr().unwrap().clone();
	assert_eq!(rows.len(), 1);
	assert_eq!(rows[0].get("renderer").and_then(Value::as_str), Some("sculpt"));
	assert!(rows[0].get("effect").is_none());
}
