//! Things that move over time (CONTRACT.md 20): what the words write into the document and what the eval tells.
//! The Studio's own reading of these documents is measured by fixtures-moving/measure.mjs.

use cc_doc::model::{Document, Form};
use cc_doc::route::{self, Placer, Take};
use cc_doc::Value;
use cc_lang::{eval, EvalOptions};
use cc_measure::Probe;

fn run(form: Form, script: &str) -> (Document, Result<cc_lang::EvalOutcome, cc_doc::KernelError>) {
	let mut doc = Document::new_project(form);
	let out = eval(&mut doc, script, EvalOptions::default(), &Probe);
	(doc, out)
}

fn object<'a>(doc: &'a Document, name: &str) -> &'a Value {
	let id = doc.scene().unwrap().path(&["stage", "kernel", "names"]).unwrap().as_arr().unwrap().iter().find(|n| n.get("name").and_then(Value::as_str) == Some(name)).unwrap().get("id").unwrap().as_str().unwrap().to_string();
	doc.object_value(&id).unwrap()
}

#[test]
fn a_thing_is_at_each_pin_at_its_frame() {
	let (doc, out) = run(Form::Box, "c = box(1, 1, 2) | pin(24) | pin(72, (6, 0)) | pin(120, (6, 1.5, 8))");
	let out = out.unwrap();
	let path = object(&doc, "c").get("path").filter(|p| !p.is_null()).cloned().unwrap();
	let take = Take::of(&doc);
	for (frame, want) in [(0.0, [0.0, 0.0, 0.0]), (24.0, [0.0, 0.0, 0.0]), (72.0, [6.0, 0.0, 0.0]), (120.0, [6.0, 1.5, 8.0]), (359.0, [6.0, 1.5, 8.0])] {
		let at = route::transform_at(Some(&path), frame, take).unwrap();
		// a wait ends a millionth of the route along (cc_lang::moving::WAIT_FRACTION): 14 micrometres here
		let near = if frame == 24.0 { 2e-5 } else { 1e-6 };
		assert!((at.x - want[0]).abs() < near && (at.y - want[1]).abs() < near && (at.z - want[2]).abs() < near, "f{frame}: {at:?}");
	}
	assert!(out.notes.iter().any(|n| n.starts_with("c: route ") && n.contains("f0-f24 (0, 0, 0)") && n.contains("f120 (6, 1.5, 8)")), "{:?}", out.notes);
}

#[test]
fn what_goes_with_a_thing_is_carried_by_its_route() {
	let (doc, out) = run(Form::Box, "cart = box(2, 1, 3) | pin(96, (10, 0))\nload = box(0.5, 0.5, 0.5) | on(cart) | with(cart)\nana = person(stand, at=(0, 1)) | with(cart)");
	out.unwrap();
	let cart = object(&doc, "cart").get("id").unwrap().as_str().unwrap().to_string();
	assert_eq!(object(&doc, "load").get("parent").and_then(Value::as_str), Some(cart.as_str()));
	let ana = doc.characters().into_iter().next().unwrap();
	assert_eq!(ana.parent.as_deref(), Some(cart.as_str()));
	let placer = Placer::of(&doc);
	let at = route::apply(&placer.world_at(&object(&doc, "load").get("id").unwrap().as_str().unwrap().to_string(), 96.0).unwrap(), [0.0, 0.0, 0.0]);
	// the cart turns to face its way (+x) at once, so what stands on it turns about its spot with it
	assert!((at[0] - 10.0).abs() < 1e-6 && (at[1] - 1.0).abs() < 1e-6 && at[2].abs() < 1e-6, "{at:?}");
}

#[test]
fn what_the_document_cannot_hold_is_refused_at_its_line() {
	for (script, line, says) in [
		("c = box(1, 1, 1) | pin(40, (3, 0)) | pin(80) | pin(120, (6, 0))", 1, "cannot stop at frame 40"),
		("c = box(1, 1, 1)\nd = box(1, 1, 1) | pin(360, (3, 0))", 2, "past the timeline's last frame 359"),
		("c = box(1, 1, 1) | pin(200, (0.08, 0))", 1, "0.01 to 50 m/s"),
		("c = box(1, 1, 1) | pin(10, (250, 0))", 1, "outside a route's limits"),
		("c = box(1, 1, 1) | with(c)", 1, "with() names a thing declared before it"),
		("a = box(1, 1, 1)\nb = box(1, 1, 1) | with(a)\na = a | with(b)", 3, "makes no loop"),
	] {
		let (_, out) = run(Form::Box, script);
		let e = out.expect_err(script);
		assert_eq!(e.line, Some(line), "{script}: {}", e.message);
		assert!(e.message.contains(says), "{script}: {}", e.message);
	}
	let (_, out) = run(Form::Human, "cart = box(2, 1, 3) | pin(96, (10, 0))\nbo = person(at=(0, 1)) | with(cart)");
	assert!(out.expect_err("rig rider").message.contains("ask with motion"));
}

#[test]
fn words_taken_back_take_the_fields_back() {
	let mut doc = Document::new_project(Form::Box);
	eval(&mut doc, "cart = box(2, 1, 3) | pin(96, (10, 0))\nload = box(0.5, 0.5, 0.5) | on(cart) | with(cart)", EvalOptions::default(), &Probe).unwrap();
	eval(&mut doc, "cart = box(2, 1, 3)\nload = box(0.5, 0.5, 0.5) | on(cart)", EvalOptions::default(), &Probe).unwrap();
	assert!(object(&doc, "cart").get("path").unwrap().is_null());
	assert!(object(&doc, "load").get("parent").unwrap().is_null());
}
