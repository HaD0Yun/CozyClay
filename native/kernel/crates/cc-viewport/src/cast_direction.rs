//! Port of `src/camera-direction.js` (95 lines at 29716da3), lane cast-fix: the cast readers the page's playback,
//! export and the agent's receipts ask of the session's cast, one synchronous JSON call each (the page's glue is
//! `src/kernel/camera-cast.js`). The follow and rail cameras of every shot (`buildShotCameraTracks`), `cameraKeyStops`
//! and `cameraKeyWarnings` were already the kernel's (cc-view camera_direction.rs, `view.camera`).
//!
//! cc-view's `camera/stage_canvas_rigs.rs` answers `castAimPoint` and `castBodyPoints` for the takes a saved scene
//! carries (the kernel arm). The page's cast plays the session's takes (`clipOf`: the active character's `motion`, the
//! others' `sessionMotion`, a target's motion), which no document holds, and a take may be posed on a rig the page
//! registered (an imported character): so the page hands its takes here once each, by key, and its cast by key, and
//! the readers run over them with the registered rigs (cc-pose's `skeletonFor`, `rig.rs` `points`).
//!
//! - `castDir.take` { key, take: { frameCount, rig, bones (the count), hips, rot, root: { frames, rootPos, anchorFrame,
//!   rotationDeg, anchorX, anchorZ } } }: keeps a take (the last `KEPT_TAKES`).
//! - `castDir.open` { key, cast: { characters, objects, shots, frameCount, fps, activeId, takes: { id: take key | null } } }:
//!   keeps a cast (the last `KEPT_CASTS`). The characters are what root-path.js and the hidden test read of a row.
//! - `castDir.aimPoint` { cast, id, frame }: `castAimPoint` ({ x, y, z } or null).
//! - `castDir.bodyPoints` { cast, id, frame }: `castBodyPoints` ([[x, y, z]...] or null).
//! - `castDir.subjects` { cast, shot, frame }: `createShotSubjectSampler(cast)(shot, frame)` as `[{ id, placed, carried }]`:
//!   `placed` the fields placementAt answers over the row (null: the row itself), `carried` the aim point carried by
//!   the parent; the page's glue spreads them over its own row (`{ ...entry, ...placed, ...carried }`).
//! - `castDir.bodies` { cast, frame }: `createShotSubjectBodies(cast)(frame)`.
//! - `castDir.track` { cast }: `shotSubjectTrack(cast)` ({ x, y, z, rot } or null a frame).
//! - `castDir.follow` { cast, track, id }: `followSubjectTrack(track, id, cast)` (null: the track as given).
//!
//! A key that is not kept answers the error `$take <key>` or `$cast <key>`; the glue keeps it again and asks once more.
use cc_doc::json::Value;
use cc_doc::math;
use cc_view::camera::cuts::shot_at_frame;
use cc_view::camera::framing::{body_scale, shot_subjects};
use cc_view::camera::shot::SUBJECT_HEIGHT_M;
use cc_view::scene::js::to_number;
use cc_view::scene::object_travel_page::{self as travel, PageTake};
use std::cell::RefCell;
use std::rc::Rc;

pub const METHODS: [&str; 8] = ["castDir.take", "castDir.open", "castDir.aimPoint", "castDir.bodyPoints", "castDir.subjects", "castDir.bodies", "castDir.track", "castDir.follow"];

/// How many takes and casts are kept at once (a cast per memoised camera state, a take per character playing one).
const KEPT_TAKES: usize = 48;
const KEPT_CASTS: usize = 16;

const DEG: f64 = math::PI / 180.0;
/// camera-direction.js `CHEST`, `HIPS_TO_CHEST`: where a character's aim sits on its body.
const CHEST: f64 = 0.75;
const HIPS_TO_CHEST: f64 = 0.35;

/// What the readers use of a take: its frames, rig, bone count, hips and turns, and the root channel of a clip
/// without hips (sample-at.js `rootAt`).
pub struct Take {
	pub frame_count: f64,
	pub rig: Option<String>,
	pub bones: Option<usize>,
	pub hips: Option<Vec<f64>>,
	pub rot: Option<Vec<f64>>,
	pub root: Value,
}

/// What the readers use of a cast (camera-direction.js's `cast`).
pub struct Cast {
	pub characters: Vec<Value>,
	pub objects: Vec<Value>,
	pub shots: Vec<Value>,
	pub frame_count: f64,
	pub fps: f64,
	pub active: Option<String>,
	/// Each character's take key (`clipOf(character)`), None where it plays none.
	pub takes: Vec<(String, Option<String>)>,
}

thread_local! {
	static TAKES: RefCell<Vec<(String, Rc<Take>)>> = const { RefCell::new(Vec::new()) };
	static CASTS: RefCell<Vec<(String, Rc<Cast>)>> = const { RefCell::new(Vec::new()) };
}

fn numbers(v: Option<&Value>) -> Option<Vec<f64>> {
	match v {
		Some(Value::Arr(a)) => Some(a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()),
		_ => None,
	}
}

fn opt_num(v: Option<&Value>) -> f64 {
	v.filter(|v| !v.is_null()).map(to_number).unwrap_or(f64::NAN)
}

impl Take {
	pub fn from_value(v: &Value) -> Take {
		Take {
			frame_count: opt_num(v.get("frameCount")),
			rig: v.get("rig").and_then(Value::as_str).map(str::to_string),
			bones: v.get("bones").and_then(Value::as_f64).map(|n| n as usize),
			hips: numbers(v.get("hips")),
			rot: numbers(v.get("rot")),
			root: v.get("root").cloned().unwrap_or(Value::Null),
		}
	}
}

impl Cast {
	pub fn from_value(v: &Value) -> Cast {
		let list = |k: &str| v.get(k).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
		let takes = match v.get("takes") {
			Some(Value::Obj(f)) => f.iter().map(|(id, key)| (id.clone(), key.as_str().map(str::to_string))).collect(),
			_ => Vec::new(),
		};
		Cast {
			characters: list("characters"),
			objects: list("objects"),
			shots: list("shots"),
			frame_count: opt_num(v.get("frameCount")),
			fps: opt_num(v.get("fps")),
			active: v.get("activeId").and_then(Value::as_str).map(str::to_string),
			takes,
		}
	}

	fn character(&self, id: &str) -> Option<&Value> {
		self.characters.iter().find(|c| c.get("id").and_then(Value::as_str) == Some(id))
	}

	/// `clipOf(character)`: the take the character plays, Err when its key is not kept.
	fn clip_of(&self, id: &str) -> Result<Option<Rc<Take>>, String> {
		let Some(Some(key)) = self.takes.iter().find(|(k, _)| k == id).map(|(_, t)| t.clone()) else { return Ok(None) };
		TAKES.with(|t| t.borrow().iter().find(|(k, _)| *k == key).map(|(_, x)| x.clone())).map(Some).ok_or_else(|| format!("$take {key}"))
	}

	/// The take `{ frameCount, fps }` the object readers read (no object tracks).
	fn page_take(&self) -> PageTake {
		PageTake { frame_count: self.frame_count, fps: self.fps, tracks: Vec::new() }
	}
}

/// Keeps `value` under `key` in `list`, the oldest let go past `kept`.
fn keep<T>(list: &mut Vec<(String, Rc<T>)>, key: String, value: T, kept: usize) {
	list.retain(|(k, _)| *k != key);
	list.push((key, Rc::new(value)));
	while list.len() > kept {
		list.remove(0);
	}
}

fn cast_of(params: &Value) -> Result<Rc<Cast>, String> {
	let key = params.get("cast").and_then(Value::as_str).ok_or("cast must be a cast key (castDir.open)")?;
	CASTS.with(|c| c.borrow().iter().find(|(k, _)| k == key).map(|(_, x)| x.clone())).ok_or_else(|| format!("$cast {key}"))
}

/// `value ?? 0` of a row's field, as a number.
fn num0(row: &Value, key: &str) -> f64 {
	match row.get(key) {
		None | Some(Value::Null) => 0.0,
		Some(v) => to_number(v),
	}
}
/// A row's field as a number (`undefined` is NaN).
fn num(row: &Value, key: &str) -> f64 {
	opt_num(row.get(key))
}

/// motion3/take.js `takeHips(take, f)`: the hips at the take's nearest frame, clamped.
fn take_hips(take: &Take, hips: &[f64], f: f64) -> [f64; 3] {
	let at = 0f64.max((take.frame_count - 1.0).min(math::round(f)));
	if at.is_nan() {
		return [f64::NAN; 3];
	}
	let ff = at as usize * 3;
	[0, 1, 2].map(|k| hips.get(ff + k).copied().unwrap_or(f64::NAN))
}

/// camera-kernel.js `placed(character)`: what root-path.js reads of a character.
fn placed_row(character: &Value) -> Value {
	let mut out: Vec<(String, Value)> = Vec::new();
	for k in ["x", "y", "z", "rot", "posture", "model", "scale"] {
		if let Some(v) = character.get(k) {
			out.push((k.to_string(), v.clone()));
		}
	}
	if let Some(w) = character.get("layer").and_then(|l| l.get("waypoints")).filter(|w| !matches!(w, Value::Null | Value::Bool(false))) {
		out.push(("layer".into(), Value::obj(vec![("waypoints", w.clone())])));
	}
	if let Some(v) = character.get("placementKeys") {
		out.push(("placementKeys".into(), v.clone()));
	}
	Value::Obj(out)
}

/// camera-kernel.js `placementAt(character, frame, { takeRoot })` as the fields it sets over the row: None when the
/// character itself is the placement. A whole placement's `pose` is the caller's own (it is left out here).
fn placement_fields(character: &Value, frame: f64, take_root: Value) -> Result<Option<Vec<(String, Value)>>, String> {
	let answer = cc_view::camera::tr_camera::answer("placementAt", &[placed_row(character), Value::Num(frame), take_root]).unwrap_or(Ok(Value::Null))?;
	Ok(match answer {
		Value::Null => None,
		Value::Obj(fields) => match fields.iter().find(|(k, _)| k == "$merge") {
			Some((_, Value::Obj(merge))) => Some(merge.clone()),
			_ => Some(fields.into_iter().filter(|(k, _)| k != "pose").collect()),
		},
		_ => None,
	})
}

/// `{ ...row, ...fields }`.
fn spread(row: &Value, fields: &[(String, Value)]) -> Value {
	let mut out = row.clone();
	for (k, v) in fields {
		out.set(k, v.clone());
	}
	out
}

/// camera-direction.js `castAimPoint(id, frame, cast)`: a character's chest where its take (or placement) puts it, an
/// object's middle where its route (or placement) puts it; None for an id the cast does not have.
pub fn cast_aim_point(id: &str, frame: f64, cast: &Cast) -> Result<Option<[f64; 3]>, String> {
	if let Some(character) = cast.character(id) {
		let clip = cast.clip_of(id)?;
		let scale = body_scale(character);
		let yaw = num0(character, "rot") * DEG;
		// a take v3 moves the hips in the character's placement frame, not its root
		if let Some((take, hips)) = clip.as_ref().and_then(|c| c.hips.as_ref().map(|h| (c, h))) {
			let [x, y, z] = take_hips(take, hips, frame);
			let (c, s) = (math::cos(yaw), math::sin(yaw));
			return Ok(Some([num(character, "x") + (x * c + z * s) * scale, num0(character, "y") + (y + HIPS_TO_CHEST) * scale, num(character, "z") + (-x * s + z * c) * scale]));
		}
		// sampleAt({ frameCount: clip.frames, motion: clip }, null, frame).subject: the clip's root channel
		let take_root = match &clip {
			Some(c) => {
				let scene = Value::obj(vec![("frameCount", c.root.get("frames").cloned().unwrap_or(Value::Null)), ("motion", c.root.clone())]);
				match cc_view::scene::sample_at::sample_at(&scene, None, frame, &|_, _, _, _| None).subject {
					Some((x, z)) => Value::obj(vec![("x", Value::Num(x)), ("z", Value::Num(z))]),
					None => Value::Null,
				}
			}
			None => Value::Null,
		};
		let at = match placement_fields(character, frame, take_root)? {
			Some(fields) => spread(character, &fields),
			None => character.clone(),
		};
		return Ok(Some([num(&at, "x"), num0(character, "y") + CHEST * SUBJECT_HEIGHT_M * scale, num(&at, "z")]));
	}
	let Some(object) = cast.objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id)) else { return Ok(None) };
	let height = num0(object, "height") * object.get("scaleY").filter(|v| !v.is_null()).map(to_number).unwrap_or(1.0);
	Ok(Some(match cc_view::scene::object_path::object_transform_at_fps(object, frame, cast.frame_count, cast.fps) {
		Some(at) => [at.x, at.y + height / 2.0, at.z],
		None => [num(object, "x"), num(object, "y") + height / 2.0, num(object, "z")],
	}))
}

/// camera-direction.js `castBodyPoints(id, frame, cast)`: a character's joints posed by its take v3 at the frame and
/// placed where the character stands; None without a take v3 or a skeleton of the take's bone count.
pub fn cast_body_points(id: &str, frame: f64, cast: &Cast) -> Result<Option<Vec<[f64; 3]>>, String> {
	let Some(character) = cast.character(id) else { return Ok(None) };
	let Some(clip) = cast.clip_of(id)? else { return Ok(None) };
	let (Some(hips), Some(rot), Some(b)) = (clip.hips.as_ref(), clip.rot.as_ref(), clip.bones) else { return Ok(None) };
	// skeletonFor(clip.rig ?? character.model)
	let Some(model) = clip.rig.clone().or_else(|| character.get("model").and_then(Value::as_str).map(str::to_string)) else { return Ok(None) };
	let Some(sk) = cc_pose::m::motion3_rigs_index::skeleton_for_typed(&model) else { return Ok(None) };
	if sk.names.len() != b {
		return Ok(None);
	}
	let f = 0f64.max((clip.frame_count - 1.0).min(math::round(frame)));
	let f = if f.is_nan() { 0 } else { f as usize };
	let quats: Vec<f64> = (0..b).flat_map(|j| (0..4).map(move |k| (f * b + j) * 4 + k)).map(|i| rot.get(i).copied().unwrap_or(f64::NAN)).collect();
	let at = take_hips(&clip, hips, f as f64);
	let out = crate::rig::points(&model, &quats, &at);
	let scale = body_scale(character);
	let yaw = num0(character, "rot") * DEG;
	let (c, s) = (math::cos(yaw), math::sin(yaw));
	let (cx, cy, cz) = (num(character, "x"), num0(character, "y"), num(character, "z"));
	Ok(Some(out.chunks_exact(4).filter(|p| p[0] == 1.0).map(|p| [cx + (p[1] * c + p[3] * s) * scale, cy + p[2] * scale, cz + (-p[1] * s + p[3] * c) * scale]).collect()))
}

/// One named subject of `createShotSubjectSampler(cast)(shot, frame)`: the fields placementAt sets over the row (None:
/// the row itself) and the aim point carried by the parent.
pub struct Subject {
	pub id: String,
	pub placed: Option<Vec<(String, Value)>>,
	pub carried: Value,
}

/// camera-direction.js `createShotSubjectSampler(cast)(shot, frame)`.
pub fn shot_subjects_at(shot: Option<&Value>, frame: f64, cast: &Cast) -> Result<Vec<(Value, Subject)>, String> {
	let mut out = Vec::new();
	for entry in shot_subjects(shot, &cast.characters, cast.active.as_deref(), &cast.objects) {
		let id = entry.get("id").and_then(Value::as_str).unwrap_or("").to_string();
		let point = cast_aim_point(&id, frame, cast)?.unwrap_or([f64::NAN; 3]);
		let placed = placement_fields(entry, frame, Value::Null)?;
		let given = Value::obj(vec![("x", Value::Num(point[0])), ("y", Value::Num(num0(entry, "y"))), ("z", Value::Num(point[2]))]);
		let parent = entry.get("parent").and_then(Value::as_str);
		let carried = travel::carried_point_at(&cast.objects, parent, &given, frame, &cast.page_take()).unwrap_or(given);
		out.push((entry.clone(), Subject { id, placed, carried }));
	}
	Ok(out)
}

/// `{ ...entry, ...placed, ...carried }`.
fn merged(entry: &Value, s: &Subject) -> Value {
	let mut out = match &s.placed {
		Some(fields) => spread(entry, fields),
		None => entry.clone(),
	};
	if let Value::Obj(fields) = &s.carried {
		for (k, v) in fields {
			out.set(k, v.clone());
		}
	}
	out
}

/// shot-subjects.js `subjectsCenter(subjects)`.
fn subjects_center(subjects: &[Value]) -> Option<[f64; 4]> {
	let first = subjects.first()?;
	let n = subjects.len() as f64;
	let mean = |k: &str| subjects.iter().map(|e| num0(e, k)).sum::<f64>() / n;
	Some([mean("x"), mean("y"), mean("z"), num0(first, "rot")])
}

/// camera-direction.js `createShotSubjectBodies(cast)(frame)`: the posed joints of every named subject of the frame's
/// shot, each carried by its parent as its point on the subject track is; None when one has no take v3 body.
pub fn shot_subject_bodies(frame: f64, cast: &Cast) -> Result<Option<Vec<[f64; 3]>>, String> {
	let shot = shot_at_frame(&cast.shots, frame);
	let subjects = shot_subjects(shot, &cast.characters, cast.active.as_deref(), &cast.objects);
	if subjects.is_empty() {
		return Ok(None);
	}
	let mut all = Vec::new();
	for entry in subjects {
		let id = entry.get("id").and_then(Value::as_str).unwrap_or("");
		let Some(points) = cast_body_points(id, frame, cast)? else { return Ok(None) };
		let carry = entry.get("parent").and_then(Value::as_str).filter(|p| !p.is_empty()).and_then(|parent| travel::scene_object_carry_matrix_at(&cast.objects, parent, frame, &cast.page_take()));
		match carry {
			Some(e) => all.extend(points.into_iter().map(|[x, y, z]| [e[0] * x + e[4] * y + e[8] * z + e[12], e[1] * x + e[5] * y + e[9] * z + e[13], e[2] * x + e[6] * y + e[10] * z + e[14]])),
			None => all.extend(points),
		}
	}
	Ok(Some(all))
}

/// camera-direction.js `shotSubjectTrack(cast)`: a camera anchor for each frame; None where no named visible target.
pub fn shot_subject_track(cast: &Cast) -> Result<Vec<Option<[f64; 4]>>, String> {
	// Array.from({ length: Math.max(1, cast.frameCount) })
	let length = 1f64.max(cast.frame_count);
	let length = if length.is_nan() { 0 } else { math::floor(length) as usize };
	(0..length)
		.map(|frame| {
			let f = frame as f64;
			let subjects: Vec<Value> = shot_subjects_at(shot_at_frame(&cast.shots, f), f, cast)?.iter().map(|(e, s)| merged(e, s)).collect();
			Ok(subjects_center(&subjects))
		})
		.collect()
}

/// camera-direction.js `followSubjectTrack(subjectTrack, subjectId, cast)`: None when the track stays as given.
pub fn follow_subject_track(track: Option<&[Value]>, id: &str, cast: &Cast) -> Result<Option<Vec<Value>>, String> {
	let Some(track) = track else { return Ok(None) };
	if cast.character(id).is_none() || cast.clip_of(id)?.is_none_or(|c| c.hips.is_none()) {
		return Ok(None);
	}
	track.iter().enumerate().map(|(frame, point)| Ok(cast_aim_point(id, frame as f64, cast)?.map(point_value).unwrap_or_else(|| point.clone()))).collect::<Result<Vec<_>, String>>().map(Some)
}

fn point_value(p: [f64; 3]) -> Value {
	Value::obj(vec![("x", Value::Num(p[0])), ("y", Value::Num(p[1])), ("z", Value::Num(p[2]))])
}
fn points_value(points: Vec<[f64; 3]>) -> Value {
	Value::Arr(points.into_iter().map(|p| Value::Arr(p.iter().map(|x| Value::Num(*x)).collect())).collect())
}

/// One `castDir.*` request, answered as the result value.
pub fn call(method: &str, params: &Value) -> Result<Value, String> {
	let frame = || opt_num(params.get("frame"));
	let id = || params.get("id").and_then(Value::as_str).unwrap_or("").to_string();
	match method {
		"castDir.take" => {
			let key = params.get("key").and_then(Value::as_str).ok_or("key must be a string")?.to_string();
			let take = Take::from_value(params.get("take").unwrap_or(&Value::Null));
			TAKES.with(|t| keep(&mut t.borrow_mut(), key, take, KEPT_TAKES));
			Ok(Value::Bool(true))
		}
		"castDir.open" => {
			let key = params.get("key").and_then(Value::as_str).ok_or("key must be a string")?.to_string();
			let cast = Cast::from_value(params.get("cast").unwrap_or(&Value::Null));
			CASTS.with(|c| keep(&mut c.borrow_mut(), key, cast, KEPT_CASTS));
			Ok(Value::Bool(true))
		}
		"castDir.aimPoint" => Ok(cast_aim_point(&id(), frame(), &*cast_of(params)?)?.map(point_value).unwrap_or(Value::Null)),
		"castDir.bodyPoints" => Ok(cast_body_points(&id(), frame(), &*cast_of(params)?)?.map(points_value).unwrap_or(Value::Null)),
		"castDir.subjects" => {
			let cast = cast_of(params)?;
			let shot = params.get("shot").filter(|s| !s.is_null());
			let list = shot_subjects_at(shot, frame(), &cast)?;
			Ok(Value::Arr(
				list.into_iter()
					.map(|(_, s)| Value::obj(vec![("id", Value::Str(s.id)), ("placed", s.placed.map(Value::Obj).unwrap_or(Value::Null)), ("carried", s.carried)]))
					.collect(),
			))
		}
		"castDir.bodies" => Ok(shot_subject_bodies(frame(), &*cast_of(params)?)?.map(points_value).unwrap_or(Value::Null)),
		"castDir.track" => Ok(Value::Arr(
			shot_subject_track(&*cast_of(params)?)?
				.into_iter()
				.map(|c| c.map(|[x, y, z, rot]| Value::obj(vec![("x", Value::Num(x)), ("y", Value::Num(y)), ("z", Value::Num(z)), ("rot", Value::Num(rot))])).unwrap_or(Value::Null))
				.collect(),
		)),
		"castDir.follow" => {
			let cast = cast_of(params)?;
			Ok(follow_subject_track(params.get("track").and_then(Value::as_arr), &id(), &cast)?.map(Value::Arr).unwrap_or(Value::Null))
		}
		_ => Err(format!("unknown method {method}")),
	}
}

#[cfg(test)]
mod tests {
	//! From camera-direction.js's own behaviour, worked by hand from its formulas.
	use super::*;
	use cc_doc::json::parse;

	fn ask(method: &str, params: &str) -> Result<Value, String> {
		call(method, &parse(params).unwrap())
	}
	fn close(a: f64, b: f64) -> bool {
		(a - b).abs() < 1e-9
	}

	/// A take v3 aims at the hips turned by the character's yaw, 0.35 above them, scaled by its body; the frame is
	/// rounded and clamped to the take.
	#[test]
	fn aim_point_follows_the_take_hips() {
		ask("castDir.take", r#"{"key":"t1","take":{"frameCount":2,"rig":"y-bot-tpose","bones":null,"hips":[0,1,0,1,1,2],"rot":null,"root":{}}}"#).unwrap();
		ask("castDir.open", r#"{"key":"c1","cast":{"characters":[{"id":"a","x":10,"z":5,"rot":90,"model":"y-bot-tpose"}],"objects":[],"shots":[],"frameCount":2,"fps":24,"activeId":"a","takes":{"a":"t1"}}}"#).unwrap();
		let p = ask("castDir.aimPoint", r#"{"cast":"c1","id":"a","frame":7}"#).unwrap();
		// frame 7 -> 1: hips (1, 1, 2); yaw 90: x' = x cos + z sin = 2, z' = -x sin + z cos = -1
		assert!(close(p.get("x").unwrap().as_f64().unwrap(), 12.0), "{p:?}");
		assert!(close(p.get("y").unwrap().as_f64().unwrap(), 1.35));
		assert!(close(p.get("z").unwrap().as_f64().unwrap(), 4.0));
	}

	/// Without a take a character aims at 0.75 of the 1.8 m figure where it stands; an object at its middle.
	#[test]
	fn aim_point_without_a_take_and_of_an_object() {
		ask("castDir.open", r#"{"key":"c2","cast":{"characters":[{"id":"a","x":1,"y":0.5,"z":2,"model":"y-bot-tpose"}],"objects":[{"id":"o","x":3,"y":1,"z":4,"height":2,"scaleY":3}],"shots":[],"frameCount":10,"fps":24,"activeId":"a","takes":{}}}"#).unwrap();
		let p = ask("castDir.aimPoint", r#"{"cast":"c2","id":"a","frame":3}"#).unwrap();
		assert_eq!((p.get("x").unwrap().as_f64(), p.get("z").unwrap().as_f64()), (Some(1.0), Some(2.0)));
		assert!(close(p.get("y").unwrap().as_f64().unwrap(), 0.5 + 0.75 * 1.8));
		let o = ask("castDir.aimPoint", r#"{"cast":"c2","id":"o","frame":3}"#).unwrap();
		assert!(close(o.get("y").unwrap().as_f64().unwrap(), 4.0));
		assert!(ask("castDir.aimPoint", r#"{"cast":"c2","id":"none","frame":3}"#).unwrap().is_null());
	}

	/// A key the module let go of answers `$cast` / `$take`, for the glue to keep it again.
	#[test]
	fn unknown_keys_ask_to_be_kept_again() {
		assert_eq!(ask("castDir.aimPoint", r#"{"cast":"missing","id":"a","frame":0}"#), Err("$cast missing".to_string()));
		ask("castDir.open", r#"{"key":"c3","cast":{"characters":[{"id":"a","x":0,"z":0}],"objects":[],"shots":[],"frameCount":1,"fps":24,"takes":{"a":"gone"}}}"#).unwrap();
		assert_eq!(ask("castDir.aimPoint", r#"{"cast":"c3","id":"a","frame":0}"#), Err("$take gone".to_string()));
	}

	/// The subject track is the mean of the active character's point a frame (no shot names anyone), its rot the
	/// first subject's; with no visible subject the frame has none.
	#[test]
	fn subject_track_and_sampler() {
		ask("castDir.open", r#"{"key":"c4","cast":{"characters":[{"id":"a","x":2,"z":-1,"rot":30,"model":"y-bot-tpose"},{"id":"b","x":5,"z":5,"hidden":true}],"objects":[],"shots":[],"frameCount":3,"fps":24,"activeId":"a","takes":{}}}"#).unwrap();
		let track = ask("castDir.track", r#"{"cast":"c4"}"#).unwrap();
		let track = track.as_arr().unwrap();
		assert_eq!(track.len(), 3);
		assert_eq!(track[1].get("x").unwrap().as_f64(), Some(2.0));
		assert_eq!(track[1].get("y").unwrap().as_f64(), Some(0.0));
		assert_eq!(track[1].get("rot").unwrap().as_f64(), Some(30.0));
		let subjects = ask("castDir.subjects", r#"{"cast":"c4","shot":{"subjectIds":["b","a"]},"frame":0}"#).unwrap();
		let subjects = subjects.as_arr().unwrap();
		// b is hidden: only a, at its own row (placementAt answers the row itself)
		assert_eq!(subjects.len(), 1);
		assert!(subjects[0].get("placed").unwrap().is_null());
		assert_eq!(subjects[0].get("carried").unwrap().get("x").unwrap().as_f64(), Some(2.0));
		// no take v3 body: no bodies, and a follow track stays as given
		assert!(ask("castDir.bodies", r#"{"cast":"c4","frame":0}"#).unwrap().is_null());
		assert!(ask("castDir.follow", r#"{"cast":"c4","id":"a","track":[null]}"#).unwrap().is_null());
	}

	/// A take without a rig the page registered poses no body.
	#[test]
	fn body_points_need_a_skeleton_of_the_take_bones() {
		ask("castDir.take", r#"{"key":"t5","take":{"frameCount":1,"rig":"no-such-rig","bones":2,"hips":[0,1,0],"rot":[0,0,0,1,0,0,0,1],"root":{}}}"#).unwrap();
		ask("castDir.open", r#"{"key":"c5","cast":{"characters":[{"id":"a","x":0,"z":0}],"objects":[],"shots":[],"frameCount":1,"fps":24,"activeId":"a","takes":{"a":"t5"}}}"#).unwrap();
		assert!(ask("castDir.bodyPoints", r#"{"cast":"c5","id":"a","frame":0}"#).unwrap().is_null());
	}
}
