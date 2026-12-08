//! The lane's own reading of the screen oracle, part `camera`, over this lane's functions alone (no session, no other
//! lane): each step starts from the JS state before it, the camera listeners get the step's inputs as the session
//! routes them (a press reaches the camera when the window listeners pass it: navigation presses are never plain left
//! presses), Home and F frame through `frame_to`, a frame step samples the shot camera, and the states' cameras, the
//! in-drag moves and the draws' cameras and export camera are compared by the oracle's rule. It exists because the
//! map's measure (`tests/oracle.rs`) seeds every step through the other lanes' code; it measures the same fields.
//!
//!   CC_VIEW_CASES=<corpus>/cases CC_VIEW_ORACLE=<corpus>/js-a cargo test -j 2 -p cc-view --lib camera_oracle -- --nocapture
#![cfg(test)]

use super::*;
use crate::oracle::{self, diff, draw_part, state_part};
use crate::types::*;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};

fn quiet<T>(f: impl FnOnce() -> T) -> Result<T, String> {
	catch_unwind(AssertUnwindSafe(f)).map_err(|e| e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "panic".into()))
}

struct Run {
	eye: EditorEye,
	shot: Option<CamState>,
	frame: u32,
	moves: Vec<CamState>,
}

/// The shot envelope of a recorded document, with the JS placements as the cast's when CC_VIEW_PLACEMENTS has them.
fn shot_scene(scene: &Value, placed: Option<&Value>) -> shot_camera::ShotScene {
	match placed {
		None => shot_camera::ShotScene::of(scene),
		Some(table) => shot_camera::ShotScene::with_placement(scene, &|row, frame| {
			let id = row.get("id").and_then(Value::as_str).unwrap_or("");
			match table.get(id).and_then(Value::as_arr) {
				Some(frames) if !frames.is_empty() => {
					let p = &frames[(frame.max(0.0) as usize).min(frames.len() - 1)];
					let at = |k: usize| p.as_arr().and_then(|a| a.get(k)).and_then(Value::as_f64).unwrap_or(f64::NAN);
					shot_camera::Placed { x: at(0), y: at(1), z: at(2), rot: at(3) }
				}
				_ => shot_camera::Placed::as_stored(row, frame),
			}
		}),
	}
}

fn shot_from(held: &CamState, doc: &Value, frame: u32, placed: Option<&Value>) -> CamState {
	let scene = doc.get("scene").unwrap_or(&Value::Null);
	shot_camera::shot_camera_follow(held, &shot_scene(scene, placed), frame as f64)
}

fn draw_cams(eye: &CamState, held: &CamState, doc: &Value, frame: u32, placed: Option<&Value>) -> Value {
	let scene = doc.get("scene").unwrap_or(&Value::Null);
	let shot = shot_from(held, doc, frame, placed);
	Value::obj(vec![
		("cameras", Value::obj(vec![("editor", oracle::cam_value(&Some(eye.clone()))), ("active", oracle::cam_value(&Some(eye.clone()))), ("shot", oracle::cam_value(&Some(shot.clone())))])),
		("exportCamera", shot_camera::export_camera_from(&shot, scene, &shot_scene(scene, placed), frame as f64)),
	])
}

#[test]
fn camera_oracle() {
	let (Ok(cases), Ok(js)) = (std::env::var("CC_VIEW_CASES"), std::env::var("CC_VIEW_ORACLE")) else {
		eprintln!("camera oracle: CC_VIEW_CASES and CC_VIEW_ORACLE not set, nothing checked");
		return;
	};
	std::panic::set_hook(Box::new(|_| {}));
	let only = std::env::var("CC_VIEW_ONLY").unwrap_or_default();
	// CC_VIEW_SIZES: the JS objectSize of the selected objects (parity/sizes.mjs), standing in for screen-scene's
	let sizes = std::env::var("CC_VIEW_SIZES").ok().map(|f| oracle::read_json(std::path::Path::new(&f)));
	// CC_VIEW_PLACEMENTS: the JS placements of walking casts (parity/placements.mjs), standing in for screen-scene's
	let placements = std::env::var("CC_VIEW_PLACEMENTS").ok().map(|f| oracle::read_json(std::path::Path::new(&f)));
	let placed_at = |case: &str, i: usize| placements.as_ref().and_then(|t| t.get(&format!("{case}|{i}")));
	let mut names: Vec<String> = std::fs::read_dir(&cases)
		.unwrap()
		.filter_map(|e| e.ok()?.file_name().into_string().ok())
		.filter(|n| n.ends_with(".json") && !n.starts_with("log-") && n.starts_with(&only))
		.collect();
	names.sort();
	let (mut n_cases, mut cases_same, mut n_steps, mut steps_same, mut n_draws, mut draws_same) = (0, 0, 0, 0, 0, 0);
	let mut by_kind: BTreeMap<String, (u32, u32)> = BTreeMap::new();
	let mut causes: BTreeMap<String, u32> = BTreeMap::new();
	let mut shown = 0;
	let (mut n_panes, mut panes_same, mut panes_shown) = (0, 0, 0);
	let t0 = std::time::Instant::now();
	for name in &names {
		let js_file = std::path::Path::new(&js).join(name);
		if !js_file.exists() {
			continue;
		}
		let case = oracle::read_case(&std::path::Path::new(&cases).join(name));
		let out = oracle::read_json(&js_file);
		let start = oracle::parse_state(out.get("start").unwrap(), None);
		let steps = out.get("steps").and_then(Value::as_arr).unwrap().to_vec();
		let mut states = vec![start.clone()];
		for s in &steps {
			let before = states.last().cloned();
			states.push(oracle::parse_state(s.get("state").unwrap(), before.as_ref()));
		}
		n_cases += 1;
		// pane_camera: the editor and plan cameras of every recorded state, as DualRender leaves them in their panes
		for st in &states {
			for (cam, inset) in [(&st.editor, false), (&st.plan, true)] {
				let Some(cam) = cam else { continue };
				n_panes += 1;
				let got = pane_camera(cam, &case.setup, inset);
				match diff(&oracle::cam_value(&Some(cam.clone())), &oracle::cam_value(&Some(got)), "pane", 1e-5) {
					None => panes_same += 1,
					Some(d) if panes_shown < 3 => {
						panes_shown += 1;
						println!("  {} pane: {d:?}", case.id);
					}
					_ => {}
				}
			}
		}
		let mut same_case = true;
		let mut note = |what: &str, kind: &str, d: Option<(String, String, String)>, same_case: &mut bool| {
			let e = by_kind.entry(kind.to_string()).or_default();
			e.0 += 1;
			match d {
				None => e.1 += 1,
				Some((path, a, b)) => {
					*same_case = false;
					let cause = if a == "ported" { b.clone() } else { format!("{kind}: {}", path.split('[').next().unwrap_or("")) };
					*causes.entry(cause).or_default() += 1;
					if shown < 40 && !b.contains("objectSize") {
						shown += 1;
						println!("  {} {what}: {path}: js {a} | rust {b}", case.id);
					}
				}
			}
		};
		// the start draws, in the order the oracle scrubbed to them (the shot camera a gap leaves is the last one posed)
		let mut held = start.shot.clone().unwrap();
		for d in out.get("draws").and_then(Value::as_arr).unwrap_or(&[]) {
			n_draws += 1;
			let frame = d.get("frame").and_then(Value::as_f64).unwrap_or(0.0) as u32;
			let got = quiet(|| {
				let v = draw_cams(start.editor.as_ref().unwrap(), &held, &start.doc, frame, placed_at(&case.id, 0));
				(v, shot_from(&held, &start.doc, frame, placed_at(&case.id, 0)))
			})
			.map(|(v, next)| {
				held = next;
				v
			});
			let r = match got {
				Ok(v) => diff(&draw_part(d, "camera"), &draw_part(&v, "camera"), "draw", 1e-5),
				Err(why) => Some(("draw".into(), "ported".into(), why)),
			};
			if r.is_none() {
				draws_same += 1;
			}
			note("start draw", "start-draw", r, &mut same_case);
		}
		for (i, inputs) in case.inputs.iter().enumerate() {
			n_steps += 1;
			let g = &case.gestures[i];
			let mut kind = g.get("kind").and_then(Value::as_str).unwrap_or("?").to_string();
			if kind == "key" {
				kind = format!("key:{}", g.get("code").or(g.get("key")).and_then(Value::as_str).unwrap_or("?"));
			}
			let before = &states[i];
			let js_step = &steps[i];
			let got = quiet(|| {
				let mut run = Run { eye: EditorEye::from_cam(before.editor.as_ref().unwrap()), shot: before.shot.clone(), frame: before.frame, moves: Vec::new() };
				let selected = before.selection.iter().find_map(|s| s.strip_prefix("object:").map(str::to_string));
				let size_of = |object: &Value| -> Value {
					let id = object.get("id").and_then(Value::as_str).unwrap_or("");
					match &sizes {
						Some(table) => table.get(&format!("{}|{id}|{i}", case.id)).cloned().expect("a size for every selected object"),
						None => crate::scene::object_size(object),
					}
				};
				let pivot = || selected.as_ref().map(|id| pivot_with(&before.doc, id, &size_of));
				let mut pressed = false;
				for input in inputs {
					match input {
						Input::Frame(f) => {
							run.frame = *f;
							run.shot = Some(shot_from(run.shot.as_ref().unwrap(), &before.doc, *f, placed_at(&case.id, i)));
						}
						Input::Mouse { kind: mk, .. } => {
							let wants = match (mk, input) {
								(MouseKind::Pressed, Input::Mouse { button, modifiers, .. }) => *button == Button::Middle || (*button == Button::Left && modifiers & crate::types::modifiers::ALT != 0),
								_ => matches!(run.eye.gesture.as_ref().map(|g| g.kind), Some(controls::GestureKind::Pan)),
							};
							let p = if wants && run.eye.gesture.as_ref().map_or(true, |g| g.kind == controls::GestureKind::Pan) { pivot().flatten() } else { None };
							let ctx = CameraCtx { setup: &case.setup, enabled: true, pivot: p };
							pointer(&mut run.eye, input, &ctx);
							match mk {
								MouseKind::Pressed => pressed = true,
								MouseKind::Released => pressed = false,
								MouseKind::Moved if pressed => {
									tick(&mut run.eye, 0.0);
									run.moves.push(run.eye.cam.clone());
								}
								_ => {}
							}
						}
						Input::Wheel { .. } => {
							let ctx = CameraCtx { setup: &case.setup, enabled: true, pivot: None };
							pointer(&mut run.eye, input, &ctx);
						}
						Input::Key { kind: KeyKind::Down, code, modifiers, .. } => {
							let ctx = CameraCtx { setup: &case.setup, enabled: true, pivot: None };
							if pointer(&mut run.eye, input, &ctx) == Claim::Taken {
								continue;
							}
							let plain = modifiers & (crate::types::modifiers::CTRL | crate::types::modifiers::META | crate::types::modifiers::ALT) == 0;
							if code == "Home" && plain {
								frame_to(&mut run.eye, &before.doc, &Value::str("all"), &case.setup);
							} else if code == "KeyF" && plain {
								if let Some(sel) = before.selection.first() {
									framing::frame_to_with(&mut run.eye, &before.doc, &Value::str(sel.clone()), &size_of);
								}
							}
						}
						Input::Key { .. } => {
							let ctx = CameraCtx { setup: &case.setup, enabled: true, pivot: None };
							pointer(&mut run.eye, input, &ctx);
						}
					}
				}
				tick(&mut run.eye, 0.0);
				// a document edit re-arms MoveRig and FollowCamRig: they pose the shot camera again at the playhead
				// (the edit itself is screen-handles'; the JS document after the step stands in for it)
				let after = &states[i + 1].doc;
				if after != &before.doc {
					run.shot = Some(shot_from(run.shot.as_ref().unwrap(), after, run.frame, placed_at(&case.id, i + 1)));
				}
				let mut state = before.clone();
				state.editor = Some(run.eye.cam.clone());
				state.active = Some(run.eye.cam.clone());
				state.shot = run.shot.clone();
				state.frame = run.frame;
				let draw = js_step.get("draw").map(|_| draw_cams(&run.eye.cam, run.shot.as_ref().unwrap(), &before.doc, run.frame, placed_at(&case.id, i)));
				(oracle::state_value(&state), run.moves, draw)
			});
			let d = match got {
				Err(why) => Some(("step".into(), "ported".into(), why)),
				Ok((state, moves, draw)) => {
					let js_state = oracle::state_value(&states[i + 1]);
					diff(&state_part(&js_state, "camera"), &state_part(&state, "camera"), "state", 1e-5)
						.or_else(|| diff(js_step.get("moves").unwrap_or(&Value::Arr(vec![])), &Value::Arr(moves.iter().map(|m| oracle::cam_value(&Some(m.clone()))).collect()), "moves", 1e-5))
						.or_else(|| match (js_step.get("draw"), draw) {
							(Some(j), Some(r)) => diff(&draw_part(j, "camera"), &draw_part(&r, "camera"), "draw", 1e-5),
							_ => None,
						})
				}
			};
			if d.is_none() {
				steps_same += 1;
			}
			note(&format!("step {i}"), &kind, d, &mut same_case);
		}
		if same_case {
			cases_same += 1;
		}
	}
	println!("camera (lane reading): {cases_same} of {n_cases} cases the same, {steps_same} of {n_steps} steps the same, {draws_same} of {n_draws} start draws the same, {:.2} s", t0.elapsed().as_secs_f64());
	println!("  pane cameras (editor, plan of every state): {panes_same} of {n_panes} the same");
	for (k, (n, s)) in &by_kind {
		println!("  {k}: {s} of {n}");
	}
	for (c, n) in &causes {
		println!("  differs {n}: {}", c.chars().take(160).collect::<String>());
	}
}
