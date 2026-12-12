//! The lane's measure (tests only): for every recorded show of the bind corpus (`<corpus>/<doc>/<show>.json`
//! `{ setup, state, draw }`), the session the recorded state shows, and what each stage furniture kind draws there,
//! written as the oracle's item records (`<out>/<doc>/<show>.json`). `tools/oracle/bind/stage-compare.mjs` compares
//! them with the JS draw's items of the same kinds.
//!
//!   CC_STAGE_CORPUS=<bind corpus>/furniture CC_STAGE_OUT=<dir> cargo test -j 2 -p cc-view --lib stage_oracle -- --ignored
use super::stage_graph::Stage;
use crate::furniture::{crane_marks, plan_board, rail_handles, route_handles, shot_ghost, shot_inset};
use crate::oracle::{parse_setup, parse_state, read_json};
use crate::page::session::Studio;
use cc_doc::json::Value;

fn records(stages: Vec<Stage>) -> Value {
	Value::Arr(stages.iter().flat_map(|s| s.finish().1).collect())
}

/// Every kind's records for a session.
pub fn kinds(s: &Studio) -> Value {
	Value::obj(vec![
		("shotGhost", records(vec![shot_ghost::ghost(&shot_ghost::props(s))])),
		("craneMarks", records(crane_marks::stages(s))),
		("routeHandles", records(vec![route_handles::stage(s)])),
		("railHandles", records(rail_handles::stages(s))),
		("planBoard", records(plan_board::stages(s))),
		("inset", shot_inset::record(s)),
	])
}

#[test]
#[ignore]
fn stage_oracle() {
	let (Ok(corpus), Ok(out)) = (std::env::var("CC_STAGE_CORPUS"), std::env::var("CC_STAGE_OUT")) else { return };
	let mut shows = 0;
	let started = std::time::Instant::now();
	let mut docs: Vec<_> = std::fs::read_dir(&corpus).unwrap().filter_map(|e| e.ok()).filter(|e| e.path().is_dir()).collect();
	docs.sort_by_key(|e| e.file_name());
	for d in docs {
		let dir = d.path();
		let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json") && p.file_name().is_some_and(|n| n != "done.json")).collect();
		files.sort();
		let od = std::path::Path::new(&out).join(d.file_name());
		std::fs::create_dir_all(&od).unwrap();
		for f in files {
			let j = read_json(&f);
			let setup = parse_setup(j.get("setup").unwrap());
			let state = parse_state(j.get("state").unwrap(), None);
			let studio = Studio::seeded(&setup, &state);
			let t0 = std::time::Instant::now();
			let mut k = kinds(&studio);
			k.set("ms", Value::Num(t0.elapsed().as_secs_f64() * 1000.0));
			std::fs::write(od.join(f.file_name().unwrap()), k.to_json()).unwrap();
			shows += 1;
		}
	}
	println!("stage-oracle: {shows} shows in {:.2} s", started.elapsed().as_secs_f64());
}

// ---------------------------------------------------------------------------------------------------------------
// The interaction measure: the recorded presses and drags on route and crane marks (tools/oracle/bind/
// stage-record.mjs) replayed on the session, the route and crane handlers (handles/stage_editor_gizmos.rs) taking
// what the JS components take, in the DOM's order (their listeners run before the canvas camera's; a press they do
// not take goes on to the session). The session's own dispatch (handles/mod.rs) does not call them yet: that is
// bind-input's wiring (the lane's notes).
//
//   CC_STAGE_CASES=<bind corpus>/stage CC_STAGE_REPLAY=<out.json> cargo test -j 2 -p cc-view --lib stage_replay -- --ignored

use crate::handles::edits;
use crate::handles::rail_dot_drag::Control;
use crate::handles::scene_bridge;
use crate::handles::stage_editor_gizmos as sg;
use crate::oracle::{diff, parse_input, state_part, state_value};
use crate::types::{Input, KeyKind, MouseKind};

fn input_of(v: &Value) -> Value {
	let mut out = v.clone();
	let kind = v.get("kind").cloned().unwrap_or(Value::Null);
	out.set("type", kind);
	out
}

/// The route patch applied as App.jsx does: `changeSceneObject(owner, { path: { ...path, ...patch } })`.
fn apply_route(s: &mut Studio, owner: &str, next: Value) -> bool {
	let rows = edits::objects(&s.doc).to_vec();
	let path = scene_bridge::create_object_path(&next);
	let mut changed = false;
	let rows: Vec<Value> = rows
		.into_iter()
		.map(|mut r| {
			if edits::id_of(&r) == Some(owner) && r.get("path").map_or(true, |p| p.to_json() != path.to_json()) {
				r.set("path", path.clone());
				changed = true;
			}
			r
		})
		.collect();
	if changed {
		edits::set_objects(s.doc.edit(), rows);
	}
	changed
}

/// The active shot's crane mark rows as stored.
fn crane_rows(s: &Studio) -> Vec<Value> {
	let shots: Vec<Value> = s.scene().path(&["shotDocument", "shots"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
	let idx = crate::camera::cuts::shot_index_at_frame(&shots, s.frame as f64);
	if idx < 0 {
		return Vec::new();
	}
	shots[idx as usize].path(&["camera", "craneHeight", "points"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default()
}

/// `shot.setCamera` on the active shot, as far as the crane patch reaches: the marks' `t` and `height` (and the
/// turns they keep), the rail's points, or whole mark rows (a mark added or removed). (The shot store's own
/// normalization is bind-camera's.)
fn apply_crane(s: &mut Studio, patch: &sg::CranePatch) {
	apply_crane_with(s, Some(patch), None)
}

fn apply_crane_with(s: &mut Studio, patch: Option<&sg::CranePatch>, rows: Option<Vec<Value>>) {
	let scene = s.scene().clone();
	let shots: Vec<Value> = scene.path(&["shotDocument", "shots"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
	let idx = crate::camera::cuts::shot_index_at_frame(&shots, s.frame as f64);
	if idx < 0 {
		return;
	}
	let mut shot = shots[idx as usize].clone();
	let mut camera = shot.get("camera").cloned().unwrap_or(Value::Null);
	if let Some(rows) = rows {
		camera.set("craneHeight", Value::obj(vec![("points", Value::Arr(rows))]));
	}
	if let Some(patch) = patch { match patch {
		sg::CranePatch::Points(points) => {
			let old = camera.path(&["craneHeight", "points"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
			let rows = points
				.iter()
				.enumerate()
				.map(|(i, (t, h))| {
					let mut r = old.get(i).cloned().unwrap_or_else(|| Value::obj::<&str>(vec![]));
					r.set("t", Value::Num(*t));
					r.set("height", Value::Num(*h));
					r
				})
				.collect();
			camera.set("craneHeight", Value::obj(vec![("points", Value::Arr(rows))]));
		}
		sg::CranePatch::Rail(points) => camera.set("cameraRail", Value::Arr(points.iter().map(|c| Value::obj(vec![("x", Value::Num(c.x)), ("z", Value::Num(c.z))])).collect())),
	} }
	shot.set("camera", camera);
	let mut all = shots;
	all[idx as usize] = shot;
	let mut sd = scene.get("shotDocument").cloned().unwrap_or(Value::Null);
	sd.set("shots", Value::Arr(all));
	let mut sc = scene;
	sc.set("shotDocument", sd);
	s.doc.edit().set("scene", sc);
}

enum Held {
	Route(sg::RouteDrag, String, Value),
	Crane(sg::CraneDrag),
}

fn replay_case(case: &Value) -> Vec<Option<(String, String, String)>> {
	let setup = parse_setup(case.get("setup").unwrap());
	let mut s = Studio::seeded(&setup, &parse_state(case.get("start").unwrap(), None));
	let mut held: Option<Held> = None;
	let mut crane_selected: Option<usize> = None;
	// CC_STAGE_BASE=1: the base (the session without the stage handlers), for the measure's base count
	let base = std::env::var("CC_STAGE_BASE").is_ok();
	let mut out = Vec::new();
	for step in case.get("steps").and_then(Value::as_arr).unwrap_or(&[]) {
		let input = parse_input(&input_of(step.get("input").unwrap()));
		let sc = super::stage_ctx::StageCtx::of(&s);
		let view = s.eye.cam.clone();
		let pane = s.setup.main_pane;
		let owner = s.handles.object_path_owner_id(&s.doc);
		let route_on = !base && !sc.look_through && sc.route.is_some();
		let marks: Option<Vec<(f64, f64)>> = sc.camera.crane_height.as_ref().map(|c| c.iter().map(|m| (m.0, m.1)).collect());
		let controls: Option<Vec<Control>> = sc.camera.camera_rail.as_ref().map(|c| c.iter().map(|p| Control { x: p.0, y: None, z: p.1 }).collect());
		let mut taken = false;
		match &input {
			Input::Mouse { kind: MouseKind::Pressed, x, y, modifiers, click_count, .. } => {
				let shift = modifiers & 8 != 0;
				if route_on {
					let path = sc.route.clone().unwrap();
					let ctx = sg::RouteCtx { path: &path, selected: sc.path_point_index.map(|i| i as usize), mode: &sc.mode, view: &view, pane };
					let p = sg::route_down(&ctx, *x, *y, shift);
					if p.taken {
						taken = true;
						if let Some(i) = p.select {
							s.handles.path_point_index = Some(i as u32);
						}
						if let (Some(d), Some(o)) = (p.drag, owner.clone()) {
							held = Some(Held::Route(d, o, path.clone()));
						}
					}
				}
				if !taken && !base && !sc.look_through {
					if let (Some(rail), Some(m)) = (sc.rail.as_ref(), marks.as_ref()) {
						let ctx = sg::CraneCtx { rail, marks: m, controls: controls.as_deref(), selected: crane_selected, mode: &sc.mode, view: &view, pane };
						let (t, sel, d) = sg::crane_down(&ctx, *x, *y, shift);
						if t {
							taken = true;
							if sel.is_some() {
								crane_selected = sel;
							}
							held = d.map(Held::Crane);
						}
					}
				}
				let _ = click_count;
			}
			Input::Mouse { kind: MouseKind::Moved, x, y, .. } => match held.as_mut() {
				Some(Held::Route(d, o, path)) => {
					let ctx = sg::RouteCtx { path, selected: sc.path_point_index.map(|i| i as usize), mode: &sc.mode, view: &view, pane };
					if let Some((patch, first)) = sg::route_move(d, &ctx, *x, *y) {
						if first {
							s.handles.objects_open = Some(Value::Arr(edits::objects(&s.doc).to_vec()));
						}
						let next = sg::route_with(path, &patch);
						let o = o.clone();
						apply_route(&mut s, &o, next);
					}
				}
				Some(Held::Crane(d)) => {
					if let (Some(rail), Some(m)) = (sc.rail.as_ref(), marks.as_ref()) {
						let ctx = sg::CraneCtx { rail, marks: m, controls: controls.as_deref(), selected: crane_selected, mode: &sc.mode, view: &view, pane };
						if let Some(patch) = sg::crane_move(d, &ctx, *x, *y) {
							apply_crane(&mut s, &patch);
						}
					}
				}
				None => {}
			},
			Input::Mouse { kind: MouseKind::Released, x, y, click_count, .. } => {
				if let Some(Held::Route(..)) = &held {
					if let Some(open) = s.handles.objects_open.take() {
						if open.to_json() != Value::Arr(edits::objects(&s.doc).to_vec()).to_json() {
							s.handles.past.push(open);
							s.handles.future.clear();
						}
					}
				}
				held = None;
				let mut doubled = false;
				// the dblclick a second release brings (ObjectPathHandles onDouble, capture on the canvas)
				if *click_count == 2 && route_on {
					let path = sc.route.clone().unwrap();
					let ctx = sg::RouteCtx { path: &path, selected: sc.path_point_index.map(|i| i as usize), mode: &sc.mode, view: &view, pane };
					if let (Some((marks, index)), Some(o)) = (sg::route_double(&ctx, *x, *y), owner.clone()) {
						let before = Value::Arr(edits::objects(&s.doc).to_vec());
						let mut next = path.clone();
						next.set("marks", sg::marks_value(&marks));
						if apply_route(&mut s, &o, next) {
							s.handles.past.push(before);
							s.handles.future.clear();
						}
						s.handles.path_point_index = Some(index as u32);
						doubled = true;
					}
				}
				// CraneHandles onDouble (capture on the canvas, mounted after the route handles; the route's
				// stopImmediatePropagation keeps it from a double the route took)
				if *click_count == 2 && !doubled && !base && !sc.look_through {
					if let (Some(rail), Some(m)) = (sc.rail.as_ref(), marks.as_ref()) {
						let rows = crane_rows(&s);
						let num = |r: &Value, k: &str| r.get(k).and_then(Value::as_f64).unwrap_or(0.0);
						let turns: Vec<(f64, f64, f64)> = rows.iter().map(|r| (num(r, "t"), num(r, "yawDeg"), num(r, "pitchDeg"))).collect();
						let ctx = sg::CraneCtx { rail, marks: m, controls: controls.as_deref(), selected: crane_selected, mode: &sc.mode, view: &view, pane };
						if let Some(add) = sg::crane_double(&ctx, &turns, *x, *y) {
							let mut row = vec![("t", Value::Num(add.t)), ("height", Value::Num(add.height))];
							if let Some((yaw, pitch)) = add.turn {
								row.push(("yawDeg", Value::Num(yaw)));
								row.push(("pitchDeg", Value::Num(pitch)));
							}
							let mut next = rows;
							next.insert(add.index, Value::obj(row));
							apply_crane_with(&mut s, None, Some(next));
							crane_selected = Some(add.index);
						}
					}
				}
			}
			Input::Key { kind: KeyKind::Down, key, .. } if (key == "Delete" || key == "Backspace") && route_on && sc.path_point_index.is_some() => {
				taken = true;
				let path = sc.route.clone().unwrap();
				let ctx = sg::RouteCtx { path: &path, selected: sc.path_point_index.map(|i| i as usize), mode: &sc.mode, view: &view, pane };
				if let (Some(marks), Some(o)) = (sg::route_delete(&ctx), owner.clone()) {
					let before = Value::Arr(edits::objects(&s.doc).to_vec());
					let mut next = path.clone();
					next.set("marks", sg::marks_value(&marks));
					if apply_route(&mut s, &o, next) {
						s.handles.past.push(before);
						s.handles.future.clear();
					}
					s.handles.path_point_index = None;
				}
			}
			// CraneHandles onKey (on the window, after the route handles' capture listener). A mark it removes ends the
			// key: the page then deletes no selected object (measured: the same press and Delete without a crane mark
			// selected deletes it). Likely cause, read from the code: the change re-renders App within the dispatch,
			// and App's keydown listener (an effect without deps, re-added on every render) is removed and not called.
			Input::Key { kind: KeyKind::Down, key, .. } if (key == "Delete" || key == "Backspace") && !base && !sc.look_through && sc.rail.is_some() && marks.is_some() => {
				let (rail, m) = (sc.rail.as_ref().unwrap(), marks.as_ref().unwrap());
				let ctx = sg::CraneCtx { rail, marks: m, controls: controls.as_deref(), selected: crane_selected, mode: &sc.mode, view: &view, pane };
				if let Some(index) = sg::crane_delete(&ctx) {
					let mut rows = crane_rows(&s);
					rows.remove(index);
					apply_crane_with(&mut s, None, Some(rows));
					crane_selected = None;
					taken = true;
				}
			}
			_ => {}
		}
		if !taken {
			s.input(&input);
		}
		s.settle();
		let mine = state_value(&s.state());
		let js = step.get("state").unwrap();
		// the document, the hierarchy selection and the route mark; the gizmo handles' places are the object gizmo's
		let pick = |v: &Value| Value::obj(vec![("selection", v.get("selection").cloned().unwrap_or(Value::Null)), ("pathPointIndex", v.get("pathPointIndex").cloned().unwrap_or(Value::Null)), ("objectPathOwnerId", v.get("objectPathOwnerId").cloned().unwrap_or(Value::Null))]);
		let d = diff(&state_part(js, "doc"), &state_part(&mine, "doc"), "doc", 1e-5).or_else(|| diff(&pick(js), &pick(&mine), "selection", 1e-5));
		out.push(d);
	}
	out
}

#[test]
#[ignore]
fn stage_replay() {
	let (Ok(dir), Ok(out)) = (std::env::var("CC_STAGE_CASES"), std::env::var("CC_STAGE_REPLAY")) else { return };
	let mut rows = Vec::new();
	let (mut cases, mut same_cases, mut steps, mut same_steps) = (0, 0, 0, 0);
	let started = std::time::Instant::now();
	let mut docs: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect();
	docs.sort();
	for d in docs {
		let mut files: Vec<_> = std::fs::read_dir(&d).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
		files.sort();
		for f in files {
			let case = read_json(&f);
			let got = std::panic::catch_unwind(|| replay_case(&case));
			cases += 1;
			let (ok, first) = match &got {
				Ok(ds) => {
					steps += ds.len();
					same_steps += ds.iter().filter(|d| d.is_none()).count();
					(ds.iter().all(Option::is_none), ds.iter().enumerate().find_map(|(i, d)| d.as_ref().map(|(p, a, b)| format!("step {i} {p}: js {} / rust {}", &a[..a.len().min(160)], &b[..b.len().min(160)]))))
				}
				Err(_) => (false, Some("panic".into())),
			};
			if ok {
				same_cases += 1;
			}
			rows.push(Value::obj(vec![("case", Value::str(format!("{}/{}", d.file_name().unwrap().to_string_lossy(), f.file_name().unwrap().to_string_lossy()))), ("same", Value::Bool(ok)), ("first", first.map_or(Value::Null, Value::Str))]));
		}
	}
	let report = Value::obj(vec![
		("cases", Value::Num(cases as f64)),
		("sameCases", Value::Num(same_cases as f64)),
		("steps", Value::Num(steps as f64)),
		("sameSteps", Value::Num(same_steps as f64)),
		("seconds", Value::Num(started.elapsed().as_secs_f64())),
		("rows", Value::Arr(rows)),
	]);
	std::fs::write(&out, report.to_json_pretty(1)).unwrap();
	println!("stage-replay: {same_cases}/{cases} cases, {same_steps}/{steps} steps");
}

/// The lane's sign through the page entry: `view.furniture` counts the ghost's items on a recorded show.
#[test]
#[ignore]
fn stage_sign() {
	let Ok(show) = std::env::var("CC_STAGE_SHOW") else { return };
	let j = read_json(std::path::Path::new(&show));
	let mut s = Studio::seeded(&parse_setup(j.get("setup").unwrap()), &parse_state(j.get("state").unwrap(), None));
	println!("{}", crate::page::entry::call(&mut s, "view.furniture", &Value::Null).unwrap().to_json());
}
