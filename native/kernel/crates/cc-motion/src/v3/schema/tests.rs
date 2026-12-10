//! The schema port against the JS module's own values (js-expected.json: the JS exports, examples, notes and type lines,
//! printed once by Node from src/motion3/schema).

use cc_doc::Value;

use super::brief::{brief_type, literal, Opts};
use super::{fields, spec_examples, topics, types};

fn expected() -> Value {
	cc_doc::json::parse(include_str!("js-expected.json")).unwrap()
}

fn same(name: &str, rust: &Value, js: &Value) {
	assert_eq!(rust.to_json(), js.to_json(), "{name}");
}

#[test]
fn field_tables_match() {
	let e = expected();
	same("fields", &fields::tables(), e.get("fields").unwrap());
}

#[test]
fn type_tables_match() {
	let e = expected();
	let rust = types::tables();
	for (k, v) in e.get("types").unwrap().as_obj().unwrap() {
		same(k, rust.get(k).unwrap_or(&Value::Null), v);
	}
	same("all types", &rust, e.get("types").unwrap());
}

#[test]
fn examples_and_notes_match() {
	let e = expected();
	same("examples", &topics::examples(), e.get("examples").unwrap());
	let notes = topics::notes_value();
	for (k, v) in e.get("notes").unwrap().as_obj().unwrap() {
		same(k, notes.get(k).unwrap_or(&Value::Null), v);
	}
	same("notes", &notes, e.get("notes").unwrap());
	same("spec examples", &spec_examples::spec_examples(), e.get("specExamples").unwrap());
	let en = Value::Arr(spec_examples::EXAMPLE_NOTES.iter().map(|s| Value::str(*s)).collect());
	same("example notes", &en, e.get("exampleNotes").unwrap());
}

#[test]
fn refusal_paths_match() {
	for pair in expected().get("refusal").unwrap().as_arr().unwrap() {
		let p = pair.as_arr().unwrap();
		assert_eq!(fields::spec_refusal_path(p[0].as_str().unwrap()), p[1].as_str().unwrap(), "{}", p[0].to_json());
	}
}

#[test]
fn literal_matches() {
	let e = expected();
	let lit = e.get("literal").unwrap().as_arr().unwrap();
	let ex = topics::examples();
	assert_eq!(literal(ex.path(&["objects", "objects"]).unwrap()), lit[0].as_str().unwrap());
	let v = cc_doc::json::parse(r#"[1, "a", {"b": [true, null]}]"#).unwrap();
	assert_eq!(literal(&v), lit[1].as_str().unwrap());
}

#[test]
fn type_lines_match() {
	let t = types::tables();
	let obj = |props: &Value, req: Option<&[&str]>| {
		let mut f = vec![("type", Value::str("object")), ("properties", props.clone())];
		if let Some(r) = req {
			f.push(("required", Value::Arr(r.iter().map(|s| Value::str(*s)).collect())));
		}
		Value::obj(f)
	};
	let means = Opts { means: true, ..Default::default() };
	let parse = |s: &str| cc_doc::json::parse(s).unwrap();
	let cases: Vec<(&str, Value, Opts)> = vec![
		("SPEC_TYPES.frames", t.path(&["SPEC_TYPES", "frames"]).unwrap().clone(), Opts::default()),
		("DEFS.when", t.path(&["DEFS", "when"]).unwrap().clone(), Opts::default()),
		("DEFS.part", t.path(&["DEFS", "part"]).unwrap().clone(), means.clone()),
		("OBJECT_TYPES.fall", t.path(&["OBJECT_TYPES", "fall"]).unwrap().clone(), means.clone()),
		("OBJECT_TYPES.keys", t.path(&["OBJECT_TYPES", "keys"]).unwrap().clone(), means.clone()),
		("OBJECT_TYPES.aim", t.path(&["OBJECT_TYPES", "aim"]).unwrap().clone(), Opts::default()),
		("CHECKS_TYPES.limits", t.path(&["CHECKS_TYPES", "limits"]).unwrap().clone(), Opts::default()),
		("FIX_TYPES object", obj(t.get("FIX_TYPES").unwrap(), None), means.clone()),
		("WALK_TYPES object", obj(t.get("WALK_TYPES").unwrap(), Some(&["type", "f0"])), means.clone()),
		("ANCHOR_TYPES object depth 1", obj(t.get("ANCHOR_TYPES").unwrap(), None), Opts { means: true, depth: Some(1), seen: None }),
		("GOAL_TYPES object", obj(t.get("GOAL_TYPES").unwrap(), None), means.clone()),
		("PROP_TYPES object", obj(t.get("PROP_TYPES").unwrap(), Some(&["hand"])), means.clone()),
		("FIT_TYPES.effector", t.path(&["FIT_TYPES", "effector"]).unwrap().clone(), means.clone()),
		("twin", parse(r##"{"type":"object","properties":{"hand_l":{"$ref":"#/$defs/vec3","description":"the WRIST target in world metres"},"hand_r":{"$ref":"#/properties/hand_l"}}}"##), means.clone()),
		("map", parse(r#"{"type":"object","description":"scene object or group id -> hinge or carry","additionalProperties":{"type":"number","minimum":0,"maximum":1}}"#), Opts::default()),
		("oneOf picks", parse(r#"{"type":"object","properties":{"a":{"type":"string"},"b":{"type":"integer"}},"oneOf":[{"required":["a"]},{"required":["b"]}]}"#), Opts::default()),
		("pattern choice", parse(r#"{"oneOf":[{"pattern":"^a","description":"an a"},{"pattern":"^b"}]}"#), Opts::default()),
		(
			"shared tail",
			parse(r#"{"type":"object","properties":{"x":{"type":"number","description":"first thing: the value as the long shared tail that runs on and on here"},"y":{"type":"number","description":"second thing: the value as the long shared tail that runs on and on here"}}}"#),
			means.clone(),
		),
	];
	let e = expected();
	let want = e.get("brief").unwrap().as_arr().unwrap();
	assert_eq!(want.len(), cases.len());
	for ((name, s, o), w) in cases.iter().zip(want) {
		let w = w.as_arr().unwrap();
		assert_eq!(w[0].as_str().unwrap(), *name);
		assert_eq!(brief_type(Some(s), o), w[1].as_str().unwrap(), "{name}");
	}
}
