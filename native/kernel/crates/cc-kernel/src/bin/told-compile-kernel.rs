//! The writer's motion tool through the BOUND kernel against the same tool in process (native/kernel/PORT-told.md):
//! every recorded call sequence is run twice, by crate cc-told's CompileTool in this process (the tool
//! told-compile-oracle holds to the JS one) and by `cozykernel serve` (`compile.open`, `compile.call`, one tool per
//! sequence), and the two answers are held to each other call by call: the answer (its text, rows, images as PNG
//! bytes) and the tool's state the same JSON once the wall times are masked, and the clip file the same bytes with its
//! one wall time written as 0.
//!   told-compile-kernel <sequences.jsonl | pairs.jsonl> --bin <cozykernel> [--threads N] [--shard i/n]
//! Prints one JSON line: sequences, calls, same, differ, and the first differences.
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use cc_doc::Value;
use cc_kernel::told::{to_js, to_value};
use cc_motion::js::{self, JsVal};
use cc_told::pi::compile_tool::CompileTool;

const TIMED: [&str; 9] = ["buildMs", "renderMs", "measureMs", "drawMs", "tellMs", "encodeMs", "ms", "baseline", "files"];

struct Proc {
	child: Child,
	stdin: ChildStdin,
	stdout: BufReader<ChildStdout>,
	next: u64,
}
impl Proc {
	fn start(bin: &Path) -> Proc {
		let mut child = Command::new(bin).arg("serve").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().expect("the kernel starts");
		let stdin = child.stdin.take().unwrap();
		let stdout = BufReader::new(child.stdout.take().unwrap());
		Proc { child, stdin, stdout, next: 1 }
	}
	fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
		self.next += 1;
		let line = Value::obj(vec![("id", Value::num(self.next as f64)), ("method", Value::str(method)), ("params", params)]).to_json();
		self.stdin.write_all(line.as_bytes()).map_err(|e| e.to_string())?;
		self.stdin.write_all(b"\n").map_err(|e| e.to_string())?;
		self.stdin.flush().ok();
		let mut text = String::new();
		if self.stdout.read_line(&mut text).map_err(|e| e.to_string())? == 0 {
			return Err("the kernel ended".into());
		}
		let r = cc_doc::json::parse(text.trim()).map_err(|e| e.message)?;
		if r.get("ok").and_then(Value::as_bool) == Some(true) {
			Ok(r.get("result").cloned().unwrap_or(Value::Null))
		} else {
			Err(r.get("error").map(|e| e.to_json()).unwrap_or_default())
		}
	}
}
impl Drop for Proc {
	fn drop(&mut self) {
		let _ = self.child.kill();
		let _ = self.child.wait();
	}
}

/// The answer less its wall times and file paths, the first line's build time masked.
fn masked(v: &JsVal) -> String {
	let mut fields = Vec::new();
	if let JsVal::Obj(list) = v {
		for (k, x) in list.iter() {
			if TIMED.contains(&k.as_str()) {
				continue;
			}
			let x = if k == "text" { JsVal::Str(mask_build(x.str().unwrap_or(""))) } else { x.clone() };
			fields.push((k.clone(), x));
		}
	}
	js::to_json(&JsVal::object(fields)).to_json()
}
fn mask_build(t: &str) -> String {
	match (t.find(", build "), t.find('\n').unwrap_or(t.len())) {
		(Some(at), end) if at < end => {
			let rest = &t[at + 8..];
			let stop = rest.find(" ms").map(|k| at + 8 + k).unwrap_or(at + 8);
			format!("{}#{}", &t[..at + 8], &t[stop..])
		}
		_ => t.to_string(),
	}
}
fn state_text(v: &JsVal) -> String {
	let mut v = v.clone();
	if let JsVal::Obj(list) = &v {
		let mut fields: Vec<(String, JsVal)> = list.iter().map(|(k, x)| (k.clone(), x.clone())).collect();
		for (k, x) in fields.iter_mut() {
			if k == "last" {
				if let JsVal::Obj(l) = x.clone() {
					*x = JsVal::object(l.iter().filter(|(k, _)| k != "buildMs").cloned().collect());
				}
			}
		}
		v = JsVal::object(fields);
	}
	js::to_json(&v).to_json()
}
fn timeless(b: &[u8]) -> Vec<u8> {
	let t = String::from_utf8_lossy(b).to_string();
	if let Some(i) = t.find("\"buildMs\":") {
		let a = i + "\"buildMs\":".len();
		let e = t[a..].find(|c: char| !(c.is_ascii_digit() || c == '-' || c == '.' || c == 'e' || c == '+')).map(|k| k + a).unwrap_or(t.len());
		return format!("{}0{}", &t[..a], &t[e..]).into_bytes();
	}
	b.to_vec()
}

struct Seq {
	k: usize,
	variant: JsVal,
	off: JsVal,
	figure: JsVal,
	calls: Vec<JsVal>,
	kept: JsVal,
	bodies: JsVal,
	shapes: JsVal,
}

fn get(v: &JsVal, k: &str) -> JsVal {
	v.get(k).clone()
}
fn or(v: JsVal, d: JsVal) -> JsVal {
	if v.is_nullish() { d } else { v }
}

/// -> (calls, same, differences)
fn run_seq(sq: &Seq, kernel: &mut Proc, scratch: &Path) -> (usize, usize, Vec<String>) {
	let name = format!("{:05}", sq.k);
	let options = |side: &str| {
		let dir = scratch.join(side).join(&name);
		JsVal::object(vec![
			("name".into(), JsVal::Str(format!("seq-{name}"))),
			("outDir".into(), JsVal::Str(dir.to_string_lossy().to_string())),
			("clipFile".into(), JsVal::Str(dir.join("clip.json").to_string_lossy().to_string())),
			("variant".into(), sq.variant.clone()),
			("off".into(), sq.off.clone()),
			("bodies".into(), sq.bodies.clone()),
			("figure".into(), sq.figure.clone()),
			("kept".into(), sq.kept.clone()),
			("shapes".into(), sq.shapes.clone()),
		])
	};
	let mut diffs = Vec::new();
	let (oa, ob) = (options("a"), options("b"));
	let mut here = match std::panic::catch_unwind(|| CompileTool::new(&oa)) {
		Ok(Ok(t)) => t,
		_ => return (0, 0, vec![format!("{name}: the tool did not open here")]),
	};
	let opened = match kernel.call("compile.open", Value::obj(vec![("options", to_value(&ob))])) {
		Ok(v) => v,
		Err(e) => return (0, 0, vec![format!("{name}: compile.open: {e}")]),
	};
	let tool = opened.get("tool").cloned().unwrap_or(Value::Null);
	let (clip_a, clip_b) = (scratch.join("a").join(&name).join("clip.json"), scratch.join("b").join(&name).join("clip.json"));
	let mut same = 0;
	for (ci, call) in sq.calls.iter().enumerate() {
		let a = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| here.call(call)));
		let a_text = match a {
			Ok(Ok(v)) => masked(&v),
			Ok(Err(e)) => format!("thrown {}", match e { cc_motion::types::Thrown::Refusal(m) | cc_motion::types::Thrown::Other(m) => m }),
			Err(_) => "panicked".into(),
		};
		let b = kernel.call("compile.call", Value::obj(vec![("tool", tool.clone()), ("args", to_value(call))]));
		let (b_text, b_state) = match b {
			Ok(v) => match v.get("thrown").and_then(Value::as_str) {
				Some(m) => (format!("thrown {m}"), String::new()),
				None => (masked(&to_js(v.get("answer").unwrap_or(&Value::Null))), state_text(&to_js(v.get("state").unwrap_or(&Value::Null)))),
			},
			Err(e) => (format!("kernel error {e}"), String::new()),
		};
		let a_state = if a_text.starts_with("thrown") || a_text == "panicked" { String::new() } else { state_text(&here.state()) };
		let ca = std::fs::read(&clip_a).ok().map(|b| timeless(&b));
		let cb = std::fs::read(&clip_b).ok().map(|b| timeless(&b));
		let mut why = Vec::new();
		if a_text != b_text {
			let at = a_text.bytes().zip(b_text.bytes()).position(|(x, y)| x != y).unwrap_or(a_text.len().min(b_text.len()));
			let lo = at.saturating_sub(60);
			why.push(format!("answer at {at}: {:?} | {:?}", a_text.get(lo..(at + 60).min(a_text.len())).unwrap_or(""), b_text.get(lo..(at + 60).min(b_text.len())).unwrap_or("")));
		}
		if a_state != b_state {
			why.push("state".into());
		}
		if ca != cb {
			why.push("clip file".into());
		}
		if why.is_empty() {
			same += 1;
		} else {
			diffs.push(format!("{name} call {ci}: {}", why.join("; ")));
		}
	}
	let _ = kernel.call("compile.close", Value::obj(vec![("tool", tool)]));
	(sq.calls.len(), same, diffs)
}

fn main() {
	let mut args: Vec<String> = std::env::args().skip(1).collect();
	let mut opt = |name: &str| -> Option<String> {
		let i = args.iter().position(|a| a == name)?;
		let v = args.get(i + 1).cloned();
		args.drain(i..(i + 2).min(args.len()));
		v
	};
	let bin = PathBuf::from(opt("--bin").expect("--bin <cozykernel>"));
	let threads: usize = opt("--threads").and_then(|x| x.parse().ok()).unwrap_or(1);
	let shard: Vec<usize> = opt("--shard").unwrap_or("0/1".into()).split('/').map(|x| x.parse().unwrap_or(0)).collect();
	let input = args.first().cloned().expect("<sequences.jsonl | pairs.jsonl>");
	for k in ["LOWVIS_BALANCE_ASSIST", "COZYCLAY_FIGURE", "COZYCLAY_MOTION_ENGINE"] {
		std::env::remove_var(k);
	}
	std::panic::set_hook(Box::new(|_| {}));
	let scratch = std::env::temp_dir().join(format!("told-compile-kernel-{}", std::process::id()));
	let t0 = std::time::Instant::now();
	let text = std::fs::read_to_string(&input).expect("input");
	let mut seqs = Vec::new();
	for (k, line) in text.split('\n').filter(|l| !l.is_empty()).enumerate() {
		if k % shard[1].max(1) != shard[0] {
			continue;
		}
		let r = js::parse(line).unwrap_or(JsVal::Undef);
		let (kept, bodies, shapes) = (or(get(&r, "kept"), JsVal::Null), or(get(&r, "bodies"), JsVal::object(vec![])), or(get(&r, "shapes"), JsVal::Null));
		let body = get(&r, "body");
		let figure = if body.num() == Some(0.943) || body.num() == Some(0.81) { JsVal::Str("cube".into()) } else { JsVal::Null };
		seqs.push(if !get(&r, "def").is_nullish() {
			Seq { k, variant: or(get(&r, "variant"), JsVal::Str("base".into())), off: or(get(&r, "off"), JsVal::array(vec![])), figure: JsVal::Null, calls: vec![JsVal::object(vec![("scene".into(), get(&r, "def")), ("spec".into(), get(&r, "spec"))])], kept, bodies, shapes }
		} else {
			Seq { k, variant: get(&r, "variant"), off: get(&r, "off"), figure, calls: get(&r, "calls").arr().map(<[JsVal]>::to_vec).unwrap_or_default(), kept, bodies, shapes }
		});
	}
	let next = std::sync::atomic::AtomicUsize::new(0);
	let done = std::sync::Mutex::new((0usize, 0usize, 0usize, Vec::<String>::new()));
	std::thread::scope(|sc| {
		for _ in 0..threads.max(1) {
			sc.spawn(|| {
				let mut kernel = Proc::start(&bin);
				loop {
					let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
					let Some(sq) = seqs.get(i) else { break };
					let (calls, same, diffs) = run_seq(sq, &mut kernel, &scratch);
					let mut d = done.lock().unwrap();
					d.0 += 1;
					d.1 += calls;
					d.2 += same;
					d.3.extend(diffs);
					if d.0 % 100 == 0 {
						eprintln!("{} sequences {} ms", d.0, t0.elapsed().as_millis());
					}
				}
			});
		}
	});
	let _ = std::fs::remove_dir_all(&scratch);
	let (n, calls, same, diffs) = done.into_inner().unwrap();
	for d in diffs.iter().take(40) {
		eprintln!("differs: {d}");
	}
	println!("{}", Value::obj(vec![("sequences", Value::num(n as f64)), ("calls", Value::num(calls as f64)), ("same", Value::num(same as f64)), ("differ", Value::num((calls - same) as f64)), ("ms", Value::num(t0.elapsed().as_millis() as f64))]).to_json());
}
