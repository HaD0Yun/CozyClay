//! describe.rs against the JS module (edge-js.json: the byte length and FNV-1a 64 of JSON.stringify of each answer,
//! printed once by Node from src/motion3/describe.js; the refusal messages).
use super::*;
use crate::v3::edge_test_host::{fnv, skill_info};

fn expected() -> Value {
	cc_doc::json::parse(include_str!("../edge-js.json")).unwrap()
}

fn check(at: &str, v: &Value, row: &[Value]) {
	let t = v.to_json();
	assert_eq!((t.len() as f64, fnv(&t)), (row[1].as_f64().unwrap(), row[2].as_str().unwrap().to_string()), "{at}: {}", &t[..t.len().min(600)]);
}

#[test]
fn every_topic_and_skill_answers_as_the_js() {
	let info = skill_info();
	for row in expected().get("cases").unwrap().as_arr().unwrap() {
		let row = row.as_arr().unwrap();
		let ask = row[0].as_arr().unwrap();
		let v = describe(info, ask.first(), ask.get(1)).unwrap();
		check(&ask.iter().map(text).collect::<Vec<_>>().join(" "), &v, row);
	}
}

#[test]
fn many_asks_fit_the_budget_as_the_js() {
	let info = skill_info();
	for row in expected().get("many").unwrap().as_arr().unwrap() {
		let row = row.as_arr().unwrap();
		let v = describe_many(info, row[0].as_arr().unwrap()).unwrap();
		check("many", &v, row);
	}
}

#[test]
fn refusals_say_what_the_js_says() {
	let info = skill_info();
	let e = expected();
	let errors: Vec<&str> = e.get("errors").unwrap().as_arr().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
	assert_eq!(describe(info, Some(&Value::str("goal")), None).unwrap_err(), errors[0]);
	assert_eq!(describe(info, Some(&Value::str("skills")), Some(&Value::str("walkto"))).unwrap_err(), errors[1]);
	assert_eq!(describe(info, None, None).unwrap_err(), errors[2]);
}

#[test]
fn a_topic_names_its_type() {
	assert_eq!(topic_named("the anchors (topic anchors)").as_deref(), Some("anchors"));
	assert_eq!(topic_named("see topic fix").as_deref(), Some("fix"));
	assert_eq!(topic_named("subtopic fix"), None);
	assert_eq!(topic_named("topic fix."), None);
	assert!(named_in(r#"{"a":"x: vec3, y"}"#, "vec3"));
	assert!(!named_in(r#"{"a":"x: vec3s"}"#, "vec3"));
	assert!(named_in(r#"["(ref, ref)"]"#, "ref"));
}

