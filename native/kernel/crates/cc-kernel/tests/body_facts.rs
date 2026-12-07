//! A human project through the session: the body facts the measurement reads from the installed takes are told,
//! and a body whose facts are told is not also named as not measured (rule 7; CONTRACT-HUMAN.md 5 and 12).

use cc_doc::json::{self, Value};
use cc_kernel::Kernel;

fn call(k: &mut Kernel, method: &str, params: &str) -> Value {
	let v = json::parse(&k.handle(&format!(r#"{{"method":"{method}","session":"s","params":{params}}}"#))).unwrap();
	assert_eq!(v.get("ok"), Some(&Value::Bool(true)), "{}", v.to_json());
	v.get("result").unwrap().clone()
}

fn open(name: &str) -> Kernel {
	let mut k = Kernel::new();
	let path = format!("{}/../../fixtures-human/{name}.cclayproject", env!("CARGO_MANIFEST_DIR"));
	call(&mut k, "open", &format!(r#"{{"path":{}}}"#, Value::str(path).to_json()));
	k
}

fn rows<'a>(v: &'a Value, key: &str) -> &'a [Value] {
	v.get(key).and_then(Value::as_arr).unwrap()
}

#[test]
fn a_posed_figure_s_facts_are_told_and_it_is_not_named_as_not_measured() {
	let mut k = open("h04-two");
	let measured = call(&mut k, "measure", "{}");
	for id in ["char-h1", "lowvis-b"] {
		assert!(rows(&measured, "facts").iter().any(|f| f.get("kind").and_then(Value::as_str) == Some("pose") && f.get("subject").and_then(Value::as_str) == Some(id)), "{id}: its pose is told");
		assert!(rows(&measured, "notMeasured").iter().all(|u| u.get("id").and_then(Value::as_str) != Some(id)), "{id}: {}", measured.get("notMeasured").unwrap().to_json());
	}
	let listed = call(&mut k, "inspect", r#"{"topic":"unmeasured"}"#);
	assert!(rows(&listed, "notMeasured").iter().all(|u| u.get("what").and_then(Value::as_str) != Some("character")), "{}", listed.to_json());
	// an eval's observation: the bodies' facts as lines, and no line that says a posed body is not measured
	let obs = call(&mut k, "eval", r#"{"script":"far = box(1, 1, 1, at=(8, 8))"}"#);
	let text = obs.get("text").and_then(Value::as_str).unwrap();
	assert!(text.lines().any(|l| l.starts_with("char-h1 f0-191 f0 hips [")), "{text}");
	assert!(!text.contains("not measured: character"), "{text}");
	println!("{text}");
}

#[test]
fn a_figure_before_its_motion_and_an_imported_row_say_what_the_kernel_does_with_them() {
	let mut k = open("h02-walk.before");
	let measured = call(&mut k, "measure", "{}");
	let list = rows(&measured, "notMeasured");
	assert_eq!(list.len(), 1, "{}", measured.to_json());
	assert_eq!(list[0].get("reason").and_then(Value::as_str), Some("no installed take: the document holds no pose of this body; the kernel counts and draws it as a box 0.49 x 1.65 x 0.21 m at its place"));
	assert!(rows(&measured, "facts").iter().all(|f| !matches!(f.get("kind").and_then(Value::as_str), Some("pose" | "travel" | "floor" | "inside" | "contact"))));
	let mut k = open("h05-imported");
	let measured = call(&mut k, "measure", "{}");
	let imported: Vec<&Value> = rows(&measured, "notMeasured").iter().filter(|u| u.get("id").and_then(Value::as_str) == Some("char-imp")).collect();
	assert_eq!(imported.len(), 1);
	assert_eq!(imported[0].get("reason").and_then(Value::as_str), Some("an imported rig (model rig-0a1b2c3d): carried, not measured, not drawn"));
}
