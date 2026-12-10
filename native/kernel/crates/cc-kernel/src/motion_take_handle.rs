//! A compiled take held by the kernel, and the reads verify_result's visuals make of it (src/studio-motion-visual.js):
//! the views of its own (motion3/views.js), the beats and the trace (motion3/beats.js), what hides the character
//! (motion3/sightline.js, over shot-framing.js placedOut), the ref check (motion3/refs.js checkRef) and the frames a
//! sheet draws (lenient.js clampFrames). Every read is the cc-motion v3 port of the JS function it names; this file only
//! keeps the compile between calls and turns its answers into JSON. `motion.v3.<name>` (motion_v3.rs passes them here):
//!
//!   takeOpen { take, model?, records? }   -> { handle } | { handle: null, skip: true } | { handle: null, reason }:
//!                                             the take's spec compiled again leniently on its rig at the size it was
//!                                             made for (posted.js skeletonAt), in the scene of the Studio records
//!                                             (scene.js motionScene), fps 24 unless the spec says; `skip` when the take
//!                                             is not a v3 take with a spec or its rig is not one motion3 drives (the
//!                                             caller looks at the next subject); `reason` when it does not compile; a
//!                                             raw track take (spec.raw, motion.v4.install) is its own track, not
//!                                             compiled (literal.js rawCompile: no QA, no timeline)
//!   takeClose { handle }                  -> { closed }
//!   takeTrailPoints { handle, ref, range } -> { points: [{ f, p }] }: views.js trailPoints
//!   takeViewCameras { handle, views, frames, focus?, trails?: [[{ f, p }]], aspect? } -> { cameras }: views.js
//!                                             viewCameras (a camera: { name, eye, target, quaternion, fovDeg, aspect,
//!                                             right, up, back, tanV, tanH, ride })
//!   takeFocusPoints { handle, frame, focus } -> { points: [{ p, own }] }: views.js focusPoints
//!   takeBlockersAt { handle, eye, frame, focus?, place?, records? } -> { share, by }: sightline.js
//!                                             blockersAt(out, eye, frame, focusPoints(out, frame, focus),
//!                                             solidsOf(records)); with `place` (a character { x, y, z, rot, scale,
//!                                             bodyScale? }) on placedOut(out, take.placement, place, take.scale): the
//!                                             joints where the stage draws them. records default: the take's own
//!   takeActionFrames { handle, range, fps? } -> { rows }: beats.js actionFrames
//!   takeBeatFrames { handle?, range, even, count? } -> { frames, picks }: beats.js beatFrames over the compile's
//!                                             timeline, QA groups, spec objects and actionFrames at 24 fps; without a
//!                                             handle (no take) the even frames
//!   takeGrabReleases { handle }           -> { rows }: beats.js grabReleases(timeline, expanded.objects)
//!   takeTraceSeries { handle, range }     -> { range, series, marks }: beats.js traceSeries over the expanded spec;
//!                                             marks: the beat starts, then the grab and release frames
//!   takeCheckRef { handle, at, ref }      -> { ok, message? }: refs.js checkRef against the expanded spec, the rig and
//!                                             the scene (the first message)
//!   viewCameraAt { camera, frame }        -> { camera }: views.js cameraAt
//!   viewProject { camera, points, width, height } -> { pixels }: views.js projectPoint per point ([x, y] or null)
//!   viewDepth { views }                   -> { views, added: { view, reason } | null }: views.js depthViews
//!   clampFrames { frames, range }         -> { frames, adjusted? }: lenient.js clampFrames
//!   takeConstants {}                      -> { hiddenShare, traceColors }: sightline.js HIDDEN_SHARE, beats.js
//!                                             TRACE_COLORS
//!
//! A handle names one compile in this module instance; the newest HANDLES are kept.
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use cc_doc::{ErrorCode, KernelError, KernelResult, Value};
use cc_measure::page_solid;
use cc_motion::v3;
use cc_motion::v3::bound::raw_lanes::{raw_compile_result, RawPorts};
use cc_motion::v3::bound::{Compiled, Ports};
use cc_motion::v3::edit_lanes::{Body, CompiledOut, Lanes};
use cc_motion::v3::edit_vals::{get, truthy};
use cc_motion::v3::pipeline::CompileResult;
use cc_motion::v3::sightline::{FocusPoint, Solid};
use cc_motion::v3::views::{TrailPoint, ViewCamera};
use cc_pose::m::motion3_compiler_skeleton::State;

type V = [f64; 3];

/// Compiles kept at once (a sheet opens one, reads it and closes it).
const HANDLES: usize = 8;
const FPS: f64 = 24.0;

fn invalid(message: impl Into<String>, path: &str) -> KernelError {
	KernelError::new(ErrorCode::InvalidArgument, message).at_path(path)
}

// ------------------------------------------------------------------------------------------------ solids

/// solid-kernel.js solidOf's `hits` for a body: the kernel's solid of a record (cc-measure page_solid).
struct RecordSolid(page_solid::Solid);

impl Solid for RecordSolid {
	fn hits(&self, b: &Body, eye: V, p: V) -> bool {
		// boxOf(box): { pos, R, half } as the motion box has them (a field it lacks is left out)
		let nums = |v: &[f64]| Value::Arr(v.iter().map(|x| Value::Num(*x)).collect());
		let mut fields = vec![("pos", nums(&b.pos))];
		if b.has_r {
			fields.push(("R", Value::Arr(b.r.iter().map(|row| nums(row)).collect())));
		}
		if b.has_half {
			fields.push(("half", nums(&b.half)));
		}
		match page_solid::Placed::of(Some(&Value::obj(fields))) {
			Ok(placed) => self.0.hits(&placed, eye, p),
			Err(_) => false,
		}
	}
}

/// solid-kernel.js solidsOf(records): { id: solid } for the records that are not hidden and have a shape of their own.
fn solids_of(records: &[Value]) -> KernelResult<Vec<(String, RecordSolid)>> {
	let mut out = Vec::new();
	for o in records {
		if !matches!(o, Value::Obj(_)) || truthy(get(o, "hidden")) {
			continue;
		}
		if let Some(solid) = page_solid::Solid::of(o).map_err(|e| invalid(e, "$.params.records"))? {
			let id = match get(o, "id") {
				Value::Str(s) => s.clone(),
				other => other.to_json(),
			};
			out.push((id, RecordSolid(solid)));
		}
	}
	Ok(out)
}

// ------------------------------------------------------------------------------------------------ the take

/// The reads of one compiled take, whatever compiled it: a spec's compile (`Ports`, `Compiled`) or a raw track's
/// (`RawPorts`, `RawOut`).
trait TakeView {
	fn out(&self) -> &dyn CompiledOut;
	fn trail_points(&self, r: &str, lo: i64, hi: i64) -> Vec<TrailPoint>;
	fn view_cameras(&self, views: &[String], frames: &[i64], focus: &[String], trails: &[Vec<TrailPoint>], aspect: f64) -> Vec<ViewCamera>;
	fn focus_points(&self, f: i64, focus: &[String]) -> Vec<FocusPoint>;
	fn action_frames(&self, lo: i64, hi: i64, fps: f64) -> Vec<v3::beats::Pick>;
	fn trace_series(&self, lo: i64, hi: i64) -> ([i64; 2], Vec<v3::beats::Series>);
	fn check_ref(&self, at: &str, r: &str) -> Option<String>;
	fn timeline(&self) -> &[Value];
	fn groups(&self) -> &[Value];
	fn objects(&self) -> &Value;
}

/// A compile (`pipeline.js compileSpec`'s { out, qa, timeline, expanded }) and the lanes it reads through.
struct Opened<L: Lanes> {
	l: L,
	r: CompileResult<L::Out>,
}

impl<L: Lanes> TakeView for Opened<L>
where
	L::Out: 'static,
{
	fn out(&self) -> &dyn CompiledOut {
		&self.r.out
	}
	fn trail_points(&self, r: &str, lo: i64, hi: i64) -> Vec<TrailPoint> {
		v3::views::trail_points(&self.l, &self.r.out, r, lo, hi)
	}
	fn view_cameras(&self, views: &[String], frames: &[i64], focus: &[String], trails: &[Vec<TrailPoint>], aspect: f64) -> Vec<ViewCamera> {
		let trails: Vec<v3::views::Trail> = trails.iter().map(|t| v3::views::Trail { points: t }).collect();
		v3::views::view_cameras(&self.l, &self.r.out, views, frames, focus, &trails, aspect)
	}
	fn focus_points(&self, f: i64, focus: &[String]) -> Vec<FocusPoint> {
		v3::views::focus_points(&self.l, &self.r.out, f, focus)
	}
	fn action_frames(&self, lo: i64, hi: i64, fps: f64) -> Vec<v3::beats::Pick> {
		v3::beats::action_frames(&self.l, &self.r.out, lo, hi, fps)
	}
	fn trace_series(&self, lo: i64, hi: i64) -> ([i64; 2], Vec<v3::beats::Series>) {
		v3::beats::trace_series(&self.l, &self.r.out, &self.r.expanded, lo, hi)
	}
	fn check_ref(&self, at: &str, r: &str) -> Option<String> {
		let mut first: Option<String> = None;
		let mut err = |m: String| {
			if first.is_none() {
				first = Some(m);
			}
		};
		let out = &self.r.out;
		let ok = v3::refs::check_ref(&self.l, &self.r.expanded, &mut err, Some(out.sk()), out.scene(), at, r, &self.l.ref_kinds());
		if ok {
			None
		} else {
			Some(first.unwrap_or_default())
		}
	}
	fn timeline(&self) -> &[Value] {
		self.r.timeline.as_arr().unwrap_or(&[])
	}
	fn groups(&self) -> &[Value] {
		get(&self.r.qa, "groups").as_arr().unwrap_or(&[])
	}
	fn objects(&self) -> &Value {
		get(&self.r.expanded, "objects")
	}
}

/// A kept take: its compile, where it was made (take.placement, take.scale), the Studio records it was compiled in,
/// and the caches of the reads that rebuild something (the solids of a record list, a placed copy of the joints).
struct Take {
	view: Rc<dyn TakeView>,
	placement: Value,
	of: f64,
	records: Vec<Value>,
	solids: RefCell<Option<(String, Rc<Vec<(String, RecordSolid)>>)>>,
	placed: RefCell<Option<(String, Rc<Option<Vec<Option<State>>>>)>>,
}

/// The compiler's neighbouring modules for this thread's compiles (compiler/seam.rs), once.
fn ready() {
	INSTALLED.with(|i| {
		if !i.get() {
			v3::compiler::seam::install(Rc::new(Ports));
			i.set(true);
		}
	});
}

thread_local! {
	static INSTALLED: Cell<bool> = const { Cell::new(false) };
	static TAKES: RefCell<Vec<(u64, Rc<Take>)>> = const { RefCell::new(Vec::new()) };
	static NEXT: Cell<u64> = const { Cell::new(1) };
}

fn keep(take: Take) -> u64 {
	let h = NEXT.with(|n| {
		let h = n.get();
		n.set(h + 1);
		h
	});
	TAKES.with(|t| {
		let mut t = t.borrow_mut();
		t.push((h, Rc::new(take)));
		if t.len() > HANDLES {
			t.remove(0);
		}
	});
	h
}

fn take_of(params: &Value) -> KernelResult<Rc<Take>> {
	let h = params.get("handle").and_then(Value::as_f64).ok_or_else(|| invalid("\"handle\" is the handle takeOpen answered", "$.params.handle"))? as u64;
	TAKES.with(|t| t.borrow().iter().find(|(k, _)| *k == h).map(|(_, v)| v.clone())).ok_or_else(|| invalid(format!("no take {h} is kept (open it again)"), "$.params.handle"))
}

/// The compile of an installed take (studio-motion-visual.js takeCompile): Ok(None) to skip it, Err(reason) when it does
/// not compile.
fn open(take: &Value, model: Option<&str>, records: &[Value]) -> Result<Option<Take>, String> {
	let spec = get(take, "spec");
	if get(take, "schema").as_str() != Some("cozyclay.take.v3") || !truthy(spec) {
		return Ok(None);
	}
	let of = take.get("scale").and_then(Value::as_f64).unwrap_or(1.0);
	let raw = truthy(get(spec, "raw"));
	let rig = take.get("rig").and_then(Value::as_str).or(model).unwrap_or("");
	let Some(sk) = v3::rigs::posted::skeleton_at(rig, if raw { 1.0 } else { of })? else { return Ok(None) };
	let kept = |view: Rc<dyn TakeView>| Take {
		view,
		placement: take.get("placement").cloned().unwrap_or(Value::Null),
		of,
		records: records.to_vec(),
		solids: RefCell::new(None),
		placed: RefCell::new(None),
	};
	// a raw take (motion.v4.install) is read as its own track (literal.js rawCompile): its spec has no keys to compile;
	// rawCompile answers none for a rig motion3 cannot drive by take.rig, and the spec is compiled as any other
	if raw {
		if let Some(out) = v3::bound::raw_out::raw_compile(take, records)? {
			return Ok(Some(kept(Rc::new(Opened { l: RawPorts, r: raw_compile_result(out) }))));
		}
	}
	ready();
	let mut sent = Value::obj(vec![("fps", Value::Num(FPS))]);
	for (k, v) in spec.as_obj().unwrap_or(&[]) {
		sent.set(k, v.clone());
	}
	let scene = v3::scene::motion_scene(records);
	let r: CompileResult<Compiled> = v3::pipeline::compile_spec(&Ports, &sent, &sk, &scene, &v3::pipeline::CompileOpts { lenient: true, ..Default::default() })?;
	Ok(Some(kept(Rc::new(Opened { l: Ports, r }))))
}

impl Take {
	/// solidsOf(records), kept while the same records are asked about.
	fn solids(&self, records: Option<&[Value]>) -> KernelResult<Rc<Vec<(String, RecordSolid)>>> {
		let records = records.unwrap_or(&self.records);
		let key = Value::Arr(records.to_vec()).to_json();
		if let Some((k, s)) = self.solids.borrow().as_ref() {
			if *k == key {
				return Ok(s.clone());
			}
		}
		let s = Rc::new(solids_of(records)?);
		*self.solids.borrow_mut() = Some((key, s.clone()));
		Ok(s)
	}
	/// placedOut's joints for a character, kept while the same character is asked about (None: nothing moved).
	fn placed(&self, character: &Value) -> Rc<Option<Vec<Option<State>>>> {
		let key = character.to_json();
		if let Some((k, s)) = self.placed.borrow().as_ref() {
			if *k == key {
				return s.clone();
			}
		}
		let body_scale = character.get("bodyScale").and_then(Value::as_f64).unwrap_or_else(|| cc_view::scene::figure::body_scale(character));
		let s = Rc::new(v3::placed_out::placed_states(self.view.out(), &self.placement, character, self.of, body_scale));
		*self.placed.borrow_mut() = Some((key, s.clone()));
		s
	}
}

// ------------------------------------------------------------------------------------------------ JSON

fn num(x: f64) -> Value {
	Value::Num(x)
}
fn vec3(v: &[f64]) -> Value {
	Value::Arr(v.iter().map(|x| num(*x)).collect())
}
fn read_v3(v: &Value) -> Option<V> {
	let a = v.as_arr()?;
	if a.len() < 3 {
		return None;
	}
	Some([a[0].as_f64().unwrap_or(f64::NAN), a[1].as_f64().unwrap_or(f64::NAN), a[2].as_f64().unwrap_or(f64::NAN)])
}
fn strings(v: &Value) -> Vec<String> {
	match v {
		Value::Null => Vec::new(),
		Value::Arr(a) => a.iter().map(|x| x.as_str().map(str::to_string).unwrap_or_else(|| x.to_json())).collect(),
		Value::Str(s) => vec![s.clone()],
		other => vec![other.to_json()],
	}
}
fn frames_of(v: &Value) -> Vec<i64> {
	v.as_arr().unwrap_or(&[]).iter().filter_map(Value::as_f64).map(|f| f as i64).collect()
}
fn range_of(params: &Value) -> KernelResult<(i64, i64)> {
	let r = get(params, "range").as_arr().unwrap_or(&[]);
	match (r.first().and_then(Value::as_f64), r.get(1).and_then(Value::as_f64)) {
		(Some(lo), Some(hi)) => Ok((lo as i64, hi as i64)),
		_ => Err(invalid("\"range\" is [first, last] frames", "$.params.range")),
	}
}
fn trail_value(points: &[TrailPoint]) -> Value {
	Value::Arr(points.iter().map(|t| Value::obj(vec![("f", num(t.f as f64)), ("p", vec3(&t.p))])).collect())
}
fn trail_of(v: &Value) -> Vec<TrailPoint> {
	v.as_arr().unwrap_or(&[]).iter().filter_map(|q| Some(TrailPoint { f: get(q, "f").as_f64()? as i64, p: read_v3(get(q, "p"))? })).collect()
}
fn picks_value(rows: &[v3::beats::Pick]) -> Value {
	Value::Arr(rows.iter().map(v3::beats::pick_value).collect())
}

/// A view camera as the JS object has it.
fn camera_value(c: &ViewCamera) -> Value {
	let ride = match &c.ride {
		None => Value::Null,
		Some(r) => Value::Obj(r.iter().map(|(f, d)| (f.to_string(), vec3(d))).collect()),
	};
	Value::obj(vec![
		("name", Value::str(&c.name)),
		("eye", vec3(&c.eye)),
		("target", vec3(&c.target)),
		("quaternion", vec3(&c.quaternion)),
		("fovDeg", num(c.fov_deg)),
		("aspect", num(c.aspect)),
		("right", vec3(&c.right)),
		("up", vec3(&c.up)),
		("back", vec3(&c.back)),
		("tanV", num(c.tan_v)),
		("tanH", num(c.tan_h)),
		("ride", ride),
	])
}
fn camera_of(v: &Value) -> KernelResult<ViewCamera> {
	let need = |k: &str| read_v3(get(v, k)).ok_or_else(|| invalid(format!("camera.{k} is [x, y, z]"), &format!("$.params.camera.{k}")));
	let n = |k: &str| get(v, k).as_f64().unwrap_or(f64::NAN);
	let q = get(v, "quaternion").as_arr().unwrap_or(&[]);
	let quaternion = std::array::from_fn(|i| q.get(i).and_then(Value::as_f64).unwrap_or(f64::NAN));
	let ride = match get(v, "ride") {
		Value::Obj(fields) => Some(fields.iter().filter_map(|(f, d)| Some((f.parse::<i64>().ok()?, read_v3(d)?))).collect::<BTreeMap<i64, V>>()),
		_ => None,
	};
	Ok(ViewCamera {
		name: get(v, "name").as_str().unwrap_or("").to_string(),
		eye: need("eye")?,
		target: need("target")?,
		quaternion,
		fov_deg: n("fovDeg"),
		aspect: n("aspect"),
		right: need("right")?,
		up: need("up")?,
		back: need("back")?,
		tan_v: n("tanV"),
		tan_h: n("tanH"),
		ride,
	})
}

// ------------------------------------------------------------------------------------------------ the methods

/// A method of this module by its name, or None when the name is not one of them.
pub fn call(name: &str, params: &Value) -> Option<KernelResult<Value>> {
	Some(match name {
		"takeOpen" => take_open(params),
		"takeClose" => {
			let h = params.get("handle").and_then(Value::as_f64).map(|h| h as u64);
			let closed = TAKES.with(|t| {
				let mut t = t.borrow_mut();
				let n = t.len();
				t.retain(|(k, _)| Some(*k) != h);
				n != t.len()
			});
			Ok(Value::obj(vec![("closed", Value::Bool(closed))]))
		}
		"takeTrailPoints" => (|| -> KernelResult<Value> {
			let take = take_of(params)?;
			let (lo, hi) = range_of(params)?;
			let r = get(params, "ref").as_str().unwrap_or("");
			Ok(Value::obj(vec![("points", trail_value(&take.view.trail_points(r, lo, hi)))]))
		})(),
		"takeViewCameras" => (|| -> KernelResult<Value> {
			let take = take_of(params)?;
			let trails: Vec<Vec<TrailPoint>> = get(params, "trails").as_arr().unwrap_or(&[]).iter().map(trail_of).collect();
			let aspect = params.get("aspect").and_then(Value::as_f64).unwrap_or(1.0);
			let cams = take.view.view_cameras(&strings(get(params, "views")), &frames_of(get(params, "frames")), &strings(get(params, "focus")), &trails, aspect);
			Ok(Value::obj(vec![("cameras", Value::Arr(cams.iter().map(camera_value).collect()))]))
		})(),
		"takeFocusPoints" => (|| -> KernelResult<Value> {
			let take = take_of(params)?;
			let f = get(params, "frame").as_f64().unwrap_or(f64::NAN) as i64;
			let points = take.view.focus_points(f, &strings(get(params, "focus")));
			Ok(Value::obj(vec![("points", Value::Arr(points.iter().map(|p| Value::obj(vec![("p", vec3(&p.p)), ("own", Value::Arr(p.own.iter().map(Value::str).collect()))])).collect()))]))
		})(),
		"takeBlockersAt" => blockers(params),
		"takeActionFrames" => (|| -> KernelResult<Value> {
			let take = take_of(params)?;
			let (lo, hi) = range_of(params)?;
			let fps = params.get("fps").and_then(Value::as_f64).unwrap_or(FPS);
			Ok(Value::obj(vec![("rows", picks_value(&take.view.action_frames(lo, hi, fps)))]))
		})(),
		"takeBeatFrames" => (|| -> KernelResult<Value> {
			let (lo, hi) = range_of(params)?;
			let even: Vec<f64> = get(params, "even").as_arr().unwrap_or(&[]).iter().filter_map(Value::as_f64).collect();
			let count = params.get("count").and_then(Value::as_f64).map(|c| c as usize).unwrap_or(6);
			let take = match params.get("handle") {
				None | Some(Value::Null) => None,
				Some(_) => Some(take_of(params)?),
			};
			let b = match &take {
				Some(t) => {
					let v = &t.view;
					let actions = v.action_frames(lo, hi, FPS);
					v3::beats::beat_frames(lo, hi, &even, v.timeline(), v.groups(), v.objects(), &actions, count)
				}
				None => v3::beats::beat_frames(lo, hi, &even, &[], &[], &Value::Null, &[], count),
			};
			Ok(Value::obj(vec![("frames", Value::Arr(b.frames.iter().map(|f| num(*f)).collect())), ("picks", picks_value(&b.picks))]))
		})(),
		"takeGrabReleases" => (|| -> KernelResult<Value> {
			let take = take_of(params)?;
			Ok(Value::obj(vec![("rows", picks_value(&v3::beats::grab_releases(take.view.timeline(), take.view.objects())))]))
		})(),
		"takeTraceSeries" => (|| -> KernelResult<Value> {
			let take = take_of(params)?;
			let (lo, hi) = range_of(params)?;
			let (range, series) = take.view.trace_series(lo, hi);
			let series = series
				.iter()
				.map(|s| {
					let values = Value::Arr(s.values.iter().map(|v| v.map(num).unwrap_or(Value::Null)).collect());
					Value::obj(vec![("name", Value::str(&s.name)), ("color", Value::str(s.color)), ("unit", Value::str(s.unit)), ("min", num(s.min)), ("minAt", num(s.min_at as f64)), ("max", num(s.max)), ("maxAt", num(s.max_at as f64)), ("values", values)])
				})
				.collect();
			// [...timeline.map(entry => entry.f?.[0]), ...grabReleases(timeline, expanded.objects).map(row => row.f)]
			let mut marks: Vec<Value> = take.view.timeline().iter().map(|e| get(e, "f").as_arr().and_then(|f| f.first()).cloned().unwrap_or(Value::Null)).collect();
			marks.extend(v3::beats::grab_releases(take.view.timeline(), take.view.objects()).iter().map(|r| num(r.f)));
			Ok(Value::obj(vec![("range", Value::Arr(vec![num(range[0] as f64), num(range[1] as f64)])), ("series", Value::Arr(series)), ("marks", Value::Arr(marks))]))
		})(),
		"takeCheckRef" => (|| -> KernelResult<Value> {
			let take = take_of(params)?;
			let at = get(params, "at").as_str().unwrap_or("");
			let r = match get(params, "ref") {
				Value::Str(s) => s.clone(),
				other => other.to_json(),
			};
			Ok(match take.view.check_ref(at, &r) {
				None => Value::obj(vec![("ok", Value::Bool(true))]),
				Some(message) => Value::obj(vec![("ok", Value::Bool(false)), ("message", Value::Str(message))]),
			})
		})(),
		"viewCameraAt" => (|| -> KernelResult<Value> {
			let cam = camera_of(get(params, "camera"))?;
			let f = get(params, "frame").as_f64().unwrap_or(f64::NAN) as i64;
			Ok(Value::obj(vec![("camera", camera_value(&v3::views::camera_at(&cam, f)))]))
		})(),
		"viewProject" => (|| -> KernelResult<Value> {
			let cam = camera_of(get(params, "camera"))?;
			let (w, h) = (get(params, "width").as_f64().unwrap_or(f64::NAN), get(params, "height").as_f64().unwrap_or(f64::NAN));
			let pixels = get(params, "points").as_arr().unwrap_or(&[]).iter().map(|p| read_v3(p).and_then(|p| v3::views::project_point(&cam, p, w, h)).map(|q| vec3(&q)).unwrap_or(Value::Null)).collect();
			Ok(Value::obj(vec![("pixels", Value::Arr(pixels))]))
		})(),
		"viewDepth" => {
			let (views, added) = v3::views::depth_views(&strings(get(params, "views")));
			let added = match added {
				None => Value::Null,
				Some((view, reason)) => Value::obj(vec![("view", view.map(Value::Str).unwrap_or(Value::Null)), ("reason", Value::Str(reason))]),
			};
			// [...views, undefined] is [..., null] in JSON
			let views = Value::Arr(views.into_iter().map(|v| if v == "undefined" { Value::Null } else { Value::Str(v) }).collect());
			Ok(Value::obj(vec![("views", views), ("added", added)]))
		}
		"clampFrames" => (|| -> KernelResult<Value> {
			let (lo, hi) = range_of(params)?;
			let frames: Vec<f64> = get(params, "frames").as_arr().unwrap_or(&[]).iter().map(|f| f.as_f64().unwrap_or(f64::NAN)).collect();
			let (kept, adjusted) = v3::lenient::clamp_frames(&frames, lo as f64, hi as f64);
			let mut out = vec![("frames", Value::Arr(kept.into_iter().map(num).collect()))];
			if let Some(a) = adjusted {
				out.push(("adjusted", Value::Str(a)));
			}
			Ok(Value::obj(out))
		})(),
		"takeConstants" => Ok(Value::obj(vec![
			("hiddenShare", num(v3::sightline::HIDDEN_SHARE)),
			("traceColors", Value::Arr(v3::beats::TRACE_COLORS.iter().map(|c| Value::str(*c)).collect())),
		])),
		_ => return None,
	})
}

fn take_open(params: &Value) -> KernelResult<Value> {
	let records: Vec<Value> = get(params, "records").as_arr().unwrap_or(&[]).to_vec();
	let model = params.get("model").and_then(Value::as_str);
	Ok(match open(get(params, "take"), model, &records) {
		Ok(None) => Value::obj(vec![("handle", Value::Null), ("skip", Value::Bool(true))]),
		Ok(Some(take)) => {
			let (f0, frames) = (take.view.out().f0(), take.view.out().frames_len());
			Value::obj(vec![("handle", num(keep(take) as f64)), ("f0", num(f0 as f64)), ("frames", num(frames as f64))])
		}
		Err(reason) => Value::obj(vec![("handle", Value::Null), ("reason", Value::Str(reason))]),
	})
}

fn blockers(params: &Value) -> KernelResult<Value> {
	let take = take_of(params)?;
	let eye = read_v3(get(params, "eye")).ok_or_else(|| invalid("\"eye\" is [x, y, z]", "$.params.eye"))?;
	let f = get(params, "frame").as_f64().unwrap_or(f64::NAN) as i64;
	let focus = take.view.focus_points(f, &strings(get(params, "focus")));
	let records = params.get("records").and_then(Value::as_arr);
	let solids = take.solids(records)?;
	let list: Vec<(String, &dyn Solid)> = solids.iter().map(|(id, s)| (id.clone(), s as &dyn Solid)).collect();
	let b = match params.get("place").filter(|p| matches!(p, Value::Obj(_))) {
		Some(character) => {
			let placed = take.placed(character);
			match placed.as_ref() {
				Some(states) => v3::sightline::blockers_at(&v3::placed_out::PlacedOut { inner: take.view.out(), states }, eye, f, &focus, &list),
				None => v3::sightline::blockers_at(take.view.out(), eye, f, &focus, &list),
			}
		}
		None => v3::sightline::blockers_at(take.view.out(), eye, f, &focus, &list),
	};
	Ok(Value::obj(vec![("share", num(b.share)), ("by", Value::Arr(b.by.into_iter().map(Value::Str).collect()))]))
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	fn run(name: &str, params: &str) -> Value {
		call(name, &parse(params).unwrap()).expect("a method of this module").unwrap_or_else(|e| panic!("{name}: {}", e.to_value().to_json()))
	}

	// the cup pick of test/motion3/verify-motion3-visual.mjs: a carried cylinder, a near goal
	const SPEC: &str = r#"{"schema":"cozyclay.motion-spec.v1","fps":24,"frames":48,"use":[{"skill":"standIdle","args":{"at":[0,0],"heading":0},"f0":0}],"props":{"grip":{"hand":"r","origin":["RightHandIndex2","RightHandMiddle2"]}},"keys":[{"f":10,"set":{"armw_r":1,"hand_r":[-0.25,0.95,0.25]}},{"f":30,"set":{"armw_r":1,"hand_r":[-0.2,1.4,0.3]}}],"objects":{"cylinder":{"prop":"grip","grab":20,"release":40}},"goals":[{"name":"cup up","near":["object:cylinder.top","landmark:mouth"],"tol":0.06,"at":[30,40]}]}"#;
	const RECORDS: &str = r#"[{"id":"cylinder","renderer":"cylinder","x":-0.25,"y":0.8,"z":0.25,"rot":0,"footprint":{"width":0.08,"depth":0.08},"height":0.12},{"id":"wall","renderer":"cube","x":0,"y":0,"z":3,"rot":0,"footprint":{"width":4,"depth":0.2},"height":3}]"#;

	fn opened() -> String {
		let a = run("takeOpen", &format!(r#"{{"take":{{"schema":"cozyclay.take.v3","rig":"x-bot-tpose","spec":{SPEC}}},"records":{RECORDS}}}"#));
		assert_eq!(get(&a, "frames"), &num(48.0), "{}", a.to_json());
		get(&a, "handle").to_json()
	}

	#[test]
	fn a_take_opens_and_answers_its_trace_beats_and_refs() {
		let h = opened();
		let trace = run("takeTraceSeries", &format!(r#"{{"handle":{h},"range":[0,99]}}"#));
		assert_eq!(get(&trace, "range").to_json(), "[0,47]");
		let names: Vec<String> = get(&trace, "series").as_arr().unwrap().iter().map(|s| get(s, "name").as_str().unwrap().to_string()).collect();
		assert_eq!(names, ["hand_l.y", "hand_r.y", "near cup up", "grip to cylinder"]);
		let hand = &get(&trace, "series").as_arr().unwrap()[1];
		assert_eq!(get(hand, "maxAt"), &num(30.0));
		assert!((get(hand, "max").as_f64().unwrap() - 1.4).abs() < 0.02);
		// marks: the beat starts, then grab 20 and release 40
		let marks = get(&trace, "marks").as_arr().unwrap();
		assert_eq!(&marks[marks.len() - 2..], &[num(20.0), num(40.0)]);
		let beats = run("takeBeatFrames", &format!(r#"{{"handle":{h},"range":[0,47],"even":[0,9,19,28,38,47]}}"#));
		let picks = get(&beats, "picks").as_arr().unwrap();
		assert!(picks.iter().any(|p| get(p, "f") == &num(20.0) && get(p, "why").as_str() == Some("grab cylinder")));
		assert!(picks.iter().any(|p| get(p, "f") == &num(40.0) && get(p, "why").as_str() == Some("release cylinder")));
		let grabs = run("takeGrabReleases", &format!(r#"{{"handle":{h}}}"#));
		// the timeline's grab event, then spec.objects' grab and release, sorted by frame
		assert_eq!(get(&grabs, "rows").to_json(), r#"[{"f":20,"why":"grab cylinder"},{"f":20,"why":"grab cylinder"},{"f":40,"why":"release cylinder"}]"#);
		let ok = run("takeCheckRef", &format!(r#"{{"handle":{h},"at":"focus[0]","ref":"joint:LeftHand"}}"#));
		assert_eq!(get(&ok, "ok"), &Value::Bool(true));
		let bad = run("takeCheckRef", &format!(r#"{{"handle":{h},"at":"focus[0]","ref":"object:mug"}}"#));
		assert_eq!(get(&bad, "ok"), &Value::Bool(false));
		assert!(get(&bad, "message").as_str().unwrap().starts_with(r#"focus[0] "object:mug""#), "{}", bad.to_json());
		assert_eq!(get(&run("takeClose", &format!(r#"{{"handle":{h}}}"#)), "closed"), &Value::Bool(true));
		assert!(call("takeTraceSeries", &parse(&format!(r#"{{"handle":{h},"range":[0,1]}}"#)).unwrap()).unwrap().is_err());
	}

	#[test]
	fn views_frame_the_trail_and_project_it_and_a_wall_hides_the_character() {
		let h = opened();
		let trail = run("takeTrailPoints", &format!(r#"{{"handle":{h},"ref":"joint:RightHand","range":[0,47]}}"#));
		let points = get(&trail, "points").clone();
		assert_eq!(points.as_arr().unwrap().len(), 48);
		let cams = run("takeViewCameras", &format!(r#"{{"handle":{h},"views":["front","top"],"frames":[10,30],"focus":["joint:RightHand"],"trails":[{}]}}"#, points.to_json()));
		let cams = get(&cams, "cameras").as_arr().unwrap();
		assert_eq!(cams.len(), 2);
		let front = cams[0].to_json();
		// the front camera stands before the character (it faces +z) and sees every trail point
		assert!(read_v3(get(&cams[0], "eye")).unwrap()[2] > read_v3(get(&cams[0], "target")).unwrap()[2]);
		let px = run("viewProject", &format!(r#"{{"camera":{front},"points":{},"width":100,"height":100}}"#, Value::Arr(points.as_arr().unwrap().iter().map(|q| get(q, "p").clone()).collect()).to_json()));
		assert!(get(&px, "pixels").as_arr().unwrap().iter().all(|q| q.as_arr().is_some_and(|q| q.iter().all(|v| (0.0..=100.0).contains(&v.as_f64().unwrap())))), "{}", px.to_json());
		// the hand travels farther than its size: the view rides with it, moved by its travel at the frame
		let at = run("viewCameraAt", &format!(r#"{{"camera":{front},"frame":10}}"#));
		let (eye, moved, d) = (read_v3(get(&cams[0], "eye")).unwrap(), read_v3(get(get(&at, "camera"), "eye")).unwrap(), read_v3(get(get(&cams[0], "ride"), "10")).unwrap());
		assert!((0..3).all(|i| (moved[i] - (eye[i] + d[i])).abs() < 1e-12), "{moved:?}");
		let still = run("viewCameraAt", &format!(r#"{{"camera":{front},"frame":11}}"#));
		assert_eq!(get(get(&still, "camera"), "eye"), get(&cams[0], "eye"));
		// from behind the wall (z 3) the character is hidden; from the front of it, not
		let behind = run("takeBlockersAt", &format!(r#"{{"handle":{h},"eye":[0,1,6],"frame":10}}"#));
		assert_eq!(get(&behind, "by").to_json(), r#"["wall"]"#);
		assert!(get(&behind, "share").as_f64().unwrap() > 0.5);
		let clear = run("takeBlockersAt", &format!(r#"{{"handle":{h},"eye":[0,1,2],"frame":10}}"#));
		assert_eq!(get(&clear, "share"), &num(0.0));
		// placed 5 m to the side the wall no longer stands between
		let moved = run("takeBlockersAt", &format!(r#"{{"handle":{h},"eye":[0,1,6],"frame":10,"place":{{"x":6,"y":0,"z":0,"rot":0,"bodyScale":1}}}}"#));
		assert_eq!(get(&moved, "share"), &num(0.0), "{}", moved.to_json());
	}

	// the synthetic beats of test/motion3/verify-motion3-visual.mjs (the JS's own cases)
	#[test]
	fn beats_pick_grabs_starts_and_worst_frames_in_that_order() {
		let timeline = parse(r#"[{"beat":"standIdle","f":[0,11],"events":[]},{"beat":"walkTo","f":[12,86],"events":[]},{"beat":"reachGrip","f":[87,140],"events":[{"f":104,"object":"empty-2","event":"grab"},{"f":106,"object":"empty-2","event":"show"}]},{"beat":"keys","f":[141,279],"events":[{"f":160,"object":"empty-2","event":"release"}]}]"#).unwrap();
		let groups = parse(r#"[{"kind":"GOAL","subject":"cup at mouth: 0.31 m at f150 (needs <= 0.06)","worstFrame":150},{"kind":"COLLIDE","subject":"thigh_r x cube","worstFrame":62},{"kind":"SLIDE","subject":"foot_l","worstFrame":200}]"#).unwrap();
		let even = [0.0, 56.0, 112.0, 167.0, 223.0, 279.0];
		let (tl, gs) = (timeline.as_arr().unwrap(), groups.as_arr().unwrap());
		let b = v3::beats::beat_frames(0, 279, &even, tl, gs, &Value::Null, &[], 6);
		let why = |f: f64| b.picks.iter().find(|p| p.f == f).map(|p| p.why.clone()).unwrap_or_default();
		assert_eq!(b.frames.len(), 6);
		assert_eq!((why(104.0), why(160.0)), ("grab empty-2".into(), "release empty-2".into()));
		assert_eq!((why(0.0), why(12.0), why(87.0), why(141.0)), ("start standIdle".into(), "start walkTo".into(), "start reachGrip".into(), "start keys".into()));
		// no timeline: the top 2 groups' worst frames, then even fill clear of them
		let w = v3::beats::beat_frames(0, 279, &even, &[], gs, &Value::Null, &[], 6);
		assert!(w.picks.iter().any(|p| p.f == 150.0 && p.why == "worst GOAL cup at mouth") && w.picks.iter().any(|p| p.f == 62.0 && p.why == "worst COLLIDE thigh_r x cube"));
		assert!(!w.frames.contains(&200.0) && w.picks.iter().filter(|p| p.why == "even").count() == 4);
		assert!(w.frames.windows(2).all(|p| p[1] - p[0] > 3.0));
		// frames outside the range are never picked
		let o = v3::beats::beat_frames(24, 71, &[24.0, 33.0, 43.0, 52.0, 62.0, 71.0], tl, gs, &Value::Null, &[], 6);
		assert!(o.frames.iter().all(|f| (24.0..=71.0).contains(f)) && o.picks.iter().any(|p| p.f == 62.0));
		// nothing to read: the even frames
		assert_eq!(v3::beats::beat_frames(0, 279, &even, &[], &[], &Value::Null, &[], 6).frames, even.to_vec());
	}

	#[test]
	fn plain_reads_answer_as_the_js_does() {
		let d = run("viewDepth", r#"{"views":["front","three-quarter"]}"#);
		assert_eq!(get(&d, "views").to_json(), r#"["front","three-quarter","side"]"#);
		assert_eq!(get(get(&d, "added"), "view"), &Value::str("side"));
		assert_eq!(get(&run("viewDepth", r#"{"views":["front","side"]}"#), "added"), &Value::Null);
		let c = run("clampFrames", r#"{"frames":[10,60,70],"range":[0,47]}"#);
		assert_eq!(c.to_json(), r#"{"frames":[10,47],"adjusted":"frames 60, 70 lie outside 0..47: drawn at 47"}"#);
		let b = run("takeBeatFrames", r#"{"handle":null,"range":[0,10],"even":[0,5,10],"count":3}"#);
		assert_eq!(get(&b, "frames").to_json(), "[0,5,10]");
		assert_eq!(get(&run("takeConstants", "{}"), "hiddenShare"), &num(0.5));
		// not a v3 take: skipped; a raw track that does not decode: the decode's reason
		assert_eq!(get(&run("takeOpen", r#"{"take":{"schema":"cozyclay.take.v2"}}"#), "skip"), &Value::Bool(true));
		let raw = run("takeOpen", r#"{"take":{"schema":"cozyclay.take.v3","rig":"x-bot-tpose","spec":{"raw":{"frames":2}}}}"#);
		assert!(get(&raw, "reason").as_str().is_some_and(|r| r.starts_with("RAW_TRACK_INVALID: ")), "{}", raw.to_json());
	}

	/// codec.js toBase64 of little-endian Float32 numbers.
	fn floats_b64(values: &[f32]) -> String {
		const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
		let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
		let mut out = String::new();
		for c in bytes.chunks(3) {
			let t = ((c[0] as u32) << 16) | ((*c.get(1).unwrap_or(&0) as u32) << 8) | *c.get(2).unwrap_or(&0) as u32;
			out.push(ABC[(t >> 18) as usize] as char);
			out.push(ABC[((t >> 12) & 63) as usize] as char);
			out.push(if c.len() > 1 { ABC[((t >> 6) & 63) as usize] as char } else { '=' });
			out.push(if c.len() > 2 { ABC[(t & 63) as usize] as char } else { '=' });
		}
		out
	}

	#[test]
	fn a_raw_track_take_opens_as_its_own_track() {
		// the X Bot at rest for 24 frames, its hips 1 m up; a cube its track lifts from the floor to 0.92 m
		let sk = cc_pose::m::motion3_rigs_index::skeleton_for_typed("x-bot-tpose").unwrap();
		let (f, b) = (24usize, sk.names.len());
		let rot: Vec<f32> = (0..f * b).flat_map(|_| [0.0f32, 0.0, 0.0, 1.0]).collect();
		let hips: Vec<f32> = (0..f).flat_map(|_| [0.0f32, 1.0, 0.0]).collect();
		let pos: Vec<f32> = (0..f).flat_map(|i| [0.0f32, 0.04 * i as f32, 0.5]).collect();
		let quat: Vec<f32> = (0..f).flat_map(|_| [0.0f32, 0.0, 0.0, 1.0]).collect();
		let bones = Value::Arr(sk.names.iter().map(|n| Value::str(n.clone())).collect()).to_json();
		let raw = format!(
			r#"{{"schema":"cozyclay.raw-track.v1","rig":"x-bot-tpose","fps":24,"frames":{f},"bones":{bones},"rot":"{}","hips":"{}","objects":{{"box":{{"pos":"{}","quat":"{}"}}}}}}"#,
			floats_b64(&rot),
			floats_b64(&hips),
			floats_b64(&pos),
			floats_b64(&quat)
		);
		let records = r#"[{"id":"box","renderer":"cube","x":0,"y":0,"z":0.5,"rot":0,"footprint":{"width":0.2,"depth":0.2},"height":0.2}]"#;
		let a = run("takeOpen", &format!(r#"{{"take":{{"schema":"cozyclay.take.v3","rig":"x-bot-tpose","spec":{{"raw":{raw}}}}},"records":{records}}}"#));
		assert_eq!((get(&a, "f0"), get(&a, "frames")), (&num(0.0), &num(24.0)), "{}", a.to_json());
		let h = get(&a, "handle").to_json();
		// the trace: the hands' heights over the whole take
		let trace = run("takeTraceSeries", &format!(r#"{{"handle":{h},"range":[0,99]}}"#));
		assert_eq!(get(&trace, "range").to_json(), "[0,23]");
		assert!(get(&trace, "series").as_arr().unwrap().iter().any(|s| get(s, "name").as_str() == Some("hand_r.y")), "{}", trace.to_json());
		// no timeline: no marks
		assert_eq!(get(&trace, "marks").to_json(), "[]");
		// the beats: the box starts moving where its track does
		let beats = run("takeBeatFrames", &format!(r#"{{"handle":{h},"range":[0,23],"even":[0,5,9,14,18,23]}}"#));
		assert_eq!(get(&beats, "frames").as_arr().unwrap().len(), 6, "{}", beats.to_json());
		let cams = run("takeViewCameras", &format!(r#"{{"handle":{h},"views":["front","side"],"frames":[0,23]}}"#));
		assert_eq!(get(&cams, "cameras").as_arr().unwrap().len(), 2);
		let trail = run("takeTrailPoints", &format!(r#"{{"handle":{h},"ref":"joint:Hips","range":[0,23]}}"#));
		assert_eq!(get(&trail, "points").as_arr().unwrap().len(), 24);
		assert_eq!(get(&run("takeCheckRef", &format!(r#"{{"handle":{h},"at":"focus[0]","ref":"joint:LeftHand"}}"#)), "ok"), &Value::Bool(true));
		assert_eq!(get(&run("takeClose", &format!(r#"{{"handle":{h}}}"#)), "closed"), &Value::Bool(true));
	}
}
