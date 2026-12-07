//! What measuring from the document's data makes possible that reading a drawn page could not (the base's set view
//! only holds objects the stage has drawn: src/box-person-probe.js setView, "An object the stage has not drawn at all
//! yet is not in the view"; tools/base-limits.mjs shows that side in Node):
//! - an object added in the same edit is measured at once;
//! - the answer does not depend on when, or whether, anything was drawn.

use cc_doc::json::{self, Value};
use cc_doc::model::Document;
use cc_measure::{FactKind, MeasureOptions};

fn read(name: &str) -> Document {
	Document::parse(&std::fs::read_to_string(format!("{}/../../fixtures/{name}.cclayproject", env!("CARGO_MANIFEST_DIR"))).unwrap()).unwrap()
}

/// A bench record made the way the Studio makes one (a sculpt of one plain box).
fn bench(id: &str, x: f64, z: f64, top: f64) -> Value {
	json::parse(&format!(r##"{{"id":"{id}","name":"new bench","renderer":"sculpt","x":{x},"y":0,"z":{z},"rot":0,"rotX":0,"rotZ":0,"scaleX":1,"scaleY":1,"scaleZ":1,"path":null,"color":"#c2c6c8","parent":null,"recipe":{{"version":1,"parts":[{{"id":"b1","shape":"box","size":[1.2,{top},0.5],"position":[0,{},0],"rotation":[0,0,0],"color":"#8a5a3c","roundness":0.1}}]}}}}"##, top / 2.0)).unwrap()
}

#[test]
fn an_object_added_in_the_same_edit_is_measured_at_once() {
	// 05-overlap-gap: "pat" walks from z -2 to z 2 at x -1. Put a new bench across that walk in the same edit.
	let mut doc = read("05-overlap-gap");
	let before = cc_measure::person_facts(&doc).unwrap();
	assert!(!before.iter().any(|f| f.data.get("objectId").and_then(Value::as_str) == Some("sculpt-new")));
	doc.scene_mut().unwrap().get_mut("objects").unwrap().as_arr_mut().unwrap().push(bench("sculpt-new", -1.0, -1.2, 0.45));
	let after = cc_measure::person_facts(&doc).unwrap();
	let hit: Vec<_> = after.iter().filter(|f| f.data.get("objectId").and_then(Value::as_str) == Some("sculpt-new")).collect();
	assert_eq!(hit.len(), 1, "{after:#?}");
	assert_eq!(hit[0].kind, FactKind::Inside);
	// the base measures the same once its stage has drawn the bench (tools/base-limits.mjs): frames 8-19
	assert_eq!(hit[0].frames, (8, 19));
	assert!(hit[0].text.contains("overlaps sculpt-new \"new bench\", up to 0.45 m of the box's height"), "{}", hit[0].text);
	// and a seat added in the same edit is what a rest height lands on
	let rest = cc_measure::rest_height(&doc, cc_doc::model::Posture::Sit, -1.0, -1.2, 0.0, 1.0).unwrap();
	assert_eq!((rest.y, rest.on.as_deref()), (0.45, Some("sculpt-new")));
}

#[test]
fn measuring_does_not_depend_on_drawing() {
	let doc = read("05-overlap-gap");
	let options = MeasureOptions { frames: vec![30, 140] };
	let first = cc_measure::facts(&doc, &options).unwrap();
	// draw every shot at many frames and the plan, in any order, then measure again: the same facts
	let shots = doc.shots();
	for frame in [159u32, 0, 77, 120, 3] {
		for s in &shots {
			let _ = cc_measure::camera_at(&doc, &s.id, frame as f64).unwrap();
		}
	}
	let again = cc_measure::facts(&doc, &options).unwrap();
	assert_eq!(first, again);
	// a copy of the document read from its text gives the same facts: nothing outside the document is read
	let copy = Document::parse(&doc.to_json()).unwrap();
	assert_eq!(cc_measure::facts(&copy, &options).unwrap(), first);
	// and the asked frames are measured: shot "behind" (120-159) gains frame 140 among its sampled frames
	let behind = first.iter().find(|f| f.kind == FactKind::Behind).unwrap();
	assert_eq!(behind.frames, (120, 159));
}

#[test]
fn a_hidden_object_leaves_the_set_and_its_fact_goes() {
	let mut doc = read("05-overlap-gap");
	let wall_overlap = |d: &Document| cc_measure::person_facts(d).unwrap().iter().any(|f| f.kind == FactKind::Inside && f.data.get("objectId").and_then(Value::as_str) == Some("sculpt"));
	assert!(wall_overlap(&doc));
	let objects = doc.scene_mut().unwrap().get_mut("objects").unwrap().as_arr_mut().unwrap();
	objects[0].set("hidden", Value::Bool(true));
	assert!(!wall_overlap(&doc));
}

#[test]
fn a_shot_without_a_camera_key_is_named_as_not_measured() {
	// a shot made in the page before any camera key was set: no framing fact can be measured, and that is said
	let mut doc = read("01-sit-walk");
	let shot_id = doc.shots()[0].id.clone();
	doc.scene_mut().unwrap().get_mut("shotDocument").unwrap().get_mut("shots").unwrap().as_arr_mut().unwrap()[0].set("cameraKeys", Value::Arr(vec![]));
	let doc = Document::parse(&doc.to_json()).unwrap();
	let facts = cc_measure::facts(&doc, &MeasureOptions::default()).unwrap();
	assert!(!facts.iter().any(|f| f.subject == shot_id && f.kind != FactKind::NotMeasured));
	let said: Vec<_> = facts.iter().filter(|f| f.subject == shot_id && f.kind == FactKind::NotMeasured).collect();
	assert_eq!(said.len(), 1);
	assert_eq!(said[0].text, "no camera key: its camera is not sampled, its framing not measured, and it cannot be drawn");
	assert!(doc.uninterpreted().iter().any(|u| u.what == "shot" && u.id == shot_id));
	assert_eq!(cc_measure::camera_at(&doc, &shot_id, 0.0).unwrap_err().code, cc_doc::ErrorCode::NotFound);
}
