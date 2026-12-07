//! cozykernel: the native kernel (CONTRACT.md, "Native binary"). Host lane.
//!
//!   cozykernel serve                 a JSON-lines server on stdin/stdout: one request per line, one response per
//!                                    line, in order (cc_kernel::Kernel::handle). Ends when stdin closes.
//!   cozykernel call <request json>   one request, its response on stdout; exit 0 when ok, 1 when not.
//!   cozykernel roundtrip <file>      read a project file and write it back to stdout as the Studio would save it.
//!   cozykernel summary <file>        what the kernel reads in a project file, as JSON.
//!   cozykernel version               the kernel and contract versions.
//!
//! Exit codes: 0 done, 1 the kernel answered an error, 2 the command line was not understood.

use std::io::{BufRead, Write};

use cc_kernel::Kernel;

fn usage() -> i32 {
	eprintln!("usage: cozykernel serve | call <request json> | roundtrip <file> | summary <file> | version");
	2
}

fn one(kernel: &mut Kernel, request: &str) -> i32 {
	let response = kernel.handle(request);
	println!("{response}");
	if response.contains("\"ok\":true") {
		0
	} else {
		1
	}
}

fn quote(text: &str) -> String {
	cc_doc::Value::str(text).to_json()
}

fn run(args: &[String]) -> i32 {
	let mut kernel = Kernel::new();
	match args.first().map(String::as_str) {
		Some("serve") => {
			let stdin = std::io::stdin();
			let mut stdout = std::io::stdout();
			for line in stdin.lock().lines() {
				let Ok(line) = line else { break };
				if line.trim().is_empty() {
					continue;
				}
				let response = kernel.handle(&line);
				if writeln!(stdout, "{response}").and_then(|_| stdout.flush()).is_err() {
					break;
				}
			}
			0
		}
		Some("call") => match args.get(1) {
			Some(request) => one(&mut kernel, request),
			None => usage(),
		},
		Some("roundtrip") => match args.get(1) {
			Some(path) => match std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|text| cc_doc::Document::parse(&text).map_err(|e| e.to_string())) {
				Ok(doc) => {
					println!("{}", doc.to_json_pretty());
					0
				}
				Err(error) => {
					eprintln!("{error}");
					1
				}
			},
			None => usage(),
		},
		Some("summary") => match args.get(1) {
			Some(path) => one(&mut kernel, &format!("{{\"method\":\"open\",\"session\":\"s\",\"params\":{{\"path\":{}}}}}", quote(path))),
			None => usage(),
		},
		Some("version") => one(&mut kernel, "{\"method\":\"version\"}"),
		_ => usage(),
	}
}

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	std::process::exit(run(&args));
}
