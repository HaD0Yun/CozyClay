//! The solid-shape measure's kernel side: the cases of a corpus (records and their sight-line, depth and top
//! questions, made by the lane's `solid-cases.mjs make`) answered by `page_solid`, one JSON line per case in the shape
//! the JS side writes (`{ id, kind, answers }`), so the two files compare line by line.
//!   cargo run --release -p cc-measure --features page --example solid_oracle -- <corpus dir> <out.jsonl>
//! The corpus dir holds `cases.jsonl` and `assets/assets.json` with the model files it names.

use cc_doc::json::{parse, Value};
use cc_measure::page_solid::{ask, register_model, Solid};
use std::io::Write;
use std::time::Instant;

fn main() {
	let args: Vec<String> = std::env::args().collect();
	let (dir, out) = (&args[1], &args[2]);
	let t0 = Instant::now();
	let assets = parse(&std::fs::read_to_string(format!("{dir}/assets/assets.json")).unwrap()).unwrap();
	for a in assets.as_arr().unwrap() {
		let (id, kind, file) = (a.get("id").and_then(Value::as_str).unwrap(), a.get("type").and_then(Value::as_str).unwrap(), a.get("file").and_then(Value::as_str).unwrap());
		let bytes = std::fs::read(format!("{dir}/assets/{file}")).unwrap();
		if let Err(e) = register_model(id, kind, &bytes) {
			eprintln!("asset {id} did not load: {e}");
		}
	}
	let load_ms = t0.elapsed().as_secs_f64() * 1000.0;
	let text = std::fs::read_to_string(format!("{dir}/cases.jsonl")).unwrap();
	let mut w = std::io::BufWriter::new(std::fs::File::create(out).unwrap());
	let mut query_ms = 0.0;
	let mut cases = 0;
	for line in text.lines().filter(|l| !l.is_empty()) {
		let c = parse(line).unwrap();
		let t = Instant::now();
		let mut row = vec![("id", c.get("id").cloned().unwrap_or(Value::Null))];
		match Solid::of(c.get("record").unwrap_or(&Value::Null)) {
			Err(e) => row.push(("error", Value::Str(e))),
			Ok(None) => row.push(("kind", Value::Null)),
			Ok(Some(solid)) => {
				row.push(("kind", Value::str("solid")));
				let boxes = c.get("boxes").and_then(Value::as_arr).unwrap_or(&[]);
				let answers = c
					.get("queries")
					.and_then(Value::as_arr)
					.unwrap_or(&[])
					.iter()
					.map(|q| {
						let mut q = q.clone();
						let b = q.get("box").and_then(Value::as_f64).map(|i| boxes[i as usize].clone()).unwrap_or(Value::Null);
						q.set("box", b);
						ask(&solid, &q).unwrap_or_else(|e| Value::obj(vec![("error", Value::Str(e))]))
					})
					.collect();
				row.push(("answers", Value::Arr(answers)));
			}
		}
		let ms = t.elapsed().as_secs_f64() * 1000.0;
		query_ms += ms;
		row.push(("ms", Value::Num(ms)));
		cases += 1;
		writeln!(w, "{}", Value::obj(row).to_json()).unwrap();
	}
	eprintln!("{{\"cases\":{cases},\"loadMs\":{},\"queryMs\":{}}}", load_ms.round(), query_ms.round());
}
