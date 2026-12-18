//! The recorded sessions' actions through the kernel's pose binding (cc_pose::bind::session), step by step: each
//! action starts from the project with the cast rows the step before saved (the recorded `state.doc`: pose, IK edits,
//! take edit and fixes; the timeline length the editor showed), runs as the kernel's `pose` method runs it, and its
//! receipt and saved cast rows are compared with the JS's by the oracle's rule (compare.mjs: numbers within 1e-5
//! relative, structure exact, random ids by first appearance).
//!
//!   CC_POSE_CORPUS=<corpus>/pose cargo test --release -j 2 -p cc-pose --test sessions -- --nocapture
//!
//! The whole replay (every step, undo and redo through the kernel's store) is tools/oracle/pose/replay-port.mjs.
use cc_doc::json::{self, Value};
use cc_pose::bind::session::{run, RunOptions};
use cc_pose::m::domains_motion::js;
use cc_pose::trace::{self, TVal};
use std::path::PathBuf;
use std::time::Instant;

fn random_id(s: &str) -> bool {
	if let Some(rest) = s.strip_prefix("fix-") {
		return (1..=6).contains(&rest.len()) && rest.bytes().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase());
	}
	s.len() == 36 && s.char_indices().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { c == '-' } else { c.is_ascii_digit() || ('a'..='f').contains(&c) })
}

/// compare.mjs canonicalIds.
fn canonical(v: &TVal, names: &mut Vec<String>) -> TVal {
	match v {
		TVal::Str(s) if random_id(s) => {
			let i = names.iter().position(|n| n == s).unwrap_or_else(|| {
				names.push(s.clone());
				names.len() - 1
			});
			TVal::Str(format!("<random {i}>"))
		}
		TVal::Arr(a) => TVal::Arr(a.iter().map(|x| canonical(x, names)).collect()),
		TVal::Obj(f) => TVal::Obj(f.iter().map(|(k, x)| (k.clone(), canonical(x, names))).collect()),
		_ => v.clone(),
	}
}

fn differ(a: &Value, b: &Value) -> Option<(String, String)> {
	let (mut na, mut nb) = (Vec::new(), Vec::new());
	trace::same(&canonical(&js::from_json(a), &mut na), &canonical(&js::from_json(b), &mut nb))
}

fn scene_mut(root: &mut Value) -> &mut Value {
	let active = root.get("scenes").and_then(|s| s.get("activeSceneId")).and_then(Value::as_str).map(str::to_string);
	let list = root.get_mut("scenes").unwrap().get_mut("scenes").unwrap().as_arr_mut().unwrap();
	let at = list.iter().position(|s| active.is_some() && s.get("id").and_then(Value::as_str) == active.as_deref()).unwrap_or(0);
	&mut list[at]
}

/// page.js DOC: the active scene's cast rows as the project file saves them.
fn doc_of(root: &Value) -> Value {
	let mut root = root.clone();
	let scene = scene_mut(&mut root);
	let chars = scene.get("stage").and_then(|s| s.get("characters")).and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
	let or_null = |v: Option<&Value>| v.cloned().unwrap_or(Value::Null);
	Value::Arr(
		chars
			.iter()
			.map(|c| {
				let take = c.get("motionTake");
				Value::obj(vec![
					("id", or_null(c.get("id"))),
					("model", or_null(c.get("model"))),
					("x", or_null(c.get("x"))),
					("y", or_null(c.get("y"))),
					("z", or_null(c.get("z"))),
					("rot", or_null(c.get("rot"))),
					("pose", or_null(c.get("pose"))),
					("ikEdits", or_null(c.get("ikEdits"))),
					("takeEdit", or_null(take.and_then(|t| t.get("edit")))),
					("takeBaked", or_null(take.and_then(|t| t.get("baked")))),
					("takeFrames", or_null(take.and_then(|t| t.get("spec")).and_then(|s| s.get("frames")))),
				])
			})
			.collect(),
	)
}

/// The project with the cast rows a recorded step saved and the timeline length its editor showed.
fn with_doc(project: &Value, doc: &Value, frame_count: Option<f64>) -> Value {
	let mut root = project.clone();
	let scene = scene_mut(&mut root);
	if let (Some(n), Some(shot_doc)) = (frame_count, scene.get_mut("shotDocument")) {
		shot_doc.set("frameCount", Value::Num(n));
	}
	let chars = scene.get_mut("stage").and_then(|s| s.get_mut("characters")).and_then(Value::as_arr_mut).unwrap();
	for c in chars.iter_mut() {
		let id = c.get("id").and_then(Value::as_str).unwrap_or("").to_string();
		let Some(rec) = doc.as_arr().and_then(|a| a.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(id.as_str()))) else { continue };
		c.set("ikEdits", rec.get("ikEdits").cloned().unwrap_or(Value::Null));
		c.set("pose", rec.get("pose").cloned().unwrap_or(Value::Null));
		if let Some(Value::Obj(take)) = c.get_mut("motionTake") {
			take.retain(|(k, _)| k != "edit" && k != "baked");
			for (k, field) in [("edit", "takeEdit"), ("baked", "takeBaked")] {
				match rec.get(field) {
					None | Some(Value::Null) => {}
					Some(v) => take.push((k.to_string(), v.clone())),
				}
			}
		}
	}
	root
}

#[test]
fn sessions() {
	let Some(corpus) = std::env::var_os("CC_POSE_CORPUS").map(PathBuf::from) else {
		eprintln!("CC_POSE_CORPUS is not set: no sessions to check");
		return;
	};
	let dir = corpus.join("js-a").join("sessions");
	let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
	files.sort();
	// CC_POSE_EXAMPLES: how many differences to print for each action (default 3)
	let examples: usize = std::env::var("CC_POSE_EXAMPLES").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
	std::panic::set_hook(Box::new(|_| {}));
	// by action id: (steps, receipt and document the same, first difference examples)
	let mut by: Vec<(String, usize, usize, Vec<String>)> = Vec::new();
	let (mut not_opened, mut nanos, mut timed) = (0usize, 0u128, 0usize);
	for f in &files {
		let name = f.file_name().unwrap().to_string_lossy().to_string();
		let id = name.split('.').next().unwrap().to_string();
		let session = json::parse(&std::fs::read_to_string(f).unwrap()).unwrap();
		let mut project = json::parse(&std::fs::read_to_string(corpus.join("projects").join(format!("{id}.cclayproject"))).unwrap()).unwrap();
		// the kernel's open: a shot document of version 7 read as the Studio reads it (cc-kernel Session::open)
		cc_pose::shot_document::read_version_7(&mut project);
		if cc_doc::Document::from_value(project.clone()).is_err() {
			not_opened += 1;
			continue;
		}
		let steps = session.get("steps").and_then(Value::as_arr).unwrap();
		let active_default = session.get("setup").and_then(|s| s.get("active")).and_then(Value::as_str).map(str::to_string);
		for i in 1..steps.len() {
			let (prev, step) = (&steps[i - 1], &steps[i]);
			if step.get("kind").and_then(Value::as_str) != Some("action") {
				continue;
			}
			let args = step.get("args").unwrap();
			let action = args.get("id").and_then(Value::as_str).unwrap().to_string();
			let (Some(prev_doc), Some(want_doc)) = (prev.get("state").and_then(|s| s.get("doc")), step.get("state").and_then(|s| s.get("doc"))) else { continue };
			let editor = prev.get("state").and_then(|s| s.get("editor"));
			let frame_count = editor.and_then(|e| e.get("frameCount")).and_then(Value::as_finite);
			let opts = RunOptions {
				active: editor.and_then(|e| e.get("active")).and_then(Value::as_str).map(str::to_string).or(active_default.clone()),
				frame: editor.and_then(|e| e.get("frame")).and_then(Value::as_finite).unwrap_or(0.0),
			};
			let root = with_doc(&project, prev_doc, frame_count);
			let start = Instant::now();
			let out = run(&root, &action, args, &opts);
			nanos += start.elapsed().as_nanos();
			timed += 1;
			let got_doc = doc_of(out.root.as_ref().unwrap_or(&root));
			// CC_POSE_DUMP=<dir>: every action's saved cast rows, as <session file>.<step>.json
			if let Some(dump) = std::env::var_os("CC_POSE_DUMP") {
				let _ = std::fs::write(PathBuf::from(dump).join(format!("{name}.{i}.json")), got_doc.to_json());
			}
			let want_receipt = step.get("receipt").cloned().unwrap_or(Value::Null);
			let d = differ(&want_receipt, &out.receipt).map(|(p, w)| format!("receipt {p}: {w}")).or_else(|| differ(want_doc, &got_doc).map(|(p, w)| format!("doc {p}: {w}")));
			let e = match by.iter_mut().find(|(k, ..)| *k == action) {
				Some(e) => e,
				None => {
					by.push((action.clone(), 0, 0, Vec::new()));
					by.last_mut().unwrap()
				}
			};
			e.1 += 1;
			match d {
				None => e.2 += 1,
				Some(why) => {
					if e.3.len() < examples {
						e.3.push(format!("{name} step {i}: {}", why.chars().take(240).collect::<String>()));
					}
				}
			}
		}
	}
	let _ = std::panic::take_hook();
	let (n, s): (usize, usize) = by.iter().fold((0, 0), |a, e| (a.0 + e.1, a.1 + e.2));
	println!("pose sessions: {} files, {not_opened} not opened by the kernel; action steps {n}, the same {s}, differ {}", files.len(), n - s);
	for (k, n, s, ex) in &by {
		println!("  {k}: {s} of {n} the same");
		for x in ex {
			println!("    {x}");
		}
	}
	if timed > 0 {
		println!("  time: {:.1} us an action over {timed} actions (release, the domain built from the document each time)", nanos as f64 / 1000.0 / timed as f64);
	}
}
