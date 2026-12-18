//! The shot camera at a frame as the page poses it: the camera half of `sampleAt` (src/sample-at.js: `sharedCamera`,
//! the keys path; the rail and follow paths read the scene's precomputed `cameraTrack`), MoveRig's apply in follow
//! mode (stage-canvas-rigs.jsx: a frame inside a shot with keys gets that shot's keyed camera, a gap or a shot
//! without keys leaves the camera where it was), ShotLookApplier (yaw, pitch, roll as a YXZ rotation) and
//! `sampleStudioStateAt` (App.jsx 4054: the export camera of a frame, `readStudioCamera` in a gap).
//!
//! The scene envelope (`playbackScene` of App.jsx) is read from the document: frameCount from the shot document,
//! the active character as the camera anchor (`cameraAnchor`), the filmback from the stage. The per-frame anchor
//! track of named subjects through their takes (`cameraAnchorTrack`, camera-direction.js `shotSubjectTrack`) and the
//! follow/rail track (`cameraTrack`, use-shot-camera-tracks.js) are inputs a caller passes in `ShotScene`; without
//! them a multi-key move rides the subjects' placed positions and a rail/follow shot answers no camera.

use super::camera_block::create_camera_block;
use super::camera_move::{camera_move_at, CameraKey, Filmback, Framing, MoveAnchor};
use super::camera_rail_schedule::{is_rail_usable, rail_camera_owner, resolve_rail_schedule, RailOwner, RailSchedule};
use super::controls::{forward_from, look_of, update_world};
use super::cuts::shot_at_frame;
use super::shot::{fov_to_focal_mm, sensor_format, shot_aspect_ratio, DEFAULT_SENSOR_FORMAT};
use super::three_math::{perspective_projection, Euler, EulerOrder, Quaternion, Vector3};
use crate::types::CamState;
use cc_doc::json::Value;
use cc_doc::math;

/// The camera `sampleAt` answers (`sharedCamera`): one shape for every render and export consumer.
#[derive(Debug, Clone, PartialEq)]
pub struct SharedCamera {
	pub pos: Vector3,
	pub yaw: f64,
	pub pitch: f64,
	pub fov_deg: f64,
	pub focal_mm: f64,
	pub sensor_id: String,
	pub roll_deg: Option<f64>,
}

/// What `sampleAt` reads of App's `playbackScene` for the camera.
pub struct ShotScene {
	pub frame_count: Option<f64>,
	pub shots: Vec<Value>,
	/// `cameraAnchor` (the active character's ground point), when there is one.
	pub anchor: Option<(f64, f64)>,
	/// `cameraAnchorTrack`: the named subjects' middle per frame (None where a frame has none).
	pub anchor_track: Option<Vec<Option<(f64, f64)>>>,
	/// `cameraTrack` (follow and rail samples per frame), when the caller has it.
	pub camera_track: Option<Vec<Option<Framing>>>,
	/// The scene lens (`fovDeg`): a sample without one renders with it.
	pub fov_deg: Option<f64>,
	pub filmback: Filmback,
}

/// The stage's filmback: `{ sensorId, aspectRatio: SHOT_ASPECT_PRESETS[shotAspect].aspect }`.
pub fn filmback_of(scene: &Value) -> Filmback {
	let stage = scene.get("stage").unwrap_or(&Value::Null);
	Filmback { sensor_id: stage.get("sensorId").and_then(Value::as_str).map(str::to_string), aspect_ratio: Some(shot_aspect_ratio(stage.get("shotAspect").and_then(Value::as_str))) }
}

/// cast.js `activeChar`: the active character, else the first (the active id is not in the document: the first).
pub fn active_character(scene: &Value) -> Option<&Value> {
	scene.path(&["stage", "characters"]).and_then(Value::as_arr).and_then(|c| c.first())
}

impl ShotScene {
	/// The envelope a document gives: the anchor track from the shots' named subjects where they are placed (no
	/// take moves them: a take's root, a route's carry and a placement key are screen-scene's and cc-motion's), no
	/// follow or rail track.
	pub fn of(scene: &Value) -> ShotScene {
		ShotScene::with_placement(scene, &Placed::as_stored)
	}

	/// The envelope with the cast placed at each frame by `place(character, frame)` (camera-direction.js
	/// `createShotSubjectSampler`: root-path.js `placementAt` and the parent carry, screen-scene's): the anchor
	/// track, the follow subject track and the rail aims read the placed rows.
	pub fn with_placement(scene: &Value, place: &dyn Fn(&Value, f64) -> Placed) -> ShotScene {
		let subjects = static_anchor_track(scene, place);
		let sd = scene.get("shotDocument").unwrap_or(&Value::Null);
		let anchor = active_character(scene).map(|c| (c.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN), c.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN)));
		ShotScene {
			frame_count: sd.get("frameCount").and_then(Value::as_f64),
			shots: sd.get("shots").and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default(),
			anchor,
			anchor_track: Some(subjects.iter().map(|p| p.map(|p| (p[0], p[2]))).collect()),
			camera_track: Some(static_camera_track(scene, &subjects, place)),
			fov_deg: None,
			filmback: filmback_of(scene),
		}
	}
}

/// App.jsx `followTrack` (use-shot-camera-tracks.js `useShotCameraTracks` over `buildShotCameraTracks`) with the
/// cast where the document places it: the subject track and the rail aims from placed positions, no posed bodies
/// (a take v3's joints are motion3's), the timeline at 24 fps (TIMELINE_FPS) and the scene lens 45 degrees (the
/// shots domain's default `fovDeg`, which the document does not store).
pub fn static_camera_track(scene: &Value, track: &[Option<[f64; 3]>], place: &dyn Fn(&Value, f64) -> Placed) -> Vec<Option<Framing>> {
	let shots = scene.path(&["shotDocument", "shots"]).and_then(Value::as_arr).unwrap_or(&[]);
	if shots.iter().all(|s| s.path(&["camera", "mode"]).and_then(Value::as_str).is_none_or(|m| m == "keys")) {
		// every shot keys its camera: buildShotCameraTracks answers nothing but empty frames
		return vec![None; track.len()];
	}
	let characters = scene.path(&["stage", "characters"]).and_then(Value::as_arr).unwrap_or(&[]);
	let objects = scene.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
	let active = characters.first().and_then(|c| c.get("id")).and_then(Value::as_str);
	let yaw_deg_of = |shot: &Value| -> f64 {
		// subjectsCenter(state.at(shot, shot.startFrame)).rot: the first named subject's facing where it is placed
		let start = shot.get("startFrame").and_then(Value::as_f64).unwrap_or(0.0);
		let subjects = super::framing::shot_subjects(Some(shot), characters, active, objects);
		subjects.first().map_or(0.0, |c| place(c, start).rot)
	};
	let aim_at = |id: &str, frame: f64| -> Option<[f64; 3]> {
		let num = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64);
		if let Some(row) = characters.iter().find(|c| c.get("id").and_then(Value::as_str) == Some(id)) {
			let placed = place(row, frame);
			let scale = super::framing::body_scale(row);
			// castAimPoint: the placed x and z, the row's own y (`character.y ?? 0`) plus the chest
			return Some([placed.x, Placed::as_stored(row, frame).y + 0.75 * super::shot::SUBJECT_HEIGHT_M * scale, placed.z]);
		}
		let o = objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id))?;
		Some([num(o, "x").unwrap_or(f64::NAN), num(o, "y").unwrap_or(f64::NAN) + (num(o, "height").unwrap_or(0.0) * num(o, "scaleY").unwrap_or(1.0)) / 2.0, num(o, "z").unwrap_or(f64::NAN)])
	};
	let inputs = super::camera_direction::TrackInputs {
		subject_track: track,
		fps: 24.0,
		yaw_deg_of: &yaw_deg_of,
		aim_at: &aim_at,
		filmback: filmback_of(scene),
		body_at: &|_| None,
		fov_deg: 45.0,
	};
	super::camera_direction::build_shot_camera_tracks(shots, &inputs)
		.into_iter()
		.map(|s| {
			s.map(|s| Framing { pos: s.pos, yaw: s.yaw, pitch: s.pitch, fov_deg: s.fov_deg.unwrap_or(f64::NAN), roll_deg: s.roll_deg, focal_mm: None, sensor_id: None })
		})
		.collect()
}

/// `sharedCamera(camera, scene)`.
pub fn shared_camera(camera: Option<&Framing>, scene: &ShotScene) -> Option<SharedCamera> {
	let camera = camera?;
	let requested = camera.sensor_id.clone().or_else(|| scene.filmback.sensor_id.clone());
	let format = requested.as_deref().and_then(sensor_format).unwrap_or_else(|| sensor_format(DEFAULT_SENSOR_FORMAT).unwrap());
	let fov_deg = if camera.fov_deg.is_finite() {
		camera.fov_deg
	} else {
		scene.fov_deg.filter(|f| f.is_finite()).unwrap_or(45.0)
	};
	let focal_mm = match camera.focal_mm {
		Some(f) if f.is_finite() => f,
		_ => fov_to_focal_mm(fov_deg * math::PI / 180.0, Some(format.id), scene.filmback.aspect_ratio),
	};
	Some(SharedCamera {
		pos: camera.pos,
		yaw: camera.yaw,
		pitch: camera.pitch,
		fov_deg,
		focal_mm,
		sensor_id: format.id.to_string(),
		roll_deg: camera.roll_deg.filter(|r| *r != 0.0 && !r.is_nan()),
	})
}

/// The camera half of `sampleAt(scene, shot, frame)`. `keys_only` is MoveRig's `{ ...shot, camera: { mode: "keys" } }`.
pub fn sample_camera_at(scene: &ShotScene, shot: Option<&Value>, frame: f64, keys_only: bool) -> Option<SharedCamera> {
	let shot = shot?;
	let track_length = scene.camera_track.as_ref().map_or(1, |t| t.len()) as f64;
	let max_frame = match scene.frame_count {
		Some(fc) if fc.is_finite() => 0f64.max(math::round(fc) - 1.0),
		_ => 0f64.max(track_length - 1.0),
	};
	let sampled = (if frame.is_finite() { frame } else { 0.0 }).min(max_frame).max(0.0);
	let mode = if keys_only { "keys" } else { shot.path(&["camera", "mode"]).and_then(Value::as_str).filter(|m| matches!(*m, "keys" | "follow" | "rail")).unwrap_or("keys") };
	let keyed = || {
		let keys: Vec<CameraKey> = shot.get("cameraKeys").and_then(Value::as_arr).unwrap_or(&[]).iter().map(CameraKey::from_value).collect();
		// `(at) => pointOnTrack(cameraAnchorTrack, at) ?? { x: 0, z: 0 }`
		let on_track = |at: f64| -> (f64, f64) {
			let track = scene.anchor_track.as_ref().unwrap();
			point_on_track(track, at).unwrap_or((0.0, 0.0))
		};
		let anchor = match (&scene.anchor_track, scene.anchor) {
			(Some(_), _) => MoveAnchor::At(&on_track),
			(None, Some((x, z))) => MoveAnchor::Point(x, z),
			(None, None) => MoveAnchor::Point(0.0, 0.0),
		};
		shared_camera(camera_move_at(&keys, &anchor, sampled, &scene.filmback).as_ref(), scene)
	};
	let on_track = || {
		let track = scene.camera_track.as_ref()?;
		if track.is_empty() {
			return None;
		}
		let index = math::round(sampled).min(track.len() as f64 - 1.0).max(0.0) as usize;
		shared_camera(track[index].as_ref(), scene)
	};
	match mode {
		"keys" => keyed(),
		"rail" => {
			// `const { aimTake, ...instruction } = shot.camera`: the block is made without the aim take
			let mut instruction = shot.get("camera").cloned().unwrap_or(Value::Null);
			let aim_take = instruction.remove("aimTake");
			let block = create_camera_block(&instruction);
			let start = shot.get("startFrame").and_then(Value::as_f64).filter(|f| f.is_finite()).unwrap_or(0.0);
			let frame_count = match shot.get("endFrame").and_then(Value::as_f64).filter(|f| f.is_finite()) {
				Some(end) => 0f64.max(math::round(end - start) + 1.0),
				None => max_frame + 1.0,
			};
			let rail_value = shot.path(&["camera", "cameraRail"]).cloned().unwrap_or(Value::Null);
			let schedule = resolve_rail_schedule(&block.rail_follow, if block.camera_rail.is_some() { &rail_value } else { &Value::Null }, frame_count);
			let owner = rail_camera_owner(true, block.camera_rail.is_some() && is_rail_usable(&rail_value), schedule, sampled - start);
			let mut camera = if owner == RailOwner::Keys { keyed() } else { on_track() };
			// aimTake?.samples?.[Math.round(sampledFrame - startFrame) - aimTake.startFrame]
			let aim = aim_take.as_ref().and_then(|t| {
				let samples = t.get("samples")?.as_arr()?;
				let index = math::round(sampled - start) - t.get("startFrame")?.as_f64()?;
				if index < 0.0 || index.fract() != 0.0 {
					return None;
				}
				let s = samples.get(index as usize)?;
				Some((s.get("yaw").and_then(Value::as_f64).unwrap_or(f64::NAN), s.get("pitch").and_then(Value::as_f64).unwrap_or(f64::NAN)))
			});
			let retained = schedule == RailSchedule::TooShort && block.rail_follow.get("mode").and_then(Value::as_str) != Some("off");
			if let (Some(c), true, Some((yaw, pitch))) = (camera.as_mut(), owner == RailOwner::Rail || retained, aim) {
				c.yaw = yaw;
				c.pitch = pitch;
			}
			camera
		}
		_ => on_track(),
	}
}

/// The shot camera with a sampled camera applied (MoveRig `apply`, then ShotLookApplier and the render's
/// `updateMatrixWorld`): position, yaw/pitch/roll, and the lens when it differs by more than 1e-3 degrees.
pub fn apply_sample(prev: &CamState, f: &SharedCamera) -> CamState {
	let mut cam = prev.clone();
	cam.position = f.pos.to_arr();
	let roll = (f.roll_deg.unwrap_or(0.0) * math::PI) / 180.0;
	cam.quaternion = Quaternion::from_euler(Euler::new(f.pitch, f.yaw, roll, EulerOrder::YXZ)).to_arr();
	if let Some(fov) = cam.fov {
		if (fov - f.fov_deg).abs() > 1e-3 {
			cam.fov = Some(f.fov_deg);
			if let Some(aspect) = cam.aspect {
				cam.projection = perspective_projection(f.fov_deg, aspect, cam.near, cam.far, cam.zoom, cam.view_offset).e;
			}
		}
	}
	update_world(&mut cam);
	cam
}

/// MoveRig in follow mode at `frame` from the shot camera `prev`: `following` holds while any shot has camera keys
/// (and no follow camera is active); the frame's shot, sampled as keys, poses the camera; a gap leaves it.
pub fn shot_camera_follow(prev: &CamState, scene: &ShotScene, frame: f64) -> CamState {
	let shot = shot_at_frame(&scene.shots, frame);
	// FollowCamRig: the frame's shot follows or rides a rail and the track has a sample there (followCameraActive)
	let mode = shot.and_then(|s| s.path(&["camera", "mode"])).and_then(Value::as_str).filter(|m| matches!(*m, "keys" | "follow" | "rail")).unwrap_or("keys");
	let tracked = scene.camera_track.as_ref().and_then(|t| t.get(frame.max(0.0) as usize)).is_some_and(Option::is_some);
	if mode != "keys" && tracked {
		return match sample_camera_at(scene, shot, frame, false) {
			Some(f) => apply_sample(prev, &f),
			None => prev.clone(),
		};
	}
	let has_keys = scene.shots.iter().any(|s| s.get("cameraKeys").and_then(Value::as_arr).is_some_and(|k| !k.is_empty()));
	if !has_keys {
		return prev.clone();
	}
	match sample_camera_at(scene, shot, frame, true) {
		Some(f) => apply_sample(prev, &f),
		None => prev.clone(),
	}
}

/// The playhead of a page just opened on a document: the timeline starts at frame 0 (no document stores a playhead).
pub const OPENED_PLAYHEAD: f64 = 0.0;

/// The shot camera of a page just opened on the document: MoveRig (or the follow rig) at the opening playhead from
/// ShotRig's seed. The export draws a frame no shot owns through this camera: applyExportFrame (App.jsx) applies
/// `sampleAt(..).camera ?? context?.framing` and leaves the live shot camera where it stands when neither answers
/// (a capture), or parks it on the framing taken when the export started (a recording, `captureCurrentFraming`).
pub fn opened_page_camera(seed: &CamState, scene: &ShotScene) -> CamState {
	shot_camera_follow(seed, scene, OPENED_PLAYHEAD)
}

/// The shot camera before any key poses it: ShotRig's preset framing (`medium`) around the framing subject, the
/// scene lens 45 degrees, the output aspect.
pub fn seed_shot_camera(scene: &Value) -> CamState {
	// stage-startup-defaults.js PRESETS.medium
	let (distance, azimuth, elevation, fov, target_y) = (2.6, 22.0, 6.0, 45.0, 1.35);
	let subject = active_character(scene).map_or((0.0, 0.0), |c| (c.get("x").and_then(Value::as_f64).unwrap_or(0.0), c.get("z").and_then(Value::as_f64).unwrap_or(0.0)));
	let az = (azimuth * math::PI) / 180.0;
	let el = (elevation * math::PI) / 180.0;
	let horizontal = distance * math::cos(el);
	let pos = Vector3::new(subject.0 + horizontal * math::sin(az), (target_y + distance * math::sin(el)).max(0.15), subject.1 + horizontal * math::cos(az));
	let (yaw, pitch) = super::controls::aim_at(pos, Vector3::new(subject.0, target_y, subject.1));
	let aspect = filmback_of(scene).aspect_ratio.unwrap_or(16.0 / 9.0);
	let mut cam = CamState {
		kind: "PerspectiveCamera".into(),
		position: pos.to_arr(),
		quaternion: Quaternion::from_euler(Euler::new(pitch, yaw, 0.0, EulerOrder::YXZ)).to_arr(),
		up: [0.0, 1.0, 0.0],
		world: [0.0; 16],
		projection: perspective_projection(fov, aspect, 0.1, 100.0, 1.0, None).e,
		fov: Some(fov),
		aspect: Some(aspect),
		near: 0.1,
		far: 100.0,
		zoom: 1.0,
		ortho: None,
		view_offset: None,
	};
	update_world(&mut cam);
	cam
}

/// The export camera of a frame in the oracle's shape (`sampleStateAt(frame)`: `{ camera, filmback }`), from App's
/// `sampleStudioStateAt`: the frame's shot sampled in its own mode, or in a gap the live shot camera
/// (`readStudioCamera`, slate "Shot camera").
pub fn export_camera_from(shot_cam: &CamState, scene_doc: &Value, scene: &ShotScene, frame: f64) -> Value {
	let fb = &scene.filmback;
	let filmback = Value::obj(vec![
		("sensorId", fb.sensor_id.clone().map_or(Value::Null, Value::Str)),
		("aspectRatio", fb.aspect_ratio.map_or(Value::Null, Value::Num)),
	]);
	let shot = shot_at_frame(&scene.shots, frame);
	let sensor = fb.sensor_id.clone().map_or(Value::Null, Value::Str);
	let point = |v: Vector3| Value::obj(vec![("x", Value::Num(v.x)), ("y", Value::Num(v.y)), ("z", Value::Num(v.z))]);
	let camera = match sample_camera_at(scene, shot, frame, false) {
		Some(s) => {
			let d = forward_from(s.yaw, s.pitch);
			Value::obj(vec![
				("position", point(s.pos)),
				("lookAt", point(Vector3::new(s.pos.x + d.x, s.pos.y + d.y, s.pos.z + d.z))),
				("focalMm", Value::Num(fov_to_focal_mm(s.fov_deg * math::PI / 180.0, fb.sensor_id.as_deref(), fb.aspect_ratio))),
				("sensorId", sensor),
			])
		}
		None => {
			let p = Vector3::from_arr(shot_cam.position);
			let (yaw, pitch) = look_of(shot_cam);
			let d = forward_from(yaw, pitch);
			Value::obj(vec![
				("position", point(p)),
				("lookAt", point(Vector3::new(p.x + d.x, p.y + d.y, p.z + d.z))),
				("focalMm", Value::Num(fov_to_focal_mm(shot_cam.fov.unwrap_or(f64::NAN) * math::PI / 180.0, fb.sensor_id.as_deref(), fb.aspect_ratio))),
				("sensorId", sensor),
				("slate", Value::str("Shot camera")),
			])
		}
	};
	let _ = scene_doc;
	Value::obj(vec![("camera", camera), ("filmback", filmback)])
}

/// sample-at.js `pointOnTrack(track, frame)` over ground points.
pub fn point_on_track(track: &[Option<(f64, f64)>], frame: f64) -> Option<(f64, f64)> {
	if track.is_empty() {
		return None;
	}
	let last = (track.len() - 1) as f64;
	let at = frame.min(last).max(0.0);
	let lo = math::floor(at);
	let hi = (lo + 1.0).min(last);
	let weight = at - lo;
	let a = track[lo as usize]?;
	if weight == 0.0 {
		return Some(a);
	}
	let b = track[hi as usize]?;
	Some((a.0 + (b.0 - a.0) * weight, a.1 + (b.1 - a.1) * weight))
}

/// `shotSubjectTrack(cast)` with every subject where the document places it: per frame the middle of the frame's
/// shot's named visible cast (shot-subjects.js `shotSubjects`, `subjectsCenter`), None where there is none.
pub fn static_anchor_track(scene: &Value, place: &dyn Fn(&Value, f64) -> Placed) -> Vec<Option<[f64; 3]>> {
	let sd = scene.get("shotDocument").unwrap_or(&Value::Null);
	let shots = sd.get("shots").and_then(Value::as_arr).unwrap_or(&[]);
	let frame_count = sd.get("frameCount").and_then(Value::as_f64).unwrap_or(1.0).max(1.0) as usize;
	let characters = scene.path(&["stage", "characters"]).and_then(Value::as_arr).unwrap_or(&[]);
	let objects = scene.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
	let active = characters.first().and_then(|c| c.get("id")).and_then(Value::as_str);
	// the named visible cast depends on the frame only through its shot: found once per shot (and once for gaps)
	let mut named: std::collections::HashMap<i64, Vec<&Value>> = std::collections::HashMap::new();
	(0..frame_count)
		.map(|frame| {
			let index = super::cuts::shot_index_at_frame(shots, frame as f64);
			let cast = named.entry(index).or_insert_with(|| super::framing::shot_subjects(shots.get(index.max(0) as usize).filter(|_| index >= 0), characters, active, objects));
			let subjects: Vec<Placed> = cast.iter().map(|c| place(c, frame as f64)).collect();
			if subjects.is_empty() {
				return None;
			}
			// subjectsCenter: `entry[axis] ?? 0` summed in order, over the count
			let n = subjects.len() as f64;
			let mean = |a: fn(&Placed) -> f64| subjects.iter().fold(0.0, |sum, e| sum + a(e)) / n;
			Some([mean(|e| e.x), mean(|e| e.y), mean(|e| e.z)])
		})
		.collect()
}

/// Where a cast row stands at a frame (what the camera reads of a placed row): x, y, z (`?? 0` read as 0) and rot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
	pub x: f64,
	pub y: f64,
	pub z: f64,
	pub rot: f64,
}

impl Placed {
	/// The row where the document places it (no take, route, placement key or carry moves it).
	pub fn as_stored(row: &Value, _frame: f64) -> Placed {
		let n = |k: &str| match row.get(k) {
			None | Some(Value::Null) => 0.0,
			Some(v) => v.as_f64().unwrap_or(f64::NAN),
		};
		Placed { x: n("x"), y: n("y"), z: n("z"), rot: n("rot") }
	}
}
