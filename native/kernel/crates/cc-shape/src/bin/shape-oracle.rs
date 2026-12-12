//! The Rust side of the shape oracle (lane shapes-surface fills `cc_shape::run::run_case`):
//!   shape-oracle <cases-<set>.jsonl> <out dir> [--shard i/n]
//! writes `<out>/cases/<id>.json` (+ .bin) and `<out>/index-<i>.json` in the forms of
//! tools/oracle/shapes/oracle.mjs, so `node tools/oracle/shapes/compare.mjs <js out> <rust out>` compares them.
//! As the JS oracle: shard 0 also writes the case "scatter-items", a case that panics is written as
//! `{ id, set, oracleThrew }`, and the closing line is `{ cases, errors, ms, runner }`.
use cc_shape::oracle::{CaseWriter, Tv};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

fn main() {
	let args: Vec<String> = std::env::args().collect();
	if args.len() < 3 {
		eprintln!("usage: shape-oracle <cases.jsonl> <out dir> [--shard i/n]");
		std::process::exit(2);
	}
	let (shard, shards) = match args.iter().position(|a| a == "--shard") {
		Some(i) => {
			let (a, b) = args[i + 1].split_once('/').expect("--shard i/n");
			(a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap())
		}
		None => (0, 1),
	};
	let started = std::time::Instant::now();
	let out = Path::new(&args[2]);
	std::fs::create_dir_all(out.join("cases")).expect("out dir");
	let text = std::fs::read_to_string(&args[1]).expect("cases file");
	let cases: Vec<Tv> = text.lines().filter(|l| !l.is_empty()).map(|line| Tv::from_value(&cc_doc::json::parse(line).expect("a case line"))).collect();
	// A panic is a case's answer (as the JS's throw is), not a message on the terminal.
	std::panic::set_hook(Box::new(|_| {}));
	let mut index = Vec::new();
	if shard == 0 {
		CaseWriter::new().save(out, "scatter-items", &cc_shape::run::scatter_items_case()).expect("write case");
		index.push(cc_doc::Value::obj(vec![("id", cc_doc::Value::str("scatter-items"))]));
	}
	let mut errors = 0;
	for (n, case) in cases.iter().enumerate() {
		if n % shards != shard {
			continue;
		}
		let id = case.get("id").and_then(Tv::str).unwrap_or("").to_string();
		let next = cases[n + 1..].iter().find(|c| c.at(&["input", "edits"]).is_none());
		let row = match catch_unwind(AssertUnwindSafe(|| cc_shape::run::run_case_with_next(case, next))) {
			Ok(row) => row,
			Err(payload) => {
				errors += 1;
				let message = payload.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_default();
				Tv::Obj(vec![("id".into(), Tv::Str(id.clone())), ("set".into(), case.get("set").cloned().unwrap_or(Tv::Null)), ("oracleThrew".into(), Tv::Str(message))])
			}
		};
		CaseWriter::new().save(out, &id, &row).expect("write case");
		index.push(cc_doc::Value::obj(vec![("id", cc_doc::Value::str(id))]));
	}
	let cases_done = index.len();
	std::fs::write(out.join(format!("index-{shard}.json")), cc_doc::Value::Arr(index).to_json()).expect("write index");
	println!("{{\"cases\":{cases_done},\"errors\":{errors},\"ms\":{},\"runner\":\"{}\"}}", started.elapsed().as_millis(), cc_shape::run::RUNNER_SIGN);
}
