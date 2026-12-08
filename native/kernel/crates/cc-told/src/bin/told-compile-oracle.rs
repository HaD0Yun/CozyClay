//! The told oracle of the writer's motion tool, Rust side: runs cc-told's CompileTool over recorded call sequences and
//! writes the files tools/oracle/told/oracle-compile.mjs writes for the JS tool (out/seq/<k>.json, out/img/*.png,
//! out/index.json), so compare.mjs holds the two to each other call by call.
//!   told-compile-oracle <sequences.jsonl | pairs.jsonl> <out dir> [--shard i/n] [--only <substring>] [--images] [--threads N] [--ks k,k,...] [--keep]
//! A record may also carry `kept`, `bodies` and `shapes` (the tool's options of those names; a recorded sequence has none,
//! which runs it with no kept motion, bodies {} and shapes null, as oracle-compile.mjs does).
use cc_motion::js::{self, JsVal};
use cc_told::pi::compile_tool::CompileTool;
use cc_told::pi::instances::jsx::*;
use cc_told::pi::render::sha256_hex;
use std::path::{Path, PathBuf};

const TIMED: [&str; 11] = ["buildMs", "renderMs", "measureMs", "drawMs", "tellMs", "encodeMs", "ms", "baseline", "images", "files", "n"];

/// The clip file with its one wall time (stats.buildMs) written as 0.
fn timeless(b: &[u8]) -> Vec<u8> {
	let t = String::from_utf8_lossy(b).to_string();
	if let Some(i) = t.find("\"buildMs\":") {
		let a = i + "\"buildMs\":".len();
		let e = t[a..].find(|c: char| !(c.is_ascii_digit() || c == '-' || c == '.' || c == 'e' || c == '+')).map(|k| k + a).unwrap_or(t.len());
		if e > a {
			return format!("{}0{}", &t[..a], &t[e..]).into_bytes();
		}
	}
	b.to_vec()
}
fn figure_of(body: &JsVal) -> JsVal {
	if same(body, &n(0.943)) || same(body, &n(0.81)) {
		s("cube")
	} else {
		JsVal::Null
	}
}
struct Seq {
	k: usize,
	id: String,
	variant: JsVal,
	off: JsVal,
	figure: JsVal,
	calls: Vec<JsVal>,
	/// optional record fields kept, bodies and shapes (a generated record's; a recorded one has none: none, {}, null)
	kept: JsVal,
	bodies: JsVal,
	shapes: JsVal,
}
fn run_seq(sq: &Seq, out: &Path, scratch: &Path, images: bool) -> JsVal {
	let name = format!("{:05}", sq.k);
	let dir = scratch.join(&name);
	let clip_file = dir.join("clip.json");
	let opts = obj(vec![("name", s(format!("seq-{name}"))), ("outDir", s(dir.to_string_lossy().to_string())), ("clipFile", s(clip_file.to_string_lossy().to_string())), ("variant", sq.variant.clone()), ("off", sq.off.clone()), ("bodies", sq.bodies.clone()), ("figure", sq.figure.clone()), ("kept", sq.kept.clone()), ("shapes", sq.shapes.clone())]);
	let mut answers: Vec<JsVal> = Vec::new();
	let mut statuses: Vec<JsVal> = Vec::new();
	let tool = std::panic::catch_unwind(|| CompileTool::new(&opts));
	let mut tool = match tool {
		Ok(Ok(t)) => t,
		Ok(Err(e)) => {
			let m = match e {
				Thrown::Refusal(m) | Thrown::Other(m) => m,
			};
			return obj(vec![("k", s(name)), ("id", s(sq.id.clone())), ("calls", n(0.0)), ("statuses", arr(vec![])), ("error", s(m))]);
		}
		Err(_) => return obj(vec![("k", s(name)), ("id", s(sq.id.clone())), ("calls", n(0.0)), ("statuses", arr(vec![]))]),
	};
	for (ci, call) in sq.calls.iter().enumerate() {
		let before = std::fs::read(&clip_file).ok();
		let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tool.call(call)));
		let r = match r {
			Ok(Ok(v)) => v,
			Ok(Err(e)) => {
				let m = match e {
					Thrown::Refusal(m) | Thrown::Other(m) => m,
				};
				answers.push(obj(vec![("threw", s(m)), ("name", s("Error"))]));
				statuses.push(s("threw"));
				continue;
			}
			Err(p) => {
				let m = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|x| x.to_string())).unwrap_or_default();
				answers.push(obj(vec![("threw", s(format!("panicked: {m}"))), ("name", s("Rust"))]));
				statuses.push(s("threw"));
				continue;
			}
		};
		if std::env::var("TOLD_TIMES").is_ok() {
			eprintln!("times {name} {ci} {}", ["buildMs", "measureMs", "drawMs", "tellMs", "encodeMs", "ms"].iter().map(|k| format!("{k}={}", text(&get(&r, k)))).collect::<Vec<_>>().join(" "));
		}
		let mut o: Vec<(String, JsVal)> = Vec::new();
		for (k, v) in entries(&r) {
			if !TIMED.contains(&k.as_str()) {
				// encode(v) of a field that is undefined: the js-value form of undefined (oracle-compile.mjs writes each field so)
				o.push((k, if v == JsVal::Undef { obj(vec![("$", s("undef"))]) } else { v }));
			}
		}
		let after = std::fs::read(&clip_file).ok();
		if std::env::var("TOLD_KEEP_CLIPS").is_ok() {
			if let Some(a) = &after {
				let _ = std::fs::write(dir.join(format!("clip-{ci}.json")), a);
			}
		}
		let clip = match (&before, &after) {
			(_, Some(a)) if before.as_ref() != Some(a) => {
				let t = timeless(a);
				obj(vec![("sha256", s(sha256_hex(&t))), ("bytes", n(t.len() as f64))])
			}
			(_, Some(_)) => s("unchanged"),
			_ => JsVal::Null,
		};
		o.push(("clip".into(), clip));
		let imgs: Vec<JsVal> = tool.images.iter().enumerate().map(|(i, im)| {
			let file = format!("{name}-{ci}-{i}.png");
			if images {
				let _ = std::fs::write(out.join("img").join(&file), &im.png);
			}
			obj(vec![("width", n(im.sheet.width as f64)), ("height", n(im.sheet.height as f64)), ("rgba", s(sha256_hex(&im.sheet.rgba))), ("png", s(file))])
		}).collect();
		o.push(("images".into(), arr(imgs)));
		o.push(("files".into(), strs(&tool.images.iter().map(|im| im.file.clone()).collect::<Vec<_>>())));
		statuses.push(get(&r, "status"));
		answers.push(JsVal::object(o));
	}
	let rec = obj(vec![("id", s(sq.id.clone())), ("figure", sq.figure.clone()), ("variant", sq.variant.clone()), ("off", sq.off.clone()), ("calls", arr(answers.clone()))]);
	let _ = std::fs::write(out.join("seq").join(format!("{name}.json")), js::to_json(&rec).to_json());
	obj(vec![("k", s(name)), ("id", s(sq.id.clone())), ("calls", n(answers.len() as f64)), ("statuses", arr(statuses))])
}
fn main() {
	let mut args: Vec<String> = std::env::args().skip(1).collect();
	let mut opt = |name: &str, flag: bool| -> Option<String> {
		let i = args.iter().position(|a| a == name)?;
		if flag {
			args.remove(i);
			Some(String::new())
		} else {
			let v = args.get(i + 1).cloned();
			args.drain(i..(i + 2).min(args.len()));
			v
		}
	};
	let only = opt("--only", false);
	let images = opt("--images", true).is_some();
	let keep = opt("--keep", true);
	let ks: Option<Vec<usize>> = opt("--ks", false).map(|v| v.split(',').filter_map(|x| x.trim().parse().ok()).collect());
	let shard: Vec<usize> = opt("--shard", false).unwrap_or("0/1".into()).split('/').map(|x| x.parse().unwrap_or(0)).collect();
	let threads: usize = opt("--threads", false).and_then(|x| x.parse().ok()).unwrap_or_else(|| std::thread::available_parallelism().map(|x| x.get()).unwrap_or(1));
	let (Some(input), Some(out)) = (args.first().cloned(), args.get(1).cloned()) else {
		eprintln!("usage: told-compile-oracle <sequences.jsonl | pairs.jsonl> <out dir> [--shard i/n] [--only s] [--images] [--threads N]");
		std::process::exit(2);
	};
	std::env::remove_var("LOWVIS_BALANCE_ASSIST");
	std::env::remove_var("COZYCLAY_FIGURE");
	std::env::remove_var("COZYCLAY_MOTION_ENGINE");
	std::panic::set_hook(Box::new(|_| {}));
	let out = PathBuf::from(out);
	let scratch = std::env::temp_dir().join(format!("told-compile-rs-{}", std::process::id()));
	let _ = std::fs::create_dir_all(out.join("seq"));
	if images {
		let _ = std::fs::create_dir_all(out.join("img"));
	}
	let t0 = std::time::Instant::now();
	let text_in = std::fs::read_to_string(&input).unwrap_or_else(|e| panic!("{input}: {e}"));
	let mut seqs: Vec<Seq> = Vec::new();
	for (k, line) in text_in.split('\n').filter(|l| !l.is_empty()).enumerate() {
		if k % shard[1].max(1) != shard[0] || ks.as_ref().is_some_and(|l| !l.contains(&k)) {
			continue;
		}
		let r = js::parse(line).unwrap_or(JsVal::Undef);
		let (kept, bodies, shapes) = (or(&get(&r, "kept"), JsVal::Null), or(&get(&r, "bodies"), obj(vec![])), or(&get(&r, "shapes"), JsVal::Null));
		let sq = if !get(&r, "def").is_nullish() && get(&r, "def") != JsVal::Undef {
			Seq { k, id: format!("pair:{}", text(&get(&r, "id"))), variant: or(&get(&r, "variant"), s("base")), off: or(&get(&r, "off"), arr(vec![])), figure: JsVal::Null, calls: vec![obj(vec![("scene", get(&r, "def")), ("spec", get(&r, "spec"))])], kept, bodies, shapes }
		} else {
			Seq { k, id: text(&get(&r, "id")), variant: get(&r, "variant"), off: get(&r, "off"), figure: figure_of(&get(&r, "body")), calls: items(&get(&r, "calls")), kept, bodies, shapes }
		};
		if only.as_ref().is_some_and(|o| !sq.id.contains(o.as_str())) {
			continue;
		}
		seqs.push(sq);
	}
	let next = std::sync::atomic::AtomicUsize::new(0);
	let done: std::sync::Mutex<Vec<(usize, JsVal)>> = std::sync::Mutex::new(Vec::new());
	std::thread::scope(|sc| {
		for _ in 0..threads.max(1) {
			sc.spawn(|| loop {
				let i = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
				let Some(sq) = seqs.get(i) else { break };
				let rec = run_seq(sq, &out, &scratch, images);
				let mut d = done.lock().unwrap();
				d.push((sq.k, rec));
				if d.len() % 100 == 0 {
					eprintln!("{} sequences {} ms", d.len(), t0.elapsed().as_millis());
				}
			});
		}
	});
	let mut index = done.into_inner().unwrap();
	index.sort_by_key(|x| x.0);
	let list: Vec<JsVal> = index.into_iter().map(|x| x.1).collect();
	let _ = std::fs::write(out.join("index.json"), js::to_json(&arr(list.clone())).to_json());
	let mut counts: Vec<(String, usize)> = Vec::new();
	for r in &list {
		for st in items(&get(r, "statuses")) {
			let k = text(&st);
			match counts.iter_mut().find(|x| x.0 == k) {
				Some(e) => e.1 += 1,
				None => counts.push((k, 1)),
			}
		}
	}
	if keep.is_some() {
		eprintln!("scratch kept: {}", scratch.display());
	} else {
		let _ = std::fs::remove_dir_all(&scratch);
	}
	println!("{{\"sequences\":{},\"calls\":{},\"statuses\":{{{}}},\"ms\":{}}}", list.len(), list.iter().map(|r| num(&get(r, "calls"))).sum::<f64>(), counts.iter().map(|(k, v)| format!("\"{k}\":{v}")).collect::<Vec<_>>().join(","), t0.elapsed().as_millis());
}
