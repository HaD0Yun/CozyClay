//! The Rust side of the shape oracle (lane shapes-surface fills `cc_shape::run::run_case`):
//!   shape-oracle <cases-<set>.jsonl> <out dir> [--shard i/n]
//! writes `<out>/cases/<id>.json` (+ .bin) and `<out>/index-<i>.json` in the forms of
//! tools/oracle/shapes/oracle.mjs, so `node tools/oracle/shapes/compare.mjs <js out> <rust out>` compares them.
use cc_shape::oracle::{CaseWriter, Tv};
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
	let out = Path::new(&args[2]);
	let text = std::fs::read_to_string(&args[1]).expect("cases file");
	let mut index = Vec::new();
	for (n, line) in text.lines().filter(|l| !l.is_empty()).enumerate() {
		if n % shards != shard {
			continue;
		}
		let case = Tv::from_value(&cc_doc::json::parse(line).expect("a case line"));
		let id = case.get("id").and_then(Tv::str).unwrap_or("").to_string();
		let row = cc_shape::run::run_case(&case);
		CaseWriter::new().save(out, &id, &row).expect("write case");
		index.push(cc_doc::Value::obj(vec![("id", cc_doc::Value::str(id))]));
	}
	std::fs::write(out.join(format!("index-{shard}.json")), cc_doc::Value::Arr(index).to_json()).expect("write index");
}
