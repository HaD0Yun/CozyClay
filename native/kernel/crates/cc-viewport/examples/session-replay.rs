//! The recorded screen cases replayed natively through the viewport session with cc-shape's meshes bound (the page's
//! module calls the same `view.*` methods after `bind()`), with no browser: the same steps as
//! tools/oracle/screen/page-switch/wasm-replay.mjs, written in the oracle's output shape for compare.mjs.
//!
//!   cargo run -j 2 --release -p cc-viewport --example session-replay -- <cases> <js-a> <out> [<only prefix>]
use cc_doc::json::{self, Value};
use cc_view::page::surface::call;
use std::path::Path;

fn read(p: &Path) -> Value {
	json::parse(&std::fs::read_to_string(p).expect("read")).expect("json")
}

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let (cases, js, out) = (Path::new(&args[0]), Path::new(&args[1]), Path::new(&args[2]));
	let only = args.get(3).cloned().unwrap_or_default();
	cc_viewport::list::bind();
	std::fs::create_dir_all(out).expect("out dir");
	let mut names: Vec<String> = std::fs::read_dir(cases).expect("cases").filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".json") && !n.starts_with("log-") && n.starts_with(&only)).collect();
	names.sort();
	let t0 = std::time::Instant::now();
	let (mut steps, mut failed) = (0, 0);
	for name in &names {
		let kase = read(&cases.join(name));
		let js = read(&js.join(name));
		let view = format!("replay-{name}");
		let setup = kase.get("setup").cloned().unwrap_or(Value::Null);
		let mut rows = vec![];
		let mut draws = vec![];
		let mut start = Value::Null;
		let run = (|| -> Result<(), String> {
			start = call("view.open", &Value::obj(vec![("view", Value::str(&view)), ("setup", setup.clone()), ("state", js.get("start").cloned().unwrap_or(Value::Null))]))?.get("state").cloned().unwrap_or(Value::Null);
			let fc = setup.get("frameCount").and_then(Value::as_f64).unwrap_or(1.0) as i64;
			let mut frames: Vec<i64> = vec![0, (fc - 1).div_euclid(2), (fc - 1).max(0)];
			frames.dedup();
			let mut seen = vec![];
			for f in frames {
				if seen.contains(&f) {
					continue;
				}
				seen.push(f);
				draws.push(call("view.draw", &Value::obj(vec![("view", Value::str(&view)), ("frame", Value::Num(f as f64))]))?);
			}
			call("view.input", &Value::obj(vec![("view", Value::str(&view)), ("events", Value::Arr(vec![Value::obj(vec![("type", Value::str("frame")), ("frame", Value::Num(0.0))])]))]))?;
			let mut before = start.get("doc").map(Value::to_json).unwrap_or_default();
			for step in kase.get("inputs").and_then(Value::as_arr).unwrap_or(&[]) {
				let answer = call("view.input", &Value::obj(vec![("view", Value::str(&view)), ("events", step.get("events").cloned().unwrap_or(Value::Arr(vec![])))]))?;
				let mut state = answer.get("state").cloned().unwrap_or(Value::Null);
				let text = state.get("doc").map(Value::to_json).unwrap_or_default();
				if text == before {
					if let Value::Obj(f) = &mut state {
						for (k, v) in f.iter_mut() {
							if k == "doc" {
								*v = Value::str("same");
							}
						}
					}
				}
				before = text;
				let gesture = step.get("gesture").cloned().unwrap_or(Value::Null);
				let mut row = vec![("gesture", gesture.clone()), ("state", state), ("moves", answer.get("moves").cloned().unwrap_or(Value::Arr(vec![])))];
				if gesture.get("kind").and_then(Value::as_str) == Some("frame") {
					row.push(("draw", call("view.draw", &Value::obj(vec![("view", Value::str(&view))]))?));
				}
				rows.push(Value::obj(row));
				steps += 1;
			}
			Ok(())
		})();
		if let Err(e) = run {
			failed += 1;
			eprintln!("{name}: {e}");
		}
		let _ = call("view.close", &Value::obj(vec![("view", Value::str(&view))]));
		let doc = Value::obj(vec![("id", kase.get("id").cloned().unwrap_or(Value::Null)), ("setup", setup), ("start", start), ("draws", Value::Arr(draws)), ("steps", Value::Arr(rows))]);
		std::fs::write(out.join(name), doc.to_json()).expect("write");
	}
	println!("{{\"cases\":{},\"steps\":{steps},\"failed\":{failed},\"ms\":{}}}", names.len(), t0.elapsed().as_millis());
}
