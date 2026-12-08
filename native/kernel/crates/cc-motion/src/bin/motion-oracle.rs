//! The whole-engine oracle, Rust side: builds every pair of a corpus with cc-motion and writes the files
//! tools/oracle/oracle.mjs writes for the JS engine (compare them with tools/oracle/compare.mjs).
//!   motion-oracle <pairs.jsonl> <out dir> [--only <substring> | @<from>-<to>] [--balance]  (@: the lines from..to-1)
fn main() {
	let mut args: Vec<String> = std::env::args().skip(1).collect();
	let only = args.iter().position(|a| a == "--only").map(|i| {
		let v = args.get(i + 1).cloned().unwrap_or_default();
		args.drain(i..(i + 2).min(args.len()));
		v
	});
	if let Some(i) = args.iter().position(|a| a == "--balance") {
		args.remove(i);
		std::env::set_var("LOWVIS_BALANCE_ASSIST", "1");
	} else {
		std::env::remove_var("LOWVIS_BALANCE_ASSIST");
	}
	let (Some(pairs), Some(out)) = (args.first(), args.get(1)) else {
		eprintln!("usage: motion-oracle <pairs.jsonl> <out dir> [--only <substring>] [--balance]");
		std::process::exit(2);
	};
	std::panic::set_hook(Box::new(|_| {}));
	match cc_motion::oracle::run_corpus(std::path::Path::new(pairs), std::path::Path::new(out), only.as_deref()) {
		Ok((n, errors)) => println!("{{\"pairs\":{n},\"errors\":{errors}}}"),
		Err(e) => {
			eprintln!("{e}");
			std::process::exit(1);
		}
	}
}
