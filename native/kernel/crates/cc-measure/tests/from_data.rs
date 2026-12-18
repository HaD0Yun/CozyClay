//! What measuring from the document's data makes possible that reading a drawn page could not (the base's set view
//! only holds objects the stage has drawn: src/box-person-probe.js setView, "An object the stage has not drawn at all
//! yet is not in the view"; tools/base-limits.mjs showed that side in Node before the JS was deleted, commit 6926e99):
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
	// the base measures the same once its stage has drawn the bench (tools/base-limits.mjs, deleted with the JS, commit 6926e99): frames 8-19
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
	assert_eq!(said[0].text, "no camera key: its camera is not sampled and its framing not measured; shot pictures, sheets and videos (cozykernel, on the GPU) draw it through the shot camera's preset framing (medium, around the active figure), which no key moves");
	assert!(doc.uninterpreted().iter().any(|u| u.what == "shot" && u.id == shot_id));
	assert_eq!(cc_measure::camera_at(&doc, &shot_id, 0.0).unwrap_err().code, cc_doc::ErrorCode::NotFound);
}

/// A one-box record as the scene language writes it: sides and the part's middle rounded to 0.001.
fn seat(w: f64, h: f64, d: f64, y: f64, rot: f64) -> Value {
	let r3 = |v: f64| (v * 1000.0).round() / 1000.0;
	json::parse(&format!(r##"{{"id":"sculpt-seat","name":"seat","renderer":"sculpt","x":0,"y":{y},"z":0,"rot":{rot},"rotX":0,"rotZ":0,"scaleX":1,"scaleY":1,"scaleZ":1,"path":null,"color":"#c2c6c8","parent":null,"recipe":{{"version":1,"parts":[{{"id":"b1","shape":"box","size":[{w},{h},{d}],"position":[0,{},0],"rotation":[0,0,0],"color":"#c2c6c8","roundness":0.1}}]}}}}"##, r3(h / 2.0))).unwrap()
}

#[test]
fn a_top_the_records_put_at_the_reach_is_within_it_whatever_the_other_sides() {
	// The rule (src/box-person-path.js restHeight): a sitting figure rests on tops up to 0.9 m, a lying one up to
	// 1.2 m. The top is the records' number: a 0.9 m box carries a sitting figure whether it is 0.5 or 2.4 m wide
	// (where the line leaves a box is found with a matrix inverse, whose last bits depend on the other sides).
	let sides = [0.5, 0.6, 0.8, 1.0, 1.2, 1.5, 2.0, 2.4, 3.0];
	let r3 = |v: f64| (v * 1000.0).round() / 1000.0;
	let mut asked = 0;
	// the box on the floor, and lower boxes lifted so that y + h is the reach (heights of whole even millimetres, so
	// the part's middle, which the language rounds to 0.001, is exact)
	let sit = [(0.9, 0.0), (0.45, 0.45), (0.3, 0.6), (0.1, 0.8)];
	let lie = [(1.2, 0.0), (0.6, 0.6), (0.4, 0.8), (0.2, 1.0)];
	for (posture, reach, splits) in [(cc_doc::model::Posture::Sit, 0.9, sit), (cc_doc::model::Posture::Lie, 1.2, lie)] {
		for (h, y) in splits {
			for w in sides {
				for d in sides {
					for rot in [0.0, 30.0, 90.0] {
						// wide and deep enough to carry the whole figure (a lying one is 1.7 m long): 3 x 3 m always is
						let mut doc = read("07-empty");
						doc.scene_mut().unwrap().get_mut("objects").unwrap().as_arr_mut().unwrap().push(seat(w, h, d, y, rot));
						// a lying figure's box runs 1.7 m ahead of its pin: asked from 0.85 m behind the middle, it lies centred
						let z = if posture == cc_doc::model::Posture::Lie { -0.85 } else { 0.0 };
						let at = cc_measure::rest_height(&doc, posture, 0.0, z, 0.0, 1.0).unwrap();
						let mut over = read("07-empty");
						over.scene_mut().unwrap().get_mut("objects").unwrap().as_arr_mut().unwrap().push(seat(w, r3(h + 0.001), d, y, rot));
						let past = cc_measure::rest_height(&over, posture, 0.0, z, 0.0, 1.0).unwrap();
						asked += 1;
						if w == 3.0 && d == 3.0 {
							assert_eq!((at.y, at.on.as_deref()), (reach, Some("sculpt-seat")), "{posture:?} on {w} x {h} x {d} lifted {y}, turned {rot}");
						}
						// whatever carries: never a top past the reach, and a top at the reach is never passed over for the floor
						// while the same box a millimetre lower would carry
						assert!(past.on.is_none(), "{posture:?}: a top a millimetre past the reach carries nothing ({w} x {d}, turned {rot}): {past:?}");
						if posture == cc_doc::model::Posture::Sit {
							assert_eq!((at.y, at.on.as_deref()), (reach, Some("sculpt-seat")), "sit on {w} x {h} x {d} lifted {y}, turned {rot}");
						}
					}
				}
			}
		}
	}
	assert_eq!(asked, 2 * 4 * 9 * 9 * 3);
}
