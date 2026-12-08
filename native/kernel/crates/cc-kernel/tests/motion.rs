//! The sessionless `motion` method: one build of cc-motion as src/lowvis/engine-simple's buildClip makes it. The
//! numbers pinned here are the JS engine's own for the same scene and spec (node, buildClip, float32 tracks).

use cc_doc::Value;
use cc_kernel::Kernel;

const SCENE: &str = r#"{"frames":48,"characters":[{"id":"a","at":[0,0],"heading":0,"scale":0.81}],"props":[{"id":"chair","size":[0.45,0.45,0.45],"at":[0.5,0.225,-0.3]}]}"#;

fn answer(kernel: &mut Kernel, params: &str) -> Value {
	let line = kernel.handle(&format!(r#"{{"id":1,"method":"motion","params":{params}}}"#));
	cc_doc::json::parse(&line).unwrap()
}

#[test]
fn a_walk_is_built_as_the_js_engine_builds_it() {
	let mut kernel = Kernel::new();
	let r = answer(&mut kernel, &format!(r#"{{"scene":{SCENE},"spec":{{"a":[[0,"walk",{{"to":[0,1]}}],[40,"idle",{{}}]]}}}}"#));
	assert_eq!(r.get("ok"), Some(&Value::Bool(true)), "{}", r.to_json());
	let clip = r.get("result").and_then(|x| x.get("clip")).unwrap();
	assert_eq!(clip.get("frameCount").and_then(Value::as_f64), Some(48.0));
	// the spec names no demo: the JS clip's demo is undefined, so the answer has none
	assert_eq!(clip.get("demo"), None);
	let pos = clip.get("characters").and_then(Value::as_arr).unwrap()[0].get("pos").unwrap();
	assert_eq!(pos.get("$").and_then(Value::as_str), Some("f32"));
	let v = pos.get("v").and_then(Value::as_arr).unwrap();
	assert_eq!(v.len(), 2448);
	assert_eq!(v[1].as_f64(), Some(0.8386154174804688));
	assert_eq!(v[v.len() - 3].as_f64(), Some(-0.06648264825344086));
	assert!(r.get("result").and_then(|x| x.get("aux")).is_some());
}

#[test]
fn a_refusal_carries_the_js_engines_words_and_bad_params_name_their_field() {
	let mut kernel = Kernel::new();
	let r = answer(&mut kernel, &format!(r#"{{"scene":{SCENE},"spec":{{"a":[[0,"hold",{{"prop":"cup"}}]]}}}}"#));
	let result = r.get("result").unwrap();
	assert_eq!(result.get("thrown").and_then(Value::as_str), Some("refusal"));
	assert_eq!(result.get("message").and_then(Value::as_str), Some(r#"engine-simple: a hold at frame 0: no prop "cup" in the scene"#));
	for (params, path) in [
		(r#"{"spec":{}}"#.to_string(), "$.params.scene"),
		(format!(r#"{{"scene":{SCENE},"spec":[]}}"#), "$.params.spec"),
		(format!(r#"{{"scene":{SCENE},"spec":{{}},"demo":3}}"#), "$.params.demo"),
		(format!(r#"{{"scene":{SCENE},"spec":{{}},"balance":"on"}}"#), "$.params.balance"),
	] {
		let r = answer(&mut kernel, &params);
		let error = r.get("error").unwrap();
		assert_eq!(error.get("code").and_then(Value::as_str), Some("INVALID_ARGUMENT"), "{}", r.to_json());
		assert_eq!(error.get("path").and_then(Value::as_str), Some(path));
	}
}
