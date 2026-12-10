//! Port of `src/stage-canvas-rigs.jsx` (375 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Where each component's camera work lives: ShotRig's preset seed, MoveRig, FollowCamRig and ShotLookApplier in
//! `shot_camera.rs`; CameraGlide's end in `framing.rs` (`glide_end`); EditorCamSeed here. RenderLoopController and
//! ViewportLayoutInvalidator only ask R3F for another frame (`invalidate`, the frame loop); they move no camera and
//! are the session's frame schedule (screen-page).

use super::editor_view_frame::frame_editor_view;
use super::framing::body_scale;
use super::three_math::{clamp, Vector3};
use super::EditorEye;
use cc_doc::json::Value;

/// stage-startup-defaults.js `editorFrameForSubject(subject)`: the editor's first view of a character (target,
/// position); `scale` is the subject's scale as given (EditorCamSeed passes `bodyScale`).
pub fn editor_frame_for_subject(subject: Option<(&Value, f64)>) -> (Vector3, Vector3) {
	let scale = subject.map(|s| s.1).filter(|s| s.is_finite() && *s > 0.0).unwrap_or(1.0);
	let distance = clamp(3.5 / scale, 2.8, 4.8);
	// `subject?.x ?? 0`: a missing or null field is 0
	let coord = |k: &str| subject.and_then(|s| s.0.get(k)).and_then(Value::as_f64).unwrap_or(0.0);
	let (x, z) = (coord("x"), coord("z"));
	let target = Vector3::new(x, 1.05, z);
	(target, Vector3::new(x + distance * 0.62, target.y + distance * 0.34, z + distance * 0.78))
}

/// JS component `EditorCamSeed`: once, on the Studio's first effect, the editor eye on the active character
/// (`subject`, App's `activeChar`; none: the stage centre) as large as it stands (`bodyScale`).
pub fn editor_cam_seed(eye: &mut EditorEye, subject: Option<&Value>) {
	let (target, position) = editor_frame_for_subject(subject.map(|s| (s, body_scale(s))));
	frame_editor_view(eye, position, target);
}


/// camera-direction.js `CHEST`, `HIPS_TO_CHEST`.
const CHEST: f64 = 0.75;
const HIPS_TO_CHEST: f64 = 0.35;
const DEG: f64 = cc_doc::math::PI / 180.0;

/// figure.js `carriedOver(row, stored, look)` with this page's look the launched one (`launched_look_body`): a stored
/// character row whose scale is of the body `stored` (the stage's `figureBody`; absent: the rig's own body, 1) as a
/// row of the launched look. scenes.js `createSceneStage` carries every row so when the page takes a document, so the
/// cast the shot rigs read stands as large as the Studio draws it. A character of another model, or a row of the same
/// body, is the row itself (per-model code in the JS, ported as it is: rules 1, 2).
pub fn carried_over(row: &Value, stored: Option<&Value>) -> Value {
	let from = stored.and_then(Value::as_f64).filter(|s| s.is_finite() && *s > 0.0).unwrap_or(1.0);
	let to = super::framing::launched_look_body();
	if from == to || row.get("model").and_then(Value::as_str) != Some("x-bot-tpose") {
		return row.clone();
	}
	let scale = row.get("scale").and_then(Value::as_f64).filter(|s| s.is_finite()).unwrap_or(1.0);
	let mut out = row.clone();
	out.set("scale", Value::Num(scale * from / to));
	out
}

/// What the shot rigs read of the cast (use-shot-camera-tracks.js `buildSubjectState`'s `cast`): the characters as
/// the page holds them (`carried_over` the stage's `figureBody`), the objects, the timeline, and the take each
/// character plays (`clipOf`: the active character's `motion`, the others' `sessionMotion`, both installed from the
/// document's `motionTake`).
pub struct Cast<'a> {
	pub characters: Vec<Value>,
	pub objects: &'a [Value],
	pub frame_count: f64,
	pub takes: Vec<Option<crate::scene::character_playback::Take>>,
}

impl<'a> Cast<'a> {
	pub fn of(scene: &'a Value) -> Cast<'a> {
		let stored = scene.path(&["stage", "figureBody"]);
		let characters: Vec<Value> = scene.path(&["stage", "characters"]).and_then(Value::as_arr).unwrap_or(&[]).iter().map(|c| carried_over(c, stored)).collect();
		let objects = scene.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
		let frame_count = scene.path(&["shotDocument", "frameCount"]).and_then(Value::as_f64).unwrap_or(1.0);
		let takes = characters.iter().map(|c| c.get("motionTake").filter(|m| !m.is_null()).and_then(crate::scene::character_playback::compile_take_source)).collect();
		Cast { characters, objects, frame_count, takes }
	}

	fn take_of(&self, id: &str) -> Option<(&Value, Option<&crate::scene::character_playback::Take>)> {
		let i = self.characters.iter().position(|c| c.get("id").and_then(Value::as_str) == Some(id))?;
		Some((&self.characters[i], self.takes[i].as_ref()))
	}
}

fn num0(row: &Value, key: &str) -> f64 {
	match row.get(key) {
		None | Some(Value::Null) => 0.0,
		Some(v) => v.as_f64().unwrap_or(f64::NAN),
	}
}

/// camera-direction.js `castAimPoint(id, frame, cast)`: a character's chest where its take v3 hips (or its placement)
/// put it, an object's middle where its route (or placement) puts it.
pub fn cast_aim_point(id: &str, frame: f64, cast: &Cast) -> Option<[f64; 3]> {
	if let Some((character, take)) = cast.take_of(id) {
		let scale = body_scale(character);
		let yaw = num0(character, "rot") * DEG;
		let cx = character.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN);
		let cz = character.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN);
		if let Some(take) = take.filter(|t| !t.hips.is_empty()) {
			// motion3/take.js takeHips: the frame rounded and clamped
			let f = 0f64.max((take.frame_count as f64 - 1.0).min(cc_doc::math::round(frame)));
			let f = if f.is_nan() { 0 } else { f as usize } * 3;
			let (x, y, z) = (take.hips[f] as f64, take.hips[f + 1] as f64, take.hips[f + 2] as f64);
			let (c, s) = (cc_doc::math::cos(yaw), cc_doc::math::sin(yaw));
			return Some([cx + (x * c + z * s) * scale, num0(character, "y") + (y + HIPS_TO_CHEST) * scale, cz + (-x * s + z * c) * scale]);
		}
		let at = crate::scene::root_path::placement_at(character, frame);
		return Some([at.x, num0(character, "y") + CHEST * crate::camera::shot::SUBJECT_HEIGHT_M * scale, at.z]);
	}
	let object = cast.objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id))?;
	let height = object.get("height").and_then(Value::as_f64).unwrap_or(0.0) * object.get("scaleY").and_then(Value::as_f64).unwrap_or(1.0);
	match crate::scene::object_path::object_transform_at(object, frame, cast.frame_count) {
		Some(at) => Some([at.x, at.y + height / 2.0, at.z]),
		None => Some([object.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN), object.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN) + height / 2.0, object.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN)]),
	}
}

/// camera-direction.js `createShotSubjectSampler(cast)` for one named subject: `{ ...entry, ...placed, ...carried }`,
/// so x and z are the aim point's carried by the parent (object-travel.js `carriedPointAt`, no take tracks), y the
/// row's `y ?? 0` carried, rot the placement's.
pub fn subject_at(row: &Value, frame: f64, cast: &Cast) -> super::shot_camera::Placed {
	let id = row.get("id").and_then(Value::as_str).unwrap_or("");
	let placed = crate::scene::root_path::placement_at(row, frame);
	let point = cast_aim_point(id, frame, cast).unwrap_or([placed.x, 0.0, placed.z]);
	let mut at = [point[0], num0(row, "y"), point[2]];
	if let Some(parent) = row.get("parent").and_then(Value::as_str) {
		let none = crate::scene::object_travel::Tracks(&[]);
		if let Some(m) = crate::scene::object_travel::scene_object_carry_matrix_at(cast.objects, parent, frame, &none, cast.frame_count) {
			at = crate::scene::three_object::apply_m4(at, &m);
		}
	}
	super::shot_camera::Placed { x: at[0], y: at[1], z: at[2], rot: placed.rot }
}

/// The shot rigs' envelope at playback (App.jsx `playbackScene`: `cameraAnchorTrack` from `useShotSubjects`, the
/// follow and rail samples from `useShotCameraTracks`): the cast where its takes, placements, routes and carries put
/// it at each frame. MoveRig and FollowCamRig sample it at the playhead; a follow or aimless rail camera keeps the
/// subjects' posed bodies in the picture (`bodyAt`: `shot_subject_bodies`, the shipped rigs only).
pub fn playback_shot_scene(scene: &Value) -> super::shot_camera::ShotScene {
	use super::camera_move::Framing;
	use super::shot_camera::{active_character, filmback_of, static_anchor_track, ShotScene};
	let cast = Cast::of(scene);
	let place = |row: &Value, frame: f64| subject_at(row, frame, &cast);
	let track = static_anchor_track(scene, &place);
	let sd = scene.get("shotDocument").unwrap_or(&Value::Null);
	let shots = sd.get("shots").and_then(Value::as_arr).unwrap_or(&[]);
	let camera_track = if shots.iter().all(|s| s.path(&["camera", "mode"]).and_then(Value::as_str).is_none_or(|m| m == "keys")) {
		// every shot keys its camera: buildShotCameraTracks answers nothing but empty frames
		vec![None; track.len()]
	} else {
		let active = cast.characters.first().and_then(|c| c.get("id")).and_then(Value::as_str);
		let yaw_deg_of = |shot: &Value| -> f64 {
			// subjectsCenter(state.at(shot, shot.startFrame)).rot
			let start = shot.get("startFrame").and_then(Value::as_f64).unwrap_or(0.0);
			let subjects = super::framing::shot_subjects(Some(shot), &cast.characters, active, cast.objects);
			subjects.first().map_or(0.0, |c| place(c, start).rot)
		};
		let aim_at = |id: &str, frame: f64| cast_aim_point(id, frame, &cast);
		let body_at = |frame: f64| shot_subject_bodies(frame, &cast, shots, active);
		let inputs = super::camera_direction::TrackInputs { subject_track: &track, fps: 24.0, yaw_deg_of: &yaw_deg_of, aim_at: &aim_at, filmback: filmback_of(scene), body_at: &body_at, fov_deg: 45.0 };
		super::camera_direction::build_shot_camera_tracks(shots, &inputs)
			.into_iter()
			.map(|s| s.map(|s| Framing { pos: s.pos, yaw: s.yaw, pitch: s.pitch, fov_deg: s.fov_deg.unwrap_or(f64::NAN), roll_deg: s.roll_deg, focal_mm: None, sensor_id: None }))
			.collect()
	};
	let anchor = active_character(scene).map(|c| (c.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN), c.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN)));
	ShotScene {
		frame_count: sd.get("frameCount").and_then(Value::as_f64),
		shots: shots.to_vec(),
		anchor,
		anchor_track: Some(track.iter().map(|p| p.map(|p| (p[0], p[2]))).collect()),
		camera_track: Some(camera_track),
		fov_deg: None,
		filmback: filmback_of(scene),
	}
}

/// motion3/rigs/index.js `skeletonFor(model)` for the shipped rigs (compiler/skeleton.js `createSkeleton`: the
/// joints' parents and their rest offsets in metres); None for any other model (a rig registered at run time,
/// `registerRig`, lives in the page's motion engine). The shipped rigs carry no tips, so no markers are added.
struct Skeleton {
	parent: Vec<i64>,
	children: Vec<Vec<usize>>,
	rest_local_pos: Vec<[f64; 3]>,
	hips: usize,
}

fn skeleton_json(model: &str) -> Option<&'static str> {
	match model {
		"x-bot-tpose" => Some(include_str!("../../../../../../src/motion3/rigs/x-bot-tpose.json")),
		"y-bot-tpose" => Some(include_str!("../../../../../../src/motion3/rigs/y-bot-tpose.json")),
		_ => None,
	}
}

fn skeleton_for(model: &str) -> Option<&'static Skeleton> {
	use std::collections::BTreeMap;
	use std::sync::{Mutex, OnceLock};
	static CACHE: OnceLock<Mutex<BTreeMap<String, Option<&'static Skeleton>>>> = OnceLock::new();
	let cache = CACHE.get_or_init(|| Mutex::new(BTreeMap::new()));
	let mut cache = cache.lock().ok()?;
	if let Some(found) = cache.get(model) {
		return *found;
	}
	let made = skeleton_json(model).and_then(|text| cc_doc::json::parse(text).ok()).and_then(|rig| {
		let bones = rig.get("bones").and_then(Value::as_arr)?;
		let parent: Vec<i64> = bones.iter().map(|b| b.get("parent").and_then(Value::as_f64).unwrap_or(-1.0) as i64).collect();
		let mut children = vec![Vec::new(); bones.len()];
		for (i, p) in parent.iter().enumerate() {
			if *p >= 0 {
				children[*p as usize].push(i);
			}
		}
		let rest_local_pos = bones.iter().map(|b| {
			let l = b.get("localPos").and_then(Value::as_arr).unwrap_or(&[]);
			[0, 1, 2].map(|k| l.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN) * 0.01)
		}).collect();
		let hips = bones.iter().position(|b| b.get("name").and_then(Value::as_str) == Some("Hips"))?;
		Some(&*Box::leak(Box::new(Skeleton { parent, children, rest_local_pos, hips })))
	});
	cache.insert(model.to_string(), made);
	made
}

/// compiler/math.js `matFromQuat`.
fn mat_from_quat([x, y, z, w]: [f64; 4]) -> [[f64; 3]; 3] {
	[
		[1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
		[2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
		[2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
	]
}

fn mat_mul(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
	let mut c = [[0.0; 3]; 3];
	for i in 0..3 {
		for j in 0..3 {
			c[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
		}
	}
	c
}

fn mat_apply(r: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
	[r[0][0] * v[0] + r[0][1] * v[1] + r[0][2] * v[2], r[1][0] * v[0] + r[1][1] * v[1] + r[1][2] * v[2], r[2][0] * v[0] + r[2][1] * v[1] + r[2][2] * v[2]]
}

/// camera-direction.js `castBodyPoints(id, frame, cast)`: a character's joints posed by its take v3 at the frame
/// (compiler/skeleton.js `fk` from the take's local quaternions and hips) and placed where the character stands;
/// None without a take v3 or a shipped skeleton of the take's bone count.
pub fn cast_body_points(id: &str, frame: f64, cast: &Cast) -> Option<Vec<[f64; 3]>> {
	let (character, take) = cast.take_of(id)?;
	let take = take.filter(|t| !t.hips.is_empty() && !t.rot.is_empty())?;
	let sk = skeleton_for(&take.rig)?;
	let b = take.bones.len();
	if sk.parent.len() != b {
		return None;
	}
	let f = 0f64.max((take.frame_count as f64 - 1.0).min(cc_doc::math::round(frame)));
	let f = if f.is_nan() { 0 } else { f as usize };
	let hips = [take.hips[f * 3] as f64, take.hips[f * 3 + 1] as f64, take.hips[f * 3 + 2] as f64];
	let quat = |j: usize| {
		let i = (f * b + j) * 4;
		[take.rot[i] as f64, take.rot[i + 1] as f64, take.rot[i + 2] as f64, take.rot[i + 3] as f64]
	};
	// fk: the Hips subtree, parents before children
	let mut p: Vec<Option<[f64; 3]>> = vec![None; b];
	let mut r: Vec<[[f64; 3]; 3]> = vec![[[0.0; 3]; 3]; b];
	let mut stack = vec![sk.hips];
	while let Some(j) = stack.pop() {
		let local = mat_from_quat(quat(j));
		match usize::try_from(sk.parent[j]).ok().filter(|_| j != sk.hips) {
			None => {
				r[j] = local;
				p[j] = Some(hips);
			}
			Some(parent) => {
				r[j] = mat_mul(&r[parent], &local);
				let offset = mat_apply(&r[parent], sk.rest_local_pos[j]);
				let at = p[parent].unwrap_or([f64::NAN; 3]);
				p[j] = Some([at[0] + offset[0], at[1] + offset[1], at[2] + offset[2]]);
			}
		}
		stack.extend(sk.children[j].iter().rev());
	}
	let scale = body_scale(character);
	let yaw = num0(character, "rot") * DEG;
	let (c, s) = (cc_doc::math::cos(yaw), cc_doc::math::sin(yaw));
	let cx = character.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN);
	let cz = character.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN);
	let y0 = num0(character, "y");
	Some(p.into_iter().flatten().map(|[x, y, z]| [cx + (x * c + z * s) * scale, y0 + y * scale, cz + (-x * s + z * c) * scale]).collect())
}

/// camera-direction.js `createShotSubjectBodies(cast)` at one frame: the posed joints of every named subject of the
/// frame's shot, each carried by its parent object as its point on the subject track is; None when a subject has no
/// take v3 body (or the shot names none).
pub fn shot_subject_bodies(frame: f64, cast: &Cast, shots: &[Value], active: Option<&str>) -> Option<Vec<[f64; 3]>> {
	let shot = super::cuts::shot_at_frame(shots, frame);
	let subjects = super::framing::shot_subjects(shot, &cast.characters, active, cast.objects);
	if subjects.is_empty() {
		return None;
	}
	let mut all = Vec::new();
	for entry in subjects {
		let id = entry.get("id").and_then(Value::as_str).unwrap_or("");
		let points = cast_body_points(id, frame, cast)?;
		let carry = entry.get("parent").and_then(Value::as_str).and_then(|parent| {
			let none = crate::scene::object_travel::Tracks(&[]);
			crate::scene::object_travel::scene_object_carry_matrix_at(cast.objects, parent, frame, &none, cast.frame_count)
		});
		match carry {
			Some(e) => all.extend(points.into_iter().map(|[x, y, z]| [e[0] * x + e[4] * y + e[8] * z + e[12], e[1] * x + e[5] * y + e[9] * z + e[13], e[2] * x + e[6] * y + e[10] * z + e[14]])),
			None => all.extend(points),
		}
	}
	Some(all)
}

#[cfg(test)]
mod tests {
	use super::*;

	/// stage-startup-defaults.js `editorFrameForSubject` (deleted with its last caller, lane tr-stage): the distance is
	/// 3.5 m over the scale, clamped to 2.8 .. 4.8, the eye 0.62, 0.34 and 0.78 of it off a target 1.05 m up.
	#[test]
	fn editor_frame_as_the_js() {
		let subject = Value::obj(vec![("x", Value::Num(2.0)), ("z", Value::Num(-1.0))]);
		let close = |a: Vector3, b: [f64; 3]| (a.x - b[0]).abs() < 1e-12 && (a.y - b[1]).abs() < 1e-12 && (a.z - b[2]).abs() < 1e-12;
		for (scale, d) in [(1.0, 3.5), (0.5, 4.8), (2.0, 2.8), (0.0, 3.5), (f64::NAN, 3.5)] {
			let (target, position) = editor_frame_for_subject(Some((&subject, scale)));
			assert!(close(target, [2.0, 1.05, -1.0]));
			assert!(close(position, [2.0 + d * 0.62, 1.05 + d * 0.34, -1.0 + d * 0.78]), "scale {scale}: {position:?}");
		}
		let (target, position) = editor_frame_for_subject(None);
		assert!(close(target, [0.0, 1.05, 0.0]) && close(position, [3.5 * 0.62, 1.05 + 3.5 * 0.34, 3.5 * 0.78]));
	}
}
