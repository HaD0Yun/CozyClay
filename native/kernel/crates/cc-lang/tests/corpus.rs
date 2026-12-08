//! The scene language against the JavaScript one, script by script (tests/corpus/corpus.json, made by
//! tests/corpus/generate.mjs from bin/agent/box-script.mjs in Node). Each script gives the same declarations
//! (values, sources, lines, vars, defs, touched, deletes, queries) or the same error line and text. Numbers are
//! compared after rounding to 9 decimal places (CONTRACT.md, "Determinism": a JS engine's sin and cos may differ
//! from the kernel's in the last bit). A script the JavaScript itself crashes on (not a script error) must give an
//! error value here, never a panic: those are listed as meant differences with their reason.

use cc_doc::json::{self, Value};
use cc_doc::math;
use cc_lang::{declare, Declarations, Query};

fn r9(v: &Value) -> Value {
	match v {
		Value::Num(n) if n.is_finite() => Value::Num(math::round(n * 1e9) / 1e9),
		Value::Arr(items) => Value::Arr(items.iter().map(r9).collect()),
		Value::Obj(fields) => Value::Obj(fields.iter().map(|(k, v)| (k.clone(), r9(v))).collect()),
		other => other.clone(),
	}
}

fn s(text: &str) -> Value {
	Value::str(text)
}

/// The Rust run in the form generate.mjs writes the JavaScript run.
fn outcome(script: &str, before: &Declarations) -> (Value, Option<Declarations>) {
	match declare(script, before) {
		Err(e) => (Value::obj(vec![("ok", Value::Bool(false)), ("line", Value::num(e.line.unwrap_or(0) as f64)), ("message", s(&e.message))]), None),
		Ok(d) => {
			let decls = Value::Arr(d.after.names.iter().map(|(n, v, src)| Value::obj(vec![("name", s(n)), ("source", s(src)), ("value", v.clone())])).collect());
			let lines = Value::Arr(d.lines.iter().filter(|(n, _)| d.after.names.iter().any(|(m, _, _)| m == n)).map(|(n, l)| Value::Arr(vec![s(n), Value::num(*l as f64)])).collect());
			// a stored reference to a name's value is compared as that value
			fn deref(v: &Value, names: &[(String, Value, String)]) -> Value {
				if v.get("kind").and_then(Value::as_str) == Some("ref") {
					let name = v.get("name").and_then(Value::as_str).unwrap_or("");
					return names.iter().find(|(n, _, _)| n == name).map(|(_, v, _)| v.clone()).unwrap_or(Value::Null);
				}
				match v {
					Value::Arr(items) => Value::Arr(items.iter().map(|i| deref(i, names)).collect()),
					other => other.clone(),
				}
			}
			let vars = Value::Arr(d.after.vars.iter().map(|(n, v)| Value::obj(vec![("name", s(n)), ("value", deref(v, &d.after.names))])).collect());
			let macros = Value::Arr(d.after.macros.iter().map(|(n, _)| s(n)).collect());
			let queries = Value::Arr(
				d.queries
					.iter()
					.map(|q| match q {
						Query::Facts { names, line } => Value::obj(vec![("kind", s("facts")), ("names", Value::Arr(names.iter().map(|n| s(n)).collect())), ("line", Value::num(*line as f64))]),
						Query::Gap { text, line } => Value::obj(vec![("kind", s("gap")), ("text", s(text)), ("line", Value::num(*line as f64))]),
					})
					.collect(),
			);
			let out = Value::obj(vec![
				("ok", Value::Bool(true)),
				("decls", decls),
				("lines", lines),
				("vars", vars),
				("macros", macros),
				("touched", Value::Arr(d.touched.iter().map(|n| s(n)).collect())),
				("deletes", Value::Arr(d.deletes.iter().map(|n| s(n)).collect())),
				("queries", queries),
			]);
			(r9(&out), Some(d.after))
		}
	}
}

/// A script the base refused only because `pin` went on a thing, which this tree's language allows (CONTRACT.md 20):
/// a meant difference, counted as such, when the kernel runs it.
fn widened(js: &Value, rust: &Value) -> bool {
	let refused = js.get("ok") == Some(&Value::Bool(false)) && js.get("message").and_then(Value::as_str).is_some_and(|m| m.starts_with("pin() goes on a person") && m.ends_with("not a thing"));
	refused && rust.get("ok") == Some(&Value::Bool(true))
}

#[test]
fn every_corpus_script_declares_what_the_javascript_declares() {
	let text = std::fs::read_to_string(format!("{}/tests/corpus/corpus.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
	let corpus = json::parse(&text).unwrap();
	let cases = corpus.as_arr().unwrap();
	let mut differ = Vec::new();
	let (mut same, mut meant) = (0, 0);
	for case in cases {
		let name = case.get("name").and_then(Value::as_str).unwrap();
		let script = case.get("script").and_then(Value::as_str).unwrap();
		let mut before = Declarations::default();
		if let Some(b) = case.get("before").and_then(Value::as_str) {
			let (out, after) = outcome(b, &Declarations::default());
			if r9(case.get("beforeOut").unwrap()).to_json() != out.to_json() {
				differ.push(format!("{name} (before): js {} | rust {}", case.get("beforeOut").unwrap().to_json(), out.to_json()));
				continue;
			}
			before = after.unwrap_or_default();
		}
		let js = r9(case.get("js").unwrap());
		let (rust, _) = outcome(script, &before);
		if js.get("crash").is_some() {
			// the JavaScript throws something other than a script error; the kernel must answer an error value
			if rust.get("ok") == Some(&Value::Bool(false)) {
				meant += 1;
			} else {
				differ.push(format!("{name}: js crashed ({}), rust {}", js.get("crash").unwrap().to_json(), rust.to_json()));
			}
			continue;
		}
		if js.to_json() == rust.to_json() {
			same += 1;
		} else if widened(&js, &rust) {
			// the base refused a pin on a thing; this tree gives any thing places at frames (CONTRACT.md 20)
			meant += 1;
		} else {
			differ.push(format!("{name}\n  script {script:?}\n  js   {}\n  rust {}", js.to_json(), rust.to_json()));
		}
	}
	println!("corpus: {} scripts, {same} the same, {meant} meant differences, {} different", cases.len(), differ.len());
	assert!(differ.is_empty(), "{} of {} scripts differ:\n{}", differ.len(), cases.len(), differ.join("\n"));
	assert!(cases.len() >= 300);
}
