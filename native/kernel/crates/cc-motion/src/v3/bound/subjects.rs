//! One compile result merged from several characters' installed takes: port of `src/commands/shot-held.js`
//! compiledTake and compiledSubjects (frame_shot's view of the whole shot, read from lenient compiles of its named
//! subjects' installed takes), and the held framing's calls over it (shot_framing.rs fitHeld and heldIssues) with the
//! sight lines through a body's own solid asked of the page.
//!
//! A take is compiled again for the body it was made for (take.scale: rigs/posted.rs skeleton_at), so its joints are
//! where the stage draws them; a raw take is its track (raw_out.rs). Each character's out is then carried to where the
//! character now stands (shot_framing.rs placed_move). The merged out (`SubjectsOut`, an edit_lanes `CompiledOut`) holds,
//! per frame of the timeline, every subject's joints one after another and the first subject's boxes with each take's
//! own objects (its spec.objects) as that take has them.
//!
//! Fixed cameras use the merged poses directly. Other callers can exchange a plain copy with the page
//! (SubjectsOut::to_value and from_value), including custom shapes via Asked.
use super::super::edit_lanes::{Body, CompiledOut};
use super::super::edit_vals::{entries, get, v3_of};
use super::super::pipeline::{compile_spec, CompileOpts};
use super::super::rigs::posted::skeleton_at;
use super::super::scene::motion_scene;
use super::super::shot_framing::{fit_held, gesture_room, held_issues, placed_move, FitHeld, Held, HeldOpts};
use super::super::shot_shoulder::{fit_shoulder, Shoulder};
use super::super::sightline::{Solid, Solids};
use super::raw_out::{box_value, boxes_value, points_value, raw_compile_at};
use super::Ports;
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::V;
use cc_pose::m::motion3_compiler_skeleton::{Skeleton, State};
use cc_pose::m::motion3_rigs_index::skeleton_for_typed;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// One subject's out, carried to where its character stands.
struct Part {
	out: Box<dyn CompiledOut>,
	moved: Option<Box<dyn Fn(V) -> V>>,
	/// `Object.keys(take.spec.objects ?? {})`
	objects: Vec<String>,
}

impl Part {
	/// `indexAt(out, frame)`: frame clamped to the out's frames.
	fn index_at(&self, frame: i64) -> usize {
		let last = self.out.frames_len() as i64 - 1;
		(frame - self.out.f0()).min(last).max(0) as usize
	}
	fn points(&self, i: usize) -> Vec<Option<V>> {
		let Some(s) = self.out.state(i) else { return Vec::new() };
		match &self.moved {
			Some(m) => s.p.iter().map(|p| p.map(m)).collect(),
			None => s.p.clone(),
		}
	}
	fn boxes(&self, i: usize) -> Vec<(String, Body)> {
		self.out.objects_at(self.out.f0() + i as i64).unwrap_or_default()
	}
}

/// shot-held.js `compiledTake(character, take, ports)`: the take's out where the character stands (placedOut), or
/// None (no take v3 with a spec, a body motion3 cannot drive, or a compile that throws). `character` carries its
/// `bodyScale` (figure.js) when the page has one; else the kernel's. Err where skeletonAt throws (the JS too).
fn compiled_take(character: &Value, take: &Value, records: &[Value], fps: f64, samples: Option<&HashSet<i64>>) -> Result<Option<Part>, String> {
	let of = take.get("scale").and_then(Value::as_f64).unwrap_or(1.0);
	let spec = get(take, "spec");
	if get(take, "schema").as_str() != Some("cozyclay.take.v3") || !super::super::edit_vals::truthy(spec) {
		return Ok(None);
	}
	let model = take.get("rig").filter(|v| !v.is_null()).or_else(|| character.get("model")).and_then(Value::as_str).unwrap_or("");
	let raw = super::super::edit_vals::truthy(get(spec, "raw"));
	let Some(sk) = skeleton_at(model, if raw { 1.0 } else { of })? else { return Ok(None) };
	let out: Box<dyn CompiledOut> = match raw_compile_at(take, records, samples) {
		Ok(Some(out)) => Box::new(out),
		Ok(None) => {
			let mut sent = Value::obj(vec![("fps", Value::Num(fps))]);
			for (k, v) in entries(spec) {
				sent.set(k, v.clone());
			}
			let scene = motion_scene(records);
			match compile_spec(&Ports, &sent, &sk, &scene, &CompileOpts { lenient: true, ..Default::default() }) {
				Ok(r) => Box::new(r.out),
				Err(_) => return Ok(None),
			}
		}
		Err(_) => return Ok(None),
	};
	let body_scale = character.get("bodyScale").and_then(Value::as_f64).unwrap_or_else(|| cc_view::scene::figure::body_scale(character));
	let moved = placed_move(get(take, "placement"), character, of, body_scale).map(|m| Box::new(m) as Box<dyn Fn(V) -> V>);
	let objects = entries(get(spec, "objects")).iter().map(|(k, _)| k.clone()).collect();
	Ok(Some(Part { out, moved, objects }))
}

/// compiledSubjects' merged out: `{ ...outs[0], f0: 0, frames, ctx: { ...outs[0].ctx, objectsAt } }`.
pub struct SubjectsOut {
	/// the characters whose takes it holds, in the asked order
	pub ids: Vec<String>,
	/// per frame of the timeline: every subject's joints one after another (no R: the JS keeps only P)
	pub frames: Vec<State>,
	/// objectsAt(frame) per frame of the timeline; None where the JS reads `undefined`
	pub boxes: Vec<Vec<(String, Option<Body>)>>,
	sk: Arc<Skeleton>,
	spec: Value,
	scene: Value,
	fps: f64,
	frame_count: usize,
	fixed: Value,
}

/// `fromEntries` of a list that names an id again: the value is the last one, the place the first.
fn put(list: &mut Vec<(String, Option<Body>)>, id: String, b: Option<Body>) {
	match list.iter_mut().find(|(k, _)| *k == id) {
		Some(slot) => slot.1 = b,
		None => list.push((id, b)),
	}
}

/// One subject: its character row (with `bodyScale`, figure.js, when the page has it) and its installed take (Null:
/// none).
pub struct Subject<'a> {
	pub character: &'a Value,
	pub take: &'a Value,
}

/// shot-held.js `compiledSubjects(ids, raw, ports, requireAll)` over the characters the ids name (the caller answers
/// None where an id names none): None when no subject has a compiled frame, or `require_all` and one has none.
/// `frame_count` is the timeline's (raw.frameCount); `fps` the compile's (24 in frame_shot).
pub fn compiled_subjects(subjects: &[Subject], records: &[Value], frame_count: usize, require_all: bool, fps: f64) -> Result<Option<SubjectsOut>, String> {
	compiled_subjects_at(subjects, records, frame_count, require_all, fps, None)
}

/// Held cameras read only their sheet samples. Leave the other slots empty so the
/// camera, occlusion checks and warnings still use the original timeline indices.
/// Travelling cameras omit the selection and keep the entire path.
pub fn compiled_subjects_at(subjects: &[Subject], records: &[Value], frame_count: usize, require_all: bool, fps: f64, samples: Option<&Value>) -> Result<Option<SubjectsOut>, String> {
	if subjects.is_empty() {
		return Ok(None);
	}
	let selected = samples.filter(|v| v.as_arr().is_some()).map(|v| frames_of(v).into_iter().collect::<HashSet<_>>());
	let mut candidates = Vec::new();
	for s in subjects {
		let part = if s.take.is_null() { None } else { compiled_take(s.character, s.take, records, fps, selected.as_ref())? };
		candidates.push((s.character, part.filter(|p| p.out.frames_len() > 0)));
	}
	if require_all && candidates.iter().any(|(_, p)| p.is_none()) {
		return Ok(None);
	}
	let parts: Vec<(&Value, Part)> = candidates.into_iter().filter_map(|(c, p)| Some((c, p?))).collect();
	let Some((_, first)) = parts.first() else { return Ok(None) };
	let wanted = |f: i64| selected.as_ref().is_none_or(|set| set.contains(&f));
	let frames = (0..frame_count as i64)
		.map(|frame| {
			let p = if wanted(frame) { parts.iter().flat_map(|(_, part)| part.points(part.index_at(frame))).collect() } else { Vec::new() };
			State { p, r: Vec::new() }
		})
		.collect();
	let boxes = (0..frame_count as i64)
		.map(|frame| {
			if !wanted(frame) {
				return Vec::new();
			}
			let mut list: Vec<(String, Option<Body>)> = first.boxes(first.index_at(frame)).into_iter().map(|(id, b)| (id, Some(b))).collect();
			for (_, part) in &parts {
				let values = part.boxes(part.index_at(frame));
				for id in &part.objects {
					let b = values.iter().find(|(k, _)| k == id).map(|(_, b)| b.clone());
					put(&mut list, id.clone(), b);
				}
			}
			list
		})
		.collect();
	let ids = parts.iter().map(|(c, _)| get(c, "id").as_str().map(str::to_string).unwrap_or_else(|| super::super::edit_vals::text(get(c, "id")))).collect();
	let out = &first.out;
	Ok(Some(SubjectsOut {
		ids,
		frames,
		boxes,
		sk: Arc::new(out.sk().clone()),
		spec: out.spec().clone(),
		scene: out.scene().clone(),
		fps: out.fps(),
		frame_count: out.frame_count(),
		fixed: Value::Null,
	}))
}

impl SubjectsOut {
	/// The merged out as plain data: `{ characters: [ids], model, f0: 0, frames: [[P]...], boxes: [{ id: box | null }...] }`.
	pub fn to_value(&self) -> Value {
		Value::obj(vec![
			("characters", Value::Arr(self.ids.iter().map(|id| Value::str(id.clone())).collect())),
			("model", Value::str(self.sk.model.clone())),
			("f0", Value::Num(0.0)),
			("frames", Value::Arr(self.frames.iter().map(|s| points_value(&s.p)).collect())),
			("boxes", Value::Arr(self.boxes.iter().map(|list| boxes_value(list.iter().map(|(id, b)| (id, b.as_ref())))).collect())),
		])
	}

	/// The merged out back from `to_value`'s data, for the held framing (it reads the joints and the boxes only). The
	/// skeleton is the model's as registered in this module (else the X Bot's); spec and scene are not carried.
	pub fn from_value(v: &Value) -> SubjectsOut {
		let frames = v.get("frames").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|f| State { p: f.as_arr().unwrap_or(&[]).iter().map(v3_of).collect(), r: Vec::new() }).collect();
		let boxes = v
			.get("boxes")
			.and_then(Value::as_arr)
			.unwrap_or(&[])
			.iter()
			.map(|f| entries(f).iter().map(|(id, b)| (id.clone(), (!b.is_null()).then(|| Body::from_value(b)))).collect())
			.collect();
		let model = v.get("model").and_then(Value::as_str).unwrap_or("x-bot-tpose");
		let sk = skeleton_for_typed(model).or_else(|| skeleton_for_typed("x-bot-tpose")).expect("the X Bot ships");
		let ids = v.get("characters").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(|id| id.as_str().map(str::to_string)).collect();
		SubjectsOut { ids, frames, boxes, sk, spec: Value::Null, scene: Value::Null, fps: 24.0, frame_count: 0, fixed: Value::Null }
	}
}

impl CompiledOut for SubjectsOut {
	fn f0(&self) -> i64 {
		0
	}
	fn frames_len(&self) -> usize {
		self.frames.len()
	}
	fn frame_count(&self) -> usize {
		self.frame_count
	}
	fn fps(&self) -> f64 {
		self.fps
	}
	fn state(&self, i: usize) -> Option<&State> {
		self.frames.get(i)
	}
	fn channels(&self, _: usize) -> Vec<(String, f64)> {
		Vec::new()
	}
	fn prop_point(&self, _: usize, _: &str, _: &str) -> Option<V> {
		None
	}
	fn sk(&self) -> &Skeleton {
		&self.sk
	}
	fn spec(&self) -> &Value {
		&self.spec
	}
	fn scene(&self) -> &Value {
		&self.scene
	}
	/// objectsAt(f) of the merged out: frames outside the timeline read `{}` (JS: objectsAt of a clamped index of each
	/// out, but the merged frames list holds the timeline only); an undefined box is a body with no half (skipped)
	fn objects_at(&self, f: i64) -> Option<Vec<(String, Body)>> {
		let list = usize::try_from(f).ok().and_then(|i| self.boxes.get(i))?;
		Some(list.iter().map(|(id, b)| (id.clone(), b.clone().unwrap_or_else(|| Body::from_value(&Value::Null)))).collect())
	}
	fn time_map(&self, _: f64) -> Option<f64> {
		None
	}
	fn has_time_map(&self) -> bool {
		false
	}
	fn baked(&self, _: &str) -> Option<Vec<f64>> {
		None
	}
	fn baked_channels(&self) -> Vec<String> {
		Vec::new()
	}
	fn baked_value(&self) -> Option<Value> {
		None
	}
	fn fixed(&self) -> Value {
		self.fixed.clone()
	}
	fn set_fixed(&mut self, fixed: Value) {
		self.fixed = fixed;
	}
	fn keys(&self) -> Value {
		Value::Null
	}
}

/// The answers the page gave for sight lines through a body's own solid: `{ ids: [id...], hits: [[id, box, eye, p,
/// hit]...] }`; and the sight lines asked meanwhile (`needs`: `[[id, box, eye, p]...]`).
#[derive(Default)]
pub struct Asked {
	ids: Vec<String>,
	hits: HashMap<String, bool>,
	needs: RefCell<Vec<Value>>,
	asked: RefCell<HashSet<String>>,
}

fn v3v(v: V) -> Value {
	Value::Arr(v.iter().map(|x| Value::Num(*x)).collect())
}

/// A sight line's question as the page answers it: `[id, box, eye, p]` (box: solid-kernel.js boxOf).
fn question(id: &str, b: &Body, eye: V, p: V) -> Value {
	let mut bx = Value::obj(vec![("pos", v3v(b.pos))]);
	if let Some(r) = box_value(b).get("R") {
		bx.set("R", r.clone());
	}
	if b.has_half {
		bx.set("half", v3v(b.half));
	}
	Value::Arr(vec![Value::str(id), bx, v3v(eye), v3v(p)])
}

impl Asked {
	pub fn from_value(v: &Value) -> Asked {
		let ids = v.get("ids").and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(Value::as_str).map(str::to_string).collect();
		let hits = v
			.get("hits")
			.and_then(Value::as_arr)
			.unwrap_or(&[])
			.iter()
			.filter_map(|h| {
				let h = h.as_arr()?;
				(h.len() == 5).then(|| (Value::Arr(h[..4].to_vec()).to_json(), super::super::edit_vals::truthy(&h[4])))
			})
			.collect();
		Asked { ids, hits, ..Default::default() }
	}
	/// The sight lines still to answer; None when there are none.
	pub fn needs_value(&self) -> Option<Value> {
		let needs = self.needs.borrow();
		(!needs.is_empty()).then(|| Value::Arr(needs.clone()))
	}
}

/// One record's solid as the page answers it.
struct PageSolid<'a> {
	id: String,
	asked: &'a Asked,
}

impl Solid for PageSolid<'_> {
	fn hits(&self, b: &Body, eye: V, p: V) -> bool {
		let q = question(&self.id, b, eye, p);
		let key = q.to_json();
		if let Some(hit) = self.asked.hits.get(&key) {
			return *hit;
		}
		if self.asked.asked.borrow_mut().insert(key) {
			self.asked.needs.borrow_mut().push(q);
		}
		true
	}
}

fn frames_of(v: &Value) -> Vec<i64> {
	v.as_arr().unwrap_or(&[]).iter().filter_map(Value::as_f64).map(|f| f as i64).collect()
}
fn ints(v: &[i64]) -> Value {
	Value::Arr(v.iter().map(|f| Value::Num(*f as f64)).collect())
}
fn num(v: &Value, k: &str) -> f64 {
	v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

/// Runs `f` with the solids `asked` answers; `{ $needs }` when a sight line through a solid is still unanswered.
fn with_solids(asked: &Asked, f: impl FnOnce(&[(String, &dyn Solid)]) -> Value) -> Value {
	let solids: Vec<PageSolid> = asked.ids.iter().map(|id| PageSolid { id: id.clone(), asked }).collect();
	let list: Vec<(String, &dyn Solid)> = solids.iter().map(|s| (s.id.clone(), s as &dyn Solid)).collect();
	let value = f(&list);
	asked.needs_value().map_or(value, |needs| Value::obj(vec![("$needs", needs)]))
}

/// shot-framing.js `fitHeld(out, frames, opts)` over the merged out's data: `{ eye, lookAt, chosen, lensFactor, hidden,
/// outOfFrame }`, null with no poses, or `{ $needs }`. opts: { asked, mirror?, tanV, aspect, fraction, levelShare,
/// fixedLens }; solids: `Asked`'s data.
pub fn fit_held_value(subjects: &Value, frames: &Value, opts: &Value, solids: &Value) -> Value {
	with_solids(&Asked::from_value(solids), |list| fit_held_with_solids(subjects, frames, opts, list))
}

/// Fit the held camera with solids supplied by the caller.
pub fn fit_held_with_solids(subjects: &Value, frames: &Value, opts: &Value, list: Solids) -> Value {
	fit_compiled(&SubjectsOut::from_value(subjects), frames, opts, list)
}

/// Frame an existing compile without serializing or reconstructing the poses.
pub fn fit_compiled(out: &SubjectsOut, frames: &Value, opts: &Value, list: Solids) -> Value {
	let frames = frames_of(frames);
	let o = HeldOpts {
		asked: num(opts, "asked"),
		mirror: opts.get("mirror").and_then(Value::as_f64),
		tan_v: num(opts, "tanV"),
		aspect: num(opts, "aspect"),
		fraction: num(opts, "fraction"),
		level_share: num(opts, "levelShare"),
		fixed_lens: super::super::edit_vals::truthy(get(opts, "fixedLens")),
		solids: list,
	};
	fit_value(fit_held(out, &frames, &o))
}

/// Front and back rigs may have different bone orders. Keep their compiles
/// separate and use the ordinary held-shot report for the named subject.
pub fn fit_over_shoulder(out: &SubjectsOut, foreground: &SubjectsOut, frames: &Value, opts: &Value, list: Solids) -> Value {
	let camera = Shoulder {
		aspect: num(opts, "aspect"),
		side: num(opts, "shoulderSide"),
		previous_eye: v3_of(get(opts, "previousEye")),
	};
	fit_value(fit_shoulder(out, foreground, &frames_of(frames), &camera, num(opts, "tanV"), list))
}

fn fit_value(fit: Option<FitHeld>) -> Value {
	match fit {
		None => Value::Null,
		Some(fit) => Value::obj(vec![
			("eye", v3v(fit.held.eye)),
			("lookAt", v3v(fit.held.look_at)),
			("chosen", Value::Num(fit.chosen)),
			("lensFactor", Value::Num(fit.lens_factor)),
			("hidden", ints(&fit.issues.hidden)),
			("outOfFrame", ints(&fit.issues.out_of_frame)),
		]),
	}
}

/// shot-framing.js `heldIssues(out, { eye, lookAt }, frames, { tanV, aspect, solids })` over the merged out's data:
/// `{ hidden, outOfFrame }` or `{ $needs }`.
pub fn held_issues_value(subjects: &Value, cam: &Value, frames: &Value, opts: &Value, solids: &Value) -> Value {
	with_solids(&Asked::from_value(solids), |list| held_issues_with_solids(subjects, cam, frames, opts, list))
}

/// Check the held camera with solids supplied by the caller.
pub fn held_issues_with_solids(subjects: &Value, cam: &Value, frames: &Value, opts: &Value, list: Solids) -> Value {
	check_compiled(&SubjectsOut::from_value(subjects), cam, frames, opts, list)
}

/// Check an existing camera against the same merged compile used for fitting.
pub fn check_compiled(out: &SubjectsOut, cam: &Value, frames: &Value, opts: &Value, list: Solids) -> Value {
	let frames = frames_of(frames);
	let at = |k: &str| v3_of(get(cam, k)).unwrap_or([f64::NAN; 3]);
	let original = Held { eye: at("eye"), look_at: at("lookAt") };
	let tan_v = num(opts, "tanV");
	let aspect = num(opts, "aspect");
	let gesture = opts.get("gestureRoom").and_then(Value::as_bool) == Some(true);
	let (held, shift) = if gesture {
		let points = frames.iter().filter_map(|&f| out.frames.get(f as usize)).flat_map(|s| s.p.iter().flatten().copied());
		gesture_room(original, tan_v, aspect, points)
	} else {
		(original, None)
	};
	let issues = held_issues(out, held, &frames, tan_v, aspect, list);
	let mut result = Value::obj(vec![("hidden", ints(&issues.hidden)), ("outOfFrame", ints(&issues.out_of_frame))]);
	if gesture && issues.bottom_only {
		result.set("bottomOnly", Value::Bool(true));
	}
	if let Some(m) = shift {
		result.set("shiftM", Value::Num(m));
	}
	if gesture && held != original {
		result.set("eye", v3v(held.eye));
		result.set("lookAt", v3v(held.look_at));
		if held.look_at[1] != original.look_at[1] {
			result.set("aimY", Value::Num(held.look_at[1]));
		}
	}
	result
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	fn standing(model: &str) -> Value {
		let sk = skeleton_for_typed(model).unwrap();
		let h = sk.rest_world_pos[sk.idx("Hips").unwrap()][1];
		parse(&format!(r#"{{"schema":"cozyclay.motion-spec.v1","fps":24,"frames":8,"flow":false,"keys":[{{"f":0,"set":{{"root":[0,{h},0]}}}}]}}"#)).unwrap()
	}
	fn take(model: &str, spec: Value) -> Value {
		Value::obj(vec![
			("schema", Value::str("cozyclay.take.v3")),
			("rig", Value::str(model)),
			("frameCount", Value::Num(8.0)),
			("spec", spec),
			("placement", parse(r#"{"position":[0,0,0],"yaw":0}"#).unwrap()),
		])
	}

	#[test]
	fn subjects_merge_joints_and_follow_their_characters() {
		super::super::super::compiler::seam::install(std::rc::Rc::new(Ports));
		let a = parse(r#"{"id":"a","model":"y-bot-tpose","x":0,"y":0,"z":0,"rot":0,"bodyScale":1}"#).unwrap();
		let b = parse(r#"{"id":"b","model":"y-bot-tpose","x":2,"y":0,"z":0,"rot":0,"bodyScale":1}"#).unwrap();
		let t = take("y-bot-tpose", standing("y-bot-tpose"));
		let subjects = [Subject { character: &a, take: &t }, Subject { character: &b, take: &t }];
		let out = compiled_subjects(&subjects, &[], 10, true, 24.0).unwrap().unwrap();
		assert_eq!(out.ids, vec!["a", "b"]);
		assert_eq!(out.frames.len(), 10, "one frame per frame of the timeline");
		let n = out.frames[0].p.len();
		assert_eq!(n % 2, 0);
		// b's joints are a's moved 2 m along x; frame 9 reads the take's last frame
		let (pa, pb) = (out.frames[9].p[0].unwrap(), out.frames[9].p[n / 2].unwrap());
		assert!((pb[0] - pa[0] - 2.0).abs() < 1e-9 && (pb[1] - pa[1]).abs() < 1e-12, "{pa:?} {pb:?}");
		// one subject without a take: refused when all are required, else the others
		let none = Value::Null;
		let some = [Subject { character: &a, take: &t }, Subject { character: &b, take: &none }];
		assert!(compiled_subjects(&some, &[], 10, true, 24.0).unwrap().is_none());
		assert_eq!(compiled_subjects(&some, &[], 10, false, 24.0).unwrap().unwrap().ids, vec!["a"]);
		// the data round trip keeps joints and boxes
		let back = SubjectsOut::from_value(&out.to_value());
		assert_eq!(back.frames, out.frames);
		assert_eq!(back.ids, out.ids);
	}

	#[test]
	fn the_last_box_of_an_id_wins_in_its_first_place() {
		let mut list = vec![("w".to_string(), None), ("c".to_string(), Some(Body::new([0.0; 3], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], [1.0; 3])))];
		put(&mut list, "w".into(), Some(Body::new([1.0; 3], [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], [1.0; 3])));
		put(&mut list, "z".into(), None);
		assert_eq!(list.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["w", "c", "z"]);
		assert_eq!(list[0].1.as_ref().unwrap().pos, [1.0; 3]);
	}

	/// A body standing in front of a wall: joints at z 0, a wall box between z 1 and 2.
	fn walled(solid: bool) -> (Value, Value) {
		let frames = r#"[[[0,0.2,0],[0,1,0],[0,1.6,0]]]"#;
		let wall = r#"{"wall":{"pos":[0,0,1.5],"R":[[1,0,0],[0,1,0],[0,0,1]],"half":[2,1,0.5]}}"#;
		let data = parse(&format!(r#"{{"characters":["a"],"model":"x-bot-tpose","f0":0,"frames":{frames},"boxes":[{wall}]}}"#)).unwrap();
		let solids = if solid { parse(r#"{"ids":["wall"],"hits":[]}"#).unwrap() } else { Value::Obj(Vec::new()) };
		(data, solids)
	}

	#[test]
	fn held_issues_names_hidden_and_out_of_frame_frames() {
		let (data, none) = walled(false);
		let opts = parse(r#"{"tanV":0.4,"aspect":1.5}"#).unwrap();
		// from behind the wall every joint is hidden; looking away, every joint is out of the picture
		let behind = parse(r#"{"eye":[0,1,5],"lookAt":[0,1,0]}"#).unwrap();
		assert_eq!(held_issues_value(&data, &behind, &parse("[0]").unwrap(), &opts, &none).to_json(), r#"{"hidden":[0],"outOfFrame":[]}"#);
		let away = parse(r#"{"eye":[0,1,-5],"lookAt":[0,1,-10]}"#).unwrap();
		assert_eq!(held_issues_value(&data, &away, &parse("[0]").unwrap(), &opts, &none).to_json(), r#"{"hidden":[],"outOfFrame":[0]}"#);
	}

	#[test]
	fn a_solid_is_asked_then_its_answers_are_read() {
		let (data, solids) = walled(true);
		let opts = parse(r#"{"tanV":0.4,"aspect":1.5}"#).unwrap();
		let behind = parse(r#"{"eye":[0,1,5],"lookAt":[0,1,0]}"#).unwrap();
		let first = held_issues_value(&data, &behind, &parse("[0]").unwrap(), &opts, &solids);
		let needs = first.get("$needs").and_then(Value::as_arr).unwrap().to_vec();
		assert_eq!(needs.len(), 3, "one question per joint behind the wall's box");
		// the page answers: the solid is open (an arch): nothing hides
		let hits: Vec<Value> = needs.iter().map(|q| { let mut h = q.as_arr().unwrap().to_vec(); h.push(Value::Bool(false)); Value::Arr(h) }).collect();
		let answered = Value::obj(vec![("ids", Value::Arr(vec![Value::str("wall")])), ("hits", Value::Arr(hits))]);
		assert_eq!(held_issues_value(&data, &behind, &parse("[0]").unwrap(), &opts, &answered).to_json(), r#"{"hidden":[],"outOfFrame":[]}"#);
	}

	#[test]
	fn fit_held_turns_off_a_blocked_view() {
		let (data, none) = walled(false);
		// asked from +z (behind the wall): the first clear view wins on a longer lens near it or further round
		let opts = parse(r#"{"asked":0,"mirror":0,"tanV":0.4,"aspect":1.5,"fraction":0.5,"levelShare":0.5,"fixedLens":true}"#).unwrap();
		let fit = fit_held_value(&data, &parse("[0]").unwrap(), &opts, &none);
		assert_eq!(fit.get("hidden").map(Value::to_json).as_deref(), Some("[]"));
		let chosen = fit.get("chosen").and_then(Value::as_f64).unwrap();
		assert!(chosen.abs() > 0.0, "the asked view is blocked: {chosen}");
		assert_eq!(fit.get("lensFactor").and_then(Value::as_f64), Some(1.0));
		// no poses: null
		let empty = parse(r#"{"frames":[],"boxes":[]}"#).unwrap();
		assert!(fit_held_value(&empty, &parse("[0]").unwrap(), &opts, &none).is_null());
	}
}
