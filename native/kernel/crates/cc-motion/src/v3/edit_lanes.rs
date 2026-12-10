//! The seam between the lane tr-m3edit modules (the second half of src/motion3's top level) and the motion3 modules
//! other lanes port at the same time: the compiler (compiler/), QA (qa/), the skills (skills/), MotionBricks (bricks/),
//! the first half of the top level (bones, carried, correct, json-patch, lenient, object-pose, people, ...) and
//! schema/fields.js. Each JS call into one of them is one method here, named after the JS function, so the join binds
//! them by delegating every method to the port that holds it (one line each). Nothing here computes a motion: the trait
//! only names the calls.
//!
//! `CompiledOut` is what these modules read of a compile result (compile.js compileMotion's `out`): its frames, the
//! skeleton, the expanded spec, the scene and the obstacle boxes per frame.
use super::edit_vals::{get, m3_of, v3_of};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{M3, V};
use cc_pose::m::motion3_compiler_skeleton::{Skeleton, State};

pub const IDENTITY: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// A motion box: { pos (base centre), R, half } and the flags a frame's objects carry (carried, ignore). `has_r` and
/// `has_half` say whether the JS object has R and half (a frame's object may lack them).
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
	pub pos: V,
	pub r: M3,
	pub half: V,
	pub has_r: bool,
	pub has_half: bool,
	pub carried: bool,
	pub ignore: bool,
}

impl Body {
	pub fn new(pos: V, r: M3, half: V) -> Body {
		Body { pos, r, half, has_r: true, has_half: true, carried: false, ignore: false }
	}
	/// A scene entry or a frame's object as a body.
	pub fn from_value(v: &Value) -> Body {
		let r = m3_of(get(v, "R"));
		let half = v3_of(get(v, "half"));
		Body {
			pos: v3_of(get(v, "pos")).unwrap_or([f64::NAN; 3]),
			r: r.unwrap_or(IDENTITY),
			half: half.unwrap_or([f64::NAN; 3]),
			has_r: r.is_some(),
			has_half: half.is_some(),
			carried: super::edit_vals::truthy(get(v, "carried")),
			ignore: super::edit_vals::truthy(get(v, "ignore")),
		}
	}
}

/// A pose { pos, R }.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
	pub pos: V,
	pub r: M3,
}

impl Pose {
	pub fn identity() -> Pose {
		Pose { pos: [0.0; 3], r: IDENTITY }
	}
	pub fn from_value(v: &Value) -> Pose {
		Pose { pos: v3_of(get(v, "pos")).unwrap_or([f64::NAN; 3]), r: m3_of(get(v, "R")).unwrap_or([[f64::NAN; 3]; 3]) }
	}
}

/// A compile's context `{ sk, scene, lenient, problems, notes }` (pipeline.js ctx): the validator and the skills add
/// to problems and notes.
pub struct Ctx<'a> {
	pub sk: &'a Skeleton,
	pub scene: &'a Value,
	pub lenient: bool,
	pub problems: Vec<String>,
	pub notes: Vec<String>,
}

impl<'a> Ctx<'a> {
	pub fn new(sk: &'a Skeleton, scene: &'a Value, lenient: bool) -> Ctx<'a> {
		Ctx { sk, scene, lenient, problems: Vec::new(), notes: Vec::new() }
	}
}

/// What these modules read of a compile result (`out`).
pub trait CompiledOut {
	/// `out.f0 ?? 0`: the absolute frame of frames[0].
	fn f0(&self) -> i64;
	/// `out.frames.length`
	fn frames_len(&self) -> usize;
	/// `out.frameCount`
	fn frame_count(&self) -> usize;
	/// `out.fps`
	fn fps(&self) -> f64;
	/// `out.frames[i].s`
	fn state(&self, i: usize) -> Option<&State>;
	/// `out.frames[i].c` (the channels of frame i), in written order
	fn channels(&self, i: usize) -> Vec<(String, f64)>;
	/// `out.frames[i].diag.props[prop][point]`
	fn prop_point(&self, i: usize, prop: &str, point: &str) -> Option<V>;
	/// `out.ctx.sk`
	fn sk(&self) -> &Skeleton;
	/// `out.ctx.spec` (the expanded spec)
	fn spec(&self) -> &Value;
	/// `out.ctx.scene`
	fn scene(&self) -> &Value;
	/// `out.ctx.objectsAt?.(f)`: the scene's bodies at absolute frame f, in written order
	fn objects_at(&self, f: i64) -> Option<Vec<(String, Body)>>;
	/// `out.timeMap?.(f)`
	fn time_map(&self, f: f64) -> Option<f64>;
	fn has_time_map(&self) -> bool;
	/// `out.baked?.[ch]` over absolute frames
	fn baked(&self, ch: &str) -> Option<Vec<f64>>;
	/// `Object.keys(out.baked ?? {})`
	fn baked_channels(&self) -> Vec<String>;
	/// `out.baked` as a JSON value (thin.js hands it to bricks/fill-density.js)
	fn baked_value(&self) -> Option<Value>;
	/// `out.fixed`
	fn fixed(&self) -> Value;
	fn set_fixed(&mut self, fixed: Value);
	/// `out.keys` (the keys the compile used)
	fn keys(&self) -> Value;
}

/// compiler/arm-orient.js `landscape(...)`'s answer: `at(th)` -> (pv, elbow, cost), and `miss`.
pub trait ArmLandscape {
	fn at(&self, th: f64) -> (V, V, f64);
	fn miss(&self) -> f64;
}

/// The other lanes' motion3 functions these modules call, by JS name.
pub trait Lanes {
	/// compile.js compileMotion's result.
	type Out: CompiledOut;
	/// compiler/hold.js bendPlane's answer.
	type BendPlane;
	/// body.js bodyFor's fitted skin.
	type Skin;

	/// `performance.now()` (ms); the host's clock.
	fn now_ms(&self) -> f64;

	// bones.js
	/// `resolveBone(sk, name)` -> (bone, hint)
	fn resolve_bone(&self, sk: &Skeleton, name: &str) -> (Option<String>, String);

	// object-pose.js
	fn object_boxes_at(&self, out: &Self::Out, id: &str, f: i64) -> Option<Vec<Body>>;
	fn parts_of(&self, scene: &Value, id: &str) -> Vec<String>;
	fn in_hand_at(&self, o: &Value, f: i64) -> bool;
	fn root_pose_at(&self, out: &Self::Out, id: &str, f: i64) -> Option<Pose>;
	/// `spanOf(out, o)` -> [grab, release]
	fn span_of(&self, out: &Self::Out, o: &Value) -> (f64, f64);
	fn rider_of(&self, out: &Self::Out, id: &str) -> bool;

	// carried.js, free-motion.js, flight.js
	fn is_carried(&self, o: &Value) -> bool;
	fn is_follow(&self, o: &Value) -> bool;
	fn is_switch(&self, o: &Value) -> bool;
	fn moves_record(&self, o: &Value) -> bool;
	fn is_free(&self, o: &Value) -> bool;
	fn carried_pose(&self, sk: &Skeleton, spec: &Value, s: &State, prop: &str, fixed: bool) -> Pose;
	fn compose(&self, a: &Pose, b: &Pose) -> Pose;
	fn relative(&self, a: &Pose, b: &Pose) -> Pose;
	/// free-motion.js G
	fn free_g(&self) -> f64;
	fn flight_time(&self, h: f64, vy: f64, g: f64) -> f64;

	// people.js
	fn person_joint(&self, scene: &Value, id: &str, bone: &str, f: i64) -> Option<V>;
	fn people_list(&self, scene: &Value) -> String;

	// compiler/validate-common.js, compiler/anchors.js, compiler/vocab.js, compiler/validate-goals.js
	fn object_ok(&self, err: &mut dyn FnMut(String), scene: &Value, tag: &str, name: &str, groups: bool) -> bool;
	/// `resolveAnchor(out.ctx, name, frames[i].s, { ...frames[i].diag, frame: f }, frames[i].c)`
	fn resolve_anchor(&self, out: &Self::Out, name: &str, i: usize, f: i64) -> Option<V>;
	fn did_you_mean(&self, name: &str, options: &[String]) -> String;
	/// vocab.js `fmt(v)` (v None: undefined)
	fn fmt(&self, v: Option<&Value>) -> String;
	/// `canonicalGoals(goals)`; None when it answers the same goals
	fn canonical_goals(&self, goals: &Value) -> Option<Value>;

	// compiler/limbs.js, compiler/arm-orient.js, compiler/hold.js, body.js
	/// `palmAxes(sk, s, side)` -> (d, l, n)
	fn palm_axes(&self, sk: &Skeleton, s: &State, side: &str) -> (V, V, V);
	/// `landscape(sk, s, side, hand, W, plane, ELBOW_REST)`
	fn landscape<'a>(&'a self, sk: &'a Skeleton, s: &'a State, side: &str, hand: &M3, w: V, plane: &Self::BendPlane) -> Box<dyn ArmLandscape + 'a>;
	fn bend_plane(&self, sk: &Skeleton, s: &State, side: &str) -> Self::BendPlane;
	fn body_for(&self, sk: &Skeleton) -> Option<Self::Skin>;
	fn segment_depth(&self, skin: &Self::Skin, sk: &Skeleton, s: &State, bone: usize, a: V, b: V) -> f64;

	// qa/geometry.js, qa/checks.js, qa/ground.js
	fn sd_box(&self, p: V, b: &Body) -> f64;
	fn box_normal(&self, p: V, b: &Body) -> V;
	fn seg_points(&self, a: V, b: V) -> Vec<V>;
	/// `capsulesFor(sk)`: [part, from joint, to joint, radius]
	fn capsules_for(&self, sk: &Skeleton) -> Vec<(String, String, String, f64)>;
	/// `QA_LIMITS[name]`
	fn qa_limit(&self, name: &str) -> f64;
	/// `groundSole(out, i, side)` -> (heel, ball), each over the ground under it
	fn ground_sole(&self, out: &Self::Out, i: usize, side: &str) -> Option<(V, V)>;

	// schema/fields.js
	fn ref_kinds(&self) -> Vec<String>;
	fn probe_fields(&self) -> Vec<String>;

	// lenient.js
	fn clamp_probe(&self, frames: &Value, last: f64, at: &str, notes: &mut Vec<String>) -> Option<[f64; 2]>;
	fn fit_every(&self, every: f64, span: f64, max: f64, at: &str, notes: &mut Vec<String>) -> f64;
	fn relax_spec(&self, spec: Value, scene: &Value, notes: &mut Vec<String>, sk: &Skeleton) -> Value;

	// skills/
	/// skills/info.js SKILL_INFO
	fn skill_info(&self) -> &Value;
	/// skills/index.js `expandUse(spec, ctx)` -> (spec, used)
	fn expand_use(&self, spec: &Value, ctx: &mut Ctx) -> Result<(Value, Value), String>;
	/// skills/frames-auto.js `resolveFrames(spec, ctx)`
	fn resolve_frames(&self, spec: &Value, ctx: &mut Ctx) -> Result<Value, String>;

	// qa/severity.js, qa/verdict.js, qa/blocking.js, ../qa-label.js
	fn excess_of(&self, g: &Value) -> f64;
	fn weight_of(&self, g: &Value) -> f64;
	fn group_key(&self, g: &Value) -> String;
	fn compare_qa(&self, next: &Value, base: &Value) -> Value;
	fn no_worse(&self, next: &Value, base: &Value) -> bool;
	fn blocking_of(&self, groups: &[Value]) -> Vec<Value>;
	fn blocking_count(&self, qa: &Value) -> f64;
	fn qa_problems(&self, qa: &Value) -> f64;

	// json-patch.js
	fn apply_patch(&self, doc: &Value, patch: &Value) -> Result<Value, String>;

	// compiler/compile.js, compiler/channels.js, compiler/walk.js, compiler/validate.js
	fn compile_motion(&self, spec: &Value, ctx: &mut Ctx, opts: &Value) -> Result<Self::Out, String>;
	fn validate_spec(&self, spec: &Value, ctx: &mut Ctx) -> Result<(), String>;
	fn expand_generators(&self, spec: &Value, sk: &Skeleton) -> Result<Value, String>;
	fn bake_channels(&self, keys: &Value, frames: f64, flow: &Value) -> Value;
	fn flow_options(&self, flow: &Value) -> Value;
	fn state_at(&self, keys: &Value, f: f64) -> Result<Value, String>;

	// correct.js, auto-spec.js, qa/check-names.js
	fn prepare_spec(&self, spec: &Value, sk: &Skeleton, scene: &Value, notes: &mut Vec<String>, refusals: &mut Vec<String>) -> Result<Value, String>;
	fn auto_spec(&self, spec: &Value, sk: &Skeleton) -> Value;
	fn name_checks(&self, spec: &Value) -> Value;

	// bricks/
	fn is_fill_key(&self, k: &Value) -> bool;
	/// bricks/fill-density.js `classifySpans(spec, baked, frames)` -> (kind per frame, spans (f0, f1, kind))
	fn classify_spans(&self, spec: &Value, baked: &Value, frames: usize) -> (Vec<String>, Vec<(f64, f64, String)>);

	// qa/ (the measurements of one compile)
	fn run_motion_qa(&self, sk: &Skeleton, out: &Self::Out, spec: &Value, opts: &Value) -> Result<Value, String>;
	fn air_runs(&self, out: &Self::Out, supports: &Value) -> Vec<[f64; 2]>;
	/// qa/flight-checks.js MIN_FLIGHT
	fn min_flight(&self) -> f64;
	fn observe_motion(&self, sk: &Skeleton, out: &Self::Out, checks: &Value) -> Value;
	fn held_readings(&self, out: &Self::Out) -> Option<Value>;
	fn observe_near(&self, sk: &Skeleton, out: &Self::Out) -> Option<Value>;
	fn observe_wrist(&self, sk: &Skeleton, out: &Self::Out) -> Option<Value>;
	fn observe_load(&self, sk: &Skeleton, out: &Self::Out) -> Option<Value>;
	fn observe_life(&self, sk: &Skeleton, out: &Self::Out, keys: &Value) -> Value;
	fn observe_gait(&self, sk: &Skeleton, out: &Self::Out, keys: &Value) -> Option<Value>;
	fn spring_pivots(&self, out: &Self::Out) -> Option<Value>;
	fn observe_asked(&self, out: &Self::Out, used: &Value, use_: &Value, checks: &Value, goals: &Value, results: &Value) -> Option<Value>;
	/// The units line of an observation: HELD_UNITS ("held"), NEAR_UNITS, WRIST_UNITS, LOAD_UNITS, LIFE_UNITS,
	/// GAIT_UNITS.
	fn units(&self, name: &str) -> String;
}

#[cfg(test)]
pub mod tests {
	//! A stand-in for the other lanes in the unit tests: the few pure functions the tests reach (qa/geometry.js sdBox,
	//! boxNormal, segPoints; carried.js compose, relative; a SKILL_INFO with two skills); every other call panics.
	use super::*;
	use cc_doc::json::parse;
	use cc_pose::m::motion3_compiler_math::r3::{add, apply, len, mul, scale, sub, t};

	pub struct FakeOut;
	impl CompiledOut for FakeOut {
		fn f0(&self) -> i64 {
			0
		}
		fn frames_len(&self) -> usize {
			0
		}
		fn frame_count(&self) -> usize {
			0
		}
		fn fps(&self) -> f64 {
			24.0
		}
		fn state(&self, _: usize) -> Option<&State> {
			None
		}
		fn channels(&self, _: usize) -> Vec<(String, f64)> {
			Vec::new()
		}
		fn prop_point(&self, _: usize, _: &str, _: &str) -> Option<V> {
			None
		}
		fn sk(&self) -> &Skeleton {
			unimplemented!()
		}
		fn spec(&self) -> &Value {
			&super::super::edit_vals::NULL
		}
		fn scene(&self) -> &Value {
			&super::super::edit_vals::NULL
		}
		fn objects_at(&self, _: i64) -> Option<Vec<(String, Body)>> {
			None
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
			Value::Null
		}
		fn set_fixed(&mut self, _: Value) {}
		fn keys(&self) -> Value {
			Value::Null
		}
	}

	pub struct Fake {
		info: Value,
	}
	impl Default for Fake {
		fn default() -> Self {
			Fake { info: parse(r#"{"standIdle":{"example":{"f0":0,"args":{"at":[0,0]}},"args":{"at":{"default":[0,0]}},"place":{"at":0.05}},"walkTo":{"example":{"f0":0,"args":{"to":[1,0,2]}},"args":{"step":{"default":0.5},"steps":{"type":"integer","default":8}},"tune":{"step":0.05},"place":{"step":0.05}}}"#).unwrap() }
		}
	}

	impl Lanes for Fake {
		type Out = FakeOut;
		type BendPlane = ();
		type Skin = ();
		fn now_ms(&self) -> f64 {
			0.0
		}
		fn resolve_bone(&self, sk: &Skeleton, name: &str) -> (Option<String>, String) {
			(sk.idx(name).map(|_| name.to_string()), String::new())
		}
		fn object_boxes_at(&self, _: &FakeOut, _: &str, _: i64) -> Option<Vec<Body>> {
			None
		}
		fn parts_of(&self, scene: &Value, id: &str) -> Vec<String> {
			if get(get(scene, "objects"), id).is_null() {
				Vec::new()
			} else {
				vec![id.to_string()]
			}
		}
		fn in_hand_at(&self, _: &Value, _: i64) -> bool {
			false
		}
		fn root_pose_at(&self, _: &FakeOut, _: &str, _: i64) -> Option<Pose> {
			None
		}
		fn span_of(&self, _: &FakeOut, _: &Value) -> (f64, f64) {
			(0.0, 0.0)
		}
		fn rider_of(&self, _: &FakeOut, _: &str) -> bool {
			false
		}
		fn is_carried(&self, o: &Value) -> bool {
			matches!(get(o, "prop"), Value::Str(_))
		}
		fn is_follow(&self, _: &Value) -> bool {
			false
		}
		fn is_switch(&self, _: &Value) -> bool {
			false
		}
		fn moves_record(&self, _: &Value) -> bool {
			false
		}
		fn is_free(&self, _: &Value) -> bool {
			false
		}
		fn carried_pose(&self, _: &Skeleton, _: &Value, _: &State, _: &str, _: bool) -> Pose {
			unimplemented!()
		}
		fn compose(&self, a: &Pose, b: &Pose) -> Pose {
			Pose { pos: add(a.pos, apply(&a.r, b.pos)), r: mul(&a.r, &b.r) }
		}
		fn relative(&self, a: &Pose, b: &Pose) -> Pose {
			Pose { pos: apply(&t(&a.r), sub(b.pos, a.pos)), r: mul(&t(&a.r), &b.r) }
		}
		fn free_g(&self) -> f64 {
			9.8
		}
		fn flight_time(&self, h: f64, vy: f64, g: f64) -> f64 {
			(vy + (vy * vy + 2.0 * g * h.max(0.0)).sqrt()) / g
		}
		fn person_joint(&self, _: &Value, _: &str, _: &str, _: i64) -> Option<V> {
			None
		}
		fn people_list(&self, _: &Value) -> String {
			"none".into()
		}
		fn object_ok(&self, _: &mut dyn FnMut(String), _: &Value, _: &str, _: &str, _: bool) -> bool {
			true
		}
		fn resolve_anchor(&self, _: &FakeOut, _: &str, _: usize, _: i64) -> Option<V> {
			None
		}
		fn did_you_mean(&self, _: &str, _: &[String]) -> String {
			String::new()
		}
		fn fmt(&self, v: Option<&Value>) -> String {
			v.map(|v| v.to_json()).unwrap_or_else(|| "undefined".into())
		}
		fn canonical_goals(&self, _: &Value) -> Option<Value> {
			None
		}
		fn palm_axes(&self, _: &Skeleton, _: &State, _: &str) -> (V, V, V) {
			unimplemented!()
		}
		fn landscape<'a>(&'a self, _: &'a Skeleton, _: &'a State, _: &str, _: &M3, _: V, _: &()) -> Box<dyn ArmLandscape + 'a> {
			unimplemented!()
		}
		fn bend_plane(&self, _: &Skeleton, _: &State, _: &str) {}
		fn body_for(&self, _: &Skeleton) -> Option<()> {
			None
		}
		fn segment_depth(&self, _: &(), _: &Skeleton, _: &State, _: usize, _: V, _: V) -> f64 {
			0.0
		}
		fn sd_box(&self, p: V, b: &Body) -> f64 {
			let q = apply(&t(&b.r), sub(p, b.pos));
			let d = [(q[0]).abs() - b.half[0], (q[1] - b.half[1]).abs() - b.half[1], (q[2]).abs() - b.half[2]];
			len([d[0].max(0.0), d[1].max(0.0), d[2].max(0.0)]) + d[0].max(d[1]).max(d[2]).min(0.0)
		}
		fn box_normal(&self, p: V, b: &Body) -> V {
			let mut q = apply(&t(&b.r), sub(p, b.pos));
			q[1] -= b.half[1];
			let d = [q[0].abs() - b.half[0], q[1].abs() - b.half[1], q[2].abs() - b.half[2]];
			let m = d[0].max(d[1]).max(d[2]);
			let n = if m < 0.0 {
				let i = (0..3).find(|i| d[*i] == m).unwrap();
				let mut n = [0.0; 3];
				n[i] = if q[i] < 0.0 { -1.0 } else { 1.0 };
				n
			} else {
				[0, 1, 2].map(|i| if d[i] > 0.0 { q[i].signum() * d[i] } else { 0.0 })
			};
			let l = len(n);
			apply(&b.r, if l > 1e-12 { scale(n, 1.0 / l) } else { [0.0, 1.0, 0.0] })
		}
		fn seg_points(&self, a: V, b: V) -> Vec<V> {
			(0..9).map(|i| add(a, scale(sub(b, a), i as f64 / 8.0))).collect()
		}
		fn capsules_for(&self, _: &Skeleton) -> Vec<(String, String, String, f64)> {
			Vec::new()
		}
		fn qa_limit(&self, name: &str) -> f64 {
			match name {
				"plantH" => 0.012,
				"slide" => 0.0015,
				_ => 0.0,
			}
		}
		fn ground_sole(&self, _: &FakeOut, _: usize, _: &str) -> Option<(V, V)> {
			None
		}
		fn ref_kinds(&self) -> Vec<String> {
			["joint", "bone", "prop", "anchor", "landmark", "object", "person"].map(String::from).to_vec()
		}
		fn probe_fields(&self) -> Vec<String> {
			["name", "distance", "position", "frames", "every"].map(String::from).to_vec()
		}
		fn clamp_probe(&self, _: &Value, _: f64, _: &str, _: &mut Vec<String>) -> Option<[f64; 2]> {
			None
		}
		fn fit_every(&self, every: f64, _: f64, _: f64, _: &str, _: &mut Vec<String>) -> f64 {
			every
		}
		fn relax_spec(&self, spec: Value, _: &Value, _: &mut Vec<String>, _: &Skeleton) -> Value {
			spec
		}
		fn skill_info(&self) -> &Value {
			&self.info
		}
		fn expand_use(&self, spec: &Value, _: &mut Ctx) -> Result<(Value, Value), String> {
			Ok((spec.clone(), Value::Arr(Vec::new())))
		}
		fn resolve_frames(&self, spec: &Value, _: &mut Ctx) -> Result<Value, String> {
			Ok(spec.clone())
		}
		fn excess_of(&self, g: &Value) -> f64 {
			get(g, "excess").as_f64().unwrap_or(0.0)
		}
		fn weight_of(&self, g: &Value) -> f64 {
			get(g, "severity").as_f64().unwrap_or(0.0)
		}
		fn group_key(&self, g: &Value) -> String {
			format!("{} {}", super::super::edit_vals::text(get(g, "kind")), super::super::edit_vals::text(get(g, "subject")))
		}
		fn compare_qa(&self, _: &Value, _: &Value) -> Value {
			Value::Null
		}
		fn no_worse(&self, _: &Value, _: &Value) -> bool {
			true
		}
		fn blocking_of(&self, groups: &[Value]) -> Vec<Value> {
			groups.to_vec()
		}
		fn blocking_count(&self, qa: &Value) -> f64 {
			if super::super::edit_vals::truthy(get(qa, "ok")) {
				0.0
			} else {
				super::super::edit_vals::arr(get(qa, "groups")).len().max(1) as f64
			}
		}
		fn qa_problems(&self, qa: &Value) -> f64 {
			super::super::edit_vals::arr(get(qa, "groups")).len() as f64
		}
		fn apply_patch(&self, _: &Value, _: &Value) -> Result<Value, String> {
			Err("not in the tests".into())
		}
		fn compile_motion(&self, _: &Value, _: &mut Ctx, _: &Value) -> Result<FakeOut, String> {
			Ok(FakeOut)
		}
		fn validate_spec(&self, _: &Value, _: &mut Ctx) -> Result<(), String> {
			Ok(())
		}
		fn expand_generators(&self, spec: &Value, _: &Skeleton) -> Result<Value, String> {
			Ok(get(spec, "keys").clone())
		}
		fn bake_channels(&self, _: &Value, _: f64, _: &Value) -> Value {
			Value::Obj(Vec::new())
		}
		fn flow_options(&self, _: &Value) -> Value {
			Value::Null
		}
		fn state_at(&self, _: &Value, _: f64) -> Result<Value, String> {
			Err("not in the tests".into())
		}
		fn prepare_spec(&self, spec: &Value, _: &Skeleton, _: &Value, _: &mut Vec<String>, _: &mut Vec<String>) -> Result<Value, String> {
			Ok(spec.clone())
		}
		fn auto_spec(&self, spec: &Value, _: &Skeleton) -> Value {
			spec.clone()
		}
		fn name_checks(&self, spec: &Value) -> Value {
			spec.clone()
		}
		fn is_fill_key(&self, _: &Value) -> bool {
			false
		}
		fn classify_spans(&self, _: &Value, _: &Value, frames: usize) -> (Vec<String>, Vec<(f64, f64, String)>) {
			(vec!["free".into(); frames], vec![(0.0, frames as f64 - 1.0, "free".into())])
		}
		fn run_motion_qa(&self, _: &Skeleton, _: &FakeOut, _: &Value, _: &Value) -> Result<Value, String> {
			Ok(parse(r#"{"ok":true,"groups":[]}"#).unwrap())
		}
		fn air_runs(&self, _: &FakeOut, _: &Value) -> Vec<[f64; 2]> {
			Vec::new()
		}
		fn min_flight(&self) -> f64 {
			3.0
		}
		fn observe_motion(&self, _: &Skeleton, _: &FakeOut, _: &Value) -> Value {
			parse(r#"{"units":"m"}"#).unwrap()
		}
		fn held_readings(&self, _: &FakeOut) -> Option<Value> {
			None
		}
		fn observe_near(&self, _: &Skeleton, _: &FakeOut) -> Option<Value> {
			None
		}
		fn observe_wrist(&self, _: &Skeleton, _: &FakeOut) -> Option<Value> {
			None
		}
		fn observe_load(&self, _: &Skeleton, _: &FakeOut) -> Option<Value> {
			None
		}
		fn observe_life(&self, _: &Skeleton, _: &FakeOut, _: &Value) -> Value {
			Value::Null
		}
		fn observe_gait(&self, _: &Skeleton, _: &FakeOut, _: &Value) -> Option<Value> {
			None
		}
		fn spring_pivots(&self, _: &FakeOut) -> Option<Value> {
			None
		}
		fn observe_asked(&self, _: &FakeOut, _: &Value, _: &Value, _: &Value, _: &Value, _: &Value) -> Option<Value> {
			None
		}
		fn units(&self, name: &str) -> String {
			name.to_string()
		}
	}
}
