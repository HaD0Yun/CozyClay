//! edit_lanes `Lanes` with `Out = RawOut`: the reads views.js, beats.js and refs.js make of a raw track's out (literal.js
//! rawOut). The JS readers take any `out` by its fields, so the motion3 functions they call ran on a rawOut as on a
//! compile's out; here every function that does not read `out` is the one `Ports` holds, and the functions that read
//! `out` are written over RawOut's frames and boxes as the JS answered them there:
//!   - rawOut's ctx.spec is the raw track's own spec ({ schema, fps, frames }): it has no objects, props or anchors, so
//!     object-pose.js moverOf finds no mover for any record. objectPoseAt is then the record's scene pose (not where a
//!     track moves it: only objectsAt and actionFrames read the tracked boxes), rootPoseAt the scene pose, riderOf
//!     none, spanOf an entry's own grab and release, and refs.js answers no anchor point (it asks resolveAnchor only
//!     for an anchor the spec names).
//!   - rawCompile answers qa { groups: [] } and timeline []: no QA, compile or observation runs on a raw track, so the
//!     QA, compile and observation methods answer the trait's "none" (None, empty, Err) and are reached by no reader
//!     of a raw take.
use std::rc::Rc;

use super::super::body::Body as Skin;
use super::super::edit_lanes::{ArmLandscape, Body, Ctx, Lanes, Pose};
use super::super::edit_vals::get;
use super::super::free_motion::{rest_of, BoxPose};
use super::super::object_pose::parts_of;
use super::raw_out::RawOut;
use super::Ports;
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{M3, V};
use cc_pose::m::motion3_compiler_skeleton::{Skeleton, State};

/// The motion3 functions over a raw track's out (literal.js rawOut).
#[derive(Clone, Copy, Debug, Default)]
pub struct RawPorts;

const NOT_COMPILED: &str = "a raw track is used as written: no compile runs on it";

impl Lanes for RawPorts {
	type Out = RawOut;
	type BendPlane = [f64; 3];
	type Skin = Rc<Skin>;
	fn now_ms(&self) -> f64 {
		Ports.now_ms()
	}
	fn resolve_bone(&self, sk: &Skeleton, name: &str) -> (Option<String>, String) {
		Ports.resolve_bone(sk, name)
	}
	/// object-pose.js objectBoxesAt(out, id, f): null outside the take's frames or for an id the scene does not know;
	/// else each part at objectPoseAt, which with no mover in the raw spec is `{ pos: rest.pos, R: rest.R }`.
	fn object_boxes_at(&self, out: &RawOut, id: &str, f: i64) -> Option<Vec<Body>> {
		let scene = &out.scene;
		let parts = parts_of(scene, id);
		if f < 0 || f as usize >= out.frames.len() || parts.is_empty() {
			return None;
		}
		let nan = [f64::NAN; 3];
		Some(
			parts
				.iter()
				.map(|p| {
					let half = BoxPose::of(get(get(scene, "objects"), p)).half;
					match rest_of(scene, p) {
						Some(rest) => Body::new(rest.pos, rest.r, half),
						None => Body::new(nan, [nan; 3], half),
					}
				})
				.collect(),
		)
	}
	fn parts_of(&self, scene: &Value, id: &str) -> Vec<String> {
		Ports.parts_of(scene, id)
	}
	fn in_hand_at(&self, o: &Value, f: i64) -> bool {
		Ports.in_hand_at(o, f)
	}
	/// rootPoseAt(out, id, f): no spec entry moves `id`, so basePoseAt's scene pose (null for an unknown id).
	fn root_pose_at(&self, out: &RawOut, id: &str, _f: i64) -> Option<Pose> {
		rest_of(&out.scene, id).map(|p| Pose { pos: p.pos, r: p.r })
	}
	/// spanOf(out, o): [grab ?? 0, release ?? frameCount - 1] (a raw out has no time map).
	fn span_of(&self, out: &RawOut, o: &Value) -> (f64, f64) {
		let release = get(o, "release").as_f64().unwrap_or(out.frame_count as f64 - 1.0);
		(get(o, "grab").as_f64().unwrap_or(0.0), release)
	}
	/// riderOf(out, id): only a carry with a release has a rider; the raw spec has no carries.
	fn rider_of(&self, _out: &RawOut, _id: &str) -> bool {
		false
	}
	fn is_carried(&self, o: &Value) -> bool {
		Ports.is_carried(o)
	}
	fn is_follow(&self, o: &Value) -> bool {
		Ports.is_follow(o)
	}
	fn is_switch(&self, o: &Value) -> bool {
		Ports.is_switch(o)
	}
	fn moves_record(&self, o: &Value) -> bool {
		Ports.moves_record(o)
	}
	fn is_free(&self, o: &Value) -> bool {
		Ports.is_free(o)
	}
	fn carried_pose(&self, sk: &Skeleton, spec: &Value, s: &State, prop: &str, fixed: bool) -> Pose {
		Ports.carried_pose(sk, spec, s, prop, fixed)
	}
	fn compose(&self, a: &Pose, b: &Pose) -> Pose {
		Ports.compose(a, b)
	}
	fn relative(&self, a: &Pose, b: &Pose) -> Pose {
		Ports.relative(a, b)
	}
	fn free_g(&self) -> f64 {
		Ports.free_g()
	}
	fn flight_time(&self, h: f64, vy: f64, g: f64) -> f64 {
		Ports.flight_time(h, vy, g)
	}
	fn person_joint(&self, scene: &Value, id: &str, bone: &str, f: i64) -> Option<V> {
		Ports.person_joint(scene, id, bone, f)
	}
	fn people_list(&self, scene: &Value) -> String {
		Ports.people_list(scene)
	}
	fn object_ok(&self, err: &mut dyn FnMut(String), scene: &Value, tag: &str, name: &str, groups: bool) -> bool {
		Ports.object_ok(err, scene, tag, name, groups)
	}
	/// resolveAnchor(out.ctx, name, ...): the raw spec names no anchor, and refPoint asks only for a named one.
	fn resolve_anchor(&self, _out: &RawOut, _name: &str, _i: usize, _f: i64) -> Option<V> {
		None
	}
	fn did_you_mean(&self, name: &str, options: &[String]) -> String {
		Ports.did_you_mean(name, options)
	}
	fn fmt(&self, v: Option<&Value>) -> String {
		Ports.fmt(v)
	}
	fn canonical_goals(&self, goals: &Value) -> Option<Value> {
		Ports.canonical_goals(goals)
	}
	fn palm_axes(&self, sk: &Skeleton, s: &State, side: &str) -> (V, V, V) {
		Ports.palm_axes(sk, s, side)
	}
	fn landscape<'a>(&'a self, sk: &'a Skeleton, s: &'a State, side: &str, hand: &M3, w: V, plane: &[f64; 3]) -> Box<dyn ArmLandscape + 'a> {
		// Ports is a unit value: the landscape borrows only sk and s
		Lanes::landscape(&Ports, sk, s, side, hand, w, plane)
	}
	fn bend_plane(&self, sk: &Skeleton, s: &State, side: &str) -> [f64; 3] {
		Ports.bend_plane(sk, s, side)
	}
	fn body_for(&self, sk: &Skeleton) -> Option<Rc<Skin>> {
		Ports.body_for(sk)
	}
	fn segment_depth(&self, skin: &Rc<Skin>, sk: &Skeleton, s: &State, bone: usize, a: V, b: V) -> f64 {
		Ports.segment_depth(skin, sk, s, bone, a, b)
	}
	fn sd_box(&self, p: V, b: &Body) -> f64 {
		Ports.sd_box(p, b)
	}
	fn box_normal(&self, p: V, b: &Body) -> V {
		Ports.box_normal(p, b)
	}
	fn seg_points(&self, a: V, b: V) -> Vec<V> {
		Ports.seg_points(a, b)
	}
	fn capsules_for(&self, sk: &Skeleton) -> Vec<(String, String, String, f64)> {
		Ports.capsules_for(sk)
	}
	fn qa_limit(&self, name: &str) -> f64 {
		Ports.qa_limit(name)
	}
	/// QA reads soles; no QA runs on a raw track.
	fn ground_sole(&self, _out: &RawOut, _i: usize, _side: &str) -> Option<(V, V)> {
		None
	}
	fn ref_kinds(&self) -> Vec<String> {
		Ports.ref_kinds()
	}
	fn probe_fields(&self) -> Vec<String> {
		Ports.probe_fields()
	}
	fn clamp_probe(&self, frames: &Value, last: f64, at: &str, notes: &mut Vec<String>) -> Option<[f64; 2]> {
		Ports.clamp_probe(frames, last, at, notes)
	}
	fn fit_every(&self, every: f64, span: f64, max: f64, at: &str, notes: &mut Vec<String>) -> f64 {
		Ports.fit_every(every, span, max, at, notes)
	}
	fn relax_spec(&self, spec: Value, scene: &Value, notes: &mut Vec<String>, sk: &Skeleton) -> Value {
		Ports.relax_spec(spec, scene, notes, sk)
	}
	fn skill_info(&self) -> &Value {
		// skill_info hands out a value kept for the life of the thread
		super::super::skills::info::skill_info(&Ports)
	}
	fn expand_use(&self, spec: &Value, ctx: &mut Ctx) -> Result<(Value, Value), String> {
		Ports.expand_use(spec, ctx)
	}
	fn resolve_frames(&self, spec: &Value, ctx: &mut Ctx) -> Result<Value, String> {
		Ports.resolve_frames(spec, ctx)
	}
	fn excess_of(&self, g: &Value) -> f64 {
		Ports.excess_of(g)
	}
	fn weight_of(&self, g: &Value) -> f64 {
		Ports.weight_of(g)
	}
	fn group_key(&self, g: &Value) -> String {
		Ports.group_key(g)
	}
	fn compare_qa(&self, next: &Value, base: &Value) -> Value {
		Ports.compare_qa(next, base)
	}
	fn no_worse(&self, next: &Value, base: &Value) -> bool {
		Ports.no_worse(next, base)
	}
	fn blocking_of(&self, groups: &[Value]) -> Vec<Value> {
		Ports.blocking_of(groups)
	}
	fn blocking_count(&self, qa: &Value) -> f64 {
		Ports.blocking_count(qa)
	}
	fn qa_problems(&self, qa: &Value) -> f64 {
		Ports.qa_problems(qa)
	}
	fn apply_patch(&self, doc: &Value, patch: &Value) -> Result<Value, String> {
		Ports.apply_patch(doc, patch)
	}
	fn compile_motion(&self, _spec: &Value, _ctx: &mut Ctx, _opts: &Value) -> Result<RawOut, String> {
		Err(NOT_COMPILED.into())
	}
	fn validate_spec(&self, spec: &Value, ctx: &mut Ctx) -> Result<(), String> {
		Ports.validate_spec(spec, ctx)
	}
	fn expand_generators(&self, spec: &Value, sk: &Skeleton) -> Result<Value, String> {
		Ports.expand_generators(spec, sk)
	}
	fn bake_channels(&self, keys: &Value, frames: f64, flow: &Value) -> Value {
		Ports.bake_channels(keys, frames, flow)
	}
	fn flow_options(&self, flow: &Value) -> Value {
		Ports.flow_options(flow)
	}
	fn state_at(&self, keys: &Value, f: f64) -> Result<Value, String> {
		Ports.state_at(keys, f)
	}
	fn prepare_spec(&self, spec: &Value, sk: &Skeleton, scene: &Value, notes: &mut Vec<String>, refusals: &mut Vec<String>) -> Result<Value, String> {
		Ports.prepare_spec(spec, sk, scene, notes, refusals)
	}
	fn auto_spec(&self, spec: &Value, sk: &Skeleton) -> Value {
		Ports.auto_spec(spec, sk)
	}
	fn name_checks(&self, spec: &Value) -> Value {
		Ports.name_checks(spec)
	}
	fn is_fill_key(&self, k: &Value) -> bool {
		Ports.is_fill_key(k)
	}
	fn classify_spans(&self, spec: &Value, baked: &Value, frames: usize) -> (Vec<String>, Vec<(f64, f64, String)>) {
		Ports.classify_spans(spec, baked, frames)
	}
	fn run_motion_qa(&self, _sk: &Skeleton, _out: &RawOut, _spec: &Value, _opts: &Value) -> Result<Value, String> {
		Err(NOT_COMPILED.into())
	}
	fn air_runs(&self, _out: &RawOut, _supports: &Value) -> Vec<[f64; 2]> {
		Vec::new()
	}
	fn min_flight(&self) -> f64 {
		Ports.min_flight()
	}
	fn observe_motion(&self, _sk: &Skeleton, _out: &RawOut, _checks: &Value) -> Value {
		Value::Null
	}
	fn held_readings(&self, _out: &RawOut) -> Option<Value> {
		None
	}
	fn observe_near(&self, _sk: &Skeleton, _out: &RawOut) -> Option<Value> {
		None
	}
	fn observe_wrist(&self, _sk: &Skeleton, _out: &RawOut) -> Option<Value> {
		None
	}
	fn observe_load(&self, _sk: &Skeleton, _out: &RawOut) -> Option<Value> {
		None
	}
	fn observe_life(&self, _sk: &Skeleton, _out: &RawOut, _keys: &Value) -> Value {
		Value::Null
	}
	fn observe_gait(&self, _sk: &Skeleton, _out: &RawOut, _keys: &Value) -> Option<Value> {
		None
	}
	fn spring_pivots(&self, _out: &RawOut) -> Option<Value> {
		None
	}
	fn observe_asked(&self, _out: &RawOut, _used: &Value, _use_: &Value, _checks: &Value, _goals: &Value, _results: &Value) -> Option<Value> {
		None
	}
	fn units(&self, name: &str) -> String {
		Ports.units(name)
	}
}

/// literal.js rawCompile's answer as a compile result: `{ out, timeline: [], qa: { groups: [] }, expanded: out.ctx.spec }`.
pub fn raw_compile_result(out: RawOut) -> super::super::pipeline::CompileResult<RawOut> {
	let expanded = out.spec.clone();
	super::super::pipeline::CompileResult {
		qa: Value::Obj(vec![("groups".into(), Value::Arr(Vec::new()))]),
		observations: Value::Null,
		spec: expanded.clone(),
		expanded,
		used: Value::Arr(Vec::new()),
		fixed: Value::Null,
		search: Value::Null,
		timeline: Value::Arr(Vec::new()),
		probes: None,
		notes: Vec::new(),
		ms: Value::Null,
		frames_auto: false,
		out,
	}
}

#[cfg(test)]
mod tests {
	use super::super::super::{beats, refs, views};
	use super::super::raw_out::tests::{bytes_b64, encoded, floats_b64};
	use super::super::raw_out::{decode_raw_track, raw_out};
	use super::*;
	use cc_doc::json::parse;

	/// A 3-frame X Bot at rest with a cup its track lifts 1 m, then 2 m, then 2 m; a lamp only shown and hidden.
	fn out() -> RawOut {
		let pos = floats_b64(&[0.0, 1.0, 0.0, 0.0, 2.0, 0.0, 0.0, 2.0, 0.0]);
		let quat = floats_b64(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
		let objects = parse(&format!(r#"{{"cup":{{"pos":"{pos}","quat":"{quat}"}},"lamp":{{"vis":"{}"}}}}"#, bytes_b64(&[1, 0, 1]))).unwrap();
		let (enc, sk) = encoded(3, objects);
		let records = parse(r#"[{"id":"cup","renderer":"cube","x":0,"y":0,"z":0,"width":0.1,"height":0.1,"depth":0.1},{"id":"lamp","renderer":"cube","x":3,"y":0,"z":0,"width":0.2,"height":0.2,"depth":0.2}]"#).unwrap();
		raw_out(&decode_raw_track(&enc, &sk).unwrap(), records.as_arr().unwrap()).unwrap()
	}

	#[test]
	fn object_refs_read_the_scene_pose_as_the_js_did() {
		let o = out();
		let l = RawPorts;
		// objectBoxesAt: the scene pose (moverOf finds nothing in the raw spec), only inside the take
		let b = l.object_boxes_at(&o, "cup", 1).unwrap();
		assert_eq!((b.len(), b[0].pos), (1, [0.0, 0.0, 0.0]));
		assert!((b[0].half[1] - 0.05).abs() < 1e-12, "{:?}", b[0].half);
		assert!(l.object_boxes_at(&o, "cup", 3).is_none() && l.object_boxes_at(&o, "cup", -1).is_none());
		assert!(l.object_boxes_at(&o, "mug", 0).is_none());
		// object:cup.top is the top of that box
		let top = refs::ref_point(&l, &o, 1, "object:cup.top").unwrap();
		assert!((top[1] - 0.1).abs() < 1e-12, "{top:?}");
		// joints are the track's; anchors and props are unknown on a raw spec
		assert!(refs::ref_point(&l, &o, 0, "joint:Hips").is_some());
		assert!(refs::ref_point(&l, &o, 0, "anchor:seat").is_none() && refs::ref_point(&l, &o, 0, "prop:grip.palm").is_none());
		assert_eq!(l.root_pose_at(&o, "lamp", 2).unwrap().pos, [3.0, 0.0, 0.0]);
		assert!(!l.rider_of(&o, "cup"));
		assert_eq!(l.span_of(&o, &parse(r#"{"grab":1}"#).unwrap()), (1.0, 2.0));
	}

	#[test]
	fn views_beats_and_trace_read_a_raw_take() {
		let o = out();
		let l = RawPorts;
		let trail = views::trail_points(&l, &o, "joint:RightHand", 0, 9);
		assert_eq!(trail.iter().map(|t| t.f).collect::<Vec<_>>(), [0, 1, 2]);
		let cams = views::view_cameras(&l, &o, &["front".to_string()], &[0, 2], &[], &[], 1.0);
		assert_eq!(cams.len(), 1);
		assert!(cams[0].eye.iter().all(|x| x.is_finite()));
		// the tracked cup starts moving at frame 0 -> 1: actionFrames reads the moved boxes
		let rows = beats::action_frames(&l, &o, 0, 2, 24.0);
		assert!(rows.iter().all(|p| (0.0..=2.0).contains(&p.f)), "{rows:?}");
		let r = raw_compile_result(o);
		assert_eq!(r.qa.to_json(), r#"{"groups":[]}"#);
		assert_eq!(r.timeline.to_json(), "[]");
		let (range, series) = beats::trace_series(&l, &r.out, &r.expanded, 0, 99);
		assert_eq!(range, [0, 2]);
		// the default series are the hands' heights
		assert!(series.iter().any(|s| s.name == "hand_r.y"), "{:?}", series.iter().map(|s| &s.name).collect::<Vec<_>>());
	}
}
