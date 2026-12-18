//! The lane tr-m3edit ports against the JS modules' own answers (edit_expect.txt: one line per case, written once by
//! running the JS in Node on the inputs below).
use super::edit_lanes::tests::Fake;
use cc_doc::json::{parse, Value};

fn expect(tag: &str) -> String {
	include_str!("edit_expect.txt").lines().find_map(|l| l.strip_prefix(&format!("{tag} "))).unwrap().to_string()
}

#[test]
fn fit_output_cuts_as_the_js() {
	let groups: Vec<String> = (0..40).map(|i| format!(r#"{{"kind":"POP","subject":"part{i}","count":1,"severity":1,"first":{i},"last":{i},"worst":1,"hint":"{}"}}"#, "h".repeat(200))).collect();
	let big = parse(&format!(r#"{{"specId":"spec-9","qa":{{"ok":false,"total":40,"groups":[{}]}},"timeline":[],"ms":{{"total":3}}}}"#, groups.join(","))).unwrap();
	assert_eq!(super::report::fit_output(&big, super::report::MOTION_OUTPUT_BUDGET).to_json(), expect("FIT"));
}

#[test]
fn spec_id_as_the_js() {
	let spec = parse(r#"{"schema":"cozyclay.motion-spec.v1","frames":48,"keys":[{"f":0,"set":{"root":[0,1,0]}}],"use":[{"skill":"walkTo","f0":4,"args":{"to":[1,0,2]}}]}"#).unwrap();
	assert_eq!(super::spec_store::spec_id_of(&spec), expect("ID"));
}

#[test]
fn motion_scene_as_the_js() {
	let records = parse(r#"[{"id":"g","renderer":"empty","x":1,"y":0,"z":0},{"id":"t","name":"table","renderer":"box","parent":"g","x":1,"y":0,"z":2,"rot":90,"height":0.8,"footprint":{"width":1.2,"depth":0.6}},{"id":"lamp","renderer":"sphere","glow":true,"height":0.2,"footprint":{"width":0.2,"depth":0.2},"grasp":{"top":{"at":[0,0.2,0]}}}]"#).unwrap();
	assert_eq!(super::scene::motion_scene(super::edit_vals::arr(&records)).to_json(), expect("SCENE"));
}

#[test]
fn pose_channels_as_the_js() {
	let ch = super::poses::pose_channels("kneel_one", None, [0.5, -1.0], 30.0).unwrap();
	assert_eq!(Value::Obj(ch).to_json(), expect("POSE"));
}

#[test]
fn tune_candidates_as_the_js() {
	let g = parse(r#"{"kind":"GOAL","cause":"short","worstFrame":30,"limit":0.05,"severity":1,"value":0.08}"#).unwrap();
	let spec = parse(r#"{"frames":60,"keys":[{"f":0,"set":{"root":[0,1,0],"spine_pitch":5}},{"f":20,"set":{"root":[0.2,1,0.1]}},{"f":40,"set":{"spine_pitch":10}}]}"#).unwrap();
	let c = super::repair_tune::tune_candidates(&Fake::default(), &g, &spec);
	assert_eq!(Value::Arr(c.into_iter().map(Value::Arr).collect()).to_json(), expect("TUNE"));
}
