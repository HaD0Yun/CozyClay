//! A recorded case replayed through the session and compared with the JS oracle's output (lane screen-page; the
//! map wrote this first version). Two modes:
//!
//! - `Step`: each step starts from the JS state before it (seeded) and its result is compared; a lane measures its
//!   part before the others exist. A press the JS page's picker answered is answered the same (`recorded_pick`)
//!   until the scene lane draws.
//! - `Whole`: the case runs from its start state through every step on the Rust session alone.
//! - `WholePicks` (a lane reading, not the pass line): `Whole`, with the JS picker's answer for the press and hover of
//!   a pick step, so differences that come only from meshes the draw does not hold yet (sculpts: the shape group's)
//!   are told apart from the rest.
//!
//! Parts (compare.mjs `--part`): camera, selection, doc, draw, materials, all. A step whose Rust code is not ported
//! yet (a `todo!`) counts as different, with the panic's words as its cause.

use crate::oracle::{self, diff, draw_part, state_part};
use crate::page::session::Studio;
use crate::types::*;
use cc_doc::json::Value;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
	Step,
	Whole,
	WholePicks,
}

#[derive(Debug, Default)]
pub struct Report {
	pub cases: usize,
	pub cases_same: usize,
	pub steps: usize,
	pub steps_same: usize,
	/// (case, step or -1 for the start draws, path, js, rust)
	pub differ: Vec<(String, i64, String, String, String)>,
}

fn quiet<T>(f: impl FnOnce() -> T) -> Result<T, String> {
	catch_unwind(AssertUnwindSafe(f)).map_err(|e| e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "panic".into()))
}

fn recorded_pick(gesture: &Value) -> Option<Option<String>> {
	match gesture.get("kind").and_then(Value::as_str) {
		Some("pick") => Some(gesture.get("id").and_then(Value::as_str).map(str::to_string)),
		Some("pickEmpty") => Some(None),
		_ => None,
	}
}

fn moves_value(moves: &[CamState]) -> Value {
	Value::Arr(moves.iter().map(|m| oracle::cam_value(&Some(m.clone()))).collect())
}

/// Replays one case against the JS output `js` (the oracle's out/<id>.json) and adds it to `report`.
pub fn run_case(case_file: &Path, js_file: &Path, part: &str, mode: Mode, report: &mut Report) {
	std::panic::set_hook(Box::new(|_| {}));
	let case = oracle::read_case(case_file);
	let js = oracle::read_json(js_file);
	let start = oracle::parse_state(js.get("start").unwrap_or(&Value::Null), None);
	let steps = js.get("steps").and_then(Value::as_arr).unwrap_or(&[]).to_vec();
	let mut states = vec![start.clone()];
	for s in &steps {
		let before = states.last().cloned();
		states.push(oracle::parse_state(s.get("state").unwrap_or(&Value::Null), before.as_ref()));
	}
	let mut same_case = true;
	let fail = |report: &mut Report, step: i64, d: (String, String, String)| {
		report.differ.push((case.id.clone(), step, d.0, d.1, d.2));
	};
	// The start draws: the document at the first, middle and last frame, the timeline put on each in turn and then
	// back on frame 0 (oracle.mjs `draws`). Step mode draws each from the start state; the whole modes run the same
	// scrubs on the one session the steps then continue (the shot camera a gap keeps is the one the last scrub left).
	let mut whole: Option<Studio> = None;
	if mode != Mode::Step {
		whole = quiet(|| Studio::seeded(&case.setup, &start)).ok();
	}
	let mut drawn_same = true;
	for js_draw in js.get("draws").and_then(Value::as_arr).unwrap_or(&[]) {
		let frame = js_draw.get("frame").and_then(Value::as_f64).unwrap_or(0.0) as u32;
		let held = whole.take();
		let (setup, from) = (&case.setup, &start);
		let got = quiet(move || {
			let mut s = held.unwrap_or_else(|| Studio::seeded(setup, from));
			s.input(&Input::Frame(frame));
			s.settle();
			let d = s.draw();
			(s, d)
		});
		let d = match got {
			Ok((s, rust)) => {
				if mode != Mode::Step {
					whole = Some(s);
				}
				if matches!(part, "draw" | "materials" | "camera" | "all") && drawn_same {
					diff(&draw_part(js_draw, part), &draw_part(&rust, part), "draw", 1e-5)
				} else {
					None
				}
			}
			Err(why) => Some(("draw".into(), "ported".into(), why)),
		};
		if let Some(d) = d {
			same_case = false;
			drawn_same = false;
			fail(report, -1, d);
		}
	}
	if let Some(s) = whole.as_mut() {
		s.input(&Input::Frame(0));
		s.settle();
	}
	for (i, inputs) in case.inputs.iter().enumerate() {
		report.steps += 1;
		let js_step = &steps[i];
		let got = quiet(|| {
			let mut s = match (mode, whole.take()) {
				(Mode::Whole | Mode::WholePicks, Some(s)) => s,
				_ => Studio::seeded(&case.setup, &states[i]),
			};
			if mode != Mode::Whole {
				s.recorded_pick = recorded_pick(&case.gestures[i]);
			}
			let mut moves = Vec::new();
			let mut pressed = false;
			for input in inputs {
				s.input(input);
				if let Input::Mouse { kind, .. } = input {
					match kind {
						MouseKind::Pressed => pressed = true,
						MouseKind::Released => pressed = false,
						// the oracle reads the camera two drawn frames after an in-drag move
						MouseKind::Moved if pressed => {
							s.settle();
							moves.push(s.eye.cam.clone())
						}
						_ => {}
					}
				}
			}
			s.settle();
			let state = oracle::state_value(&s.state());
			let draw = js_step.get("draw").map(|_| s.draw());
			(s, state, moves, draw)
		});
		let d = match got {
			Err(why) => Some(("step".into(), "ported".into(), why)),
			Ok((mut s, state, moves, draw)) => {
				if mode != Mode::Step {
					s.recorded_pick = None;
					whole = Some(s);
				}
				let js_state = oracle::state_value(&states[i + 1]);
				diff(&state_part(&js_state, part), &state_part(&state, part), "state", 1e-5)
					.or_else(|| if part == "camera" || part == "all" { diff(js_step.get("moves").unwrap_or(&Value::Arr(vec![])), &moves_value(&moves), "moves", 1e-5) } else { None })
					.or_else(|| match (js_step.get("draw"), draw) {
						(Some(j), Some(r)) if matches!(part, "draw" | "materials" | "camera" | "all") => diff(&draw_part(j, part), &draw_part(&r, part), "draw", 1e-5),
						_ => None,
					})
			}
		};
		match d {
			None => report.steps_same += 1,
			Some(d) => {
				same_case = false;
				fail(report, i as i64, d);
				if mode != Mode::Step {
					break;
				}
			}
		}
	}
	report.cases += 1;
	if same_case {
		report.cases_same += 1;
	}
}
