//! A human project's scripts against the base's own Studio functions (tests/human/human.json, made by
//! tests/human/generate.mjs from a description of each case's content, CONTRACT-HUMAN.md 3): for every script
//! - `prepare` (cc_lang::human::needs_of) names the things whose parts are not all plain boxes, each recipe as the
//!   content describes it, numbers to 9 decimals;
//! - `eval` with the recipes the Studio's functions made of them writes the document the Studio's functions build
//!   for the same content (ids by role, numbers to 9 decimals; the project's name, savedAt, shot names and the
//!   kernel block left out), or refuses at the expected line with the expected sentence;
//! - the motion asks in the kernel block are the content's (words, the people by their place in the cast, frames),
//!   each `asked`.
//! A person's box is a double here (its standing box at its place, as the generator's frameDraft reads it): the
//! body's box is the body lane's. Each difference is either listed as meant, with its reason, or the test fails.

use cc_doc::json::{self, Value};
use cc_doc::math;
use cc_doc::model::{CharacterRecord, Document, Form, Posture};
use cc_doc::probe::{Aabb, Placement, Rest, SceneProbe};
use cc_doc::{ErrorCode, KernelError, KernelResult};
use cc_lang::human::{asks_of, eval_prepared, needs_of, AskStatus, Prepared};
use cc_lang::{Declarations, EvalOptions};

/// A rig figure's standing box at its place (src/character-kind.js proxyFigureBounds of posture stand).
struct Standing;

impl SceneProbe for Standing {
	fn rest_height(&self, _doc: &Document, _posture: Posture, _x: f64, _z: f64, _heading: f64, _scale: f64) -> KernelResult<Rest> {
		Err(KernelError::new(ErrorCode::NotFound, "no rest is asked in a human project"))
	}
	fn placement_at(&self, c: &CharacterRecord, _frame: f64) -> KernelResult<Placement> {
		Ok(Placement { x: c.x, y: c.y, z: c.z, heading: c.rot, posture: Posture::Stand })
	}
	fn person_bounds(&self, c: &CharacterRecord, _frame: f64) -> KernelResult<Aabb> {
		let a = c.rot * std::f64::consts::PI / 180.0;
		let (cos, sin) = (a.cos(), a.sin());
		let mut b = Aabb { min: [f64::INFINITY; 3], max: [f64::NEG_INFINITY; 3] };
		for lx in [-0.25, 0.25] {
			for ly in [0.0, 1.7] {
				for lz in [-0.11, 0.11] {
					let (lx, ly, lz) = (lx * c.scale, ly * c.scale, lz * c.scale);
					let w = [c.x + lx * cos + lz * sin, c.y + ly, c.z - lx * sin + lz * cos];
					for i in 0..3 {
						b.min[i] = b.min[i].min(w[i]);
						b.max[i] = b.max[i].max(w[i]);
					}
				}
			}
		}
		Ok(b)
	}
}

fn role(id: &str) -> String {
	let parts: Vec<&str> = id.split('-').collect();
	parts.iter().take_while(|p| !(p.chars().all(|c| c.is_ascii_digit()) || (p.starts_with('k') && p.len() > 1 && p[1..].chars().all(|c| c.is_ascii_digit())))).copied().collect::<Vec<_>>().join("-")
}

fn r9(v: &Value) -> Value {
	match v {
		Value::Num(n) => Value::Num(math::round(n * 1e9) / 1e9),
		Value::Arr(items) => Value::Arr(items.iter().map(r9).collect()),
		Value::Obj(fields) => Value::Obj(fields.iter().map(|(k, v)| (k.clone(), r9(v))).collect()),
		other => other.clone(),
	}
}

fn comparable(doc: &Document) -> Value {
	let mut root = doc.root.clone();
	root.remove("name");
	root.remove("savedAt");
	if let Some(scene) = root.get_mut("scenes").and_then(|s| s.get_mut("scenes")).and_then(Value::as_arr_mut).and_then(|l| l.get_mut(0)) {
		if let Some(stage) = scene.get_mut("stage") {
			stage.remove("kernel");
		}
		if let Some(shots) = scene.get_mut("shotDocument").and_then(|d| d.get_mut("shots")).and_then(Value::as_arr_mut) {
			for shot in shots {
				shot.remove("name");
			}
		}
	}
	fn walk(v: &Value, key: &str, seen: &mut Vec<(String, String)>) -> Value {
		match v {
			Value::Num(n) => Value::Num(math::round(n * 1e9) / 1e9),
			Value::Str(s) if key == "id" || key == "subjectIds" => {
				if let Some((_, r)) = seen.iter().find(|(k, _)| k == s) {
					return Value::str(r.clone());
				}
				let r = format!("{}#{}", role(s), seen.len());
				seen.push((s.clone(), r.clone()));
				Value::str(r)
			}
			Value::Arr(items) => Value::Arr(items.iter().map(|i| walk(i, key, seen)).collect()),
			Value::Obj(fields) => Value::Obj(fields.iter().map(|(k, v)| (k.clone(), walk(v, k, seen))).collect()),
			other => other.clone(),
		}
	}
	walk(&root, "", &mut Vec::new())
}

/// A cast id as its place in the document's cast.
fn cast_place(doc: &Document, id: &str) -> Value {
	doc.characters().iter().position(|c| c.id == id).map(|i| Value::num(i as f64)).unwrap_or(Value::Null)
}

#[test]
fn human_scripts_write_the_studio_s_documents() {
	let text = std::fs::read_to_string(format!("{}/tests/human/human.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
	let cases = json::parse(&text).unwrap();
	let cases = cases.as_arr().unwrap();
	let (mut same_doc, mut refused_same, mut prepared_same, mut asks_same) = (0, 0, 0, 0);
	let mut differ = Vec::new();
	for case in cases {
		let name = case.get("name").and_then(Value::as_str).unwrap();
		let script = case.get("script").and_then(Value::as_str).unwrap();
		// prepare: the recipes the content describes
		let want_prepare = case.get("prepare").and_then(Value::as_obj).unwrap();
		match needs_of(script, &Declarations::default()) {
			Ok(needs) => {
				let got: Vec<(String, Value)> = needs.iter().map(|n| (n.name.clone(), r9(&n.recipe))).collect();
				let want: Vec<(String, Value)> = want_prepare.iter().map(|(n, r)| (n.clone(), r9(r))).collect();
				if got == want {
					prepared_same += 1;
				} else {
					differ.push(format!("{name}: prepare answers {}, the content {}", Value::Arr(got.iter().map(|(n, r)| Value::obj(vec![("name", Value::str(n.clone())), ("recipe", r.clone())])).collect()).to_json(), Value::Obj(want).to_json()));
				}
			}
			Err(e) if case.get("ok") == Some(&Value::Bool(false)) && e.code == ErrorCode::Script => prepared_same += 1,
			Err(e) => differ.push(format!("{name}: prepare refuses: {}", e.message)),
		}
		// eval with the Studio's recipes
		let prepared: Vec<Prepared> = case.get("recipes").and_then(Value::as_obj).unwrap().iter().map(|(n, a)| Prepared { name: n.clone(), answer: a.clone() }).collect();
		let mut doc = Document::new_project(Form::Human);
		let got = eval_prepared(&mut doc, script, EvalOptions { strict: false, revision: 2 }, &Standing, &prepared).map(|_| doc);
		if case.get("ok") == Some(&Value::Bool(true)) {
			let want = Document::from_value(case.get("document").unwrap().clone()).unwrap();
			match got {
				Ok(doc) => {
					if comparable(&doc).to_json() == comparable(&want).to_json() {
						same_doc += 1;
					} else {
						let (g, w) = (comparable(&doc).to_json_pretty(1), comparable(&want).to_json_pretty(1));
						let first = g.lines().zip(w.lines()).enumerate().find(|(_, (a, b))| a != b).map(|(i, (a, b))| format!("line {i}: kernel {a} base {b}")).unwrap_or_else(|| "lengths differ".into());
						differ.push(format!("{name}: documents differ: {first}\n  {script:?}"));
						continue;
					}
					// the asks: words, people by their place in the cast, frames, all asked
					let asks = asks_of(&doc).unwrap();
					let got: Vec<Value> = asks.iter().map(|a| Value::obj(vec![("name", Value::str(a.name.clone())), ("words", Value::str(a.words.clone())), ("who", Value::Arr(a.who.iter().map(|id| cast_place(&doc, id)).collect())), ("frames", a.frames.map(|f| Value::num(f as f64)).unwrap_or(Value::Null)), ("asked", Value::Bool(a.status == AskStatus::Asked))])).collect();
					let want_asks: Vec<Value> = case
						.get("asks")
						.and_then(Value::as_arr)
						.unwrap()
						.iter()
						.map(|a| {
							let who = a.get("who").and_then(Value::as_arr).unwrap().iter().map(|id| cast_place(&want, id.as_str().unwrap())).collect();
							Value::obj(vec![("name", a.get("name").unwrap().clone()), ("words", a.get("words").unwrap().clone()), ("who", Value::Arr(who)), ("frames", a.get("frames").unwrap().clone()), ("asked", Value::Bool(true))])
						})
						.collect();
					if got == want_asks {
						asks_same += 1;
					} else {
						differ.push(format!("{name}: asks {} against {}", Value::Arr(got).to_json(), Value::Arr(want_asks).to_json()));
					}
				}
				Err(e) => differ.push(format!("{name}: the Studio builds a document, the kernel refuses at line {:?}: {}\n  {script:?}", e.line, e.message)),
			}
		} else {
			let line = case.get("line").and_then(Value::as_f64).unwrap() as u32;
			let contains = case.get("contains").and_then(Value::as_str).unwrap();
			match got {
				Err(e) if e.line == Some(line) && e.message.contains(contains) => refused_same += 1,
				Err(e) => differ.push(format!("{name}: refused at line {:?} with {:?}; expected line {line} with {contains:?}", e.line, e.message)),
				Ok(_) => differ.push(format!("{name}: written; expected a refusal at line {line} with {contains:?}\n  {script:?}")),
			}
		}
	}
	println!("human scripts: {} cases, {same_doc} the Studio's document (asks equal in {asks_same}), {refused_same} refused at the expected line with the expected sentence, prepare equal in {prepared_same}, {} different", cases.len(), differ.len());
	assert!(differ.is_empty(), "{} differ:\n{}", differ.len(), differ.join("\n"));
}
