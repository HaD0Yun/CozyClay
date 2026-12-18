//! shown() (crate::run::span_word, crate::span_record): the vis track it writes into the take that holds the thing,
//! what the eval says, its refusals, where it is no word, and what inspect writes back. The comparison with the page's
//! own functions on generated scripts is the lane's measure (lang, 024h).

use cc_doc::model::{CharacterRecord, Document, Form, Posture};
use cc_doc::probe::{Aabb, Placement, Rest, SceneProbe};
use cc_doc::{ErrorCode, KernelError, KernelResult, Value};
use cc_lang::human::eval_prepared;
use cc_lang::span_record::{from_base64, to_base64};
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
fn fixture(name: &str) -> Document {
	let text = std::fs::read_to_string(format!("{}/../../fixtures-human/{name}.cclayproject", env!("CARGO_MANIFEST_DIR"))).unwrap();
	Document::from_value(cc_doc::json::parse(&text).unwrap()).unwrap()
}
fn rows(doc: &Document) -> Vec<Value> {
	doc.scene().unwrap().path(&["stage", "characters"]).unwrap().as_arr().unwrap().to_vec()
}
fn vis(doc: &Document, row: usize, id: &str) -> Option<Vec<u8>> {
	let r = rows(doc);
	let track = r[row].path(&["motionTake", "spec", "raw", "objects", id])?;
	track.get("vis").and_then(Value::as_str).map(|t| from_base64(t).unwrap())
}

#[test]
fn a_span_is_a_vis_track_of_the_first_take() {
	let mut doc = fixture("h01-stand");
	let out = run(&mut doc, "fire = effect(\"fire\", at=(0.5, 0.2, 1)) | shown(10, 20)").unwrap();
	let v = vis(&doc, 0, "effect-k1").unwrap();
	assert_eq!(v.len(), 96);
	assert!(v.iter().enumerate().all(|(f, b)| *b == ((10..=20).contains(&f)) as u8));
	assert!(out.notes.iter().any(|n| n.starts_with("fire: shown on frames 10-20 of char-h1's take (96 frames)")), "{:?}", out.notes);
	// the take's saved scene lists the effect, as motion.v4.install saves it
	assert!(rows(&doc)[0].path(&["motionTake", "scene", "others", "effect-k1"]).is_some());
	// listed and run again on the base: the same track
	let listing = cc_lang::scene_as_script(&doc).unwrap();
	assert!(listing.contains("| shown(10, 20)"), "{listing}");
	// a span over every frame writes none; removing the spans takes the track out
	run(&mut doc, "fire = effect(\"fire\", at=(0.5, 0.2, 1)) | shown(0, 95)").unwrap();
	assert!(rows(&doc)[0].path(&["motionTake", "spec", "raw", "objects", "effect-k1"]).is_none());
	run(&mut doc, "fire = effect(\"fire\", at=(0.5, 0.2, 1)) | shown(3, 4) | shown(90, 200)").unwrap();
	let v = vis(&doc, 0, "effect-k1").unwrap();
	assert_eq!((v[2], v[3], v[4], v[5], v[89], v[90], v[95]), (0, 1, 1, 0, 0, 1, 1));
	run(&mut doc, "fire = effect(\"fire\", at=(0.5, 0.2, 1))").unwrap();
	assert!(rows(&doc)[0].path(&["motionTake", "spec", "raw", "objects", "effect-k1"]).is_none());
}

#[test]
fn a_take_that_moves_the_thing_gets_the_bytes_beside_its_track_and_a_later_eval_writes_them_again() {
	let mut doc = fixture("h04-two");
	run(&mut doc, "lamp = light(\"point\", at=(1, 2, 1)) | shown(5, 9)").unwrap();
	assert!(vis(&doc, 0, "light-k1").is_some());
	// a later motion replaces the take: the next eval writes the span again
	let fresh = fixture("h04-two");
	let take = rows(&fresh)[0].get("motionTake").cloned().unwrap();
	doc.scene_mut().unwrap().get_mut("stage").unwrap().get_mut("characters").unwrap().as_arr_mut().unwrap()[0].set("motionTake", take);
	assert!(vis(&doc, 0, "light-k1").is_none());
	run(&mut doc, "pot = box(0.2, 0.2, 0.2)").unwrap();
	assert!(vis(&doc, 0, "light-k1").is_some());
	// the existing { pos, quat } track of sculpt-2 keeps its key order with vis last
	let track = rows(&doc)[0].path(&["motionTake", "spec", "raw", "objects", "sculpt-2"]).cloned().unwrap();
	assert_eq!(track.as_obj().unwrap().iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["pos", "quat"]);
}

#[test]
fn no_take_stores_nothing_and_says_so() {
	let mut doc = fixture("h01-stand.before");
	let out = run(&mut doc, "fire = effect(\"fire\") | shown(1, 2)").unwrap();
	assert!(out.notes.iter().any(|n| n.starts_with("fire: shown(1, 2) is not stored")), "{:?}", out.notes);
}

#[test]
fn refused_at_its_line_and_no_word_in_a_box_project() {
	for (script, says) in [
		("t = box(1, 1, 1) | shown(5, 4)", "is before its first frame"),
		("t = box(1, 1, 1) | shown(-1, 4)", "is a whole frame from 0 to 28799"),
		("t = box(1, 1, 1) | shown(1.5, 4)", "is a whole frame from 0 to 28799"),
		("t = box(1, 1, 1) | shown(0, 28800)", "is a whole frame from 0 to 28799"),
		("t = box(1, 1, 1) | shown(3)", "shown(from, to)"),
		("p = person(at=(1, 1)) | shown(1, 2)", "a person is shown on every frame"),
		("t = group(box(1, 1, 1) | shown(1, 2), box(1, 1, 1, at=(2, 0)))", "and so is shown()"),
	] {
		let mut doc = Document::new_project(Form::Human);
		let e = run(&mut doc, script).unwrap_err();
		assert!(e.message.contains(says), "{script}: {}", e.message);
		assert_eq!(e.line, Some(1));
	}
	let mut doc = Document::new_project(Form::Box);
	let e = run(&mut doc, "t = box(1, 1, 1) | shown(1, 2)").unwrap_err();
	assert!(e.message.contains("shown is no function here"), "{}", e.message);
	assert_eq!(to_base64(&[0, 1]), "AAE=");
}

#[test]
fn the_take_the_studio_reads_holds_the_span_when_two_takes_track_the_thing() {
	// objectTracksOf lets a later row's track of an id replace an earlier one's: the span goes into the later take
	let mut doc = fixture("h04-two");
	run(&mut doc, "lamp = light(\"point\", at=(1, 2, 1))").unwrap();
	let moving = Value::obj(vec![("pos", Value::str(to_base64(&[0; 12]))), ("quat", Value::str(to_base64(&[0; 16])))]);
	for row in doc.scene_mut().unwrap().get_mut("stage").unwrap().get_mut("characters").unwrap().as_arr_mut().unwrap() {
		row.get_mut("motionTake").unwrap().get_mut("spec").unwrap().get_mut("raw").unwrap().get_mut("objects").unwrap().set("light-k1", moving.clone());
	}
	let out = run(&mut doc, "lamp = light(\"point\", at=(1, 2, 1)) | shown(5, 9)").unwrap();
	assert!(vis(&doc, 0, "light-k1").is_none());
	assert!(vis(&doc, 1, "light-k1").is_some());
	assert!(out.notes.iter().any(|n| n.starts_with("lamp: shown on frames 5-9 of lowvis-b's take")), "{:?}", out.notes);
}
