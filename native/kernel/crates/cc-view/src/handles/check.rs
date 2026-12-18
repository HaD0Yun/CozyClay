//! The lane's own check against the screen oracle, beside the map's `tests/oracle.rs`: the handles alone, with every
//! camera taken from the JS record (the camera lane's part), so this lane's parts (`selection`, `doc`) are measured
//! before the other lanes land. Two modes:
//! - `step`: each step starts from the JS state before it (`Handles::from_view_state`), as the map's Step mode;
//! - `chain`: the handles and the document carry from step to step through a whole case (the cameras still from the
//!   record): what Ctrl+Z needs, since a seeded state holds only undo depths, not the documents behind them.
//!
//!   CC_VIEW_CASES=<corpus>/cases CC_VIEW_ORACLE=<corpus>/js-a CC_VIEW_PART=selection|doc [HANDLES_MODE=chain]
//!   cargo test -j 2 -p cc-view --lib handles::check -- --nocapture
use super::*;
use crate::oracle::{self, diff, state_part};
use crate::types::*;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};

fn recorded_pick(gesture: &Value) -> Option<Option<String>> {
	match gesture.get("kind").and_then(Value::as_str) {
		Some("pick") => Some(gesture.get("id").and_then(Value::as_str).map(str::to_string)),
		Some("pickEmpty") => Some(None),
		_ => None,
	}
}

fn eye_of(cam: &CamState) -> EditorEye {
	EditorEye::from_cam(cam)
}

/// One step through the handles: the inputs, then the state's handle parts read with the camera the JS showed after
/// the step. A panic from another lane's stub after the handles' own work (framing keys) is caught and counted.
fn run_step(h: &mut Handles, doc: &mut Value, setup: &Setup, before: &ViewState, after: &ViewState, gesture: &Value, inputs: &[Input]) -> (Option<String>, ViewState) {
	let view_before = before.active.clone().or(before.editor.clone()).unwrap();
	let mut foreign = None;
	let pick = recorded_pick(gesture);
	let mut frame = before.frame;
	let with_draw = std::env::var("HANDLES_DRAW").is_ok() && pick.is_none();
	for input in inputs {
		if let Input::Frame(f) = input {
			frame = *f;
			continue;
		}
		// the scene lane's draw for a press the record does not answer (HANDLES_DRAW)
		let draw = if with_draw && matches!(input, Input::Mouse { kind: MouseKind::Pressed, .. }) {
			let shot = before.shot.clone().unwrap_or_else(|| view_before.clone());
			let cams = ViewCams { editor: before.editor.clone().unwrap(), shot, look_through_shot: before.look_through_shot };
			let show = crate::scene::EditorShow { selection: h.selection(), gizmo_mode: h.mode.clone(), ..Default::default() };
			catch_unwind(AssertUnwindSafe(|| crate::scene::draw_at(doc, frame, &cams, setup, &show))).ok()
		} else {
			None
		};
		let r = catch_unwind(AssertUnwindSafe(|| {
			let mut ctx = HandleCtx { setup, doc: &mut *doc, view: &view_before, draw: draw.as_ref(), frame, frame_count: setup.frame_count, recorded_pick: pick.clone() };
			match input {
				Input::Mouse { .. } => {
					pointer(h, input, &mut ctx);
				}
				Input::Key { .. } => {
					let mut eye = eye_of(&view_before);
					key(h, input, &mut ctx, &mut eye);
				}
				_ => {}
			}
		}));
		if let Err(e) = r {
			let why = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "panic".into());
			foreign = Some(why);
		}
	}
	let view_after = after.active.clone().or(after.editor.clone()).unwrap();
	let mut out = after.clone();
	let r = catch_unwind(AssertUnwindSafe(|| {
		let mut d = doc.clone();
		let ctx = HandleCtx { setup, doc: &mut d, view: &view_after, draw: None, frame, frame_count: setup.frame_count, recorded_pick: None };
		on_screen(h, &ctx)
	}));
	match r {
		Ok((hs, cs)) => {
			out.handles = hs;
			out.char_handles = cs;
		}
		Err(e) => {
			let why = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "panic".into());
			foreign = Some(why);
			out.handles = vec![];
			out.char_handles = vec![];
		}
	}
	out.selection = h.selection();
	out.path_point_index = h.path_point_index;
	out.object_path_owner_id = h.object_path_owner_id(doc);
	out.history = Some(h.history());
	out.doc = doc.clone();
	(foreign, out)
}

#[test]
fn handles_oracle() {
	let (Ok(cases), Ok(js)) = (std::env::var("CC_VIEW_CASES"), std::env::var("CC_VIEW_ORACLE")) else { return };
	std::panic::set_hook(Box::new(|_| {}));
	let part = std::env::var("CC_VIEW_PART").unwrap_or_else(|_| "selection".into());
	let chain = std::env::var("HANDLES_MODE").as_deref() == Ok("chain");
	let only = std::env::var("CC_VIEW_ONLY").unwrap_or_default();
	let mut names: Vec<String> = std::fs::read_dir(&cases).unwrap().filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| n.ends_with(".json") && !n.starts_with("log-") && n.starts_with(&only)).collect();
	names.sort();
	let (mut n_cases, mut same_cases, mut steps, mut same_steps) = (0, 0, 0, 0);
	let mut by_kind: BTreeMap<String, (u32, u32)> = BTreeMap::new();
	let mut causes: BTreeMap<String, u32> = BTreeMap::new();
	let mut shown = Vec::new();
	let t0 = std::time::Instant::now();
	for name in &names {
		let js_file = std::path::Path::new(&js).join(name);
		if !js_file.exists() {
			continue;
		}
		let case = oracle::read_case(&std::path::Path::new(&cases).join(name));
		let out = oracle::read_json(&js_file);
		let start = oracle::parse_state(out.get("start").unwrap(), None);
		let js_steps = out.get("steps").and_then(Value::as_arr).unwrap().to_vec();
		let mut states = vec![start];
		for s in &js_steps {
			let b = states.last().cloned();
			states.push(oracle::parse_state(s.get("state").unwrap(), b.as_ref()));
		}
		let mut h = Handles::from_view_state(&states[0]);
		let mut doc = states[0].doc.clone();
		let mut case_same = true;
		for (i, inputs) in case.inputs.iter().enumerate() {
			if !chain {
				h = Handles::from_view_state(&states[i]);
				doc = states[i].doc.clone();
			}
			let g = &case.gestures[i];
			let kind = match g.get("kind").and_then(Value::as_str).unwrap_or("") {
				"key" => format!("key:{}", g.get("code").and_then(Value::as_str).unwrap_or("")),
				"handle" if g.get("character") == Some(&Value::Bool(true)) => "handle:char".into(),
				k => k.to_string(),
			};
			if std::env::var("HANDLES_DEBUG").ok().as_deref() == Some(&format!("{}:{i}", case.id)) {
				eprintln!("debug before: selected {} mode {} drag {:?} flying {} past {} cast {:?}", h.selected, h.mode, h.gizmo_drag.as_ref().map(|d| d.1.key.clone()), h.flying, h.past.len(), h.cast.open.is_some());
			}
			let (foreign, got) = run_step(&mut h, &mut doc, &case.setup, &states[i], &states[i + 1], g, inputs);
			steps += 1;
			let want = oracle::state_value(&states[i + 1]);
			let d = diff(&state_part(&want, &part), &state_part(&oracle::state_value(&got), &part), "state", 1e-5);
			let e = by_kind.entry(kind.clone()).or_default();
			e.0 += 1;
			match d {
				None => {
					same_steps += 1;
					e.1 += 1;
				}
				Some((path, a, b)) => {
					case_same = false;
					let short = path.split('[').next().unwrap_or("").to_string();
					*causes.entry(format!("{kind} {short}{}", foreign.as_ref().map(|f| format!(" [{}]", f.chars().take(40).collect::<String>())).unwrap_or_default())).or_default() += 1;
					if shown.len() < 40 {
						shown.push(format!("  {} step {i} ({kind}): {path}: js {a} | rust {b}", case.id));
					}
					if chain {
						// carry on from the JS state so one difference is counted once
						h = Handles::from_view_state(&states[i + 1]);
						doc = states[i + 1].doc.clone();
					}
				}
			}
		}
		n_cases += 1;
		if case_same {
			same_cases += 1;
		}
	}
	println!("handles part {part} (mode {}): {same_cases} of {n_cases} cases the same, {same_steps} of {steps} steps the same, {:.2} s", if chain { "chain" } else { "step" }, t0.elapsed().as_secs_f64());
	for (k, (n, s)) in &by_kind {
		println!("  {k}: {s} of {n}");
	}
	for (c, n) in &causes {
		println!("  differs: {n} x {c}");
	}
	for l in &shown {
		println!("{l}");
	}
}
