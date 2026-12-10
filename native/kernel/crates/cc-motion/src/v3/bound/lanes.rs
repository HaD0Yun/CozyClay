//! edit_lanes `Lanes` for `Ports`: each method delegates to the port that holds the JS function it names (group
//! seam-lanes). cc-pose's skeleton and states become the compiler's with `conv`; JSON values become the JS values the
//! compiler and the second half of qa hold with `conv::js_of` / `conv::value_of`. A port that answers Err where the
//! trait has no error (the JS would throw past the caller) answers the trait's "none" (None, false).
use std::rc::Rc;

use super::super::body::{self, Body as Skin};
use super::super::bones;
use super::super::bricks::{fill_density, fill_src, Baked as BrickBaked};
use super::super::carried;
use super::super::compiler::anchors;
use super::super::compiler::arm_orient::{self, ELBOW_REST};
use super::super::compiler::channels::{self, Baked, Flow, Key};
use super::super::compiler::compile::{self as cc, CompileOpts};
use super::super::compiler::hold::{self as chold, Pose3};
use super::super::compiler::limbs;
use super::super::compiler::skeleton::Skeleton as CSkeleton;
use super::super::compiler::validate::{self, SpecOpts};
use super::super::compiler::validate_common::{self, Errs};
use super::super::compiler::validate_goals;
use super::super::compiler::vocab;
use super::super::compiler::walk;
use super::super::correct;
use super::super::edit_lanes::{ArmLandscape, Body, Ctx, Lanes, Pose};
use super::super::edit_vals::{arr, entries, get, text, truthy};
use super::super::flight;
use super::super::free_motion;
use super::super::json_patch;
use super::super::lenient;
use super::super::load;
use super::super::object_pose;
use super::super::people;
use super::super::qa::host::{self as qh, ObjBox};
use super::super::qa::index::{QaOpts, QaResult};
use super::super::qa::seam_b::{self as qb, Group};
use super::super::qa::{asked, blocking, check_names, checks, flight_checks, gait_observe, geometry, goals::GoalResult, ground, key_checks, motion_life, near, severity, spring_pivot, style, verdict, wrist_obs};
use super::super::qa_label;
use super::super::schema::fields::{PROBE_FIELDS, REF_KINDS};
use super::super::skills::{self, index::Opts as UseOpts};
use super::conv::{self, js_of, value_of};
use super::{Compiled, Ports};
use crate::js::JsVal;
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{M3, V};
use cc_pose::m::motion3_compiler_skeleton::{Skeleton, State};

// ---- shapes between the lanes ----

fn csk(sk: &Skeleton) -> CSkeleton {
	conv::compiler_skeleton(sk)
}

/// The rig as the modules that read it as JSON data read it (bones.js resolveBone: index, names; auto-spec.js
/// standY: index, restWorldPos).
pub(super) fn rig_value(names: &[String], index: &[(String, usize)], rest_world_pos: &[[f64; 3]]) -> Value {
	Value::Obj(vec![
		("index".into(), Value::Obj(index.iter().map(|(k, i)| (k.clone(), Value::Num(*i as f64))).collect())),
		("names".into(), Value::Arr(names.iter().map(|n| Value::Str(n.clone())).collect())),
		("restWorldPos".into(), Value::Arr(rest_world_pos.iter().map(|p| Value::Arr(p.iter().map(|x| Value::Num(*x)).collect())).collect())),
	])
}

fn sk_value(sk: &Skeleton) -> Value {
	rig_value(&sk.names, &sk.index, &sk.rest_world_pos)
}

/// resolveBone(sk, name).bone on the compiler's skeleton (object-pose.js, refs.js).
pub(super) fn bone_of(sk: &CSkeleton, name: &str) -> Option<String> {
	let mut index: Vec<(String, usize)> = sk.index.iter().map(|(k, v)| (k.clone(), *v)).collect();
	index.sort_by_key(|(_, i)| *i);
	bones::resolve_bone(&rig_value(&sk.names, &index, &[]), Some(&Value::str(name))).0
}

fn epose(p: &Pose3) -> Pose {
	Pose { pos: p.pos, r: p.r }
}
fn p3(p: &Pose) -> Pose3 {
	Pose3 { pos: p.pos, r: p.r }
}

/// A motion box as qa/geometry.js reads it.
fn obj_box(b: &Body) -> ObjBox {
	ObjBox { pos: b.pos, r: b.r, half: b.has_half.then_some(b.half), ignore: b.ignore }
}

/// spec keys (JSON) as the compiler holds them; Err for a value that is no list (`[...keys]` throws).
fn keys_of(keys: &Value) -> Result<Vec<Key>, String> {
	match keys {
		Value::Arr(list) => Ok(list.iter().map(|k| Key::from_js(&js_of(k))).collect()),
		_ => Err(format!("TypeError: keys is not iterable ({})", vocab::fmt(&js_of(keys)))),
	}
}

fn keys_value(keys: &[Key]) -> Value {
	Value::Arr(keys.iter().map(|k| value_of(&k.to_js())).collect())
}

/// The baked channels as the JS object: { channel: [value per frame] }.
pub(super) fn baked_value(b: &Baked) -> Value {
	Value::Obj(b.iter().map(|(k, v)| (k.clone(), Value::Arr(v.iter().map(|c| value_of(&c.to_js())).collect()))).collect())
}

/// channels.js flowOptions' answer as the JS object { smooth, lag, overlap, headLead, seed, hands: { l, r } }.
fn flow_value(f: &Flow) -> Value {
	let hands = |h: &[(f64, f64)]| Value::Arr(h.iter().map(|(a, b)| Value::Arr(vec![Value::Num(*a), Value::Num(*b)])).collect());
	Value::Obj(vec![
		("smooth".into(), Value::Bool(f.smooth)),
		("lag".into(), Value::Obj(f.lag.iter().map(|(k, v)| (k.clone(), Value::Num(*v))).collect())),
		("overlap".into(), Value::Num(f.overlap)),
		("headLead".into(), Value::Num(f.head_lead)),
		("seed".into(), Value::Str(f.seed.clone())),
		("hands".into(), Value::Obj(vec![("l".into(), hands(&f.hands[0])), ("r".into(), hands(&f.hands[1]))])),
	])
}

/// The JS flow options object back as the compiler's Flow (bakeChannels reads it as it is).
fn flow_of(v: &Value) -> Flow {
	if v.is_null() {
		return Flow::default();
	}
	let nan = |x: &Value| x.as_f64().unwrap_or(f64::NAN);
	let pair = |k: &str| -> Vec<(f64, f64)> { arr(get(get(v, "hands"), k)).iter().map(|p| (arr(p).first().map_or(f64::NAN, nan), arr(p).get(1).map_or(f64::NAN, nan))).collect() };
	Flow {
		smooth: get(v, "smooth") != &Value::Bool(false),
		lag: entries(get(v, "lag")).iter().map(|(k, x)| (k.clone(), nan(x))).collect(),
		overlap: nan(get(v, "overlap")),
		head_lead: nan(get(v, "headLead")),
		seed: get(v, "seed").as_str().unwrap_or_default().to_string(),
		hands: [pair("l"), pair("r")],
	}
}

/// compileMotion's opts { window, keys, fixes, selfRepair }.
fn compile_opts(opts: &Value) -> Result<CompileOpts, String> {
	let w = get(opts, "window");
	let window = truthy(w).then(|| (arr(w).first().and_then(Value::as_f64).unwrap_or(f64::NAN), arr(w).get(1).and_then(Value::as_f64).unwrap_or(f64::NAN)));
	let keys = if get(opts, "keys").is_null() { None } else { Some(keys_of(get(opts, "keys"))?) };
	Ok(CompileOpts { window, keys, fixes: get(opts, "fixes") != &Value::Bool(false), self_repair: get(opts, "selfRepair") != &Value::Bool(false) })
}

/// A QA issue group (JSON) as qa/severity.js and qa/verdict.js read it.
fn group_of(g: &Value) -> Group {
	let n = |k: &str| get(g, k).as_f64().unwrap_or(f64::NAN);
	let i = |k: &str| get(g, k).as_f64().map_or(0, |x| x as i64);
	let s = |k: &str| get(g, k).as_str().map(String::from);
	Group {
		kind: text(get(g, "kind")),
		subject: text(get(g, "subject")),
		count: n("count"),
		worst: n("worst"),
		worst_frame: i("worstFrame"),
		first: i("first"),
		last: i("last"),
		limit: n("limit"),
		excess: get(g, "excess").as_f64(),
		severity: get(g, "severity").as_f64(),
		cause: s("cause"),
		hint: s("hint"),
		patch: get(g, "patch").as_arr().map(|p| p.iter().map(js_of).collect()),
		..Default::default()
	}
}

/// runMotionQa's answer (JSON) as qa/verdict.js reads it; None for null (the JS's `qa?.`).
fn qa_of(qa: &Value) -> Option<QaResult> {
	if qa.is_null() {
		return None;
	}
	let u = |k: &str| get(qa, k).as_f64().map_or(0, |x| x as usize);
	Some(QaResult {
		ok: truthy(get(qa, "ok")),
		total: u("total"),
		problems: u("problems"),
		goals: (!get(qa, "goals").is_null()).then(|| js_of(get(qa, "goals"))),
		groups: arr(get(qa, "groups")).iter().map(group_of).collect(),
		warnings: arr(get(qa, "warnings")).iter().map(js_of).collect(),
	})
}

/// qa.goals (goals.js results) as observeAsked reads them.
fn goal_result(r: &Value) -> GoalResult {
	GoalResult {
		name: text(get(r, "name")),
		kind: text(get(r, "kind")),
		ok: truthy(get(r, "ok")),
		value: get(r, "value").as_f64(),
		at: get(r, "at").as_f64().map(|x| x as i64),
		need: get(r, "need").as_f64(),
	}
}

fn strings(v: Vec<String>) -> Value {
	Value::Arr(v.into_iter().map(Value::Str).collect())
}

// ---- the readers of a compile result, generic over how the compile is held ----

/// resolveAnchor(out.ctx, name, frames[i].s, { ...frames[i].diag, frame: f }, frames[i].c).
pub(super) fn anchor_at<O: std::ops::Deref<Target = cc::Out>>(c: &Compiled<O>, name: &str, i: usize, f: i64) -> Option<V> {
	let fr = c.out.frames.borrow().get(i).cloned().flatten()?;
	let mut diag = fr.diag.clone();
	diag.frame = Some(f as f64);
	anchors::resolve_anchor(&c.out, name, &fr.s, &diag, &fr.c, None).ok()
}

/// objectBoxesAt(out, id, f) as motion boxes.
pub(super) fn boxes_at<O: std::ops::Deref<Target = cc::Out>>(c: &Compiled<O>, id: &str, f: i64) -> Option<Vec<Body>> {
	let boxes = object_pose::object_boxes_at(c, id, f as f64).ok().flatten()?;
	Some(boxes.into_iter().map(|(_, b)| Body::new(b.pos, b.r, b.half)).collect())
}

/// `performance.now()`: ms since the first call. The browser module (wasm32) has no clock of its own: the module that
/// links this crate gives the host's with `set_clock` (cc-wasm: the page's performance.now); without one, 0, and the
/// time limits of repair, thin and compile-job never cut a run short.
#[cfg(not(target_arch = "wasm32"))]
fn clock_ms() -> f64 {
	static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
	START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64() * 1000.0
}
#[cfg(target_arch = "wasm32")]
thread_local! {
	static CLOCK: std::cell::Cell<Option<fn() -> f64>> = const { std::cell::Cell::new(None) };
}
#[cfg(target_arch = "wasm32")]
fn clock_ms() -> f64 {
	CLOCK.with(|c| c.get().map_or(0.0, |now| now()))
}
/// The host's clock in ms for the browser module (see clock_ms); native builds keep their own.
#[cfg(target_arch = "wasm32")]
pub fn set_clock(now: fn() -> f64) {
	CLOCK.with(|c| c.set(Some(now)));
}
#[cfg(not(target_arch = "wasm32"))]
pub fn set_clock(_now: fn() -> f64) {}

impl Lanes for Ports {
	type Out = Compiled;
	type BendPlane = [f64; 3];
	type Skin = Rc<Skin>;
	fn now_ms(&self) -> f64 {
		clock_ms()
	}
	fn resolve_bone(&self, sk: &Skeleton, name: &str) -> (Option<String>, String) {
		bones::resolve_bone(&sk_value(sk), Some(&Value::str(name)))
	}
	fn object_boxes_at(&self, out: &Compiled, id: &str, f: i64) -> Option<Vec<Body>> {
		boxes_at(out, id, f)
	}
	fn parts_of(&self, scene: &Value, id: &str) -> Vec<String> {
		object_pose::parts_of(scene, id)
	}
	fn in_hand_at(&self, o: &Value, f: i64) -> bool {
		object_pose::in_hand_at(o, f as f64)
	}
	fn root_pose_at(&self, out: &Compiled, id: &str, f: i64) -> Option<Pose> {
		object_pose::root_pose_at(out, id, f as f64, None).ok().flatten().map(|p| epose(&p))
	}
	fn span_of(&self, out: &Compiled, o: &Value) -> (f64, f64) {
		object_pose::span_of(out, o)
	}
	fn rider_of(&self, out: &Compiled, id: &str) -> bool {
		object_pose::rider_of(out, id).ok().flatten().is_some()
	}
	fn is_carried(&self, o: &Value) -> bool {
		carried::is_carried(o)
	}
	fn is_follow(&self, o: &Value) -> bool {
		carried::is_follow(o)
	}
	fn is_switch(&self, o: &Value) -> bool {
		carried::is_switch(o)
	}
	fn moves_record(&self, o: &Value) -> bool {
		carried::moves_record(o)
	}
	fn is_free(&self, o: &Value) -> bool {
		free_motion::is_free(o)
	}
	/// carriedPose(sk, spec, s, { prop }, fixed)
	fn carried_pose(&self, sk: &Skeleton, spec: &Value, s: &State, prop: &str, fixed: bool) -> Pose {
		let o = Value::Obj(vec![("prop".into(), Value::str(prop))]);
		epose(&carried::carried_pose(&csk(sk), spec, &conv::compiler_state(s), &o, fixed))
	}
	fn compose(&self, a: &Pose, b: &Pose) -> Pose {
		epose(&carried::compose(&p3(a), &p3(b)))
	}
	fn relative(&self, a: &Pose, b: &Pose) -> Pose {
		epose(&carried::relative(&p3(a), &p3(b)))
	}
	fn free_g(&self) -> f64 {
		free_motion::G
	}
	fn flight_time(&self, h: f64, vy: f64, g: f64) -> f64 {
		flight::flight_time(h, vy, g)
	}
	fn person_joint(&self, scene: &Value, id: &str, bone: &str, f: i64) -> Option<V> {
		people::person_joint(scene, id, bone, f as f64)
	}
	fn people_list(&self, scene: &Value) -> String {
		people::people_list(scene)
	}
	fn object_ok(&self, err: &mut dyn FnMut(String), scene: &Value, tag: &str, name: &str, groups: bool) -> bool {
		let mut errs = Errs { errors: Vec::new(), lenient: false, max_found: usize::MAX };
		let ok = validate_common::object_ok(&mut errs, &js_of(scene), tag, &JsVal::Str(name.to_string()), groups);
		for e in errs.errors {
			err(e);
		}
		ok
	}
	fn resolve_anchor(&self, out: &Compiled, name: &str, i: usize, f: i64) -> Option<V> {
		anchor_at(out, name, i, f)
	}
	fn did_you_mean(&self, name: &str, options: &[String]) -> String {
		vocab::did_you_mean(name, options)
	}
	fn fmt(&self, v: Option<&Value>) -> String {
		match v {
			Some(v) => vocab::fmt(&js_of(v)),
			None => vocab::fmt(&JsVal::Undef),
		}
	}
	fn canonical_goals(&self, goals: &Value) -> Option<Value> {
		let g = js_of(goals);
		let c = validate_goals::canonical_goals(&g);
		(c != g).then(|| value_of(&c))
	}
	fn palm_axes(&self, sk: &Skeleton, s: &State, side: &str) -> (V, V, V) {
		let a = limbs::palm_axes(&csk(sk), &conv::compiler_state(s), side);
		(a.d, a.l, a.n)
	}
	fn landscape<'a>(&'a self, sk: &'a Skeleton, s: &'a State, side: &str, hand: &M3, w: V, plane: &[f64; 3]) -> Box<dyn ArmLandscape + 'a> {
		Box::new(arm_orient::landscape(&csk(sk), &conv::compiler_state(s), side, hand, w, *plane, ELBOW_REST, 0.0, false))
	}
	fn bend_plane(&self, sk: &Skeleton, s: &State, side: &str) -> [f64; 3] {
		chold::bend_plane(&csk(sk), &conv::compiler_state(s), side)
	}
	fn body_for(&self, sk: &Skeleton) -> Option<Rc<Skin>> {
		body::body_for(&csk(sk))
	}
	fn segment_depth(&self, skin: &Rc<Skin>, sk: &Skeleton, s: &State, bone: usize, a: V, b: V) -> f64 {
		body::segment_depth(skin, &csk(sk), &conv::compiler_state(s), bone, a, b)
	}
	fn sd_box(&self, p: V, b: &Body) -> f64 {
		geometry::sd_box(p, &obj_box(b))
	}
	fn box_normal(&self, p: V, b: &Body) -> V {
		geometry::box_normal(p, &obj_box(b))
	}
	/// segPoints(a, b) (n = 9)
	fn seg_points(&self, a: V, b: V) -> Vec<V> {
		geometry::seg_points(a, b, 9)
	}
	fn capsules_for(&self, sk: &Skeleton) -> Vec<(String, String, String, f64)> {
		geometry::capsules_for(&conv::qa_skeleton(&csk(sk)))
	}
	fn qa_limit(&self, name: &str) -> f64 {
		checks::qa_limit(name)
	}
	fn ground_sole(&self, out: &Compiled, i: usize, side: &str) -> Option<(V, V)> {
		out.pose_state(i)?;
		let g = ground::ground_sole(out as &dyn qh::Out, i, side);
		Some((g.get("heel"), g.get("ball")))
	}
	fn ref_kinds(&self) -> Vec<String> {
		REF_KINDS.iter().map(|k| k.to_string()).collect()
	}
	fn probe_fields(&self) -> Vec<String> {
		PROBE_FIELDS.iter().map(|k| k.to_string()).collect()
	}
	fn clamp_probe(&self, frames: &Value, last: f64, at: &str, notes: &mut Vec<String>) -> Option<[f64; 2]> {
		lenient::clamp_probe(frames, last, at, notes)
	}
	fn fit_every(&self, every: f64, span: f64, max: f64, at: &str, notes: &mut Vec<String>) -> f64 {
		lenient::fit_every(every, span, max, at, notes)
	}
	fn relax_spec(&self, spec: Value, scene: &Value, notes: &mut Vec<String>, sk: &Skeleton) -> Value {
		lenient::relax_spec(self, spec, scene, notes, Some(sk))
	}
	fn skill_info(&self) -> &Value {
		skills::info::skill_info(self)
	}
	/// expandUse(spec, ctx): ctx carries no auto and no fit.
	fn expand_use(&self, spec: &Value, ctx: &mut Ctx) -> Result<(Value, Value), String> {
		let opts = UseOpts { sk: ctx.sk, scene: ctx.scene, lenient: ctx.lenient, auto: false, fit: None };
		let (spec, used) = skills::index::expand_use(self, spec, &opts)?;
		Ok((spec, Value::Arr(used)))
	}
	fn resolve_frames(&self, spec: &Value, ctx: &mut Ctx) -> Result<Value, String> {
		skills::frames_auto::resolve_frames(self, spec, ctx.sk, ctx.scene, ctx.lenient)
	}
	fn excess_of(&self, g: &Value) -> f64 {
		severity::excess_of(&group_of(g))
	}
	fn weight_of(&self, g: &Value) -> f64 {
		severity::weight_of(&group_of(g))
	}
	fn group_key(&self, g: &Value) -> String {
		severity::group_key(&text(get(g, "kind")), &text(get(g, "subject")))
	}
	fn compare_qa(&self, next: &Value, base: &Value) -> Value {
		value_of(&verdict::compare_qa(qa_of(next).as_ref(), qa_of(base).as_ref()).to_js())
	}
	fn no_worse(&self, next: &Value, base: &Value) -> bool {
		verdict::no_worse(qa_of(next).as_ref(), qa_of(base).as_ref())
	}
	fn blocking_of(&self, groups: &[Value]) -> Vec<Value> {
		blocking::blocking_of(groups)
	}
	fn blocking_count(&self, qa: &Value) -> f64 {
		blocking::blocking_count(qa) as f64
	}
	fn qa_problems(&self, qa: &Value) -> f64 {
		qa_label::qa_problems(qa)
	}
	fn apply_patch(&self, doc: &Value, patch: &Value) -> Result<Value, String> {
		json_patch::apply_patch(doc, patch, None)
	}
	/// compileMotion(spec, { sk, scene }, opts)
	fn compile_motion(&self, spec: &Value, ctx: &mut Ctx, opts: &Value) -> Result<Compiled, String> {
		let out = cc::compile_motion(&js_of(spec), Rc::new(csk(ctx.sk)), &js_of(ctx.scene), compile_opts(opts)?)?;
		Ok(Compiled::new(out))
	}
	/// validateSpec(spec, ctx). The JS mends `spec` in place (validate-mend.js) when ctx has notes; the trait hands a
	/// shared spec, so the mended copy stays here and only the notes go back.
	fn validate_spec(&self, spec: &Value, ctx: &mut Ctx) -> Result<(), String> {
		let mut s = js_of(spec);
		let sk = csk(ctx.sk);
		let scene = js_of(ctx.scene);
		validate::validate_spec(&mut s, SpecOpts { sk: Some(&sk), scene: &scene, lenient: ctx.lenient, problems: ctx.problems.clone(), notes: Some(&mut ctx.notes) })
	}
	fn expand_generators(&self, spec: &Value, sk: &Skeleton) -> Result<Value, String> {
		Ok(keys_value(&walk::expand_generators(&js_of(spec), &csk(sk))?))
	}
	fn bake_channels(&self, keys: &Value, frames: f64, flow: &Value) -> Value {
		let keys = keys_of(keys).unwrap_or_default();
		baked_value(&channels::bake_channels(&keys, frames.max(0.0).ceil() as usize, &flow_of(flow)))
	}
	/// flowOptions(flow) (seed "", no busy hands)
	fn flow_options(&self, flow: &Value) -> Value {
		flow_value(&channels::flow_options(&js_of(flow), "", [Vec::new(), Vec::new()]))
	}
	fn state_at(&self, keys: &Value, f: f64) -> Result<Value, String> {
		Ok(value_of(&walk::state_at(&keys_of(keys)?, f).to_js()))
	}
	fn prepare_spec(&self, spec: &Value, sk: &Skeleton, scene: &Value, notes: &mut Vec<String>, refusals: &mut Vec<String>) -> Result<Value, String> {
		Ok(correct::prepare_spec(self, self, spec, sk, scene, notes, refusals))
	}
	fn auto_spec(&self, spec: &Value, sk: &Skeleton) -> Value {
		super::super::auto_spec::auto_spec(spec, Some(&sk_value(sk)))
	}
	fn name_checks(&self, spec: &Value) -> Value {
		check_names::name_checks(spec)
	}
	fn is_fill_key(&self, k: &Value) -> bool {
		fill_src::is_fill_key(k)
	}
	fn classify_spans(&self, spec: &Value, baked: &Value, frames: usize) -> (Vec<String>, Vec<(f64, f64, String)>) {
		let (kinds, spans) = fill_density::classify_spans(spec, &BrickBaked(baked), frames);
		(kinds.into_iter().map(|k| k.word().to_string()).collect(), spans.into_iter().map(|s| (s.f0 as f64, s.f1 as f64, s.kind.word().to_string())).collect())
	}
	/// runMotionQa(sk, out, spec, opts) on the compile's own skeleton (out.ctx.sk is the one sk names).
	fn run_motion_qa(&self, _sk: &Skeleton, out: &Compiled, spec: &Value, opts: &Value) -> Result<Value, String> {
		let user_spec = get(opts, "userSpec");
		let o = QaOpts { explain: get(opts, "explain") != &Value::Bool(false), user_spec: (!user_spec.is_null()).then(|| js_of(user_spec)) };
		Ok(value_of(&super::super::qa::index::run_motion_qa(out.qa_sk(), out as &dyn qb::Out, &js_of(spec), &o).to_js()))
	}
	/// airRuns(out, supports) (skin on, the default)
	fn air_runs(&self, out: &Compiled, supports: &Value) -> Vec<[f64; 2]> {
		style::air_runs(out as &dyn qb::Out, &js_of(supports), true).into_iter().map(|(a, b)| [a as f64, b as f64]).collect()
	}
	fn min_flight(&self) -> f64 {
		flight_checks::MIN_FLIGHT as f64
	}
	fn observe_motion(&self, _sk: &Skeleton, out: &Compiled, checks: &Value) -> Value {
		value_of(&style::observe_motion(out.qa_sk(), out as &dyn qb::Out, &js_of(checks)))
	}
	fn held_readings(&self, out: &Compiled) -> Option<Value> {
		key_checks::held_readings(out as &dyn qb::Out).map(|v| value_of(&v))
	}
	fn observe_near(&self, _sk: &Skeleton, out: &Compiled) -> Option<Value> {
		near::observe_near(out.qa_sk(), out as &dyn qb::Out).map(|v| value_of(&v))
	}
	fn observe_wrist(&self, _sk: &Skeleton, out: &Compiled) -> Option<Value> {
		wrist_obs::observe_wrist(out.qa_sk(), out as &dyn qb::Out).map(|v| value_of(&v))
	}
	fn observe_load(&self, _sk: &Skeleton, out: &Compiled) -> Option<Value> {
		load::observe_load(out.sk(), out)
	}
	fn observe_life(&self, _sk: &Skeleton, out: &Compiled, keys: &Value) -> Value {
		value_of(&motion_life::observe_life(out.qa_sk(), out as &dyn qb::Out, &js_of(keys)))
	}
	fn observe_gait(&self, _sk: &Skeleton, out: &Compiled, keys: &Value) -> Option<Value> {
		gait_observe::observe_gait(out.qa_sk(), out as &dyn qh::Out, arr(keys))
	}
	fn spring_pivots(&self, out: &Compiled) -> Option<Value> {
		spring_pivot::spring_pivots(out as &dyn qb::Out).map(strings)
	}
	/// observeAsked(out, { used, use, checks, goals, results })
	fn observe_asked(&self, out: &Compiled, used: &Value, use_: &Value, checks: &Value, goals: &Value, results: &Value) -> Option<Value> {
		let results: Vec<GoalResult> = arr(results).iter().map(goal_result).collect();
		let a = asked::Asked { used: arr(used), use_: arr(use_), checks, goals: arr(goals), results: &results };
		asked::observe_asked(out as &dyn qh::Out, &a).map(strings)
	}
	fn units(&self, name: &str) -> String {
		match name {
			"held" => key_checks::HELD_UNITS,
			"near" => near::NEAR_UNITS,
			"wrist" => wrist_obs::WRIST_UNITS,
			"load" => load::LOAD_UNITS,
			"life" => motion_life::LIFE_UNITS,
			"gait" => gait_observe::GAIT_UNITS,
			_ => "",
		}
		.to_string()
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	fn xbot() -> Skeleton {
		conv::pose_skeleton(&super::super::super::compiler::skeleton::create_skeleton_text(super::super::super::compiler::skeleton::shipped_rig("x-bot-tpose").unwrap()).unwrap())
	}

	#[test]
	fn plain_calls_reach_their_ports() {
		let l = Ports;
		let sk = xbot();
		assert_eq!(l.resolve_bone(&sk, "hips").0.as_deref(), Some("Hips"));
		assert_eq!(l.resolve_bone(&sk, "hand_l").0.as_deref(), Some("LeftHand"));
		assert!(l.is_carried(&parse(r#"{"prop":"cup"}"#).unwrap()));
		assert!(l.is_switch(&parse(r#"{"visible":0}"#).unwrap()));
		assert_eq!(l.free_g(), 9.8);
		assert_eq!(l.qa_limit("plantH"), checks::qa_limit("plantH"));
		assert_eq!(l.seg_points([0.0; 3], [8.0, 0.0, 0.0]).len(), 9);
		let b = Body::new([0.0; 3], super::super::super::edit_lanes::IDENTITY, [0.5, 0.5, 0.5]);
		assert!((l.sd_box([0.0, 2.0, 0.0], &b) - 1.0).abs() < 1e-12);
		assert_eq!(l.box_normal([0.0, 2.0, 0.0], &b), [0.0, 1.0, 0.0]);
		assert_eq!(l.fmt(None), "undefined");
		assert_eq!(l.fmt(Some(&parse(r#"{"a":1}"#).unwrap())), r#"{"a":1}"#);
		assert_eq!(l.ref_kinds().len(), 7);
		assert_eq!(l.units("held"), key_checks::HELD_UNITS);
		assert_eq!(l.min_flight(), 3.0);
		assert_eq!(l.qa_problems(&parse(r#"{"ok":false,"groups":[{},{}]}"#).unwrap()), 2.0);
		let a = Pose { pos: [1.0, 0.0, 0.0], r: super::super::super::edit_lanes::IDENTITY };
		assert_eq!(l.relative(&a, &l.compose(&a, &a)).pos, [1.0, 0.0, 0.0]);
		assert!(l.canonical_goals(&parse(r#"[{"moved":"cup"}]"#).unwrap()).is_some());
		assert!(l.canonical_goals(&parse(r#"[{"moved":"object:cup"}]"#).unwrap()).is_none());
	}

	#[test]
	fn qa_groups_read_as_severity_and_verdict_do() {
		let l = Ports;
		let g = parse(r#"{"kind":"PEN","subject":"hand in cube-6 3.2cm f12","count":4,"worst":0.05,"limit":0.01,"severity":8}"#).unwrap();
		assert!((l.excess_of(&g) - 0.04).abs() < 1e-12);
		assert!((l.weight_of(&g) - 4.0 * (1.0 + 3.0)).abs() < 1e-12);
		assert_eq!(l.group_key(&g), severity::group_key("PEN", "hand in cube-6 3.2cm f12"));
		let base = Value::Obj(vec![("groups".into(), Value::Arr(vec![g.clone()]))]);
		let next = parse(r#"{"groups":[]}"#).unwrap();
		assert!(l.no_worse(&next, &base));
		assert!(!l.no_worse(&base, &next));
		assert_eq!(get(&l.compare_qa(&next, &base), "better"), &Value::Bool(true));
	}

	#[test]
	fn keys_bake_and_flow_as_the_compiler_does() {
		let l = Ports;
		let sk = xbot();
		let spec = parse(r#"{"schema":"cozyclay.motion-spec.v1","frames":24,"keys":[{"f":0,"set":{"yaw":0}},{"f":12,"set":{"yaw":30}},{"f":23,"set":{"yaw":30}}]}"#).unwrap();
		let keys = l.expand_generators(&spec, &sk).unwrap();
		assert_eq!(arr(&keys).len(), 3);
		let flow = l.flow_options(&Value::Null);
		assert_eq!(flow_of(&flow), channels::flow_options(&JsVal::Undef, "", [Vec::new(), Vec::new()]));
		let baked = l.bake_channels(&keys, 24.0, &flow);
		let yaw = arr(get(&baked, "yaw"));
		assert_eq!(yaw.len(), 24);
		assert_eq!(yaw[12].as_f64(), Some(30.0));
		assert_eq!(get(&l.state_at(&keys, 13.0).unwrap(), "yaw").as_f64(), Some(30.0));
		assert!(l.state_at(&Value::Null, 0.0).is_err());
		let off = l.flow_options(&Value::Bool(false));
		assert_eq!(get(&off, "smooth"), &Value::Bool(false));
		assert_eq!(flow_of(&off), channels::flow_options(&JsVal::Bool(false), "", [Vec::new(), Vec::new()]));
	}

	#[test]
	fn arm_and_skin_calls_take_the_compiler_shapes() {
		let l = Ports;
		let sk = xbot();
		let s = conv::pose_state(&super::super::super::compiler::skeleton::rest_state(&csk(&sk)));
		let (d, _, n) = l.palm_axes(&sk, &s, "Left");
		assert!((vocab_len(d) - 1.0).abs() < 1e-9 && (vocab_len(n) - 1.0).abs() < 1e-9);
		let plane = l.bend_plane(&sk, &s, "Left");
		assert!(plane.iter().all(|x| x.is_finite()));
		let hand = sk.rest_world_rot[sk.index.iter().find(|(k, _)| k == "LeftHand").unwrap().1];
		let w = s.p[sk.index.iter().find(|(k, _)| k == "LeftHand").unwrap().1].unwrap();
		let land = l.landscape(&sk, &s, "Left", &hand, w, &plane);
		assert!(land.at(0.0).2.is_finite());
		assert!(!l.capsules_for(&sk).is_empty());
		assert!(l.body_for(&sk).is_some());
		let cp = l.carried_pose(&sk, &parse(r#"{"props":{"cup":{"hand":"l","origin":["LeftHand"]}}}"#).unwrap(), &s, "cup", false);
		assert!(cp.pos.iter().all(|x| x.is_finite()));
	}

	fn vocab_len(v: V) -> f64 {
		(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
	}

	/// The X Bot and one keyed spec through compileMotion, then read back through CompiledOut. It needs compiler/seam
	/// `Env` for Ports (group seam-env): un-ignore once that is in.
	#[test]
	fn compiles_one_keyed_spec() {
		use super::super::super::edit_lanes::CompiledOut;
		super::super::super::compiler::seam::install(Rc::new(Ports));
		let l = Ports;
		let sk = xbot();
		let scene = parse("{}").unwrap();
		let mut ctx = Ctx::new(&sk, &scene, false);
		let spec = parse(r#"{"schema":"cozyclay.motion-spec.v1","fps":24,"frames":24,"keys":[{"f":0,"set":{"yaw":0}},{"f":12,"set":{"yaw":30}},{"f":23,"set":{"yaw":30}}]}"#).unwrap();
		let out = l.compile_motion(&spec, &mut ctx, &parse("{}").unwrap()).unwrap();
		assert_eq!((out.frames_len(), out.frame_count(), CompiledOut::f0(&out)), (24, 24, 0));
		assert_eq!(CompiledOut::baked(&out, "yaw").unwrap()[12], 30.0);
		assert!(out.state(23).is_some());
		let win = l.compile_motion(&spec, &mut ctx, &parse(r#"{"window":[5,9],"fixes":false}"#).unwrap()).unwrap();
		assert_eq!((win.frames_len(), CompiledOut::f0(&win)), (5, 5));
	}
}
