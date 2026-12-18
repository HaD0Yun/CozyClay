//! What the qa files read from the rest of src/motion3, in one place: the shapes of the compile result they measure
//! (compiler/skeleton.js's sk, compile.js's frames { s, diag, c } and out), the few compiler/math.js, skeleton.js and
//! limbs.js helpers they call (one to one, by their JS names), and the `Out` trait: the compile result and every
//! function of another motion3 module a qa file calls (refs.js, object-pose.js, shapes.js, sockets.js, seat.js,
//! carried.js, anchors.js, compile.js, channels.js, pose.js, body.js, report.js, head-steady.js, object-keys.js and the
//! qa files of the second half: style.js, spec-checks.js, inertia.js, people-checks.js, hints-knee.js, hints-self.js,
//! patch.js and the hint tables of key-reach.js, hints-motion.js, hints-object.js, hints-goal.js, wrist-checks.js,
//! hints-grasp.js and load.js). The compile result implements it; each method names the JS function it answers.
use crate::math as jm;
use cc_doc::Value;
use std::cell::OnceCell;
use std::collections::BTreeMap;

pub type V3 = [f64; 3];
pub type M3 = [[f64; 3]; 3];

pub static NULL: Value = Value::Null;

// ---- compiler/math.js (vectors [x, y, z]; matrices row-major acting on column vectors) ----

pub fn add(a: V3, b: V3) -> V3 {
	[a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: V3, s: f64) -> V3 {
	[a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn len(a: V3) -> f64 {
	jm::hypot3(a[0], a[1], a[2])
}
pub fn dist(a: V3, b: V3) -> f64 {
	len(sub(a, b))
}
pub fn norm(a: V3) -> V3 {
	let l = len(a);
	if l > 1e-12 {
		[a[0] / l, a[1] / l, a[2] / l]
	} else {
		[0.0, 0.0, 0.0]
	}
}
pub fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
	jm::min(hi, jm::max(lo, x))
}
fn rad(d: f64) -> f64 {
	d * jm::PI / 180.0
}
fn deg(r: f64) -> f64 {
	r * 180.0 / jm::PI
}
pub fn apply(r: &M3, v: V3) -> V3 {
	[
		r[0][0] * v[0] + r[0][1] * v[1] + r[0][2] * v[2],
		r[1][0] * v[0] + r[1][1] * v[1] + r[1][2] * v[2],
		r[2][0] * v[0] + r[2][1] * v[1] + r[2][2] * v[2],
	]
}
/// T: the transpose.
pub fn t(r: &M3) -> M3 {
	[[r[0][0], r[1][0], r[2][0]], [r[0][1], r[1][1], r[2][1]], [r[0][2], r[1][2], r[2][2]]]
}
pub fn ry(d: f64) -> M3 {
	let a = rad(d);
	let (c, s) = (jm::cos(a), jm::sin(a));
	[[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}
/// Angle in degrees between two directions.
pub fn angle(a: V3, b: V3) -> f64 {
	deg(jm::acos(clamp(dot(norm(a), norm(b)), -1.0, 1.0)))
}

// ---- JS number helpers the qa files lean on ----

/// `+value.toFixed(4)`.
pub fn fix4(x: f64) -> f64 {
	fixed(x, 4)
}
/// `+x.toFixed(d)`.
pub fn fixed(x: f64, d: usize) -> f64 {
	jm::to_fixed(x, d).parse().unwrap_or(f64::NAN)
}
/// `${x}`.
pub fn ns(x: f64) -> String {
	jm::num_str(x)
}

// ---- dynamic values (spec, scene, diag, channels): what JS reads with ?. and ?? ----

/// `v[key]`, Null when v is no object or has no such field.
pub fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
	v.get(key).unwrap_or(&NULL)
}
/// `v[i]` of an array, Null past its end.
pub fn at(v: &Value, i: usize) -> &Value {
	v.as_arr().and_then(|a| a.get(i)).unwrap_or(&NULL)
}
pub fn num(v: &Value) -> Option<f64> {
	v.as_f64()
}
pub fn s(v: &Value) -> Option<&str> {
	v.as_str()
}
pub fn is_arr(v: &Value) -> bool {
	v.as_arr().is_some()
}
pub fn is_obj(v: &Value) -> bool {
	v.as_obj().is_some()
}
pub fn entries(v: &Value) -> &[(String, Value)] {
	v.as_obj().unwrap_or(&[])
}
pub fn arr(v: &Value) -> &[Value] {
	v.as_arr().unwrap_or(&[])
}
/// A JS truthiness test.
pub fn truthy(v: &Value) -> bool {
	match v {
		Value::Null => false,
		Value::Bool(b) => *b,
		Value::Num(n) => *n != 0.0 && !n.is_nan(),
		Value::Str(t) => !t.is_empty(),
		_ => true,
	}
}
/// [x, y, z] of an array of three numbers (a missing entry reads NaN, as undefined does in arithmetic).
pub fn v3(v: &Value) -> Option<V3> {
	let a = v.as_arr()?;
	let n = |i: usize| a.get(i).and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
	Some([n(0), n(1), n(2)])
}
pub fn m3x3(v: &Value) -> Option<M3> {
	let a = v.as_arr()?;
	let row = |i: usize| a.get(i).and_then(v3).unwrap_or([f64::NAN; 3]);
	Some([row(0), row(1), row(2)])
}
pub fn vv(p: V3) -> Value {
	Value::Arr(p.iter().map(|x| Value::Num(*x)).collect())
}
pub fn mv(r: &M3) -> Value {
	Value::Arr(r.iter().map(|row| vv(*row)).collect())
}
/// `{ ...a, ...b }` of two objects.
pub fn spread(a: &Value, b: &Value) -> Value {
	let mut out = Value::Obj(entries(a).to_vec());
	for (k, x) in entries(b) {
		out.set(k, x.clone());
	}
	out
}

// ---- the compile result's shapes ----

/// compiler/skeleton.js's sk as qa reads it.
#[derive(Clone, Debug, Default)]
pub struct Skeleton {
	pub names: Vec<String>,
	pub parent: Vec<i64>,
	pub index: BTreeMap<String, usize>,
	pub rest_world_pos: Vec<V3>,
	pub rest_world_rot: Vec<M3>,
	pub landmarks: Landmarks,
	/// body.js bodyFor(sk): the fitted skin's distance grids, None for a rig without one.
	pub body: Option<Body>,
}

#[derive(Clone, Debug, Default)]
pub struct Landmarks {
	pub head_centre: V3,
	pub head_radii: V3,
	pub mouth: V3,
	/// landmarks.sole: { ball, tip } drops (m) and heel [back, up].
	pub sole_ball: Option<f64>,
	pub sole_tip: Option<f64>,
	pub sole_heel: Option<[f64; 2]>,
	/// landmarks.scale: { girth, hips, hand, ... }.
	pub scale: BTreeMap<String, f64>,
}

impl Skeleton {
	/// sk.index[name].
	pub fn i(&self, name: &str) -> Option<usize> {
		self.index.get(name).copied()
	}
	/// sk.index[name] where the JS reads a joint it takes as present (a missing one throws there).
	pub fn ix(&self, name: &str) -> usize {
		match self.i(name) {
			Some(i) => i,
			None => panic!("Cannot read properties of undefined (joint {name})"),
		}
	}
}

/// One bone's signed distance grid (body.js): data in mm, dims [nx, ny, nz], min the first cell's corner (bind frame).
#[derive(Clone, Debug, Default)]
pub struct Grid {
	pub b: usize,
	pub dims: [usize; 3],
	pub min: V3,
	pub data: Vec<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct Body {
	pub step: f64,
	pub grids: Vec<Grid>,
	/// floor.js and foot-checks.js keep the skin points they derive per skeleton (a WeakMap there).
	pub skin_fine: OnceCell<Vec<(usize, V3, String)>>,
	pub skin_coarse: OnceCell<Vec<(usize, V3, String)>>,
	pub foot_left: OnceCell<Vec<(usize, V3)>>,
	pub foot_right: OnceCell<Vec<(usize, V3)>>,
}

/// A solved pose: world joint positions P and rotations R.
#[derive(Clone, Debug, Default)]
pub struct Pose {
	pub p: Vec<V3>,
	pub r: Vec<M3>,
}

/// out.frames[i]: the pose s, the solver's diag and the channel values c.
#[derive(Clone, Debug)]
pub struct Frame {
	pub s: Pose,
	pub diag: Value,
	pub c: Value,
}

impl Default for Frame {
	fn default() -> Frame {
		Frame { s: Pose::default(), diag: Value::Obj(Vec::new()), c: Value::Obj(Vec::new()) }
	}
}

/// A scene body as out.objectsAt(i) gives it: base pivot pos, rotation R, half extents (None: a group), ignore.
#[derive(Clone, Debug, Default)]
pub struct ObjBox {
	pub pos: V3,
	pub r: M3,
	pub half: Option<V3>,
	pub ignore: bool,
}

impl ObjBox {
	/// A box from an object value { pos, R, half, ignore }.
	pub fn of(v: &Value) -> ObjBox {
		ObjBox {
			pos: v3(get(v, "pos")).unwrap_or([f64::NAN; 3]),
			r: m3x3(get(v, "R")).unwrap_or([[f64::NAN; 3]; 3]),
			half: v3(get(v, "half")),
			ignore: truthy(get(v, "ignore")),
		}
	}
	pub fn h(&self) -> V3 {
		self.half.unwrap_or([f64::NAN; 3])
	}
}

/// One QA issue: { kind, msg, frame, value, limit }.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
	pub kind: String,
	pub msg: String,
	pub frame: i64,
	pub value: f64,
	pub limit: f64,
}

impl Issue {
	/// The issue as push makes it: value rounded to 4 places.
	pub fn new(kind: &str, msg: String, frame: i64, value: f64, limit: f64) -> Issue {
		Issue { kind: kind.into(), msg, frame, value: fix4(value), limit }
	}
	pub fn to_value(&self) -> Value {
		Value::obj(vec![
			("kind", Value::str(&self.kind)),
			("msg", Value::str(&self.msg)),
			("frame", Value::Num(self.frame as f64)),
			("value", Value::Num(self.value)),
			("limit", Value::Num(self.limit)),
		])
	}
}

/// push(kind, msg, frame, value, limit).
pub type Push<'a> = dyn FnMut(&str, String, i64, f64, f64) + 'a;

/// A hint function's answer: { cause, hint, fix? }.
#[derive(Clone, Debug, PartialEq)]
pub struct Hint {
	pub cause: String,
	pub hint: String,
	pub fix: Option<Value>,
}

/// body.js limbDepth: the deepest point of bone b in another part of the body ({ into: -1 } as None when none).
#[derive(Clone, Debug, Default)]
pub struct LimbHit {
	pub into: Option<usize>,
	pub depth: f64,
	pub p: Option<V3>,
}

/// inertia.js momentumOf: { L kg m^2/s, J kg m^2 }.
#[derive(Clone, Debug)]
pub struct Momentum {
	pub l: V3,
	pub j: M3,
}

// ---- compiler/skeleton.js and compiler/limbs.js helpers qa calls ----

/// rigScale(sk, part).
pub fn rig_scale(sk: &Skeleton, part: &str) -> f64 {
	sk.landmarks.scale.get(part).copied().unwrap_or(1.0)
}
/// soleHeel(sk): [back, up].
pub fn sole_heel(sk: &Skeleton) -> [f64; 2] {
	sk.landmarks.sole_heel.unwrap_or([0.045, 0.005])
}
/// bonePoint(s, b, local).
pub fn bone_point(s: &Pose, b: usize, local: V3) -> V3 {
	add(s.p[b], apply(&s.r[b], local))
}
/// carried(sk, s, b, restDir): a rest-frame direction carried by bone b.
pub fn carried(sk: &Skeleton, s: &Pose, b: usize, rest_dir: V3) -> V3 {
	apply(&s.r[b], apply(&t(&sk.rest_world_rot[b]), rest_dir))
}
/// palmAxes(sk, s, side): { d, l, n }.
pub fn palm_axes(sk: &Skeleton, s: &Pose, side: &str) -> (V3, V3, V3) {
	let h = sk.ix(&format!("{side}Hand"));
	let m1 = sk.ix(&format!("{side}HandMiddle1"));
	let d = norm(sub(s.p[m1], s.p[h]));
	let l = sub(s.p[sk.ix(&format!("{side}HandIndex1"))], s.p[sk.ix(&format!("{side}HandPinky1"))]);
	let l = norm(sub(l, scale(d, dot(l, d))));
	(d, l, cross(d, l))
}
/// limbs.js ELBOW_STOP and KNEE_STOP (deg).
pub const ELBOW_STOP: f64 = 150.0;
pub const KNEE_STOP: f64 = 160.0;
/// vocab.js PALM_GRASPS.
pub const PALM_GRASPS: [&str; 2] = ["palm", "support"];
/// face-lean.js FACE_LEAN.
pub const FACE_LEAN: f64 = 45.0;
/// report.js MOTION_OUTPUT_BUDGET.
pub const MOTION_OUTPUT_BUDGET: usize = 6000;
/// sockets.js SUPPORT_SLIDE, SUPPORT_LEAD.
pub const SUPPORT_SLIDE: f64 = 0.1;
pub const SUPPORT_LEAD: i64 = 6;
/// seat.js SETTLE.
pub const SETTLE: f64 = 4.0;

/// The compile result (compileMotion's out) and the motion3 functions the qa files call on it.
pub trait Out {
	// ---- out's own fields ----
	fn frames(&self) -> &[Frame];
	/// out.f0 ?? 0.
	fn f0(&self) -> i64;
	/// out.fps (None: undefined).
	fn fps(&self) -> Option<f64>;
	/// out.frameCount.
	fn frame_count(&self) -> i64;
	/// out.ctx.sk.
	fn sk(&self) -> &Skeleton;
	/// out.ctx.spec.
	fn spec(&self) -> &Value;
	/// out.ctx.scene.
	fn scene(&self) -> &Value;
	/// out.objectsAt(i): the scene bodies at frame index i, in their order.
	fn objects_at(&self, i: usize) -> Vec<(String, ObjBox)>;
	/// out.timeMap(t), t when the compile has none.
	fn time_map(&self, t: f64) -> f64;
	/// out.ctx.hold?.entry?.(id).
	fn hold_entry(&self, id: &str) -> Option<Value>;
	/// out.baked[ch] (per absolute frame index).
	fn baked(&self, ch: &str) -> Option<&[Value]>;
	/// out.keys.
	fn keys(&self) -> &[Value];
	/// out.flightRuns.
	fn flight_runs(&self) -> Vec<(i64, i64)>;
	/// out.flightPops.get(key).
	fn flight_pop(&self, key: &str) -> Option<Issue>;
	/// out.fixed (Null when none).
	fn fixed(&self) -> &Value;
	/// out.ctx.sockets?.get(name)?.rim.
	fn socket_rim(&self, name: &str) -> bool;

	// ---- refs.js ----
	fn ref_point(&self, f: i64, r: &str) -> Option<V3>;
	fn ref_distance(&self, f: i64, a: &str, b: &str) -> Option<f64>;
	/// openingOf(boxes).o.
	fn opening_of(&self, boxes: &[Value]) -> V3;
	// ---- object-pose.js ----
	fn parts_of(&self, scene: &Value, id: &str) -> Vec<String>;
	fn object_boxes_at(&self, id: &str, f: i64) -> Option<Vec<ObjBox>>;
	/// handOf(out, id, f): "l", "r" or None.
	fn hand_of(&self, id: &str, f: i64) -> Option<String>;
	fn mover_of(&self, id: &str) -> String;
	/// spanOf(out, o): [from, to].
	fn span_of(&self, o: &Value) -> (f64, f64);
	/// objectPoseAt(out, part, f): { pos, R }.
	fn object_pose_at(&self, part: &str, f: i64) -> Value;
	// ---- shapes.js, on an entry { ...scene object, ...pose } ----
	/// shapeOf(o).kind.
	fn shape_kind(&self, o: &Value) -> String;
	fn normal_at(&self, e: &Value, p: V3) -> V3;
	fn closest_point(&self, e: &Value, p: V3) -> V3;
	fn capsule_depth(&self, e: &Value, a: V3, b: V3, r: f64) -> f64;
	fn signed_distance(&self, e: &Value, p: V3) -> f64;
	// ---- sockets.js, seat.js, carried.js, object-keys.js ----
	/// gapUnder(scene, ids, points, out.ctx.objectsAt?.(f)).gap.
	fn gap_under(&self, ids: &[String], points: &[V3], f: i64) -> f64;
	fn bottom_points(&self, e: &Value, half: V3) -> Vec<V3>;
	fn seats_in_hand(&self, spec: &Value, o: &Value, id: &str) -> bool;
	fn is_carried(&self, o: &Value) -> bool;
	fn is_follow(&self, o: &Value) -> bool;
	fn moves_record(&self, o: &Value) -> bool;
	/// keyedEntries(spec).
	fn keyed_entries(&self, spec: &Value) -> Vec<(String, Value)>;
	// ---- compiler: anchors.js, compile.js, channels.js, pose.js, limbs.js, head-steady.js ----
	/// resolveAnchor(ctx, name, s, diag, c); Err where it throws.
	fn resolve_anchor(&self, name: &str, s: &Pose, diag: &Value, c: &Value) -> Result<V3, String>;
	/// objectFrame(ctx, a, name, frame, k).R.
	fn object_frame(&self, a: &Value, name: &str, fr: &Frame, k: &str) -> M3;
	/// solveFrame(ctx, channels, f).s.
	fn solve_frame(&self, channels: &Value, f: i64) -> Pose;
	/// channelsAt(out.baked, f).
	fn channels_at(&self, f: i64) -> Value;
	/// tiltFrame(yaw, pitch, roll)?.R.
	fn tilt_frame(&self, yaw: f64, pitch: f64, roll: f64) -> Option<M3>;
	/// limbs.js wrist(sk, s, side, twistDeg, flexDeg): turns the hand's subtree in place.
	fn wrist(&self, s: &mut Pose, side: &str, twist: f64, flex: f64);
	/// walkSpans(keys): [[a, b]].
	fn walk_spans(&self, keys: &[Value]) -> Vec<(f64, f64)>;
	// ---- body.js ----
	fn limb_depth(&self, s: &Pose, b: usize) -> LimbHit;
	/// bodyNormal(body, s, p, body.skip.get(bone)).
	fn body_normal(&self, s: &Pose, p: V3, bone: usize) -> Option<V3>;
	// ---- the qa files of the second half ----
	/// style.js popChecks(sk, out, L, push).
	fn pop_checks(&self, limits: &Value, push: &mut Push);
	/// style.js floatChecks(out, checks).
	fn float_checks(&self, checks: &Value) -> Vec<Issue>;
	/// style.js airRuns(out, supports).
	fn air_runs(&self, supports: &Value) -> Vec<(usize, usize)>;
	/// style.js missingFall(out, a, b).
	fn missing_fall(&self, a: i64, b: i64) -> f64;
	/// style.js FLOAT_LIMIT.
	fn float_limit(&self) -> f64;
	/// spec-checks.js active(out, f, when).
	fn active(&self, f: usize, when: &Value) -> bool;
	/// spec-checks.js contactGap(out, f, k).
	fn contact_gap(&self, f: usize, k: &Value) -> Option<f64>;
	/// inertia.js momentumOf(sk, frames, f, fps).
	fn momentum_of(&self, f: usize, fps: f64) -> Option<Momentum>;
	/// people-checks.js personCapsules(p0, f): [[part, a, b, r]].
	fn person_capsules(&self, person: &Value, f: i64) -> Vec<(String, V3, V3, f64)>;
	/// hints-knee.js kneeWhy(prefix, fold).
	fn knee_why(&self, prefix: &str, fold: &Value) -> String;
	/// hints-knee.js kneeFoldHint(X, k, f, why, foot).
	fn knee_fold_hint(&self, x: &super::explain::Ctx, k: &str, f: i64, why: &str, foot: &Value) -> Option<Hint>;
	/// hints-self.js selfNote(X, g, part).
	fn self_note(&self, x: &super::explain::Ctx, g: &Value, part: Option<&str>) -> String;
	/// The hint of a kind the other hint tables answer (key-reach, hints-motion, hints-object, hints-goal, wrist-checks,
	/// load, hints-grasp), in explain.js's HINTS order; None when none has the kind. hints-object.js COLLIDE is "COLLIDE".
	fn sibling_hint(&self, kind: &str, x: &super::explain::Ctx, g: &Value) -> Option<Option<Hint>>;
	/// patch.js attachPatches(groups, { X, userSpec }); fixes ride on the groups as their "fix" (explain.js).
	fn attach_patches(&self, groups: Vec<Value>, fixes: Vec<Option<Value>>, x: &super::explain::Ctx, user_spec: Option<&Value>) -> Vec<Value>;
}
