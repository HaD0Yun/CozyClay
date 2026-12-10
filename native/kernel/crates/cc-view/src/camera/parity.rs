//! Parity of the pure camera modules with their JS originals, run in Node on generated inputs (no browser): the
//! follow and rail cameras (camera-follow.js with dolly-spring, camera-follow-bounds, monotone-cubic and the speed
//! envelope), the shots' tracks (camera-direction.js with camera-block, rail schedule, rail head, hold body), and
//! the editor navigation with the WASD walk of a fly (controls.jsx listeners and useFrame at fixed `delta`s), and the
//! editor's first view of a subject (EditorCamSeed). Each test runs the matching script
//! in `parity/` with the repository's `src/` and compares by the oracle's rule (1e-5 relative). Without `node` on
//! the PATH, or without the repository's node_modules for the scripts that load three.js, a test says so and checks
//! nothing.
#![cfg(test)]

use super::camera_follow::*;
use super::speed_envelope::create_timing;
use crate::oracle::diff;
use cc_doc::json::{self, Value};
use std::path::PathBuf;
use std::process::Command;

fn repo_root() -> PathBuf {
	PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

fn run_node(script: &str) -> Option<Value> {
	let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/camera/parity").join(script);
	// fly.mjs and direction.mjs load three.js (directly, or through the modules camera-direction.js imports)
	if script != "follow.mjs" && !repo_root().join("node_modules/three").exists() {
		eprintln!("parity: {script} needs the repository's node_modules (npm ci), nothing checked");
		return None;
	}
	// the JS originals these scripts read were deleted once the page called the Rust (lane tr-camera: controls.jsx,
	// fly-speed.js, camera-move.js, root-path.js, cuts.js); a script whose original is gone checks nothing
	let originals: &[&str] = match script {
		"fly.mjs" => &["src/controls.jsx", "src/fly-speed.js"],
		"seed.mjs" => &["src/controls.jsx"],
		"time.mjs" => &["src/camera-move.js"],
		"placements.mjs" => &["src/root-path.js", "src/cuts.js"],
		_ => &[],
	};
	// camera-direction.js re-exports the kernel's buildShotCameraTracks: the script would compare the Rust with itself
	let direction = std::fs::read_to_string(repo_root().join("src/camera-direction.js")).unwrap_or_default();
	if script == "direction.mjs" && !direction.contains("export function buildShotCameraTracks") {
		eprintln!("parity: direction.mjs reads buildShotCameraTracks, which the page now takes from the Rust, nothing checked");
		return None;
	}
	if let Some(gone) = originals.iter().find(|f| !repo_root().join(f).exists()) {
		eprintln!("parity: {script} reads {gone}, which is deleted (the page calls the Rust), nothing checked");
		return None;
	}
	let out = Command::new("node").arg(path).arg(repo_root()).output().ok()?;
	if !out.status.success() {
		panic!("node {script}: {}", String::from_utf8_lossy(&out.stderr));
	}
	Some(json::parse(&String::from_utf8(out.stdout).unwrap()).unwrap())
}

fn n(v: &Value, k: &str) -> f64 {
	v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn ground(v: &Value) -> Vec<Ground> {
	v.as_arr().unwrap().iter().map(|g| Ground { x: n(g, "x"), y: g.get("y").and_then(Value::as_f64), z: n(g, "z") }).collect()
}

fn params(v: &Value) -> FollowParams {
	let mut p = FollowParams::default();
	let set = |field: &mut f64, k: &str| {
		if let Some(x) = v.get(k).and_then(Value::as_f64) {
			*field = x;
		}
	};
	set(&mut p.distance, "distance");
	set(&mut p.height, "height");
	set(&mut p.response, "response");
	set(&mut p.lead, "lead");
	set(&mut p.pitch_offset_deg, "pitchOffsetDeg");
	set(&mut p.orbit_offset_deg, "orbitOffsetDeg");
	set(&mut p.lens_half_tan, "lensHalfTan");
	set(&mut p.distance_influence, "distanceInfluence");
	if let Some(d) = v.get("initialDir") {
		p.initial_dir = Some((n(d, "x"), n(d, "z")));
	}
	if let Some(m) = v.get("railStartMode").and_then(Value::as_str) {
		p.rail_start_mode = m.into();
	}
	p.aim_per_frame = v.get("aimPerFrame").and_then(Value::as_bool).unwrap_or(false);
	p.crane = v.get("craneHeight").and_then(crane_points);
	p
}

fn track_value(t: &[TrackSample]) -> Value {
	Value::Arr(
		t.iter()
			.map(|s| {
				let mut fields = vec![
					("pos", Value::obj(vec![("x", Value::Num(s.pos.x)), ("y", Value::Num(s.pos.y)), ("z", Value::Num(s.pos.z))])),
					("yaw", Value::Num(s.yaw)),
					("pitch", Value::Num(s.pitch)),
				];
				if let Some(x) = s.s {
					fields.push(("s", Value::Num(x)));
				}
				Value::obj(fields)
			})
			.collect(),
	)
}

#[test]
fn follow_and_rail_tracks_match_the_js() {
	let Some(out) = run_node("follow.mjs") else {
		eprintln!("parity: node not found, nothing checked");
		return;
	};
	let (mut total, mut same) = (0, 0);
	for case in out.get("cases").and_then(Value::as_arr).unwrap() {
		total += 1;
		let f = case.get("fn").and_then(Value::as_str).unwrap();
		let want = case.get("out").unwrap();
		let got = match f {
			"buildFollowTrack" => track_value(&build_follow_track(&ground(case.get("subject").unwrap()), n(case, "fps"), &params(case.get("params").unwrap()))),
			"buildRailFollowTrack" => {
				let control: Vec<(f64, f64)> = case.get("control").and_then(Value::as_arr).unwrap().iter().map(|p| (n(p, "x"), n(p, "z"))).collect();
				let rail = build_rail(&control, 0.05).unwrap();
				let mut p = params(case.get("params").unwrap());
				p.dolly_timing = case.get("timingInput").and_then(create_timing);
				let jr = case.get("rail").unwrap();
				let rail_value = Value::obj(vec![
					("points", Value::Arr(rail.points.iter().map(|q| Value::obj(vec![("x", Value::Num(q.0)), ("z", Value::Num(q.1))])).collect())),
					("cumLen", Value::Arr(rail.cum_len.iter().map(|x| Value::Num(*x)).collect())),
					("length", Value::Num(rail.length)),
				]);
				if let Some(d) = diff(jr, &rail_value, "rail", 1e-5) {
					println!("  rail differs: {d:?}");
				}
				track_value(&build_rail_follow_track(&ground(case.get("subject").unwrap()), n(case, "fps"), &rail, &p))
			}
			_ => {
				let stroke: Vec<(f64, f64)> = case.get("stroke").and_then(Value::as_arr).unwrap().iter().map(|p| (n(p, "x"), n(p, "z"))).collect();
				Value::Arr(simplify_stroke(&stroke, 0.12).iter().map(|q| Value::obj(vec![("x", Value::Num(q.0)), ("z", Value::Num(q.1))])).collect())
			}
		};
		match diff(want, &got, f, 1e-5) {
			None => same += 1,
			Some(d) => println!("  {f} differs: {d:?}"),
		}
	}
	println!("follow parity: {same} of {total} cases the same");
	assert_eq!(same, total);
}

#[test]
fn shot_camera_tracks_match_the_js() {
	use super::camera_direction::{build_shot_camera_tracks, TrackInputs};
	use super::camera_move::Filmback;
	let Some(out) = run_node("direction.mjs") else {
		eprintln!("parity: node not found, nothing checked");
		return;
	};
	let (mut total, mut same) = (0, 0);
	for case in out.get("cases").and_then(Value::as_arr).unwrap() {
		total += 1;
		let shots = case.get("shots").and_then(Value::as_arr).unwrap();
		let track: Vec<Option<[f64; 3]>> = case.get("subjectTrack").and_then(Value::as_arr).unwrap().iter().map(|p| (!p.is_null()).then(|| [n(p, "x"), n(p, "y"), n(p, "z")])).collect();
		let fb = case.get("filmback").unwrap();
		let with_bodies = case.get("withBodies").and_then(Value::as_bool).unwrap();
		let aim_at = |id: &str, frame: f64| -> Option<[f64; 3]> {
			let l = id.len() as f64;
			(id != "gone").then(|| [l * 0.7 + 0.01 * frame, 1.1 + l * 0.1, -l + 0.02 * frame])
		};
		let body_at = |frame: f64| -> Option<Vec<[f64; 3]>> {
			let p = (*track.get(frame as usize)?)?;
			with_bodies.then(|| vec![[p[0] - 0.3, 0.0, p[2] - 0.3], [p[0] + 0.3, 0.0, p[2] + 0.3], [p[0] - 0.2, 1.7, p[2] + 0.2], [p[0] + 0.25, 1.5, p[2] - 0.1]])
		};
		let inputs = TrackInputs {
			subject_track: &track,
			fps: 24.0,
			yaw_deg_of: &|_| 30.0,
			aim_at: &aim_at,
			filmback: Filmback { sensor_id: fb.get("sensorId").and_then(Value::as_str).map(str::to_string), aspect_ratio: fb.get("aspectRatio").and_then(Value::as_f64) },
			body_at: &body_at,
			fov_deg: 40.0,
		};
		let got = build_shot_camera_tracks(shots, &inputs);
		let got_value = Value::Arr(
			got.iter()
				.map(|s| match s {
					None => Value::Null,
					Some(s) => {
						let mut f = vec![
							("pos", Value::obj(vec![("x", Value::Num(s.pos.x)), ("y", Value::Num(s.pos.y)), ("z", Value::Num(s.pos.z))])),
							("yaw", Value::Num(s.yaw)),
							("pitch", Value::Num(s.pitch)),
						];
						if let Some(x) = s.s {
							f.push(("s", Value::Num(x)));
						}
						if let Some(x) = s.fov_deg {
							f.push(("fovDeg", Value::Num(x)));
						}
						if let Some(x) = s.roll_deg {
							f.push(("rollDeg", Value::Num(x)));
						}
						Value::obj(f)
					}
				})
				.collect(),
		);
		match diff(case.get("out").unwrap(), &got_value, "track", 1e-5) {
			None => same += 1,
			Some(d) => println!("  case {} ({}): {d:?}", total - 1, shots[0].path(&["camera", "mode"]).and_then(Value::as_str).unwrap_or("")),
		}
	}
	println!("shot track parity: {same} of {total} cases the same");
	assert_eq!(same, total);
}

#[test]
fn fly_walk_matches_the_js() {
	use super::controls::{fly_controls_frame, fly_controls_input};
	use super::{CameraCtx, EditorEye};
	use crate::types::*;
	let Some(out) = run_node("fly.mjs") else {
		eprintln!("parity: node not found, nothing checked");
		return;
	};
	let setup = Setup { window: [800.0, 600.0], dpr: 1.0, canvas: [0.0, 0.0, 800.0, 600.0], buffer: [800.0, 600.0], main_pane: [0.0, 0.0, 800.0, 600.0], inset_pane: [0.0; 4], look_through_shot: false, frame_count: 240 };
	let (mut total, mut same) = (0, 0);
	for sc in out.get("scenarios").and_then(Value::as_arr).unwrap() {
		total += 1;
		let cam = CamState {
			kind: "PerspectiveCamera".into(),
			position: [1.5, 1.7, 4.0],
			quaternion: [0.0, 0.0, 0.0, 1.0],
			up: [0.0, 1.0, 0.0],
			world: [0.0; 16],
			projection: [0.0; 16],
			fov: Some(55.0),
			aspect: Some(16.0 / 9.0),
			near: 0.1,
			far: 100.0,
			zoom: 1.0,
			ortho: None,
			view_offset: None,
		};
		let mut eye = EditorEye { cam, yaw: 0.3, pitch: -0.2, speed: 1.0, gesture: None, keys: vec![], cursor: String::new(), flying: false };
		let ctx = CameraCtx { setup: &setup, enabled: true, pivot: Some([0.0, 1.0, 0.0]) };
		let mut buttons = 0u32;
		let mut frames = Vec::new();
		for e in sc.get("events").and_then(Value::as_arr).unwrap() {
			let t = e.get("t").and_then(Value::as_str).unwrap();
			let button = match n(e, "button") as i64 {
				0 => Button::Left,
				1 => Button::Middle,
				2 => Button::Right,
				_ => Button::None,
			};
			let bit = match button {
				Button::Left => 1,
				Button::Right => 2,
				Button::Middle => 4,
				Button::None => 0,
			};
			let alt = if e.get("alt").and_then(Value::as_bool) == Some(true) { modifiers::ALT } else { 0 };
			let code = e.get("code").and_then(Value::as_str).unwrap_or("").to_string();
			let key = e.get("key").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| code.clone());
			let input = match t {
				"down" => {
					buttons |= bit;
					Input::Mouse { kind: MouseKind::Pressed, x: n(e, "x"), y: n(e, "y"), button, buttons, click_count: 1, modifiers: alt }
				}
				"move" => Input::Mouse { kind: MouseKind::Moved, x: n(e, "x"), y: n(e, "y"), button: Button::None, buttons, click_count: 0, modifiers: 0 },
				"up" => {
					buttons &= !bit;
					Input::Mouse { kind: MouseKind::Released, x: n(e, "x"), y: n(e, "y"), button, buttons, click_count: 1, modifiers: 0 }
				}
				"wheel" => Input::Wheel { x: 0.0, y: 0.0, delta_y: n(e, "dy"), modifiers: 0 },
				"keydown" => Input::Key { kind: KeyKind::Down, code, key, modifiers: 0 },
				"keyup" => Input::Key { kind: KeyKind::Up, code, key, modifiers: 0 },
				_ => {
					fly_controls_frame(&mut eye, true, n(e, "dt"));
					frames.push(Value::obj(vec![
						("position", Value::Arr(eye.cam.position.iter().map(|x| Value::Num(*x)).collect())),
						("quaternion", Value::Arr(eye.cam.quaternion.iter().map(|x| Value::Num(*x)).collect())),
					]));
					continue;
				}
			};
			fly_controls_input(&mut eye, &input, &ctx);
		}
		match diff(sc.get("frames").unwrap(), &Value::Arr(frames), "frames", 1e-5) {
			None => same += 1,
			Some(d) => println!("  scenario {}: {d:?}", total - 1),
		}
	}
	println!("fly parity: {same} of {total} scenarios the same");
	assert_eq!(same, total);
}

#[test]
fn shot_math_matches_the_js() {
	use super::camera_move::{camera_move_at, CameraKey, Filmback, Framing, MoveAnchor};
	use super::rail_aim_feel::{aim_radians_per_pixel, read_rail_aim_feel, smooth_aim};
	use super::shot::{derive_shot, slate_line};
	let Some(out) = run_node("shot.mjs") else {
		eprintln!("parity: node not found, nothing checked");
		return;
	};
	let framing_value = |f: &Option<Framing>| match f {
		None => Value::Null,
		Some(f) => {
			let mut v = vec![
				("pos", Value::obj(vec![("x", Value::Num(f.pos.x)), ("y", Value::Num(f.pos.y)), ("z", Value::Num(f.pos.z))])),
				("yaw", Value::Num(f.yaw)),
				("pitch", Value::Num(f.pitch)),
				("fovDeg", Value::Num(f.fov_deg)),
			];
			if let Some(r) = f.roll_deg {
				v.push(("rollDeg", Value::Num(r)));
			}
			Value::obj(v)
		}
	};
	let filmback = |v: &Value| Filmback { sensor_id: v.get("sensorId").and_then(Value::as_str).map(str::to_string), aspect_ratio: v.get("aspectRatio").and_then(Value::as_f64) };
	let (mut total, mut same) = (0, 0);
	for m in out.get("moves").and_then(Value::as_arr).unwrap() {
		total += 1;
		let keys: Vec<CameraKey> = m.get("keys").and_then(Value::as_arr).unwrap().iter().map(CameraKey::from_value).collect();
		let fb = filmback(m.get("filmback").unwrap());
		let anchor_at = |f: f64| (cc_doc::math::sin(f / 30.0) * 2.0, f / 50.0);
		let anchor = if m.get("fixed").and_then(Value::as_bool).unwrap() { MoveAnchor::Point(1.0, -2.0) } else { MoveAnchor::At(&anchor_at) };
		let got = Value::Arr(m.get("frames").and_then(Value::as_arr).unwrap().iter().map(|f| framing_value(&camera_move_at(&keys, &anchor, f.as_f64().unwrap(), &fb))).collect());
		match diff(m.get("out").unwrap(), &got, "move", 1e-5) {
			None => same += 1,
			Some(d) => println!("  move {}: {d:?}", total - 1),
		}
	}
	for d in out.get("derived").and_then(Value::as_arr).unwrap() {
		total += 1;
		let c = d.get("cam").unwrap();
		let s = d.get("subject").unwrap();
		let fb = filmback(d.get("filmback").unwrap());
		let r = derive_shot([n(c, "x"), n(c, "y"), n(c, "z")], (n(s, "x"), n(s, "z"), n(s, "rot")), n(d, "fovRad"), n(d, "height"), fb.sensor_id.as_deref(), fb.aspect_ratio);
		let got = Value::obj(vec![
			("sizeLabel", Value::str(r.size_label.clone())),
			("sizeContext", Value::str(r.size_context.clone())),
			("levelLabel", Value::str(r.level_label.clone())),
			("levelPhrase", Value::str(r.level_phrase.clone())),
			("viewShort", Value::str(r.view_short.clone())),
			("viewPhrase", Value::str(r.view_phrase.clone())),
			("focalMm", Value::Num(r.focal_mm)),
			("exactFocalMm", Value::Num(r.exact_focal_mm)),
			("sensorId", Value::str(r.sensor_id.clone())),
			("usedSensorHeightMm", Value::Num(r.used_sensor_height_mm)),
			("distance", Value::Num(r.distance)),
			("screenFraction", Value::Num(r.screen_fraction)),
			("elevationDeg", Value::Num(r.elevation_deg)),
		]);
		match diff(d.get("out").unwrap(), &got, "derived", 1e-5).or_else(|| diff(d.get("slate").unwrap(), &Value::str(slate_line(&r)), "slate", 0.0)) {
			None => same += 1,
			Some(x) => println!("  derived {}: {x:?}", total - 1),
		}
	}
	for a in out.get("aims").and_then(Value::as_arr).unwrap() {
		total += 1;
		let (sens, smooth) = read_rail_aim_feel(a.get("stored").unwrap());
		let (sh, tg) = (a.get("shown").unwrap(), a.get("target").unwrap());
		let (y, p) = smooth_aim((n(sh, "yaw"), n(sh, "pitch")), (n(tg, "yaw"), n(tg, "pitch")), n(a, "seconds"), smooth);
		let got = Value::obj(vec![
			("feel", Value::obj(vec![("sensitivity", Value::Num(sens)), ("smoothing", Value::Num(smooth))])),
			("perPixel", Value::Num(aim_radians_per_pixel(sens))),
			("smoothed", Value::obj(vec![("yaw", Value::Num(y)), ("pitch", Value::Num(p))])),
		]);
		let want = Value::obj(vec![("feel", a.get("feel").cloned().unwrap()), ("perPixel", a.get("perPixel").cloned().unwrap()), ("smoothed", a.get("smoothed").cloned().unwrap())]);
		match diff(&want, &got, "aim", 1e-5) {
			None => same += 1,
			Some(x) => println!("  aim {}: {x:?}", total - 1),
		}
	}
	println!("shot math parity: {same} of {total} cases the same");
	assert_eq!(same, total);
}

/// Times of the port beside the JS original's on the same inputs (parity/time.mjs). Run in release:
/// `cargo test -j 2 --release -p cc-view --lib times_beside_the_js -- --ignored --nocapture`.
#[test]
#[ignore]
fn times_beside_the_js() {
	use super::camera_move::{camera_move_at, CameraKey, Filmback, MoveAnchor};
	let Some(out) = run_node("time.mjs") else { return };
	let subject = ground(out.get("subject").unwrap());
	let control: Vec<(f64, f64)> = out.get("control").and_then(Value::as_arr).unwrap().iter().map(|p| (n(p, "x"), n(p, "z"))).collect();
	let keys: Vec<CameraKey> = out.get("keys").and_then(Value::as_arr).unwrap().iter().map(CameraKey::from_value).collect();
	let p = FollowParams::default();
	let rail = build_rail(&control, 0.05).unwrap();
	let median = |f: &dyn Fn()| {
		for _ in 0..3 {
			f();
		}
		let mut times: Vec<f64> = (0..20)
			.map(|_| {
				let t = std::time::Instant::now();
				f();
				t.elapsed().as_secs_f64() * 1000.0
			})
			.collect();
		times.sort_by(|a, b| a.partial_cmp(b).unwrap());
		times[10]
	};
	let fb = Filmback::default();
	let rust = [
		("follow", median(&|| drop(std::hint::black_box(build_follow_track(&subject, 24.0, &p))))),
		("rail", median(&|| drop(std::hint::black_box(build_rail_follow_track(&subject, 24.0, &rail, &p))))),
		(
			"moves",
			median(&|| {
				for f in 0..20000 {
					std::hint::black_box(camera_move_at(&keys, &MoveAnchor::Point(0.0, 0.0), f as f64 / 10.0, &fb));
				}
			}),
		),
	];
	for (name, ms) in rust {
		println!("time {name}: js {:.3} ms, rust {ms:.3} ms (median of 20)", n(out.get("ms").unwrap(), name));
	}
}

/// EditorCamSeed against stage-canvas-rigs.jsx's JS (parity/seed.mjs): the first editor view of a subject.
#[test]
fn editor_seed_matches_the_js() {
	use super::stage_canvas_rigs::editor_cam_seed;
	use super::EditorEye;
	use crate::types::CamState;
	let Some(out) = run_node("seed.mjs") else {
		return;
	};
	let (mut total, mut same) = (0, 0);
	for case in out.get("cases").and_then(Value::as_arr).unwrap() {
		total += 1;
		let cam = CamState { kind: "PerspectiveCamera".into(), position: [0.0; 3], quaternion: [0.0, 0.0, 0.0, 1.0], up: [0.0, 1.0, 0.0], world: [0.0; 16], projection: [0.0; 16], fov: Some(50.0), aspect: Some(16.0 / 9.0), near: 0.05, far: 500.0, zoom: 1.0, ortho: None, view_offset: None };
		let mut eye = EditorEye::from_cam(&cam);
		let subject = case.get("subject").filter(|s| !matches!(s, Value::Null));
		editor_cam_seed(&mut eye, subject);
		let num = |v: &[f64]| Value::Arr(v.iter().map(|x| Value::Num(*x)).collect());
		let got = Value::obj(vec![("subject", case.get("subject").cloned().unwrap_or(Value::Null)), ("position", num(&eye.cam.position)), ("quaternion", num(&eye.cam.quaternion)), ("yaw", Value::Num(eye.yaw)), ("pitch", Value::Num(eye.pitch))]);
		match diff(case, &got, "seed", 1e-5) {
			None => same += 1,
			Some((p, a, b)) => eprintln!("seed {total}: {p}: js {a} | rust {b}"),
		}
	}
	eprintln!("editor seed: {same} of {total} the same");
	assert_eq!(same, total);
}
