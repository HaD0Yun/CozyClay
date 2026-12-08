//! The Rust side of the told answer oracle (tools/oracle/told/oracle-answer.mjs): the same files, made by this crate's
//! port of what a human project's motion ask is answered with (agent/human_kernel_motion fulfil_asks_v), so
//! tools/oracle/told/compare.mjs holds the two to each other pair by pair (PORT-told.md).
//!   told-answer-oracle <facts pairs.json> <out dir> --bin <cozykernel> --js <JS answer out> --replay <writer replay dir>
//!                      [--set] [--only <k>] [--shard i/n]
//! Per pair: a human document on the kernel (`cozykernel serve`: new, eval), then the asks answered by the port; the
//! writer is the recorded one (the JS compile tool's answer over the same scene, kept by the lane's replay tool: def,
//! spec, world and the compile's told lines), its clip built by cc-motion. Until the shape maker is a crate, the drawn
//! parts and the sculpts' triangle soups are read from the JS oracle's files (--js: pairs/<k>.json parts and
//! meshes/<sha256>.json), through the Drawn seam; the stand-in primitives are built here. Written per pair: out/pairs/<k>.json
//! { id, writer, fulfil, observation, parts, gaps }, out/meshes/<sha256>.json, out/index.json; on stderr the clip
//! differences against the replay's JS clip and the nearest-face ties the gaps met.
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::rc::Rc;

use cc_motion::js::{self, FromJs, JsVal, ToJs};
use cc_motion::types::{Def, Res, Spec, Thrown};
use cc_told::agent::human_kernel_install::Editor;
use cc_told::agent::human_kernel_motion::{fulfil_asks_v, Kernel};
use cc_told::studio::scene::jsx::*;
use cc_told::types::{Drawn, Writer};

fn sha256(data: &[u8]) -> String {
	const K: [u32; 64] = [
		0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
		0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
	];
	let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
	let mut msg = data.to_vec();
	let bits = (data.len() as u64).wrapping_mul(8);
	msg.push(0x80);
	while msg.len() % 64 != 56 {
		msg.push(0);
	}
	msg.extend_from_slice(&bits.to_be_bytes());
	for chunk in msg.chunks(64) {
		let mut w = [0u32; 64];
		for i in 0..16 {
			w[i] = u32::from_be_bytes([chunk[i * 4], chunk[i * 4 + 1], chunk[i * 4 + 2], chunk[i * 4 + 3]]);
		}
		for i in 16..64 {
			let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
			let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
			w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
		}
		let mut v = h;
		for i in 0..64 {
			let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
			let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
			let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
			let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
			let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
			let t2 = s0.wrapping_add(maj);
			v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
		}
		for i in 0..8 {
			h[i] = h[i].wrapping_add(v[i]);
		}
	}
	h.iter().map(|x| format!("{x:08x}")).collect()
}

/// js-value.mjs encode's refs: an object met again in the same tree is written {"$":"ref","to":<path where first met>}.
/// The JS shares one array for a look solid's triangles across every frame that reads it (contacts.js probesOf,
/// motion-fit.mjs gapLines); the port's values share the same storage there (an Arc), and only there in a gaps query.
fn with_refs(v: &JsVal, path: &str, seen: &mut HashMap<usize, String>) -> JsVal {
	let ptr = match v {
		JsVal::Arr(x) => Some(std::sync::Arc::as_ptr(&x.0) as *const u8 as usize),
		JsVal::Obj(x) => Some(std::sync::Arc::as_ptr(&x.0) as *const u8 as usize),
		_ => None,
	};
	let Some(p) = ptr else { return v.clone() };
	if let Some(to) = seen.get(&p) {
		return o(vec![("$", s("ref")), ("to", s(to.clone()))]);
	}
	seen.insert(p, path.to_string());
	match v {
		JsVal::Arr(x) => a(x.iter().enumerate().map(|(i, y)| with_refs(y, &format!("{path}/{i}"), seen)).collect()),
		JsVal::Obj(x) => JsVal::object(x.iter().filter(|(_, y)| !matches!(y, JsVal::Undef)).map(|(k, y)| (k.clone(), with_refs(y, &format!("{path}/{k}"), seen))).collect()),
		_ => v.clone(),
	}
}

/// `cozykernel serve` as a child process: one JSON line per request, in order.
struct KernelProc {
	child: Child,
	stdin: ChildStdin,
	stdout: BufReader<ChildStdout>,
	next: u64,
	rec: Rc<RefCell<Rec>>,
}
impl KernelProc {
	fn start(bin: &Path, rec: Rc<RefCell<Rec>>) -> KernelProc {
		let mut child = Command::new(bin).arg("serve").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().expect("the kernel starts");
		let stdin = child.stdin.take().unwrap();
		let stdout = BufReader::new(child.stdout.take().unwrap());
		KernelProc { child, stdin, stdout, next: 1, rec }
	}
}
impl Kernel for KernelProc {
	fn call(&mut self, method: &str, session: &str, params: &JsVal) -> Result<JsVal, JsErr> {
		if method == "fulfil" {
			self.rec.borrow_mut().fulfil.push(timeless(&json_clone(params)));
		}
		let id = self.next;
		self.next += 1;
		let line = format!("{}\n", stringify(&o(vec![("id", n(id as f64)), ("method", s(method)), ("session", s(session)), ("params", params.clone())])));
		self.stdin.write_all(line.as_bytes()).map_err(|e| JsErr::new(e.to_string()))?;
		self.stdin.flush().ok();
		loop {
			let mut text = String::new();
			if self.stdout.read_line(&mut text).map_err(|e| JsErr::new(e.to_string()))? == 0 {
				return Err(JsErr::coded("KERNEL_GONE", "the scene kernel ended"));
			}
			if text.trim().is_empty() {
				continue;
			}
			let r = js::parse(text.trim()).map_err(JsErr::new)?;
			if r.get("id").num() != Some(id as f64) {
				continue;
			}
			if truthy(r.get("ok")) {
				return Ok(r.get("result").clone());
			}
			let e = r.get("error");
			return Err(JsErr { code: Some(if e.get("code").is_nullish() { "KERNEL".into() } else { js_string(e.get("code")) }), message: if e.get("message").is_nullish() { "the kernel answered an error".into() } else { js_string(e.get("message")) } });
		}
	}
}
impl Drop for KernelProc {
	fn drop(&mut self) {
		let _ = self.child.kill();
		let _ = self.child.wait();
	}
}

#[derive(Default)]
struct Rec {
	writer: Vec<JsVal>,
	fulfil: Vec<JsVal>,
	parts: Ob,
	gaps: Vec<JsVal>,
}

/// The drawn parts and sculpt soups of the JS oracle's record of the same pair (until cc-shape).
struct OracleDrawn {
	parts: JsVal,
	meshes: HashMap<String, PathBuf>,
	cache: RefCell<HashMap<String, Vec<Vec<f32>>>>,
}
impl Drawn for OracleDrawn {
	fn parts(&self, row: &JsVal) -> Option<JsVal> {
		let p = self.parts.get(&js_string(row.get("id")));
		if matches!(p, JsVal::Undef) { None } else { Some(p.clone()) }
	}
	fn soups(&self, objects: &JsVal) -> Vec<(String, Vec<Vec<f32>>)> {
		let mut out = Vec::new();
		for row in arr(objects) {
			let id = js_string(row.get("id"));
			if row.get("renderer").str() != Some("sculpt") {
				continue;
			}
			let Some(file) = self.meshes.get(&id) else { continue };
			let soups = self.cache.borrow_mut().entry(id.clone()).or_insert_with(|| {
				let text = std::fs::read_to_string(file).unwrap_or_default();
				let v = js::parse(&text).unwrap_or(JsVal::Null);
				arr(v.get("soups")).iter().map(|x| fl(x).iter().map(|y| *y as f32).collect()).collect()
			}).clone();
			out.push((id, soups));
		}
		out
	}
}

/// The recorded writer: the replay of the JS compile tool's answer for this pair, its clip built by cc-motion.
struct Replay {
	dir: PathBuf,
	k: String,
	asks: usize,
	rec: Rc<RefCell<Rec>>,
	clip_diffs: Rc<RefCell<Vec<String>>>,
}
impl Writer for Replay {
	fn run(&mut self, args: &JsVal) -> Res<JsVal> {
		let mut w = Ob::new().with("request", args.get("request").clone()).with("studio", or(args.get("studio"), &NULL).clone()).with("variant", args.get("variant").clone()).with("off", args.get("off").clone());
		w.set("bodies", if matches!(args.get("bodies"), JsVal::Undef) { o(vec![]) } else { args.get("bodies").clone() });
		w.set("shapes", if matches!(args.get("shapes"), JsVal::Undef) { NULL } else { args.get("shapes").clone() });
		w.set("kept", if matches!(args.get("kept"), JsVal::Undef) { NULL } else { args.get("kept").clone() });
		self.rec.borrow_mut().writer.push(w.done());
		let file = self.dir.join(format!("{}-{}.json", self.k, self.asks));
		self.asks += 1;
		let text = std::fs::read_to_string(&file).map_err(|e| Thrown::Other(format!("{}: {e}", file.display())))?;
		let r = js::parse(&text).map_err(Thrown::Other)?;
		let status = js_string(r.get("status"));
		if status != "ok" {
			let err = cc_told::agent::motion_left::slice16(&js_string(r.get("error")), 0, 200);
			return Ok(o(vec![("final", NULL), ("report", s(format!("Made: nothing.\nMissing: the compile was {status}: {err}"))), ("missing", s(format!("the compile was {status}: {err}"))), ("wallMs", n(1.0)), ("compiles", n(0.0)), ("finished", b(true)), ("calls", o(vec![("shots", a(vec![o(vec![("n", r.get("n").clone()), ("status", s(status))])]))]))]));
		}
		let written = Ob::new().spread(r.get("spec")).with("demo", args.get("name").clone()).done();
		let built = std::panic::catch_unwind(|| cc_motion::m::engine::build_clip(&Spec::from_js(&written), &Def::from_js(r.get("world"))));
		let clip = match built {
			Ok(Ok(b_)) => cc_motion::oracle::parsed_clip(&b_.clip),
			_ => return Err(Thrown::Other("cc-motion refused the recorded compile".into())),
		};
		let js_clip = r.get("clip");
		let mut clip_c = clip.clone();
		del(&mut clip_c, "demo");
		del(&mut clip_c, "stats");
		let mut js_c = js_clip.clone();
		del(&mut js_c, "demo");
		del(&mut js_c, "stats");
		if let Err((path, what)) = js::same(&js_c, &clip_c, 0.0) {
			self.clip_diffs.borrow_mut().push(format!("{} {path} {what}", self.k));
		}
		let _ = clip_c.to_js();
		let def = r.get("def").clone();
		let spec = r.get("spec").clone();
		let frames = clip.get("frameCount").clone();
		Ok(o(vec![
			("final", o(vec![("clip", clip.clone()), ("scene", def.clone()), ("spec", spec.clone()), ("frames", frames)])),
			("report", s("Made: the recorded motion.\nMissing: none")),
			("missing", s("none")),
			("wallMs", n(5.0)),
			("compiles", n(1.0)),
			("finished", b(true)),
			("calls", o(vec![("shots", a(vec![o(vec![("n", r.get("n").clone()), ("status", s("ok"))])]))])),
			("compiled", a(vec![o(vec![("n", r.get("n").clone()), ("scene", def), ("spec", spec), ("clip", clip), ("told", r.get("told").clone())])])),
		]))
	}
}

fn r3(v: f64) -> String {
	ns(round(v * 1000.0) / 1000.0)
}
/// oracle-answer.mjs scriptOf(pair).
fn script_of(pair: &JsVal, set: bool) -> String {
	let sc = pair.get("scene");
	let mut lines = vec![format!("timeline({})", ns(max2(24.0, or_n(sc.get("frames"), 120.0))))];
	let mut names = Vec::new();
	for (i, c) in arr(sc.get("characters")).iter().enumerate() {
		let name = format!("p{i}");
		names.push(name.clone());
		let at = fl(c.get("at"));
		let tint = if truthy(c.get("tint")) { format!(", color=\"{}\"", js_string(c.get("tint"))) } else { String::new() };
		let scale = if truthy(c.get("scale")) && c.get("scale").num() != Some(1.0) { format!(", scale={}", js_string(c.get("scale"))) } else { String::new() };
		lines.push(format!("{name} = person(at=({}, {}), face={}{tint}{scale})", r3(at[0]), r3(at[1]), ns(round(or_n(c.get("heading"), 0.0)))));
	}
	if set {
		for (i, p) in arr(sc.get("props")).iter().enumerate() {
			if truthy(p.get("moves")) || truthy(p.get("line")) || !is_arr(p.get("size")) || p.get("shape").str() == Some("sphere") || to_number(p.get("size").get("1")) < 0.05 {
				continue;
			}
			let size = fl(p.get("size"));
			let at = fl(p.get("at"));
			let turn = if truthy(p.get("turn")) { format!(", turn={}", ns(round(to_number(p.get("turn"))))) } else { String::new() };
			lines.push(format!("s{i} = box({}, at=({}, {}){turn})", size.iter().map(|v| r3(*v)).collect::<Vec<_>>().join(", "), r3(at[0]), r3(at[2])));
		}
	}
	lines.push(format!("m1 = motion(\"replay\", who=[{}])", names.join(", ")));
	lines.join("\n")
}

fn main() {
	let mut argv: Vec<String> = std::env::args().skip(1).collect();
	let mut opt = |name: &str, flag: bool| -> Option<String> {
		let i = argv.iter().position(|a| a == name)?;
		if flag {
			argv.remove(i);
			Some(String::new())
		} else {
			let v = argv.get(i + 1).cloned();
			argv.drain(i..(i + 2).min(argv.len()));
			v
		}
	};
	let bin = opt("--bin", false).expect("--bin <cozykernel>");
	let js_out = PathBuf::from(opt("--js", false).expect("--js <JS answer out>"));
	let replay = PathBuf::from(opt("--replay", false).expect("--replay <writer replay dir>"));
	let set = opt("--set", true).is_some();
	let only = opt("--only", false);
	let shard: Vec<usize> = opt("--shard", false).unwrap_or("0/1".into()).split('/').map(|x| x.parse().unwrap_or(0)).collect();
	let (pairs_file, out_dir) = (PathBuf::from(&argv[0]), PathBuf::from(&argv[1]));
	for (k, v) in [("COZYCLAY_FIGURE", "cube"), ("COZYCLAY_MOTION_ENGINE", "lowvis")] {
		std::env::set_var(k, v);
	}
	for k in ["COZYCLAY_KERNEL_MOTION", "LOWVIS_BALANCE_ASSIST", "COZYCLAY_MOTION_OFF"] {
		std::env::remove_var(k);
	}
	let env = cc_told::studio::scene::local::process_env();
	let pairs = js::parse(&std::fs::read_to_string(&pairs_file).expect("pairs")).expect("pairs parse");
	std::fs::create_dir_all(out_dir.join("pairs")).unwrap();
	std::fs::create_dir_all(out_dir.join("meshes")).unwrap();
	let t0 = std::time::Instant::now();
	let mut index: Vec<JsVal> = Vec::new();
	let clip_diffs = Rc::new(RefCell::new(Vec::new()));
	let mut times: Vec<(String, f64)> = Vec::new();
	for (k, pair) in arr(&pairs).iter().enumerate() {
		if only.as_ref().is_some_and(|x| *x != format!("{k:05}")) || k % shard[1].max(1) != shard[0] {
			continue;
		}
		let name5 = format!("{k:05}");
		let tp = std::time::Instant::now();
		let rec = Rc::new(RefCell::new(Rec::default()));
		let js_rec = std::fs::read_to_string(js_out.join("pairs").join(format!("{name5}.json"))).ok().and_then(|t| js::parse(&t).ok()).unwrap_or(JsVal::Null);
		let mut meshes = HashMap::new();
		for g in arr(js_rec.get("gaps")) {
			for (id, file) in entries(g.get("meshes")) {
				meshes.insert(id, js_out.join("meshes").join(js_string(&file)));
			}
		}
		let drawn = OracleDrawn { parts: js_rec.get("parts").clone(), meshes, cache: RefCell::new(HashMap::new()) };
		let mut kernel = KernelProc::start(Path::new(&bin), rec.clone());
		let session = format!("s{k}");
		let mut writer = Replay { dir: replay.clone(), k: name5.clone(), asks: 0, rec: rec.clone(), clip_diffs: clip_diffs.clone() };
		let out_meshes = out_dir.join("meshes");
		let rec2 = rec.clone();
		let hooks = move |editor: &mut Editor| {
			let r1 = rec2.clone();
			editor.on_parts = Some(Box::new(move |id: &str, parts: &JsVal| {
				r1.borrow_mut().parts.set(id, parts.clone());
			}));
			let r2 = rec2.clone();
			let dir = out_meshes.clone();
			editor.on_gaps = Some(Box::new(move |args: &JsVal, answer: &JsVal, soups: &[(String, Vec<Vec<f64>>)]| {
				let mut meshes = Ob::new();
				for (id, list) in soups {
					let text = stringify(&o(vec![("id", s(id.clone())), ("soups", a(list.iter().map(|x| nums(x)).collect()))]));
					let file = format!("{}.json", sha256(text.as_bytes()));
					let path = dir.join(&file);
					if !path.exists() {
						let _ = std::fs::write(&path, &text);
					}
					meshes.set(id, s(file));
				}
				let args = with_refs(args, "", &mut HashMap::new());
				r2.borrow_mut().gaps.push(o(vec![("args", args), ("answer", answer.clone()), ("meshes", meshes.done())]));
			}));
		};
		let run = (|| -> Result<Vec<(JsVal, JsVal)>, JsErr> {
			kernel.call("new", &session, &o(vec![("form", s("human"))]))?;
			kernel.call("eval", &session, &o(vec![("script", s(script_of(pair, set)))]))?;
			fulfil_asks_v(&mut kernel, &session, &s("replay"), &s("cube"), &env, &mut writer, Some(&format!("told-{k}")), &drawn, &hooks).map_err(|(e, _)| e)
		})();
		let id = pair.get("id").clone();
		let out = match run {
			Ok(answered) => {
				let r = rec.borrow();
				let observation: Vec<JsVal> = answered.iter().map(|(_, ans)| { let t = ans.get("text"); if t.is_nullish() { s("") } else { t.clone() } }).collect();
				index.push(o(vec![("k", s(name5.clone())), ("id", id.clone()), ("asks", n(answered.len() as f64))]));
				o(vec![("id", id.clone()), ("writer", a(r.writer.clone())), ("fulfil", a(r.fulfil.clone())), ("observation", a(observation)), ("parts", r.parts.clone().done()), ("gaps", a(r.gaps.clone()))])
			}
			Err(e) => {
				index.push(o(vec![("k", s(name5.clone())), ("id", id.clone()), ("error", s(cc_told::agent::motion_left::slice16(&e.message, 0, 200)))]));
				o(vec![("id", id.clone()), ("error", s(e.message))])
			}
		};
		drop(kernel);
		let text = js::to_json(&timeless(&out)).to_json();
		std::fs::write(out_dir.join("pairs").join(format!("{name5}.json")), text).unwrap();
		times.push((name5, tp.elapsed().as_secs_f64()));
		if index.len() % 20 == 0 {
			eprintln!("{} pairs {} ms", index.len(), t0.elapsed().as_millis());
		}
	}
	std::fs::write(out_dir.join("index.json"), js::to_json(&a(index.clone())).to_json_pretty(1)).unwrap();
	std::fs::write(out_dir.join("times.json"), stringify(&a(times.iter().map(|(k, t)| o(vec![("k", s(k.clone())), ("s", n(*t))])).collect()))).unwrap();
	let diffs = clip_diffs.borrow();
	for d in diffs.iter() {
		eprintln!("clip differs from the replay's JS clip: {d}");
	}
	println!("{}", stringify(&o(vec![("pairs", n(index.len() as f64)), ("errors", n(index.iter().filter(|r| !matches!(r.get("error"), JsVal::Undef)).count() as f64)), ("set", b(set)), ("ms", n(t0.elapsed().as_millis() as f64)), ("clipDiffers", n(diffs.len() as f64)), ("gapTies", n(cc_told::studio::gaps::ties_seen() as f64))])));
}
