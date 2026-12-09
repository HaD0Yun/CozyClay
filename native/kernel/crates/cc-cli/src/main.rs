//! cozykernel: the native kernel (CONTRACT.md, "Native binary"). Host lane.
//!
//!   cozykernel serve [--root <dir>]  a JSON-lines server on stdin/stdout: one request per line, one response per
//!                                    line, in order (cc_kernel::Kernel::handle). Ends when stdin closes. With
//!                                    --root, a `new` or `open` that names no journal keeps its journal in
//!                                    <dir>/<session>, so the session's history outlives the process.
//!   cozykernel call <request json>   one request, its response on stdout; exit 0 when ok, 1 when not.
//!   cozykernel roundtrip <file>      read a project file and write it back to stdout as the Studio would save it.
//!   cozykernel summary <file>        what the kernel reads in a project file, as JSON.
//!   cozykernel version               the kernel and contract versions.
//!
//! One-shot calls over files (each a thin call of Kernel::handle on a session opened from the file):
//!   cozykernel eval <script file> [--doc <project file>] [--out <project file>] [--strict]
//!       runs the script on the document (a new box project without --doc) and prints the response; --out writes
//!       the document after the eval.
//!   cozykernel measure <project file> [--frames a,b,...]
//!   cozykernel render <project file> --out <png> [--view plan|shot|sheet|timeline] [--shot s] [--frame n]
//!       [--frames a,b,...] [--width w] [--height h] [--toon on|off]
//!       a picture through a shot camera (shot, timeline) is the Studio's picture drawn on the GPU (src/pictures.rs:
//!       the document through cc-view's draw list and cc-gpu's pass graph); --toon off is the Studio's toon look
//!       switched off (a box project draws its plain look either way); each tile of a sheet is the same picture; the plan is the Studio's plan diagram (src/plan-diagram.js) drawn on the CPU.
//!       --view timeline: the frame as the whole timeline's video shows it (the camera of the shot that owns the
//!       frame, else the shot camera of the page opened on the document: its playhead at frame 0).
//!   cozykernel frames <project file> --dir <dir> [--from a --to b] [--view plan|shot|timeline] [--shot s]
//!       [--width w] [--height h] [--threads n] [--toon on|off]
//!       without --view and --shot each frame is drawn through the shot that owns it (a frame no shot owns is an
//!       error); --view timeline draws the frames the Studio's export of the whole timeline records, from 0 to the
//!       last of them when --from and --to are left out, a frame no shot owns through the shot camera of the page
//!       opened on the document, as the Studio draws it (CONTRACT-HUMAN.md 6.1, 10b, and its shot camera section). The GPU draws the frames in
//!       order; --threads: 1 (the default) writes the PNG files one by one, 0 on one thread per core; the bytes are the
//!       same.
//!   cozykernel video <project file> --out <mp4> [--from a --to b] [--view plan|shot|timeline] [--shot s]
//!       [--width w] [--height h] [--threads n] [--fps n] [--toon on|off]
//!       the frames the frames command draws, handed to ffmpeg as raw video through a pipe (src/video.rs).
//!
//! Exit codes: 0 done, 1 the kernel answered an error, 2 the command line was not understood.

use std::io::{BufRead, Write};

use cc_doc::Value;
use cc_kernel::Kernel;

mod video;

const USAGE: &str = "usage: cozykernel serve [--root <dir>] | call <request json> | roundtrip <file> | summary <file> | version\n       cozykernel eval <script file> [--doc <file>] [--out <file>] [--strict]\n       cozykernel measure <file> [--frames a,b]\n       cozykernel render <file> --out <png> [--view plan|shot|sheet|timeline] [--shot s] [--frame n] [--frames a,b] [--width w] [--height h] [--toon on|off]\n       cozykernel frames <file> --dir <dir> [--from a --to b] [--view plan|shot|timeline] [--shot s] [--width w] [--height h] [--threads n] [--toon on|off]\n       cozykernel video <file> --out <mp4> [--from a --to b] [--view plan|shot|timeline] [--shot s] [--width w] [--height h] [--threads n] [--fps n] [--toon on|off]";

fn usage() -> i32 {
	eprintln!("{USAGE}");
	2
}

fn ok_of(response: &str) -> bool {
	cc_doc::json::parse(response).ok().and_then(|v| v.get("ok").and_then(Value::as_bool)) == Some(true)
}

fn one(kernel: &mut Kernel, request: &str) -> i32 {
	let response = kernel.handle(request);
	println!("{response}");
	if ok_of(&response) {
		0
	} else {
		1
	}
}

fn quote(text: &str) -> String {
	Value::str(text).to_json()
}

/// `--name value` pairs and `--flag` switches after the positional arguments.
struct Flags {
	positional: Vec<String>,
	named: Vec<(String, Option<String>)>,
}

impl Flags {
	fn parse(args: &[String], switches: &[&str]) -> Option<Flags> {
		let (mut positional, mut named) = (Vec::new(), Vec::new());
		let mut i = 0;
		while i < args.len() {
			if let Some(name) = args[i].strip_prefix("--") {
				if switches.contains(&name) {
					named.push((name.to_string(), None));
					i += 1;
				} else {
					named.push((name.to_string(), Some(args.get(i + 1)?.clone())));
					i += 2;
				}
			} else {
				positional.push(args[i].clone());
				i += 1;
			}
		}
		Some(Flags { positional, named })
	}
	fn get(&self, name: &str) -> Option<&str> {
		self.named.iter().find(|(n, _)| n == name).and_then(|(_, v)| v.as_deref())
	}
	fn has(&self, name: &str) -> bool {
		self.named.iter().any(|(n, _)| n == name)
	}
	fn only(&self, allowed: &[&str]) -> bool {
		self.named.iter().all(|(n, _)| allowed.contains(&n.as_str()))
	}
}

/// A whole number flag as a JSON number, or the text itself (the kernel names a bad value).
fn number_or_text(text: &str) -> Value {
	match text.parse::<f64>() {
		Ok(n) if n.is_finite() => Value::num(n),
		_ => Value::str(text),
	}
}

fn list_of(text: &str) -> Value {
	Value::Arr(text.split(',').filter(|s| !s.trim().is_empty()).map(|s| number_or_text(s.trim())).collect())
}

/// Opens session "s" on `path` (exit code 1 and the response printed when the kernel refuses it).
fn open_file(kernel: &mut Kernel, path: &str) -> Result<(), i32> {
	let response = kernel.handle(&format!("{{\"method\":\"open\",\"session\":\"s\",\"params\":{{\"path\":{}}}}}", quote(path)));
	if ok_of(&response) {
		Ok(())
	} else {
		println!("{response}");
		Err(1)
	}
}

/// Standard padded base64 (cc_kernel::base64::encode's form) back to bytes; None for any other text.
fn decode_base64(text: &str) -> Option<Vec<u8>> {
	let bytes = text.as_bytes();
	if bytes.len() % 4 != 0 {
		return None;
	}
	let value = |c: u8| -> Option<u32> {
		match c {
			b'A'..=b'Z' => Some((c - b'A') as u32),
			b'a'..=b'z' => Some((c - b'a') as u32 + 26),
			b'0'..=b'9' => Some((c - b'0') as u32 + 52),
			b'+' => Some(62),
			b'/' => Some(63),
			_ => None,
		}
	};
	let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
	for (i, chunk) in bytes.chunks(4).enumerate() {
		let last = i + 1 == bytes.len() / 4;
		let pad = chunk.iter().rev().take_while(|c| **c == b'=').count();
		if pad > 2 || (pad > 0 && !last) {
			return None;
		}
		let mut n = 0u32;
		for (k, c) in chunk.iter().enumerate() {
			n = n << 6 | if k >= 4 - pad { 0 } else { value(*c)? };
		}
		out.push((n >> 16) as u8);
		if pad < 2 {
			out.push((n >> 8) as u8);
		}
		if pad < 1 {
			out.push(n as u8);
		}
	}
	Some(out)
}

fn request(method: &str, params: Value) -> String {
	Value::obj(vec![("method", Value::str(method)), ("session", Value::str("s")), ("params", params)]).to_json()
}

/// A session name that can be a folder name: letters, digits, dot, dash, underscore, not only dots.
fn folder_name(name: &str) -> bool {
	!name.is_empty() && name.len() <= 128 && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) && name.chars().any(|c| c != '.')
}

/// With a root, a `new` or `open` without a journal gets `<root>/<session>`.
fn with_root(line: &str, root: Option<&str>) -> Result<String, String> {
	let Some(root) = root else { return Ok(line.to_string()) };
	let Ok(mut request) = cc_doc::json::parse(line) else { return Ok(line.to_string()) };
	let method = request.get("method").and_then(Value::as_str).unwrap_or("");
	if method != "new" && method != "open" {
		return Ok(line.to_string());
	}
	let session = request.get("session").and_then(Value::as_str).or_else(|| request.path(&["params", "session"]).and_then(Value::as_str)).unwrap_or("").to_string();
	let has_journal = request.path(&["params", "journal"]).is_some_and(|v| !v.is_null());
	if has_journal {
		return Ok(line.to_string());
	}
	if !folder_name(&session) {
		let id = request.get("id").cloned().unwrap_or(Value::Null);
		let error = Value::obj(vec![("code", Value::str("INVALID_ARGUMENT")), ("message", Value::str("with --root a session name is a folder name: letters, digits, dot, dash, underscore")), ("path", Value::str("$.session"))]);
		return Err(Value::obj(vec![("id", id), ("ok", Value::Bool(false)), ("error", error)]).to_json());
	}
	let dir = std::path::Path::new(root).join(&session).to_string_lossy().into_owned();
	if !matches!(request.get("params"), Some(Value::Obj(_))) {
		request.set("params", Value::obj(Vec::<(String, Value)>::new()));
	}
	if let Some(params) = request.get_mut("params") {
		params.set("journal", Value::str(dir));
	}
	Ok(request.to_json())
}

fn serve(root: Option<&str>) -> i32 {
	let mut kernel = Kernel::new();
	let stdin = std::io::stdin();
	let mut stdout = std::io::stdout();
	for line in stdin.lock().lines() {
		let Ok(line) = line else { break };
		if line.trim().is_empty() {
			continue;
		}
		let response = match with_root(&line, root) {
			Ok(line) => kernel.handle(&line),
			Err(refusal) => refusal,
		};
		if writeln!(stdout, "{response}").and_then(|_| stdout.flush()).is_err() {
			break;
		}
	}
	0
}

fn eval_file(flags: &Flags) -> i32 {
	if flags.positional.len() != 2 || !flags.only(&["doc", "out", "strict"]) {
		return usage();
	}
	let script = match std::fs::read_to_string(&flags.positional[1]) {
		Ok(text) => text,
		Err(error) => {
			eprintln!("cannot read {}: {error}", flags.positional[1]);
			return 1;
		}
	};
	let mut kernel = Kernel::new();
	match flags.get("doc") {
		Some(path) => {
			if let Err(code) = open_file(&mut kernel, path) {
				return code;
			}
		}
		None => {
			kernel.handle("{\"method\":\"new\",\"session\":\"s\",\"params\":{\"form\":\"box\"}}");
		}
	}
	let mut params = vec![("script", Value::str(script))];
	if flags.has("strict") {
		params.push(("strict", Value::Bool(true)));
	}
	let code = one(&mut kernel, &request("eval", Value::obj(params)));
	if let Some(out) = flags.get("out") {
		let doc = kernel.session("s").map(|s| s.document().to_json_pretty()).unwrap_or_default();
		if let Err(error) = std::fs::write(out, format!("{doc}\n")) {
			eprintln!("cannot write {out}: {error}");
			return 1;
		}
	}
	code
}

fn measure_file(flags: &Flags) -> i32 {
	if flags.positional.len() != 2 || !flags.only(&["frames"]) {
		return usage();
	}
	let mut kernel = Kernel::new();
	if let Err(code) = open_file(&mut kernel, &flags.positional[1]) {
		return code;
	}
	let params = match flags.get("frames") {
		Some(list) => Value::obj(vec![("frames", list_of(list))]),
		None => Value::obj(Vec::<(String, Value)>::new()),
	};
	one(&mut kernel, &request("measure", params))
}

/// The picture fields the render and frames commands share.
fn picture_params(flags: &Flags, out: &mut Vec<(&'static str, Value)>) {
	for (flag, key) in [("view", "view"), ("shot", "shot")] {
		if let Some(text) = flags.get(flag) {
			out.push((key, Value::str(text)));
		}
	}
	for (flag, key) in [("width", "width"), ("height", "height"), ("frame", "frame"), ("from", "from"), ("to", "to"), ("threads", "threads")] {
		if let Some(text) = flags.get(flag) {
			out.push((key, number_or_text(text)));
		}
	}
	if let Some(list) = flags.get("frames") {
		out.push(("frames", list_of(list)));
	}
	if let Some(toon) = flags.get("toon") {
		out.push(("toon", toon_value(toon)));
	}
}

/// `--toon on|off` as the request's `toon` (any other word goes as text: the kernel names it).
pub(crate) fn toon_value(text: &str) -> Value {
	match text {
		"on" => Value::Bool(true),
		"off" => Value::Bool(false),
		_ => Value::str(text),
	}
}

fn render_file(flags: &Flags) -> i32 {
	if flags.positional.len() != 2 || !flags.only(&["out", "view", "shot", "frame", "frames", "width", "height", "toon"]) {
		return usage();
	}
	let Some(out) = flags.get("out") else { return usage() };
	let mut kernel = Kernel::new();
	if let Err(code) = open_file(&mut kernel, &flags.positional[1]) {
		return code;
	}
	let mut params = Vec::new();
	picture_params(flags, &mut params);
	let response = kernel.handle(&request("render", Value::obj(params)));
	let parsed = cc_doc::json::parse(&response).ok();
	let png = parsed.as_ref().and_then(|v| v.path(&["result", "png"])).and_then(Value::as_str).and_then(decode_base64);
	match png {
		Some(bytes) => {
			if let Err(error) = std::fs::write(out, bytes) {
				eprintln!("cannot write {out}: {error}");
				return 1;
			}
			let (w, h) = parsed.as_ref().map(|v| (v.path(&["result", "width"]).cloned().unwrap_or(Value::Null), v.path(&["result", "height"]).cloned().unwrap_or(Value::Null))).unwrap_or((Value::Null, Value::Null));
			println!("{}", Value::obj(vec![("ok", Value::Bool(true)), ("file", Value::str(out)), ("width", w), ("height", h)]).to_json());
			0
		}
		None => {
			println!("{response}");
			1
		}
	}
}

fn frames_file(flags: &Flags) -> i32 {
	if flags.positional.len() != 2 || !flags.only(&["dir", "view", "shot", "from", "to", "width", "height", "threads", "toon"]) {
		return usage();
	}
	let Some(dir) = flags.get("dir") else { return usage() };
	if let Err(error) = std::fs::create_dir_all(dir) {
		eprintln!("cannot make {dir}: {error}");
		return 1;
	}
	let mut kernel = Kernel::new();
	if let Err(code) = open_file(&mut kernel, &flags.positional[1]) {
		return code;
	}
	let mut params = vec![("dir", Value::str(dir))];
	picture_params(flags, &mut params);
	one(&mut kernel, &request("frames", Value::obj(params)))
}

fn run(args: &[String]) -> i32 {
	let mut kernel = Kernel::new();
	match args.first().map(String::as_str) {
		Some("serve") => match args.len() {
			1 => serve(None),
			3 if args[1] == "--root" => serve(Some(&args[2])),
			_ => usage(),
		},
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
		Some(command @ ("eval" | "measure" | "render" | "frames" | "video")) => match Flags::parse(args, &["strict"]) {
			Some(flags) => match command {
				"eval" => eval_file(&flags),
				"measure" => measure_file(&flags),
				"render" => render_file(&flags),
				"video" => video::video_file(&flags),
				_ => frames_file(&flags),
			},
			None => usage(),
		},
		_ => usage(),
	}
}

#[cfg(test)]
mod tests {
	use super::{decode_base64, folder_name, with_root};

	#[test]
	fn base64_comes_back() {
		for (text, coded) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")] {
			assert_eq!(decode_base64(coded).as_deref(), Some(text.as_bytes()));
			assert_eq!(decode_base64(&cc_kernel::base64::encode(text.as_bytes())).as_deref(), Some(text.as_bytes()));
		}
		let all: Vec<u8> = (0..=255u8).collect();
		assert_eq!(decode_base64(&cc_kernel::base64::encode(&all)), Some(all));
		assert_eq!(decode_base64("Zg="), None);
		assert_eq!(decode_base64("Z==="), None);
		assert_eq!(decode_base64("Zg==Zg=="), None);
		assert_eq!(decode_base64("Z!=="), None);
	}

	#[test]
	fn a_root_gives_new_and_open_a_journal() {
		let line = r#"{"id":1,"method":"new","session":"run-1"}"#;
		let out = with_root(line, Some("/tmp/k")).unwrap();
		assert!(out.contains(r#""journal":"/tmp/k/run-1""#), "{out}");
		let given = r#"{"method":"open","session":"a","params":{"journal":"/x","text":"{}"}}"#;
		assert_eq!(with_root(given, Some("/tmp/k")).unwrap(), given);
		let eval = r#"{"method":"eval","session":"a","params":{"script":"x = 1"}}"#;
		assert_eq!(with_root(eval, Some("/tmp/k")).unwrap(), eval);
		assert_eq!(with_root(line, None).unwrap(), line);
		let refused = with_root(r#"{"id":7,"method":"new","session":"../up"}"#, Some("/tmp/k")).unwrap_err();
		assert!(refused.contains(r#""id":7"#) && refused.contains("INVALID_ARGUMENT"), "{refused}");
		assert!(!folder_name("..") && !folder_name("") && !folder_name("a/b") && folder_name("ep.024_a-1"));
	}
}

fn main() {
	let args: Vec<String> = std::env::args().skip(1).collect();
	// the Studio's pictures through a shot camera are drawn on this machine's GPU (src/pictures.rs)
	cc_cli::pictures::install();
	std::process::exit(run(&args));
}
