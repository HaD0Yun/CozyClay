//! Loss-free load and save of the shared fixtures (native/kernel/fixtures, made by the base's own JavaScript):
//! the text the kernel writes is, byte for byte, the text the Studio saved, and the typed views read what the
//! Studio wrote.

use cc_doc::json;
use cc_doc::model::{Document, Form, Posture};

const FIXTURES: [&str; 7] = ["01-sit-walk", "02-lie", "03-multi-shot", "04-stacked-nested", "05-overlap-gap", "06-human-carried", "07-empty"];

fn read(name: &str, ext: &str) -> String {
	std::fs::read_to_string(format!("{}/../../fixtures/{name}.{ext}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn every_fixture_round_trips_byte_for_byte() {
	for name in FIXTURES {
		let text = read(name, "cclayproject");
		let doc = Document::parse(&text).unwrap();
		// The file is `JSON.stringify(document, null, 2)` plus a newline.
		assert_eq!(format!("{}\n", doc.to_json_pretty()), text, "{name}: pretty text differs");
		// Compact text parses back to the same value, and the facts files (many long floats) survive too.
		assert_eq!(Document::parse(&doc.to_json()).unwrap(), doc, "{name}: compact round trip");
		let facts = read(name, "facts.json");
		assert_eq!(format!("{}\n", json::parse(&facts).unwrap().to_json_pretty(2)), facts, "{name}: facts text differs");
	}
}

#[test]
fn the_views_read_the_records_of_a_box_project() {
	let doc = Document::parse(&read("01-sit-walk", "cclayproject")).unwrap();
	assert_eq!(doc.form(), Form::Box);
	assert_eq!(doc.frame_count(), 360);
	let objects = doc.objects();
	assert_eq!(objects.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(), ["table", "cup", "a", "b"]);
	assert!(objects.iter().all(|o| o.interpreted()));
	let table = &objects[0];
	assert_eq!((table.id.as_str(), table.x, table.y, table.z, table.rot), ("sculpt", -2.8, 0.0, -0.3, 0.0));
	assert_eq!((table.parts[0].size, table.parts[0].position), ([0.7, 0.74, 0.7], [0.0, 0.37, 0.0]));
	assert_eq!(table.parts[0].color.as_deref(), Some("#8a5a3c"));
	// the Studio wraps a yaw into -180..180 with 180 stored as -180 (src/scene-objects.js wrapAngle)
	assert_eq!((objects[1].y, objects[3].rot), (0.74, -180.0), "the cup rests on the table's top; the second seat is turned");
	assert_eq!(objects[2].parts.len(), 2);

	let people = doc.characters();
	assert_eq!(people.len(), 2);
	let ana = &people[0];
	assert!(ana.is_box_person());
	assert_eq!((ana.posture, ana.x, ana.z, ana.tint.as_deref()), (Posture::Stand, 2.0, -4.0, Some("#2f6fd0")));
	assert_eq!(ana.waypoints.len(), 2);
	assert_eq!((ana.waypoints[0].frame, ana.waypoints[0].x, ana.waypoints[0].z, ana.waypoints[0].heading, ana.waypoints[0].posture, ana.waypoints[0].y), (30.0, 2.0, -2.4, None, None, Some(0.0)));
	assert_eq!((ana.waypoints[1].frame, ana.waypoints[1].heading, ana.waypoints[1].posture, ana.waypoints[1].y), (116.0, Some(0.0), Some(Posture::Sit), Some(0.45)));
	let ben = &people[1];
	assert_eq!((ben.posture, ben.y, ben.rot), (Posture::Sit, 0.45, -180.0), "a sitting person rests on its seat from frame 0");

	let shots = doc.shots();
	assert_eq!(shots.len(), 1);
	assert_eq!((shots[0].start_frame, shots[0].end_frame, shots[0].camera_mode.as_str()), (0.0, 119.0, "keys"));
	assert_eq!(shots[0].subject_ids, [ana.id.clone(), ben.id.clone()]);
	assert_eq!(shots[0].camera_keys.len(), 1);
	assert_eq!(shots[0].camera_keys[0].framing.fov_deg, 45.0);
	assert!(doc.uninterpreted().is_empty());
}

#[test]
fn shots_and_keys_of_a_multi_shot_project() {
	let doc = Document::parse(&read("03-multi-shot", "cclayproject")).unwrap();
	let shots = doc.shots();
	assert_eq!(shots.iter().map(|s| (s.start_frame, s.end_frame, s.camera_keys.len())).collect::<Vec<_>>(), [(0.0, 59.0, 1), (60.0, 131.0, 3), (132.0, 199.0, 1), (200.0, 239.0, 1)]);
	assert_eq!(shots[1].camera_keys.iter().map(|k| k.frame).collect::<Vec<_>>(), [60.0, 100.0, 131.0]);
	assert_eq!(shots[1].camera_keys[0].framing.pos, [-3.2, 1.5, -2.0]);
}

#[test]
fn what_the_kernel_does_not_interpret_is_carried_and_named() {
	let text = read("06-human-carried", "cclayproject");
	let doc = Document::parse(&text).unwrap();
	let people = doc.characters();
	assert_eq!(people.iter().map(|c| c.is_box_person()).collect::<Vec<_>>(), [false, true]);
	let named = doc.uninterpreted();
	assert_eq!(named.len(), 1);
	assert_eq!((named[0].what.as_str(), named[0].id.as_str()), ("character", "char-rig"));
	// fields no kernel type names are still in the text it writes
	let out = doc.to_json_pretty();
	for kept in ["\"futureField\"", "\"unknownStageField\"", "\"unknownObjectField\": \"kept\"", "\"mixamorigLeftArm\"", "\"pinResiduals\"", "1e+21", "-3e-7"] {
		assert!(out.contains(kept), "{kept} was lost");
	}
}

#[test]
fn an_empty_project_matches_what_the_kernel_makes_new() {
	let mut studio = Document::parse(&read("07-empty", "cclayproject")).unwrap();
	// The Studio's file carries what a save adds: a name, a time, and the page's figure body.
	studio.root.set("name", json::Value::str("Untitled"));
	studio.root.remove("savedAt");
	studio.scene_mut().unwrap().get_mut("stage").unwrap().remove("figureBody");
	assert_eq!(studio.to_json(), Document::new_project(Form::Box).to_json());
}
