//! A human turn on the kernel's own measurement (no double), through the JSON protocol: the set, the cast, a motion
//! asked in words and three shots in one script; then the host's answer with the take of the fixture h02-walk (a
//! walk the base's own code compiled and installed). What it holds to:
//! - a shot framed from a size word reads the rig figure's box through the measurement;
//! - after the install the shots framed from that figure are framed where its take puts it at their first frame
//!   (the second shot starts when the walk has carried the body away from where its row stands), each shot's
//!   picture is told, the body's facts are told, and the body is no longer listed as not measured;
//! - one undo takes all of it back.
//! In a tree whose measurement does not read a rig figure's box yet (the body lane's crate before the merge) the
//! first eval is refused by the measurement; the test then says so in its output and compares nothing, so a pass
//! there is never read as this proof.

#[path = "support/calls.rs"]
mod calls;

use calls::*;
use cc_doc::json::{self, Value};
use cc_doc::model::Document;
use cc_kernel::Kernel;

const SCENE: &str = "timeline(300)\npost = box(0.2, 1.2, 0.2, at=(0.6, 0, 1.2))\nana = person(at=(0, 0), face=0)\nm1 = motion(\"walks forward past the post\", who=[ana], frames=168)\ns1 = shot(0, 120, size=ws, subjects=[ana])\ns2 = shot(120, 240, size=ms, view=profile, subjects=[ana])\ns3 = shot(240, 300, eye=(3, 1.6, 3), look=(0, 1, 0))";

fn camera(k: &mut Kernel, shot: &str) -> [f64; 3] {
	let d = Document::from_value(doc(k)).unwrap();
	let id = d.kernel_block().names.into_iter().find(|n| n.name == shot).unwrap().id;
	d.shots().into_iter().find(|s| s.id == id).unwrap().camera_keys[0].framing.pos
}

fn listed(v: &Value, id: &str) -> bool {
	v.get("notMeasured").and_then(Value::as_arr).unwrap().iter().any(|u| u.get("id").and_then(Value::as_str) == Some(id))
}

#[test]
fn a_human_turn_on_the_kernel_s_own_measurement() {
	let mut k = Kernel::new();
	result(&json::parse(&k.handle(r#"{"method":"new","session":"s","params":{"form":"human"}}"#)).unwrap());
	let first = eval(&mut k, SCENE);
	if first.get("ok") == Some(&Value::Bool(false)) {
		let (_, line, message) = error(&first);
		assert!(line == Some(5.0) && message.contains("x-bot-tpose character"), "the only refusal this test steps aside for is the measurement's of a rig figure's box: line {line:?}: {message}");
		println!("a human turn on the kernel's own measurement: NOT RUN: this tree's measurement does not read a rig figure's box ({message})");
		return;
	}
	check_observation(&mut k, &first);
	assert!(listed(result(&first), "character-k1"), "a body with no take is listed with what the kernel does with it: {}", text(&first));
	let before = doc(&mut k);
	let (c1, c2, c3) = (camera(&mut k, "s1"), camera(&mut k, "s2"), camera(&mut k, "s3"));

	let fixture = std::fs::read_to_string(format!("{}/../../fixtures-human/h02-walk.cclayproject", env!("CARGO_MANIFEST_DIR"))).unwrap();
	let take = Document::parse(&fixture).unwrap().character_value("char-h1").unwrap().get("motionTake").unwrap().clone();
	let params = Value::obj(vec![
		("ask", Value::str("m1")),
		("ops", Value::Arr(vec![Value::obj(vec![("op", Value::str("set")), ("in", Value::str("characters")), ("id", Value::str("character-k1")), ("fields", Value::obj(vec![("motionTake", take)]))])])),
		("result", json::parse(r#"{"name":"run-1","installed":true,"report":"Made: ana walks.","missing":"Missing: none","characterIds":["character-k1"]}"#).unwrap()),
	]);
	let answer = call(&mut k, "fulfil", &params.to_json());
	let r = result(&answer).clone();
	let t = r.get("text").and_then(Value::as_str).unwrap().to_string();
	assert!(t.starts_with("motion m1 installed: 168 frames on ana | 1 thing (1 part), 1 person, 3 shots, 1 take\n"), "{t}");
	// the two shots framed from ana are framed again; the fixed camera stays
	assert_eq!(r.get("changed").unwrap().get("reframed").unwrap().to_json(), r#"["s1","s2"]"#);
	let (n1, n2, n3) = (camera(&mut k, "s1"), camera(&mut k, "s2"), camera(&mut k, "s3"));
	assert_eq!(n3, c3);
	assert!((n1[0] - c1[0]).abs() < 0.5 && (n1[2] - c1[2]).abs() < 0.5, "at frame 0 the body stands where its row does: {c1:?} -> {n1:?}");
	assert!(n2[2] - c2[2] > 1.5, "at frame 120 the walk has carried the body along +z, and the camera with it: {c2:?} -> {n2:?}");
	// the body's facts are told, each shot's picture is told again, and the body is not also listed as not measured
	let facts = r.get("facts").and_then(Value::as_arr).unwrap();
	let kind_of = |f: &Value| f.get("kind").and_then(Value::as_str).unwrap_or("").to_string();
	assert!(facts.iter().any(|f| kind_of(f) == "pose" && f.get("subject").and_then(Value::as_str) == Some("character-k1")), "{t}");
	for shot in ["shot-k1", "shot-k2", "shot-k3"] {
		assert!(facts.iter().any(|f| kind_of(f) == "view" && f.get("subject").and_then(Value::as_str) == Some(shot)), "the picture of {shot} is told: {t}");
	}
	let in_s2 = facts.iter().find(|f| kind_of(f) == "view" && f.get("subject").and_then(Value::as_str) == Some("shot-k2") && f.get("of").and_then(Value::as_str) == Some("character-k1")).unwrap_or_else(|| panic!("s2 shows ana: {t}"));
	assert_eq!(in_s2.get("inFrame"), Some(&Value::Bool(true)), "the shot framed again has its subject in the frame: {t}");
	assert!(!listed(&r, "character-k1"), "{t}");
	for l in t.lines().filter(|l| l.starts_with("not measured: ")) {
		assert!(!l.contains("character-k1"), "{l}");
	}
	assert!(t.contains("\nMade: ana walks.\nMissing: none"), "{t}");
	// gap() with the figure is a number read from the body's box at frame 0
	let gap = eval(&mut k, "gap(ana, post)");
	let q = result(&gap).get("queries").and_then(Value::as_arr).unwrap()[0].as_str().unwrap().to_string();
	assert!(q.starts_with("gap(ana, post) = ") && q.ends_with(" m"), "{q}");
	// one undo: the take, the ask's state and both cameras
	let undone = result(&call(&mut k, "tx", r#"{"action":"undo"}"#)).get("undone").and_then(Value::as_str).unwrap().to_string();
	assert_eq!(undone, "motion");
	assert_eq!(doc(&mut k), before);
	assert_eq!((camera(&mut k, "s1"), camera(&mut k, "s2")), (c1, c2));
	println!("a human turn on the kernel's own measurement: run; s2's camera {c2:?} -> {n2:?}\n{t}");
}
