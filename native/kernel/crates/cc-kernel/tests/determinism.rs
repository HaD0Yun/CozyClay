//! The same requests give byte-equal answers natively and in WASM (CONTRACT.md 14): every corpus script and every
//! fixture script is evaluated in its own session, then inspected, patched, rolled back, asked for its delta and
//! its document, natively and through the wasm32 build of the kernel (examples/determinism.rs, run in Node: no
//! other WASM runtime on this machine). The measurement is the tests' double on both sides.
//!
//! The WASM build is made here with cargo into its own target folder; node must be on the PATH.

#[path = "support/double.rs"]
mod double;

use std::process::Command;

use cc_doc::json::{self, Value};

fn requests() -> Vec<String> {
	let root = env!("CARGO_MANIFEST_DIR");
	let mut scripts: Vec<(Option<String>, String)> = Vec::new();
	for name in ["01-sit-walk", "02-lie", "03-multi-shot", "04-stacked-nested", "05-overlap-gap", "06-human-carried", "07-empty"] {
		scripts.push((None, std::fs::read_to_string(format!("{root}/../../fixtures/scripts/{name}.script")).unwrap()));
	}
	let corpus = json::parse(&std::fs::read_to_string(format!("{root}/../cc-lang/tests/corpus/corpus.json")).unwrap()).unwrap();
	for case in corpus.as_arr().unwrap() {
		scripts.push((case.get("before").and_then(Value::as_str).map(str::to_string), case.get("script").and_then(Value::as_str).unwrap().to_string()));
	}
	let mut out = Vec::new();
	for (i, (before, script)) in scripts.iter().enumerate() {
		let s = format!("c{i}");
		let req = |method: &str, params: Value| Value::obj(vec![("id", Value::num(out_len(i))), ("method", Value::str(method)), ("session", Value::str(s.clone())), ("params", params)]).to_json();
		out.push(req("new", Value::obj(vec![("form", Value::str("box"))])));
		if let Some(b) = before {
			out.push(req("eval", Value::obj(vec![("script", Value::str(b.clone()))])));
		}
		out.push(req("tx", Value::obj(vec![("action", Value::str("checkpoint")), ("name", Value::str("before"))])));
		out.push(req("eval", Value::obj(vec![("script", Value::str(script.clone()))])));
		out.push(req("inspect", Value::Obj(vec![])));
		out.push(req("patch", json::parse(r#"{"ops":[{"op":"project","fields":{"name":"det"}},{"op":"timeline","frameCount":480}]}"#).unwrap()));
		out.push(req("delta", Value::obj(vec![("since", Value::num(1.0))])));
		out.push(req("eval", Value::obj(vec![("script", Value::str(script.clone()))])));
		out.push(req("doc", Value::Obj(vec![])));
		out.push(req("tx", Value::obj(vec![("action", Value::str("rollback")), ("name", Value::str("before"))])));
		out.push(req("tx", Value::obj(vec![("action", Value::str("list"))])));
		out.push(req("close", Value::Obj(vec![])));
	}
	out
}

fn out_len(i: usize) -> f64 {
	i as f64
}

#[test]
fn native_and_wasm_answer_byte_for_byte_the_same() {
	let root = env!("CARGO_MANIFEST_DIR");
	let work = std::env::temp_dir().join(format!("cozy-determinism-{}", std::process::id()));
	std::fs::create_dir_all(&work).unwrap();
	let target = format!("{root}/../../target/wasm-determinism");
	let built = Command::new(env!("CARGO"))
		.args(["build", "--release", "-p", "cc-kernel", "--example", "determinism", "--target", "wasm32-unknown-unknown"])
		.env("CARGO_TARGET_DIR", &target)
		.current_dir(format!("{root}/../.."))
		.status()
		.expect("cargo runs");
	assert!(built.success(), "the wasm32 build of the kernel (rustup target add wasm32-unknown-unknown)");
	let wasm = format!("{target}/wasm32-unknown-unknown/release/examples/determinism.wasm");

	let lines = requests();
	let mut kernel = double::double_kernel();
	let native: Vec<String> = lines.iter().map(|l| kernel.handle(l)).collect();
	let requests_path = work.join("requests.jsonl");
	let out_path = work.join("wasm.jsonl");
	std::fs::write(&requests_path, format!("{}\n", lines.join("\n"))).unwrap();
	let ran = Command::new("node").arg(format!("{root}/tests/determinism/run-wasm.mjs")).arg(&wasm).arg(&requests_path).arg(&out_path).status().expect("node runs");
	assert!(ran.success(), "node ran the wasm module");
	let wasm_lines: Vec<String> = std::fs::read_to_string(&out_path).unwrap().lines().map(str::to_string).collect();
	assert_eq!(wasm_lines.len(), native.len());
	let differ: Vec<usize> = (0..native.len()).filter(|i| native[*i] != wasm_lines[*i]).collect();
	let evals = lines.iter().filter(|l| l.contains(r#""method":"eval""#)).count();
	let ok_evals = lines.iter().zip(native.iter()).filter(|(l, r)| l.contains(r#""method":"eval""#) && r.contains(r#""ok":true"#)).count();
	let bytes: usize = native.iter().map(String::len).sum();
	println!("determinism: {} requests ({evals} evals, {ok_evals} of them applied), {bytes} bytes of answers, {} differ between native and wasm", lines.len(), differ.len());
	let _ = std::fs::remove_dir_all(&work);
	assert!(differ.is_empty(), "first difference at request {}:\n{}\nnative {}\nwasm   {}", differ[0], lines[differ[0]], native[differ[0]], wasm_lines[differ[0]]);
}

#[test]
fn the_same_requests_twice_give_the_same_bytes() {
	let lines = requests();
	let (mut a, mut b) = (double::double_kernel(), double::double_kernel());
	for line in lines.iter().take(3000) {
		assert_eq!(a.handle(line), b.handle(line), "{line}");
	}
}
