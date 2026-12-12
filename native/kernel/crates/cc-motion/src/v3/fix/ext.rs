//! What fix/ and schema/ read from the rest of src/motion3, in one place.
//!
//! Two kinds:
//!   - small pure pieces of compiler/math.js, compiler/pose.js (SIDES, turnWeight, REACH_FIX_MAX, tiltFrame),
//!     bricks/fill-src.js (isFillKey) and qa/checks.js (allowance), and the constants of the modules fix/ and schema/ name
//!     (QA_LIMITS, MIN_RUN, CAPSULES, CONVENTIONS ...). They are written out here, the JS's values and order, so these
//!     two folders build alone; where the port of their own module lands (v3/compiler, v3/qa, v3/poses ...) each item
//!     becomes a `pub use` of it and nothing else here changes;
//!   - everything else (the solve, QA, the body's skin, anchors, object poses): the `Host` trait, one method per JS
//!     function, its JS name in the doc line. The compile port implements it once over its own modules.

use std::rc::Rc;

use cc_doc::Value;

use super::take::{Ctx, Frame, Key, ObjBox, Out, Pop, Solved};
use crate::math as jm;

pub type V3 = [f64; 3];
pub type M3 = [[f64; 3]; 3];

// ---- compiler/math.js ----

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
	d * std::f64::consts::PI / 180.0
}
pub fn deg(r: f64) -> f64 {
	r * 180.0 / std::f64::consts::PI
}
pub fn mul(a: M3, b: M3) -> M3 {
	let mut c = [[0.0; 3]; 3];
	for i in 0..3 {
		for j in 0..3 {
			c[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
		}
	}
	c
}
pub fn apply(r: M3, v: V3) -> V3 {
	[
		r[0][0] * v[0] + r[0][1] * v[1] + r[0][2] * v[2],
		r[1][0] * v[0] + r[1][1] * v[1] + r[1][2] * v[2],
		r[2][0] * v[0] + r[2][1] * v[1] + r[2][2] * v[2],
	]
}
/// T(R): the transpose.
pub fn tr(r: M3) -> M3 {
	[[r[0][0], r[1][0], r[2][0]], [r[0][1], r[1][1], r[2][1]], [r[0][2], r[1][2], r[2][2]]]
}
pub fn rx(d: f64) -> M3 {
	let t = rad(d);
	let (c, s) = (jm::cos(t), jm::sin(t));
	[[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}
pub fn ry(d: f64) -> M3 {
	let t = rad(d);
	let (c, s) = (jm::cos(t), jm::sin(t));
	[[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}
pub fn rz(d: f64) -> M3 {
	let t = rad(d);
	let (c, s) = (jm::cos(t), jm::sin(t));
	[[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}
/// Rotation by `d` degrees about the unit-normalised axis `ax` (Rodrigues).
pub fn axis_rot(ax: V3, d: f64) -> M3 {
	let [x, y, z] = norm(ax);
	let t = rad(d);
	let (c, s) = (jm::cos(t), jm::sin(t));
	let k = 1.0 - c;
	[
		[c + x * x * k, x * y * k - z * s, x * z * k + y * s],
		[y * x * k + z * s, c + y * y * k, y * z * k - x * s],
		[z * x * k - y * s, z * y * k + x * s, c + z * z * k],
	]
}
/// The angle in degrees between two directions.
pub fn angle(a: V3, b: V3) -> f64 {
	deg(jm::acos(clamp(dot(norm(a), norm(b)), -1.0, 1.0)))
}

// ---- compiler/pose.js ----

/// SIDES: { l: "Left", r: "Right" }, in that order.
pub const SIDES: [(&str, &str); 2] = [("l", "Left"), ("r", "Right")];
pub fn side_of(k: &str) -> &'static str {
	if k == "l" {
		"Left"
	} else {
		"Right"
	}
}
/// How much of an auto-fix elbow turn an arm at IK weight w takes.
pub fn turn_weight(w: f64) -> f64 {
	let x = jm::min(1.0, jm::max(0.0, w));
	x * x * (3.0 - 2.0 * x)
}
pub const REACH_FIX_MAX: f64 = 0.05;
const TILT_FROM: f64 = 60.0;
const TILT_FULL: f64 = 120.0;
fn wrap180(a: f64) -> f64 {
	a - 360.0 * jm::round(a / 360.0)
}
/// The root's tilt frame past upright { yaw, R }, or None under TILT_FROM.
pub fn tilt_frame(yaw: f64, pitch: f64, roll: f64) -> Option<(f64, M3)> {
	let (p, r) = (wrap180(pitch), wrap180(roll));
	let u = (jm::max(p.abs(), r.abs()) - TILT_FROM) / (TILT_FULL - TILT_FROM);
	if u <= 0.0 || u.is_nan() {
		return None;
	}
	let w = if u >= 1.0 { 1.0 } else { u * u * (3.0 - 2.0 * u) };
	Some((yaw, mul(ry(yaw), mul(rx(p * w), rz(r * w)))))
}

// ---- bricks/fill-src.js ----

/// isFillKey: a key MotionBricks filled (src "fill" or "fill#...").
pub fn is_fill_key(k: &Key) -> bool {
	k.src.as_deref().is_some_and(|s| s == "fill" || s.starts_with("fill#"))
}

// ---- qa/checks.js ----

/// QA_LIMITS, in its order.
pub const QA_LIMITS: [(&str, f64); 19] = [
	("allow", 0.005),
	("groundAllow", 0.01),
	("reach", 0.01),
	("slide", 0.0015),
	("plantH", 0.012),
	("speedCore", 0.04),
	("speedLimb", 0.16),
	("accCore", 0.015),
	("accLimb", 0.05),
	("flip", 60.0),
	("knee", 150.0),
	("headAllow", 0.003),
	("self", 0.0),
	("body", 0.005),
	("skin", 0.015),
	("hands", 0.01),
	("object", 0.005),
	("grab", 0.03),
	("balance", 0.08),
];
pub fn qa_limit(name: &str) -> f64 {
	QA_LIMITS.iter().find(|(k, _)| *k == name).map(|(_, v)| *v).unwrap_or(f64::NAN)
}
/// `{ ...QA_LIMITS, ...limits }` as an object.
pub fn limits_with(limits: Option<&Value>) -> Value {
	let mut out = Value::Obj(QA_LIMITS.iter().map(|(k, v)| (k.to_string(), Value::Num(*v))).collect());
	if let Some(Value::Obj(extra)) = limits {
		for (k, v) in extra {
			out.set(k, v.clone());
		}
	}
	out
}
/// allowance(allow, part, obj): the depth of the first checks.allow entry whose part prefixes `part` and whose object is
/// `obj` (or ends in * and prefixes it).
pub fn allowance(allow: Option<&Value>, part: &str, obj: &str) -> Option<f64> {
	for a in allow.and_then(|v| v.as_arr()).unwrap_or(&[]) {
		let ap = a.get("part").and_then(|x| x.as_str()).unwrap_or("undefined");
		let ao = a.get("object").and_then(|x| x.as_str()).unwrap_or("undefined");
		if part.starts_with(ap) && (ao == obj || (ao.ends_with('*') && obj.starts_with(&ao[..ao.len() - 1]))) {
			return a.get("depth").and_then(|x| x.as_f64());
		}
	}
	None
}

// ---- constants of other modules ----

/// qa/flight-checks.js
pub const MIN_RUN: i64 = 4;
pub const MIN_FLIGHT: i64 = 3;
pub const SPIN_TOL: f64 = 0.2;
pub const MIN_TURN: f64 = 30.0;
/// qa/ballistic.js
pub const MAX_FIX: f64 = 0.5;
/// qa/style.js
pub const FLOAT_LIMIT: f64 = 0.75;
/// qa/blocking.js
pub const POP_HARD: f64 = 0.25;
/// object-keys.js
pub const KEY_BLEND: f64 = 8.0;
/// compiler/arm-orient.js WRIST_LIMITS
pub const WRIST_LIMITS: [(&str, f64, f64); 3] = [("twist", -85.0, 85.0), ("flex", -70.0, 70.0), ("dev", -35.0, 20.0)];
/// compiler/spring.js SPRING: [name, min, max, default]
pub const SPRING: [(&str, f64, f64, Option<f64>); 3] = [("length", 0.05, 2.0, None), ("stiffness", 0.0, 500.0, None), ("damping", 0.0, 1.0, Some(0.5))];
/// compiler/vocab.js
pub const GRASPS: [&str; 6] = ["power", "pinch", "hook", "palm", "spherical", "support"];
pub fn carry_grasps() -> Vec<&'static str> {
	GRASPS.iter().copied().filter(|g| *g != "support").collect()
}
pub const CONVENTION_YAW: &str = "yaw 0 faces +Z and + turns toward +X";
pub const CONVENTION_POLE: &str = "body-frame direction (root yaw): +z forward, +x its left, +y up";
/// qa/geometry.js CAPSULES: [part, from bone, to bone, radius], in its order.
pub fn capsules() -> Vec<(String, String, String, f64)> {
	let mut out: Vec<(String, String, String, f64)> = vec![
		("torso_lo".into(), "Spine".into(), "Spine2".into(), 0.12),
		("torso_hi".into(), "Spine2".into(), "Neck".into(), 0.105),
		("hips".into(), "LeftUpLeg".into(), "RightUpLeg".into(), 0.095),
		("neck".into(), "Neck".into(), "Head".into(), 0.055),
	];
	for s in ["Left", "Right"] {
		let k = if s == "Left" { "l" } else { "r" };
		out.push((format!("thigh_{k}"), format!("{s}UpLeg"), format!("{s}Leg"), 0.07));
		out.push((format!("shin_{k}"), format!("{s}Leg"), format!("{s}Foot"), 0.05));
		out.push((format!("uarm_{k}"), format!("{s}Arm"), format!("{s}ForeArm"), 0.042));
		out.push((format!("farm_{k}"), format!("{s}ForeArm"), format!("{s}Hand"), 0.033));
		out.push((format!("hand_{k}"), format!("{s}Hand"), format!("{s}HandMiddle3"), 0.022));
	}
	out
}
/// poses.js POSES: name and what it says, in its order.
pub const POSES: [(&str, &str); 8] = [
	("stand", "standing, arms down"),
	("ready", "athletic stance, knees bent (before a run, a jump, a catch)"),
	("crouch", "half squat, hips at knee height"),
	("squat", "deep squat, heels down"),
	("sit_floor", "sitting on the floor, legs out, hands on the floor behind"),
	("kneel", "kneeling on both knees, upright, knees on the floor"),
	("kneel_one", "on the right knee (on the floor), left foot forward"),
	("lunge", "lunge, left foot forward"),
];

// ---- what the rest of the engine answers ----

/// A QA group as the fixes weigh it (qa/severity.js).
#[derive(Clone, Debug, PartialEq)]
pub struct QaGroup {
	pub kind: String,
	pub subject: String,
	pub severity: Option<f64>,
}

/// A QA answer (runMotionQa) as the fixes read it: its groups and its goals; the rest is the host's.
pub trait QaView {
	fn groups(&self) -> Vec<QaGroup>;
	/// qa.goals: [name, ok].
	fn goals(&self) -> Vec<(String, bool)>;
}

/// qa/verdict.js compareQa: { sev: [a, b], problems: [a, b] }.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Verdict {
	pub sev: [f64; 2],
	pub problems: [f64; 2],
}

/// qa/style.js kinematics of one joint: a[f] = |A[f]| (m/frame^2), A[f] the acceleration.
#[derive(Clone, Debug, PartialEq)]
pub struct Kin {
	pub a: Vec<f64>,
	pub acc: Vec<V3>,
}

/// A sole's points (qa/geometry.js solePoints, qa/ground.js groundSole).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sole {
	pub heel: V3,
	pub ball: V3,
	pub tip: V3,
}

impl Sole {
	pub fn get(&self, key: &str) -> V3 {
		match key {
			"heel" => self.heel,
			"ball" => self.ball,
			_ => self.tip,
		}
	}
}

/// qa/foot-checks.js footDepths: how deep the foot is in a box's side and top, and where in the side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FootDepth {
	pub side: f64,
	pub top: f64,
	pub side_at: V3,
}

/// body.js limbDepth: the deepest skin bone `into` (-1: none), how deep and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LimbDepth {
	pub into: i64,
	pub depth: f64,
	pub p: V3,
}

/// An issue a QA check reports: { kind, msg, frame, value }.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
	pub kind: String,
	pub msg: String,
	pub frame: i64,
	pub value: f64,
}

/// The engine the fixes run on (compile.js engine) and the QA, body, anchor and object-pose functions they call.
pub trait Host {
	/// What the take keeps besides fix/'s fields (Out::ext).
	type X: Clone;
	/// body.js bodyFor's fitted skin.
	type Body;
	/// runMotionQa's answer.
	type Qa: QaView;

	// compile.js engine
	/// engine.solve(frames): solve those absolute frames again into out.frames.
	fn solve(&mut self, out: &mut Out<Self::X>, frames: &[i64]);
	/// engine.rebake(keys): out.keys = keys, the channels baked anew.
	fn rebake(&mut self, out: &mut Out<Self::X>, keys: Vec<Key>);
	/// engine.all(): every absolute frame the take solves.
	fn all(&self, out: &Out<Self::X>) -> Vec<i64>;
	/// out.objectsAt(i): the scene bodies on frame index i, [id, box] in the tracks' order.
	fn objects_at(&self, out: &Out<Self::X>, i: i64) -> Vec<(String, ObjBox)>;
	/// ctx.objectHand(id, f): the hand carrying object id at absolute frame f, if any.
	fn object_hand(&self, out: &Out<Self::X>, id: &str, f: i64) -> bool;

	// qa/index.js, verdict.js, severity.js
	/// runMotionQa(sk, out, spec, { explain: false }).
	fn run_motion_qa(&self, out: &Out<Self::X>, spec: &Value) -> Self::Qa;
	/// noWorse(a, b).
	fn no_worse(&self, a: &Self::Qa, b: &Self::Qa) -> bool;
	/// compareQa(a, b).
	fn compare_qa(&self, a: &Self::Qa, b: &Self::Qa) -> Verdict;
	/// groupKey(g).
	fn group_key(&self, g: &QaGroup) -> String;

	// qa/style.js
	/// airRuns(out, supports): [a, b] frame indices.
	fn air_runs(&self, out: &Out<Self::X>, supports: &[Value]) -> Vec<(i64, i64)>;
	/// speedExcess(sk, out, lim, L).
	fn speed_excess(&self, out: &Out<Self::X>, lim: Option<&Value>, limits: &Value) -> Vec<f64>;
	/// missingFall(out, a, b).
	fn missing_fall(&self, out: &Out<Self::X>, a: i64, b: i64) -> f64;
	/// isPop(k, f, floor).
	fn is_pop(&self, k: &Kin, f: usize, floor: f64) -> bool;
	/// popChecks(sk, { frames }, L, push): every push as (kind, msg, f, value, limit).
	fn pop_checks(&self, out: &Out<Self::X>, frames: &[Rc<Frame>], limits: &Value) -> Vec<(String, String, i64, f64, f64)>;

	// qa/flight-checks.js
	/// flights(out, runs).
	fn flights(&self, out: &Out<Self::X>, runs: &[(i64, i64)]) -> Vec<(i64, i64)>;
	/// fallingRuns(out, runs).
	fn falling_runs(&self, out: &Out<Self::X>, runs: &[(i64, i64)]) -> Vec<(i64, i64)>;
	/// popsOf(out): "<joint> <frame>" -> the POP, in the order QA pushed them.
	fn pops_of(&self, out: &Out<Self::X>) -> Vec<(String, Pop)>;
	/// runDrift(out, a, b).
	fn run_drift(&self, out: &Out<Self::X>, a: i64, b: i64) -> f64;

	// qa/checks.js, object-checks.js, people-checks.js, goals.js
	/// worldChecks(sk, frame, i, objs, L, allow, push): every push as (kind, msg, value).
	fn world_checks(&self, out: &Out<Self::X>, i: i64, objs: &[(String, ObjBox)], limits: &Value, allow: Option<&Value>) -> Vec<(String, String, f64)>;
	/// objectChecks(sk, out, spec).
	fn object_checks(&self, out: &Out<Self::X>) -> Vec<Issue>;
	/// peopleChecks(sk, { ctx, f0, frames }, checks): frame numbers are indexes of `frames`.
	fn people_checks(&self, out: &Out<Self::X>, ctx: &Ctx, f0: i64, frames: &[Rc<Frame>], checks: &Value) -> Vec<Issue>;
	/// goalChecks(out, goals).results: [name, ok].
	fn goal_checks(&self, out: &Out<Self::X>, goals: &Value) -> Vec<(String, bool)>;
	/// personCapsules(p, f): [part, C, D, radius] of person `id` at absolute frame f.
	fn person_capsules(&self, out: &Out<Self::X>, id: &str, f: i64) -> Vec<(String, V3, V3, f64)>;
	/// apartOf(p).
	fn apart_of(&self, out: &Out<Self::X>, id: &str) -> f64;

	// qa/geometry.js, ground.js, foot-checks.js, body-checks.js
	/// capsulesFor(sk): [part, a, b, r].
	fn capsules_for(&self, out: &Out<Self::X>) -> Vec<(String, String, String, f64)>;
	/// segPoints(a, b, n).
	fn seg_points(&self, a: V3, b: V3, n: usize) -> Vec<V3>;
	/// sdBox(p, box).
	fn sd_box(&self, p: V3, b: &ObjBox) -> f64;
	/// boxNormal(p, box).
	fn box_normal(&self, p: V3, b: &ObjBox) -> V3;
	/// segDist(p1, q1, p2, q2).
	fn seg_dist(&self, p1: V3, q1: V3, p2: V3, q2: V3) -> f64;
	/// headDepth(sk, s, p).
	fn head_depth(&self, out: &Out<Self::X>, s: &Solved, p: V3) -> f64;
	/// solePoints(sk, s, side).
	fn sole_points(&self, out: &Out<Self::X>, s: &Solved, side: &str) -> Sole;
	/// groundSole(out, i, side).
	fn ground_sole(&self, out: &Out<Self::X>, i: i64, side: &str) -> Sole;
	/// groundY(out, i, p).
	fn ground_y(&self, out: &Out<Self::X>, i: i64, p: V3) -> f64;
	/// footProbes(sk, s, side).
	fn foot_probes(&self, out: &Out<Self::X>, s: &Solved, side: &str) -> Vec<V3>;
	/// footDepths(probes, box).
	fn foot_depths(&self, probes: &[V3], b: &ObjBox) -> FootDepth;
	/// regionOf(sk, b).
	fn region_of(&self, out: &Out<Self::X>, b: usize) -> String;

	// qa/com.js, ballistic.js, inertia.js
	/// bodyCentre(sk, s).
	fn body_centre(&self, out: &Out<Self::X>, s: &Solved) -> V3;
	/// ballisticArc(y, a, b, g, maxFix).delta, or None.
	fn ballistic_arc(&self, y: &[f64], a: i64, b: i64, g: f64, max_fix: f64) -> Option<Vec<f64>>;
	/// momentumOf(sk, frames, i, fps): (L, J), or None.
	fn momentum_of(&self, out: &Out<Self::X>, i: i64, fps: f64) -> Option<(V3, M3)>;
	/// rotationVector(R).
	fn rotation_vector(&self, r: M3) -> V3;

	// body.js
	/// bodyFor(sk).
	fn body_for(&self, out: &Out<Self::X>) -> Option<Self::Body>;
	/// body.skip.get(b).
	fn body_skip(&self, body: &Self::Body, b: usize) -> Vec<usize>;
	/// bodyNormal(body, s, p, skip).
	fn body_normal(&self, body: &Self::Body, s: &Solved, p: V3, skip: &[usize]) -> Option<V3>;
	/// limbDepth(body, sk, s, b).
	fn limb_depth(&self, body: &Self::Body, out: &Out<Self::X>, s: &Solved, b: usize) -> LimbDepth;
	/// segmentDepth(body, sk, s, bone, A, B).
	fn segment_depth(&self, body: &Self::Body, out: &Out<Self::X>, s: &Solved, bone: usize, a: V3, b: V3) -> f64;
	/// bodyDistance(body, s, p, skip): (bone or -1, d).
	fn body_distance(&self, body: &Self::Body, s: &Solved, p: V3, skip: &[usize]) -> (i64, f64);
	/// axisEnd(sk, b).
	fn axis_end(&self, out: &Out<Self::X>, b: usize) -> usize;

	// compiler/anchors.js, object-pose.js
	/// resolveAnchor(ctx, name, s, { ...diag, frame: f }, c).
	fn resolve_anchor(&self, out: &Out<Self::X>, name: &str, frame: &Frame, f: i64) -> Option<V3>;
	/// armReach(sk, k).
	fn arm_reach(&self, out: &Out<Self::X>, k: &str) -> f64;
	/// rootPoseAt(out, id, f): { pos, R }.
	fn root_pose_at(&self, out: &Out<Self::X>, id: &str, f: i64) -> Option<(V3, M3)>;
	/// spanOf(out, o): [grab, release].
	fn span_of(&self, out: &Out<Self::X>, o: &Value) -> (i64, i64);
}

/// JS Math.max(...v) (-Infinity for none, NaN if any is NaN).
pub fn max_of(v: impl IntoIterator<Item = f64>) -> f64 {
	let v: Vec<f64> = v.into_iter().collect();
	jm::max_of(&v)
}
/// JS Math.min(...v).
pub fn min_of(v: impl IntoIterator<Item = f64>) -> f64 {
	let v: Vec<f64> = v.into_iter().collect();
	jm::min_of(&v)
}
/// JS Math.hypot over a vector.
pub fn hyp(v: V3) -> f64 {
	jm::hypot3(v[0], v[1], v[2])
}
