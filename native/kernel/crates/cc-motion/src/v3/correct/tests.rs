//! correct.rs against the JS module (edge-js.json "correct": correctSpec's answer and notes for each spec, printed once
//! by Node from src/motion3/correct.js).
use super::*;

/// SKILL_INFO as the JS builds it; spec.use already in its shape (the cases send use as a list of entries).
struct C;
impl CorrectLanes for C {
	fn skill_info(&self) -> &Value {
		crate::v3::edge_test_host::skill_info()
	}
	fn shape_use(&self, _: &Value, _: &mut Vec<String>) -> Option<Value> {
		None
	}
}

#[test]
fn corrections_are_the_js_ones() {
	let e = cc_doc::json::parse(include_str!("../edge-js.json")).unwrap();
	for (i, case) in e.get("correct").unwrap().as_arr().unwrap().iter().enumerate() {
		let mut notes = Vec::new();
		let out = correct_spec(&C, case.get("in").unwrap(), &mut notes);
		assert_eq!(out.to_json(), case.get("out").unwrap().to_json(), "case {i}");
		let want: Vec<String> = case.get("notes").unwrap().as_arr().unwrap().iter().map(|n| n.as_str().unwrap().to_string()).collect();
		assert_eq!(notes, want, "case {i}");
	}
}

#[test]
fn sided_names_read_as_the_regexes() {
	assert_eq!(sided("arm_swing_left"), "arm_swing_l");
	assert_eq!(sided("armSwingR"), "armSwing_r");
	assert_eq!(sided("x-_LEFT"), "x-_l");
	assert_eq!(sided("ALL"), "AL_l");
	assert_eq!(sided("yaw"), "yaw");
}

#[test]
fn a_spec_without_a_walk_to_a_point_is_not_fitted() {
	let sk = crate::v3::rigs::index::skeleton_for("x-bot-tpose").unwrap();
	let spec = cc_doc::json::parse(r#"{"frames":10,"use":[{"skill":"walkTo","f0":0,"args":{"steps":2}}]}"#).unwrap();
	let (mut notes, mut refusals) = (Vec::new(), Vec::new());
	let out = prepare_spec(&C, &crate::v3::edge_test_host::SchemaHost, &spec, &sk, &Value::Null, &mut notes, &mut refusals);
	assert_eq!(out, spec);
	assert!(notes.is_empty() && refusals.is_empty());
}
