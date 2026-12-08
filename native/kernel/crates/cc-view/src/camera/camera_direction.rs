//! Port of `src/camera-direction.js` (211 lines at 251d40bb), lane screen-camera: `buildShotCameraTracks` (the
//! per-frame follow and rail camera of every shot) and `cameraKeyStops`. The JS is the specification
//! (PORT-screen.md). The cast readers (`createShotSubjectSampler`, `createShotSubjectBodies`, `shotSubjectTrack`,
//! `castAimPoint`, `castBodyPoints`, `followSubjectTrack`) place characters through their takes, routes and carries
//! (motion3, root-path.js, object-travel.js: cc-motion's and screen-scene's): here they are inputs, `subject_track`,
//! `aim_at` and `body_at`. The `reuse` cache keeps results equal and is not ported.

use super::camera_block::{create_camera_block, CameraBlock, RailAim};
use super::camera_follow::{build_follow_track, build_rail, build_rail_follow_track, FollowParams, Ground, TrackSample};
use super::camera_hold_body::{hold_body, HoldSample, DEFAULT_MARGIN};
use super::camera_move::{shortest_arc, Filmback};
use super::camera_rail_head::{apply_rail_head, rail_turn_at};
use super::camera_rail_schedule::{resolve_rail_schedule, RailSchedule};
use super::shot::{focal_mm_to_fov, DEFAULT_ASPECT_RATIO};
use super::three_math::Vector3;
use cc_doc::json::Value;
use cc_doc::math;

const DEG: f64 = math::PI / 180.0;

/// A follow or rail sample as the track holds it (`{ pos, yaw, pitch, s?, fovDeg?, rollDeg? }`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShotSample {
	pub pos: Vector3,
	pub yaw: f64,
	pub pitch: f64,
	pub s: Option<f64>,
	pub fov_deg: Option<f64>,
	pub roll_deg: Option<f64>,
}

/// What `buildShotCameraTracks` reads besides the shots.
pub struct TrackInputs<'a> {
	/// The camera anchor per frame (`shotSubjectTrack`): x, y, z of the named subjects' middle, None where none.
	pub subject_track: &'a [Option<[f64; 3]>],
	pub fps: f64,
	/// `yawDegOf(shot)`: the subjects' facing at the shot's start.
	pub yaw_deg_of: &'a dyn Fn(&Value) -> f64,
	/// `aimAt(id, frame)`: one cast member's aim point.
	pub aim_at: &'a dyn Fn(&str, f64) -> Option<[f64; 3]>,
	pub filmback: Filmback,
	/// `bodyAt(frame)`: the shot subjects' posed joints at a frame.
	pub body_at: &'a dyn Fn(f64) -> Option<Vec<[f64; 3]>>,
	pub fov_deg: f64,
}

fn to_hold(t: &ShotSample) -> HoldSample {
	HoldSample { pos: t.pos.to_arr(), yaw: t.yaw, pitch: t.pitch, fov_deg: t.fov_deg, roll_deg: t.roll_deg }
}

fn from_track(t: &TrackSample) -> ShotSample {
	ShotSample { pos: t.pos, yaw: t.yaw, pitch: t.pitch, s: t.s, fov_deg: None, roll_deg: None }
}

fn held(track: Vec<ShotSample>, from: usize, dolly: bool, inputs: &TrackInputs) -> Vec<ShotSample> {
	let hold: Vec<Option<HoldSample>> = track.iter().map(|t| Some(to_hold(t))).collect();
	let bodies: Vec<Option<Vec<[f64; 3]>>> = (0..track.len()).map(|offset| (inputs.body_at)((from + offset) as f64)).collect();
	let out = hold_body(&hold, &bodies, inputs.fov_deg, inputs.filmback.aspect_ratio.unwrap_or(f64::NAN), dolly, inputs.fps, DEFAULT_MARGIN, 0.4);
	track.iter().zip(out).map(|(t, h)| h.map_or(*t, |h| ShotSample { pos: Vector3::from_arr(h.pos), yaw: h.yaw, pitch: h.pitch, ..*t })).collect()
}

fn rail_aim_point(aim: &RailAim, frame: f64, aim_at: &dyn Fn(&str, f64) -> Option<[f64; 3]>) -> Option<[f64; 3]> {
	match aim {
		RailAim::Point(x, y, z) => Some([*x, *y, *z]),
		RailAim::Cast { ids, height, .. } => {
			let points: Option<Vec<[f64; 3]>> = ids.iter().map(|id| aim_at(id, frame)).collect();
			let points = points?;
			let mean = |a: usize| points.iter().fold(0.0, |s, p| s + p[a]) / points.len() as f64;
			Some([mean(0), height.unwrap_or_else(|| mean(1)), mean(2)])
		}
	}
}

/// One shot's samples before its rail head's angle: `(from, samples, rail length or None)`.
fn shot_track(shot: &Value, camera: &CameraBlock, inputs: &TrackInputs) -> Option<(usize, Vec<ShotSample>, Option<f64>)> {
	let start = shot.get("startFrame").and_then(Value::as_f64).unwrap_or(0.0) as usize;
	let end = shot.get("endFrame").and_then(Value::as_f64).unwrap_or(-1.0);
	let stop = (inputs.subject_track.len() as f64).min(end + 1.0).max(start as f64) as usize;
	let subject_slice: Vec<Option<[f64; 3]>> = inputs.subject_track.get(start..stop.max(start)).map(<[_]>::to_vec).unwrap_or_default();
	let yaw = (inputs.yaw_deg_of)(shot) * DEG;
	let initial_dir = (math::sin(yaw), math::cos(yaw));
	let rail = if camera.mode == "rail" { camera.camera_rail.as_deref().and_then(|c| build_rail(c, 0.05)) } else { None };
	let lens_deg = match (&rail, camera.focal_mm) {
		(Some(_), Some(f)) => Some(focal_mm_to_fov(f, inputs.filmback.sensor_id.as_deref(), inputs.filmback.aspect_ratio) / DEG),
		_ => None,
	};
	let aspect = inputs.filmback.aspect_ratio.filter(|a| *a > 0.0).unwrap_or(DEFAULT_ASPECT_RATIO);
	let lens_half_tan = math::tan((lens_deg.unwrap_or(inputs.fov_deg) * DEG) / 2.0) * aspect;
	let fc = &camera.follow_cam;
	let mut params = FollowParams { distance: fc.distance, height: fc.height, response: fc.response, lead: fc.lead, rail_start_mode: fc.rail_start_mode.clone(), pitch_offset_deg: fc.pitch_offset_deg, orbit_offset_deg: fc.orbit_offset_deg, initial_dir: Some(initial_dir), ..FollowParams::default() };
	params.crane = camera.crane_height.as_ref().map(|c| c.iter().map(|p| (p.0, p.1)).collect());
	params.dolly_timing = camera.dolly_timing.clone();
	if lens_half_tan > 0.0 {
		params.lens_half_tan = lens_half_tan;
	}
	let ground = |pts: &[Option<[f64; 3]>]| -> Vec<Ground> { pts.iter().map(|p| { let p = p.unwrap(); Ground { x: p[0], y: Some(p[1]), z: p[2] } }).collect() };
	let Some(rail) = rail else {
		if subject_slice.is_empty() || subject_slice.iter().any(Option::is_none) {
			return None;
		}
		let track: Vec<ShotSample> = build_follow_track(&ground(&subject_slice), inputs.fps, &params).iter().map(from_track).collect();
		return Some((start, held(track, start, true, inputs), None));
	};
	let shot_frames = subject_slice.len() as f64;
	let mut schedule = resolve_rail_schedule(&camera.rail_follow, &Value::Arr(camera.camera_rail.as_ref().unwrap().iter().map(|p| Value::obj(vec![("x", Value::Num(p.0)), ("z", Value::Num(p.1))])).collect()), shot_frames);
	let rail_off = camera.rail_follow.get("mode").and_then(Value::as_str) == Some("off");
	if schedule == RailSchedule::TooShort {
		if let (Some(take), false) = (&camera.aim_take, rail_off) {
			let end_frame = (subject_slice.len() as f64 - 1.0).min((take.start_frame + take.samples.len() as i64 - 1) as f64);
			if take.start_frame as f64 > end_frame {
				return None;
			}
			schedule = RailSchedule::Range { start_frame: take.start_frame as f64, end_frame };
		}
	}
	let (s0, e0) = match schedule {
		RailSchedule::Range { start_frame, end_frame } | RailSchedule::Legacy { start_frame, end_frame } => (start_frame as usize, end_frame as usize),
		_ => return None,
	};
	let from = start + s0;
	let length = e0 - s0 + 1;
	let aim: Option<Vec<Option<[f64; 3]>>> = camera.aim.as_ref().map(|a| (0..length).map(|offset| rail_aim_point(a, (from + offset) as f64, inputs.aim_at)).collect());
	let aimed: Option<Vec<[f64; 3]>> = aim.as_ref().and_then(|a| a.iter().copied().collect());
	let follows = camera.head.is_none_or(|h| h.follow);
	let picked = matches!(camera.aim, Some(RailAim::Cast { picked: true, .. }));
	let any_missing = subject_slice.iter().any(Option::is_none);
	if follows && ((picked && aimed.is_none()) || (aimed.is_none() && any_missing)) {
		return None;
	}
	let lone = aimed.is_none() && any_missing;
	let subject: Vec<Option<[f64; 3]>> = subject_slice[s0..=e0.min(subject_slice.len().saturating_sub(1))].to_vec();
	let track: Vec<TrackSample> = if let Some(aimed) = &aimed {
		let pts: Vec<Ground> = aimed.iter().map(|p| Ground { x: p[0], y: Some(p[1]), z: p[2] }).collect();
		let p = FollowParams { aim_per_frame: true, distance_influence: 0.0, pitch_offset_deg: 0.0, ..params.clone() };
		build_rail_follow_track(&pts, inputs.fps, &rail, &p)
	} else if lone {
		let first = rail.points[0];
		let pts: Vec<Ground> = subject.iter().map(|_| Ground { x: first.0, y: None, z: first.1 }).collect();
		let p = FollowParams { distance_influence: 0.0, ..params.clone() };
		build_rail_follow_track(&pts, inputs.fps, &rail, &p)
	} else {
		build_rail_follow_track(&ground(&subject), inputs.fps, &rail, &params)
	};
	let framed: Vec<ShotSample> = track
		.iter()
		.map(|t| ShotSample { fov_deg: lens_deg, roll_deg: (camera.roll_deg != 0.0).then_some(camera.roll_deg), ..from_track(t) })
		.collect();
	let samples = if aimed.is_some() || !follows { framed } else { held(framed, from, false, inputs) };
	Some((from, samples, Some(rail.length)))
}

/// JS `buildShotCameraTracks({ shots, subjectTrack, fps, yawDegOf, aimAt, filmback, bodyAt, fovDeg })`: one sample
/// per timeline frame (None where a shot keys its camera or its rail is off).
pub fn build_shot_camera_tracks(shots: &[Value], inputs: &TrackInputs) -> Vec<Option<ShotSample>> {
	let mut combined: Vec<Option<ShotSample>> = vec![None; inputs.subject_track.len()];
	for shot in shots {
		let camera = create_camera_block(shot.get("camera").unwrap_or(&Value::Null));
		if camera.mode == "keys" {
			continue;
		}
		let Some((from, samples, rail)) = shot_track(shot, &camera, inputs) else { continue };
		let marks: Option<Vec<(f64, f64, f64)>> = camera.crane_height.as_ref().map(|c| c.iter().map(|p| (p.0, p.2, p.3)).collect());
		for (offset, sample) in samples.iter().enumerate() {
			let at = from + offset;
			if at >= combined.len() {
				// JS writes past the end of the array (it grows); the timeline never reads there
				continue;
			}
			combined[at] = Some(match rail {
				Some(length) => {
					let turn = marks.as_deref().and_then(|m| rail_turn_at(m, sample.s.unwrap_or(f64::NAN) / length));
					let (yaw, pitch) = apply_rail_head(sample.yaw, sample.pitch, camera.head, turn);
					ShotSample { yaw, pitch, ..*sample }
				}
				None => *sample,
			});
		}
	}
	combined
}

/// JS `cameraKeyStops(keys)` over `(frame, pos, yaw, pitch, fovDeg, ease)`: the frames of interior keys a move halts
/// at for no reason.
pub fn camera_key_stops(keys: &[(f64, [f64; 3], f64, f64, f64, Option<String>)]) -> Vec<f64> {
	if keys.len() < 3 {
		return Vec::new();
	}
	let steps: Vec<[f64; 6]> = keys
		.windows(2)
		.map(|w| {
			let (a, b) = (&w[0], &w[1]);
			[b.1[0] - a.1[0], b.1[1] - a.1[1], b.1[2] - a.1[2], shortest_arc(a.2, b.2), b.3 - a.3, (b.4 - a.4) * DEG]
		})
		.collect();
	let length = |s: &[f64; 6]| s.iter().fold(0.0, |acc: f64, v| math::hypot(acc, *v));
	(1..keys.len() - 1)
		.filter(|&k| {
			let index = k - 1;
			let (u, v) = (&steps[index], &steps[index + 1]);
			let dot: f64 = u.iter().zip(v).map(|(a, b)| a * b).sum();
			let before = keys[index].5.as_deref();
			let own = keys[index + 1].5.as_deref();
			let slow_in = before != Some("linear") && before != Some("easeIn");
			let slow_out = own != Some("linear") && own != Some("easeOut");
			let (lu, lv) = (length(u), length(v));
			slow_in && slow_out && lu > 0.02 && lv > 0.02 && dot > 0.5 * lu * lv
		})
		.map(|k| keys[k].0)
		.collect()
}
