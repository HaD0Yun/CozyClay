//! The recorded Pose mode drags through the bound chain (PORT-pose.md, page-pose): Pose mode opened by the viewport
//! (`cc_viewport::pose::PoseMode`: cc-pose's editor on the document at the playhead, the handle model on its live
//! rig), the step's recorded pointer events through the handles, the drag's solves run on the document as the
//! kernel's `pose` method runs them (`cc_pose::bind::session::run_drag`), and the cast rows it saves compared with
//! the JS's by the oracle's rule (numbers within 1e-5 relative, structure exact, random ids by first appearance).
//! A Fix mode off drag leaves its edit in preview; the session's `apply` step after it is the drag run again with
//! Apply range.
//!
//!   CC_POSE_CORPUS=<corpus>/pose cargo test --release -j 2 -p cc-viewport --test pose_drags -- --nocapture
//!
//! The page's layout is the recording's (the canvas, its visible centre and the chrome over it, as the handle lane
//! fitted them: cc-pose m/posestudio.rs check); the camera is the step before's.
use cc_doc::json::{self, Value};
use cc_pose::bind::session::{run_drag, After, Drag, RunOptions, Solve};
use cc_pose::m::domains_motion::js;
use cc_pose::m::posestudio::{Pointer, Rect, View};
use cc_pose::trace::{self, TVal};
use cc_viewport::pose::{PoseMode, PoseSetup};
use std::path::PathBuf;
use std::time::Instant;

const CANVAS: Rect = Rect { left: 0.0, top: 0.0, width: 1600.0, height: 913.0 };
const WINDOW: [f64; 2] = [1600.0, 1000.0];
const CHROME: [f64; 3] = [190.0, 1320.0, 700.0];
const VISIBLE_CENTER: [f64; 2] = [769.0, 357.0];
const NEAR: f64 = 0.1;
const FAR: f64 = 100.0;

fn random_id(s: &str) -> bool {
	if let Some(rest) = s.strip_prefix("fix-") {
		return (1..=6).contains(&rest.len()) && rest.bytes().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase());
	}
	s.len() == 36 && s.char_indices().all(|(i, c)| if [8, 13, 18, 23].contains(&i) { c == '-' } else { c.is_ascii_digit() || ('a'..='f').contains(&c) })
}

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

fn nums(v: Option<&Value>) -> Option<Vec<f64>> {
	v?.as_arr()?.iter().map(|x| x.as_f64()).collect()
}

/// The poser camera of a recorded editor state over the recorded page's canvas.
fn view_of(editor: &Value) -> Option<View> {
	let cam = editor.get("camera")?;
	let p = nums(cam.get("position"))?;
	let q = nums(cam.get("quaternion"))?;
	Some(View::poser([p[0], p[1], p[2]], [q[0], q[1], q[2], q[3]], cam.get("fov")?.as_f64()?, cam.get("zoom").and_then(Value::as_f64).unwrap_or(1.0), NEAR, FAR, CANVAS, VISIBLE_CENTER))
}

/// The drag's solves from the step's events through Pose mode (None: the events made no drag).
fn solves_of(root: &Value, setup: PoseSetup, focus: Option<String>, targets: Vec<(String, [f64; 3])>, view: &View, events: &[Value]) -> (Option<Vec<Solve>>, Option<Value>) {
	let mut pose = PoseMode::open_with(root, setup, focus, targets);
	let refused = pose.refused().cloned();
	if std::env::var("CC_POSE_DEBUG").is_ok() {
		for c in &pose.scene().controls {
			println!("  control {} {:?} screen {:?}", c.id, c.joint.world_pos, view.screen(c.joint.world_pos));
		}
		let presses: Vec<String> = events.iter().filter(|e| e.get("type").and_then(Value::as_str) == Some("mousePressed")).map(|e| e.to_json()).collect();
		println!("  presses {presses:?} refused {:?}", refused.as_ref().map(|r| r.to_json()));
	}
	let mut buttons = 0u32;
	let mut finished = None;
	for e in events {
		let ty = e.get("type").and_then(Value::as_str).unwrap_or("");
		let num = |k: &str| e.get(k).and_then(Value::as_f64).unwrap_or(0.0);
		let p = Pointer { x: num("x"), y: num("y"), button: if e.get("button").and_then(Value::as_str) == Some("left") { 0 } else { -1 }, alt: (num("modifiers") as u32) & 1 != 0 };
		if (p.x < 0.0 || p.y < 0.0 || p.x >= WINDOW[0] || p.y >= WINDOW[1]) && buttons == 0 {
			continue;
		}
		let on_canvas = p.x >= CANVAS.left && p.y >= CANVAS.top && p.x < CANVAS.left + CANVAS.width && p.y < CANVAS.top + CANVAS.height && p.x >= CHROME[0] && p.x < CHROME[1] && p.y < CHROME[2];
		match ty {
			"mousePressed" if !on_canvas => buttons = 1,
			"mousePressed" => {
				buttons = 1;
				pose.press(p, view);
			}
			"mouseMoved" => {
				buttons = num("buttons") as u32;
				pose.pointer_move(p, buttons, view);
			}
			"mouseReleased" => {
				buttons = 0;
				if let Some(f) = pose.release().finished {
					finished = Some(f.solves);
				}
			}
			_ => {}
		}
	}
	(finished, refused)
}

#[test]
fn pose_drags() {
	let Some(corpus) = std::env::var_os("CC_POSE_CORPUS").map(PathBuf::from) else {
		eprintln!("CC_POSE_CORPUS is not set: no sessions to check");
		return;
	};
	let dir = corpus.join(std::env::var("CC_POSE_RUN").unwrap_or_else(|_| "js-a".into())).join("sessions");
	let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
	files.sort();
	let examples: usize = std::env::var("CC_POSE_EXAMPLES").ok().and_then(|v| v.parse().ok()).unwrap_or(4);
	let only = std::env::var("CC_POSE_ONLY").ok();
	std::panic::set_hook(Box::new(|_| {}));
	// by kind: (steps, the same, examples)
	let mut by: Vec<(String, usize, usize, Vec<String>)> = Vec::new();
	let mut causes: Vec<(String, usize)> = Vec::new();
	let (mut nanos, mut timed) = (0u128, 0usize);
	for f in &files {
		let name = f.file_name().unwrap().to_string_lossy().to_string();
		if only.as_deref().is_some_and(|o| !name.starts_with(o)) {
			continue;
		}
		let id = name.split('.').next().unwrap().to_string();
		let session = json::parse(&std::fs::read_to_string(f).unwrap()).unwrap();
		let mut project = json::parse(&std::fs::read_to_string(corpus.join("projects").join(format!("{id}.cclayproject"))).unwrap()).unwrap();
		cc_pose::shot_document::read_version_7(&mut project);
		let steps = session.get("steps").and_then(Value::as_arr).unwrap();
		let active_default = session.get("setup").and_then(|s| s.get("active")).and_then(Value::as_str).map(str::to_string);
		let mut fix_mode = true;
		// the Fix mode off drag in preview: its document, options and solves (the apply step runs it again)
		let mut pending: Option<(Value, RunOptions, Vec<Solve>, Vec<(String, [f64; 3])>)> = None;
		for i in 1..steps.len() {
			let (prev, step) = (&steps[i - 1], &steps[i]);
			let kind = step.get("kind").and_then(Value::as_str).unwrap_or("");
			if kind == "fixmode" {
				fix_mode = !fix_mode;
				continue;
			}
			if kind == "undo" {
				pending = None;
			}
			if kind != "drag" && kind != "drag-key" && kind != "apply" {
				continue;
			}
			let (Some(prev_doc), Some(want_doc)) = (prev.get("state").and_then(|s| s.get("doc")), step.get("state").and_then(|s| s.get("doc"))) else { continue };
			let editor = prev.get("state").and_then(|s| s.get("editor")).cloned().unwrap_or(Value::Null);
			// the oracle puts the playhead on the drag's frame before its events (args.frame); when that did not take
			// (a press on the page chrome before moved the playhead) and every press of the step is on the canvas, the
			// playhead the drag ran at is the one the step ends on (a canvas drag does not move it)
			let presses_on_canvas = step.get("events").and_then(Value::as_arr).is_some_and(|ev| {
				ev.iter().filter(|e| e.get("type").and_then(Value::as_str) == Some("mousePressed")).all(|e| {
					let (x, y) = (e.get("x").and_then(Value::as_f64).unwrap_or(-1.0), e.get("y").and_then(Value::as_f64).unwrap_or(-1.0));
					x >= CANVAS.left && y >= CANVAS.top && x < CANVAS.left + CANVAS.width && y < CANVAS.top + CANVAS.height && x >= CHROME[0] && x < CHROME[1] && y < CHROME[2]
				})
			});
			let ended_at = step.get("state").and_then(|s| s.get("editor")).and_then(|e| e.get("frame")).and_then(Value::as_f64).filter(|_| presses_on_canvas);
			let frame = ended_at.or_else(|| step.get("args").and_then(|a| a.get("frame")).and_then(Value::as_f64)).or_else(|| editor.get("frame").and_then(Value::as_f64)).unwrap_or(0.0);
			let opts = RunOptions { active: editor.get("active").and_then(Value::as_str).map(str::to_string).or(active_default.clone()), frame };
			let label = format!("{}{}", if name.contains("fixoff") { "fixoff " } else if name.contains("keys") { "keys " } else { "" }, kind);
			let got = if kind == "apply" {
				let Some((root, o, solves, targets)) = pending.take() else { continue };
				let t0 = Instant::now();
				let out = run_drag(&root, &Drag { solves, end: true, apply: true, fix_mode, after: Vec::new(), targets }, &o);
				nanos += t0.elapsed().as_nanos();
				timed += 1;
				Ok(doc_of(out.root.as_ref().unwrap_or(&root)))
			} else {
				let root = with_doc(&project, prev_doc, editor.get("frameCount").and_then(Value::as_f64));
				let Some(view) = view_of(&editor) else { continue };
				let events: &[Value] = step.get("events").and_then(Value::as_arr).unwrap_or(&[]);
				let focus = editor.get("ikFocus").and_then(Value::as_str).map(String::from);
				// CC_POSE_BONES: the live rig at the drag's frame against a recorded state on that frame with the same
				// document (the page's bones), largest bone distance
				if std::env::var("CC_POSE_BONES").is_ok() {
					let rec = (0..i).rev().map(|k| &steps[k]).find(|x| x.get("kind").and_then(Value::as_str).is_some_and(|k| !k.starts_with("drag")) && x.get("state").and_then(|s| s.get("editor")).and_then(|e| e.get("frame")).and_then(Value::as_f64) == Some(frame) && x.get("state").and_then(|s| s.get("doc")).map(Value::to_json) == Some(prev_doc.to_json()));
					let pm = PoseMode::open(&root, PoseSetup { active: opts.active.clone(), frame, fix_mode }, None);
					if let (Some(rec), Some((rig, _))) = (rec, pm.rig()) {
						let all = rec.get("state").and_then(|s| s.get("bones"));
						let bones = all.and_then(|b| b.get(opts.active.as_deref().unwrap_or(""))).or_else(|| all.and_then(Value::as_obj).filter(|o| o.len() == 1).map(|o| &o[0].1));
						let mut worst = (0.0f64, String::new());
						for (n, node) in rig.nodes.iter().enumerate() {
							if node.name.ends_with("_End") { continue; }
							let Some(w) = bones.and_then(|b| b.get(&node.name)).and_then(|m| nums(Some(m))) else { continue };
							let p = [rig.world[n][12], rig.world[n][13], rig.world[n][14]];
							let d = if std::env::var("CC_POSE_BONES").as_deref() == Ok("matrix") { (0..16).map(|k| (rig.world[n][k] - w[k]).abs()).fold(0.0, f64::max) } else { ((p[0] - w[12]).powi(2) + (p[1] - w[13]).powi(2) + (p[2] - w[14]).powi(2)).sqrt() };
							if d > 1e-4 && std::env::var("CC_POSE_BONES").as_deref() == Ok("all") {
								println!("  bone {} {:.5}", node.name, d);
							}
							if worst.1.is_empty() {
								worst.1 = format!("({})", node.name);
							}
							if d > worst.0 {
								worst = (d, node.name.clone());
							}
						}
						println!("BONES {name} step {i} frame {frame}: worst {:e} m at {}", worst.0, worst.1);
					}
				}
				let t0 = Instant::now();
				// the chain handles where the page held them: its Pose mode stayed open on this frame (editor.handles)
				let targets: Vec<(String, [f64; 3])> = if editor.get("frame").and_then(Value::as_f64) == Some(frame) && editor.get("active").and_then(Value::as_str) == opts.active.as_deref() {
					editor.get("handles").and_then(Value::as_obj).map(|o| o.iter().filter_map(|(k, v)| nums(Some(v)).filter(|n| n.len() == 3).map(|n| (k.clone(), [n[0], n[1], n[2]]))).collect()).unwrap_or_default()
				} else {
					Vec::new()
				};
				let (solves, refused) = solves_of(&root, PoseSetup { active: opts.active.clone(), frame: opts.frame, fix_mode }, focus, targets.clone(), &view, events);
				// the key bar session's drag ends with K (its events' last key)
				let k = events.iter().any(|e| e.get("type").and_then(Value::as_str) == Some("rawKeyDown") && e.get("code").and_then(Value::as_str) == Some("KeyK"));
				match (solves, refused) {
					(_, Some(r)) => Err(format!("Pose mode refused: {}", r.to_json().chars().take(160).collect::<String>())),
					(None, None) if !k => {
						if std::env::var("CC_POSE_DEBUG").is_ok() {
							println!("DEBUG {name} step {i}: no drag");
						}
						nanos += t0.elapsed().as_nanos();
						timed += 1;
						Ok(doc_of(&root))
					}
					(solves, None) => {
						let solves = solves.unwrap_or_default();
						if std::env::var("CC_POSE_DEBUG").is_ok() {
							println!("DEBUG {name} step {i}: {} solves, first {:?}", solves.len(), solves.first().map(|s| s.to_value().to_json()));
							for s in &solves {
								println!("SOLVE {}", s.to_value().to_json());
							}
						}
						let after = if k { vec![After::Key] } else { Vec::new() };
						let out = run_drag(&root, &Drag { end: !solves.is_empty(), solves: solves.clone(), apply: false, fix_mode, after, targets: targets.clone() }, &opts);
						nanos += t0.elapsed().as_nanos();
						timed += 1;
						if std::env::var("CC_POSE_AFTER").is_ok() {
							if let Some(after_root) = out.root.as_ref() {
								let pm = PoseMode::open(after_root, PoseSetup { active: opts.active.clone(), frame, fix_mode }, None);
								let all = step.get("state").and_then(|s| s.get("bones"));
								let bones = all.and_then(Value::as_obj).filter(|o| o.len() == 1).map(|o| &o[0].1);
								if let (Some(bones), Some((rig, _))) = (bones, pm.rig()) {
									let mut rows: Vec<(f64, String)> = Vec::new();
									for (n, node) in rig.nodes.iter().enumerate() {
										let Some(w) = bones.get(&node.name).and_then(|m| nums(Some(m))) else { continue };
										rows.push(((0..16).map(|k| (rig.world[n][k] - w[k]).abs()).fold(0.0, f64::max), node.name.clone()));
									}
									rows.sort_by(|a, b| b.0.total_cmp(&a.0));
									println!("AFTER {name} step {i} frame {frame}: {:?}", rows.iter().take(4).map(|(d, n)| format!("{n} {d:e}")).collect::<Vec<_>>());
								}
							}
						}
						if !fix_mode && !solves.is_empty() {
							pending = Some((root.clone(), opts.clone(), solves, targets.clone()));
						}
						if out.receipt.get("ok").and_then(Value::as_bool) != Some(true) {
							Err(format!("refused {}", out.receipt.to_json().chars().take(200).collect::<String>()))
						} else {
							Ok(doc_of(out.root.as_ref().unwrap_or(&root)))
						}
					}
				}
			};
			if std::env::var("CC_POSE_DEBUG").is_ok() {
				if let Ok(doc) = &got {
					let summary = |d: &Value| d.as_arr().map(|a| a.iter().map(|r| r.get("ikEdits").and_then(|e| e.get("keys")).and_then(Value::as_arr).map(|ks| ks.iter().map(|k| format!("{}:{}", k.get("frame").map(Value::to_json).unwrap_or_default(), k.get("tracks").and_then(Value::as_obj).map(|t| t.iter().map(|(n, _)| n.as_str()).take(4).collect::<Vec<_>>().join("/")).unwrap_or_default())).collect::<Vec<_>>().join(" ")).unwrap_or_default()).collect::<Vec<_>>()).unwrap_or_default();
					println!("GOT  {:?}\nWANT {:?}", summary(doc), summary(want_doc));
				}
			}
			if let (Ok(doc), Ok(dir)) = (&got, std::env::var("CC_POSE_DUMP")) {
				let _ = std::fs::write(format!("{dir}/{name}-{i}.json"), doc.to_json());
			}
			let d = match got {
				Err(e) => Some(e),
				Ok(doc) => differ(want_doc, &doc).map(|(p, w)| format!("doc {p}: {w}")),
			};
			let e = match by.iter_mut().find(|(k, ..)| *k == label) {
				Some(e) => e,
				None => {
					by.push((label.clone(), 0, 0, Vec::new()));
					by.last_mut().unwrap()
				}
			};
			e.1 += 1;
			match d {
				None => e.2 += 1,
				Some(why) => {
					let cause = why.split(':').next().unwrap_or("").chars().take(60).collect::<String>();
					match causes.iter_mut().find(|(c, _)| *c == cause) {
						Some(c) => c.1 += 1,
						None => causes.push((cause, 1)),
					}
					if e.3.len() < examples {
						e.3.push(format!("{name} step {i}: {}", why.chars().take(240).collect::<String>()));
					}
				}
			}
		}
	}
	let _ = std::panic::take_hook();
	let (n, s): (usize, usize) = by.iter().fold((0, 0), |a, e| (a.0 + e.1, a.1 + e.2));
	println!("pose drags: drag steps {n}, the same {s}, differ {}", n - s);
	for (k, n, s, ex) in &by {
		println!("  {k}: {s} of {n} the same");
		for x in ex {
			println!("    {x}");
		}
	}
	causes.sort_by(|a, b| b.1.cmp(&a.1));
	for (c, k) in causes.iter().take(12) {
		println!("  cause {k}: {c}");
	}
	if timed > 0 {
		println!("  time: {:.1} ms a drag over {timed} drags (Pose mode opened, the events, the kernel's drag)", nanos as f64 / 1e6 / timed as f64);
	}
}
