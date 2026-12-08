//! Parity of the pure camera modules with their JS originals, run in Node on generated inputs (no browser): the
//! follow and rail cameras (camera-follow.js with dolly-spring, camera-follow-bounds, monotone-cubic and the speed
//! envelope), the WASD walk of a fly (controls.jsx useFrame at a fixed `delta`). Each test runs the matching script
//! in `parity/` with the repository's `src/` and compares by the oracle's rule (1e-5 relative). Without `node` on
//! the PATH the tests say so and check nothing.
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
