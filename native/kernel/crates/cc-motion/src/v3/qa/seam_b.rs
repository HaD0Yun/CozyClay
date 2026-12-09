//! The seam of the second half of src/motion3/qa (severity ... wrist-obs): everything these modules read from the rest
//! of the motion3 port, in one place. The JS passes plain objects and closures (`out`, `out.ctx`, the explain context
//! `X`); here they are the traits `Sk`, `Out` and `Explain`, and every function of another motion3 module these files
//! import is a method of `Out` named as the JS names it (snake case). The modules that own those functions are other
//! ports of the same tree; binding them is one `impl Out` over the compile result, so no file of this half changes when
//! they land.
//!
//! Plain data (a spec, a scene, a key, a box, the channels of a frame, a frame's diag) is a `JsVal`, as the JS holds it.
//! compiler/math.js and qa/fmt.js are pure and tiny: their functions this half uses are written out below, one to one
//! (`cm`, `m3`, `vec`), until the port of compiler/math.js and qa/fmt.js is named in their place.
use std::rc::Rc;

pub use crate::js::JsVal;
use crate::math as jm;

pub type V3 = [f64; 3];
pub type M3 = [[f64; 3]; 3];

// ---- the solved frame (compiler/compile.js solveFrame: { s, diag, c }) ----

/// A solved pose: s.P (world joint positions) and s.R (world joint turns, row-major, R v).
#[derive(Clone, Debug, Default)]
pub struct Pose {
	pub p: Vec<V3>,
	pub r: Vec<M3>,
}

/// One solved frame: the pose, what the solver measured on it (diag) and the channels it was solved from (c).
#[derive(Clone, Debug, Default)]
pub struct Frame {
	pub s: Pose,
	pub diag: JsVal,
	pub c: JsVal,
}

/// The rig (compiler/skeleton.js): sk.index, sk.parent, sk.names, sk.restWorldPos, sk.restWorldRot.
pub trait Sk {
	/// sk.index[name] (None: undefined).
	fn index(&self, name: &str) -> Option<usize>;
	/// sk.parent[b] (None: -1).
	fn parent(&self, b: usize) -> Option<usize>;
	/// sk.names.length.
	fn names_len(&self) -> usize;
	fn rest_world_pos(&self, b: usize) -> V3;
	fn rest_world_rot(&self, b: usize) -> M3;
	/// qa/com.js SEGMENT_FRACTIONS: [id, start joint, end joint, mass share].
	fn segment_fractions(&self) -> Vec<(String, String, String, f64)>;
}

/// sk.index[name] where the JS reads a joint it expects: a missing one indexes past every array (the JS throws there).
pub fn ix(sk: &dyn Sk, name: &str) -> usize {
	sk.index(name).unwrap_or(usize::MAX)
}

/// A body capsule (qa/geometry.js CAPSULES, capsulesFor): [part, joint a, joint b, radius].
#[derive(Clone, Debug)]
pub struct Cap {
	pub part: String,
	pub a: String,
	pub b: String,
	pub r: f64,
}

/// The sole points of a foot (qa/geometry.js solePoints, qa/ground.js groundSole).
#[derive(Clone, Copy, Debug)]
pub struct Sole {
	pub heel: V3,
	pub ball: V3,
	pub tip: V3,
}

/// compiler/arm-orient.js wristNeed (and diag.hold_<k>): the wrist's turn on its forearm, deg.
#[derive(Clone, Copy, Debug, Default)]
pub struct WristNeed {
	pub flex: f64,
	pub dev: f64,
	pub twist: f64,
}
impl WristNeed {
	pub fn axis(&self, n: &str) -> f64 {
		match n {
			"flex" => self.flex,
			"dev" => self.dev,
			"twist" => self.twist,
			_ => f64::NAN,
		}
	}
}

/// qa/ballistic.js ballisticArc: { from, to, v0, delta, worst }.
#[derive(Clone, Debug)]
pub struct Arc {
	pub from: i64,
	pub to: i64,
	pub delta: Vec<f64>,
	pub worst: i64,
}
/// qa/ballistic.js arcPrescription: { off, frames, apex, height, fits }.
#[derive(Clone, Copy, Debug)]
pub struct Presc {
	pub off: f64,
	pub frames: f64,
	pub apex: f64,
	pub height: f64,
	pub fits: f64,
}

/// qa/com.js balanceAt: "air", or the margin of the centre of mass inside the feet (m).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Balance {
	Air,
	Margin(f64),
}

/// One QA issue (every check's push): { kind, msg, frame, value, limit, off? }; frame indexes out.frames until
/// qa/index.js adds out.f0.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
	pub kind: String,
	pub msg: String,
	pub frame: i64,
	pub value: f64,
	pub limit: f64,
	pub off: Option<f64>,
}
impl Issue {
	pub fn new(kind: &str, msg: String, frame: i64, value: f64, limit: f64) -> Issue {
		Issue { kind: kind.into(), msg, frame, value, limit, off: None }
	}
}

/// What a fix's ops answer for the agent's spec (qa/patch.js `fix.ops`): the operations, or None.
pub type Ops = Rc<dyn Fn(&JsVal) -> Option<Vec<JsVal>>>;

/// A hint's fix (qa/patch.js): rides on the group unseen, never in the output.
#[derive(Clone, Default)]
pub struct Fix {
	pub channel: Option<String>,
	pub f: Option<f64>,
	pub delta: Option<JsVal>,
	pub value: Option<JsVal>,
	pub path: Option<String>,
	pub hold: bool,
	pub ops: Option<Ops>,
	pub candidates: Vec<Ops>,
}
impl std::fmt::Debug for Fix {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("Fix").field("channel", &self.channel).field("f", &self.f).field("delta", &self.delta).field("value", &self.value).field("path", &self.path).field("hold", &self.hold).field("ops", &self.ops.is_some()).finish()
	}
}
impl Fix {
	/// { channel, f, delta }
	pub fn delta(channel: &str, f: f64, delta: V3) -> Fix {
		Fix { channel: Some(channel.into()), f: Some(f), delta: Some(JsVal::from_v3(delta)), ..Fix::default() }
	}
	/// { channel, f, value }
	pub fn value(channel: &str, f: f64, value: JsVal) -> Fix {
		Fix { channel: Some(channel.into()), f: Some(f), value: Some(value), ..Fix::default() }
	}
	/// { path, delta }
	pub fn path_delta(path: String, delta: V3) -> Fix {
		Fix { path: Some(path), delta: Some(JsVal::from_v3(delta)), ..Fix::default() }
	}
	/// { path, value }
	pub fn path_value(path: String, value: JsVal) -> Fix {
		Fix { path: Some(path), value: Some(value), ..Fix::default() }
	}
}

/// A hint function's answer: { cause, hint, fix? }.
#[derive(Clone, Debug, Default)]
pub struct Hint {
	pub cause: String,
	pub hint: String,
	pub fix: Option<Fix>,
}

/// A QA issue group (qa/index.js summarizeIssues, severity.js rankGroups, explain.js, patch.js).
#[derive(Clone, Debug, Default)]
pub struct Group {
	pub kind: String,
	pub subject: String,
	pub count: f64,
	pub worst: f64,
	pub worst_frame: i64,
	pub first: i64,
	pub last: i64,
	pub limit: f64,
	pub excess: Option<f64>,
	pub severity: Option<f64>,
	pub cause: Option<String>,
	pub hint: Option<String>,
	pub patch: Option<Vec<JsVal>>,
	/// non-enumerable in the JS: never in the output
	pub fix: Option<Fix>,
	/// non-enumerable in the JS: never in the output
	pub candidates: Vec<Vec<JsVal>>,
}
impl Group {
	/// The group as the JS object enumerates it (fix and candidates are not enumerable).
	pub fn to_js(&self) -> JsVal {
		let mut o: Vec<(String, JsVal)> = vec![
			("kind".into(), JsVal::Str(self.kind.clone())),
			("subject".into(), JsVal::Str(self.subject.clone())),
			("count".into(), JsVal::Num(self.count)),
			("worst".into(), JsVal::Num(self.worst)),
			("worstFrame".into(), JsVal::Num(self.worst_frame as f64)),
			("first".into(), JsVal::Num(self.first as f64)),
			("last".into(), JsVal::Num(self.last as f64)),
			("limit".into(), JsVal::Num(self.limit)),
		];
		if let Some(x) = self.excess {
			o.push(("excess".into(), JsVal::Num(x)));
		}
		if let Some(x) = self.severity {
			o.push(("severity".into(), JsVal::Num(x)));
		}
		if let Some(x) = &self.cause {
			o.push(("cause".into(), JsVal::Str(x.clone())));
		}
		if let Some(x) = &self.hint {
			o.push(("hint".into(), JsVal::Str(x.clone())));
		}
		if let Some(x) = &self.patch {
			o.push(("patch".into(), JsVal::array(x.clone())));
		}
		JsVal::object(o)
	}
}

/// A key of the explain context's key table (qa/explain.js keyTable): { f, src, step, fill? }.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyRef {
	pub f: f64,
	pub src: String,
	pub step: bool,
	pub fill: bool,
}

/// What drives a hand (qa/explain.js X.hand): { label, ch, anchor?, fit? }.
#[derive(Clone, Debug, PartialEq)]
pub struct HandDrive {
	pub label: String,
	pub ch: String,
	pub anchor: Option<String>,
	pub fit: Option<usize>,
}

/// The explain context every hint function reads (qa/explain.js context): X.sk, X.out, X.spec, X.I, X.fr, X.rel,
/// X.keys, X.bracket, X.cause, X.hand.
pub trait Explain {
	fn sk(&self) -> &dyn Sk;
	fn out(&self) -> &dyn Out;
	fn spec(&self) -> &JsVal;
	fn fr(&self, f: i64) -> &Frame;
	fn rel(&self, f: i64) -> i64;
	fn keys(&self, ch: &str) -> Vec<KeyRef>;
	fn bracket(&self, ch: &str, f: f64) -> (Option<KeyRef>, Option<KeyRef>);
	fn cause(&self, ch: &str, f: i64) -> String;
	fn hand(&self, k: &str, f: i64) -> HandDrive;
}

/// The compile result (compiler/compile.js compileMotion: out, out.ctx) and the functions of the other motion3
/// modules this half calls, each named after its JS export.
pub trait Out {
	// ---- out and out.ctx ----
	fn frames(&self) -> &[Frame];
	/// out.f0 ?? 0
	fn f0(&self) -> i64;
	/// out.fps (None: undefined)
	fn fps(&self) -> Option<f64>;
	/// out.ctx.sk
	fn sk(&self) -> &dyn Sk;
	/// out.ctx.spec
	fn spec(&self) -> &JsVal;
	/// out.ctx.scene
	fn scene(&self) -> &JsVal;
	/// out.baked: { <channel>: [value per absolute frame] } (Undef when none)
	fn baked(&self) -> &JsVal;
	/// out.fixed
	fn fixed(&self) -> &JsVal;
	/// out.selfKeys
	fn self_keys(&self) -> &JsVal;
	/// out.flightMoved?.[ch]?.get(f)
	fn flight_moved(&self, ch: &str, f: i64) -> Option<V3>;
	/// out.objectsAt(i): the obstacle boxes at frame index i, { <id>: box }
	fn objects_at(&self, i: i64) -> JsVal;
	/// out.ctx.objectsAt(f): every body at absolute frame f, { <id>: box }
	fn ctx_objects_at(&self, f: i64) -> JsVal;
	/// out.ctx.objectPose?.(id, f)
	fn ctx_object_pose(&self, id: &str, f: i64) -> Option<JsVal>;
	/// out.ctx.swivel?.[k]?.get(f)
	fn swivel(&self, k: &str, f: i64) -> Option<f64>;
	/// out.ctx.hold?.entry?.(id)
	fn hold_entry(&self, id: &str) -> Option<JsVal>;
	/// out.ctx.hold?.grips?.() ?? []: [{ hand, id, name, cost, today }]
	fn hold_grips(&self) -> Vec<JsVal>;
	/// out.ctx.sockets?.get(name)?.owner
	fn socket_owner(&self, name: &str) -> Option<String>;

	// ---- compiler/* ----
	/// compile.js solveFrame(out.ctx, c, f)
	fn solve_frame(&self, c: &JsVal, f: i64) -> Frame;
	/// channels.js channelsAt(out.baked, f)
	fn channels_at(&self, f: i64) -> JsVal;
	/// anchors.js resolveAnchor(out.ctx, name, s, diag, c)
	fn resolve_anchor(&self, name: &str, s: &Pose, diag: &JsVal, c: &JsVal) -> Option<V3>;
	/// pose.js tiltFrame(yaw, pitch, roll)?.R
	fn tilt_frame(&self, yaw: f64, pitch: f64, roll: f64) -> Option<M3>;
	/// limbs.js carried(sk, s, j, v)
	fn carried(&self, sk: &dyn Sk, s: &Pose, j: usize, v: V3) -> V3;
	/// limbs.js reachAt(a, b, fold)
	fn reach_at(&self, a: f64, b: f64, fold: f64) -> f64;
	/// limbs.js ELBOW_FOLD, ELBOW_STOP, KNEE_FOLD, KNEE_STOP
	fn elbow_fold(&self) -> f64;
	fn elbow_stop(&self) -> f64;
	fn knee_fold(&self) -> f64;
	fn knee_stop(&self) -> f64;
	/// limbs.js palmAxes(sk, s, S).l
	fn palm_axes_l(&self, sk: &dyn Sk, s: &Pose, side: &str) -> V3;
	/// arm-orient.js WRIST_LIMITS, WRIST_COMFORT ([name, lo, hi] in its key order), FOREARM_SHARE
	fn wrist_limits(&self) -> Vec<(String, f64, f64)>;
	fn wrist_comfort(&self) -> Vec<(String, f64, f64)>;
	fn forearm_share(&self) -> f64;
	/// arm-orient.js wristNeed(neutral, R, axT, l)
	fn wrist_need(&self, neutral: M3, r: M3, ax_t: V3, l: V3) -> WristNeed;

	// ---- qa/* (the first half) ----
	fn qa_limits(&self) -> JsVal;
	/// checks.js allowance(allow, part, obj) (None: null)
	fn allowance(&self, allow: &JsVal, part: &str, obj: &str) -> Option<f64>;
	/// checks.js kneeFront(sk, s, S, toward)
	fn knee_front(&self, sk: &dyn Sk, s: &Pose, side: &str, toward: V3) -> Option<V3>;
	/// geometry.js CAPSULES and capsulesFor(sk)
	fn capsules(&self) -> Vec<Cap>;
	fn capsules_for(&self, sk: &dyn Sk) -> Vec<Cap>;
	fn seg_points(&self, a: V3, b: V3) -> Vec<V3>;
	fn sd_box(&self, p: V3, b: &JsVal) -> f64;
	fn box_normal(&self, p: V3, b: &JsVal) -> V3;
	fn seg_dist(&self, p1: V3, q1: V3, p2: V3, q2: V3) -> f64;
	fn sole_points(&self, sk: &dyn Sk, s: &Pose, side: &str) -> Sole;
	fn ankle_y(&self, sk: &dyn Sk) -> f64;
	/// floor.js visitSkin(sk, s, visit, keep): visit(part, x, y, z, r) true stops and answers true
	fn visit_skin(&self, sk: &dyn Sk, s: &Pose, visit: &mut dyn FnMut(&str, f64, f64, f64, f64) -> bool, keep: Option<&dyn Fn(&str) -> bool>) -> bool;
	/// ground.js groundSole(out, i, S), groundY(out, i, p)
	fn ground_sole(&self, i: i64, side: &str) -> Sole;
	fn ground_y(&self, i: i64, p: V3) -> f64;
	/// com.js balanceAt(out, i)
	fn balance_at(&self, i: i64) -> Balance;
	/// grasp-checks.js clearanceAt(out, id, f): { gap, on }
	fn clearance_at(&self, id: &str, f: i64) -> (f64, Option<String>);
	/// goals.js goalKinds, goalName, goalNeed (as a template literal prints it), goalWindow ({ a?, b?, wait?, skip? }),
	/// movedHome, movedRef, nearRefs
	fn goal_kinds(&self, g: &JsVal) -> Vec<String>;
	fn goal_name(&self, g: &JsVal, i: usize) -> String;
	fn goal_need(&self, g: &JsVal, kind: &str) -> String;
	fn goal_window(&self, goals: &JsVal, i: usize) -> JsVal;
	fn moved_home(&self, g: &JsVal, from: &JsVal) -> Option<V3>;
	fn moved_ref(&self, r: &str) -> String;
	fn near_refs(&self, g: &JsVal) -> (String, String);
	/// ballistic.js ballisticArc, arcFrames, arcPrescription
	fn ballistic_arc(&self, y: &[f64], a: i64, b: i64, g: f64) -> Option<Arc>;
	fn arc_frames(&self, arc: &Arc) -> Vec<i64>;
	fn arc_prescription(&self, y: &[f64], a: i64, b: i64, g: f64) -> Option<Presc>;
	/// hints-contact.js moveHint(X, part, f, delta, why) and contactHints.COLLIDE
	fn move_hint(&self, x: &dyn Explain, part: &str, f: i64, delta: V3, why: &str) -> Hint;
	fn contact_collide(&self, x: &dyn Explain, g: &Group) -> Option<Hint>;

	// ---- object-pose.js, carried.js, scene.js, shapes.js, refs.js, bones.js, seat.js, object-keys.js ----
	fn in_hand_at(&self, o: &JsVal, f: i64) -> bool;
	fn parts_of(&self, scene: &JsVal, id: &str) -> Vec<String>;
	/// restingAt(out, id, f): { pos, R } or None
	fn resting_at(&self, id: &str, f: i64) -> Option<JsVal>;
	/// objectPoseAt(out, id, f): { pos, R } or None
	fn object_pose_at(&self, id: &str, f: i64) -> Option<JsVal>;
	/// objectBoxesAt(out, id, f): [{ id, pos, R, half }] or None
	fn object_boxes_at(&self, id: &str, f: i64) -> Option<Vec<JsVal>>;
	/// spanOf(out, o): [grab, release]
	fn span_of(&self, o: &JsVal) -> (f64, f64);
	/// basePoseAt(out, id, f): { pos, R } or None
	fn base_pose_at(&self, id: &str, f: i64) -> Option<JsVal>;
	/// frameAt(out, f)
	fn frame_at(&self, f: i64) -> &Frame;
	/// handOf(out, id, f): "l" | "r" | None
	fn hand_of(&self, id: &str, f: i64) -> Option<String>;
	fn is_carried(&self, o: &JsVal) -> bool;
	fn is_follow(&self, o: &JsVal) -> bool;
	/// propOrigin(out.ctx.sk, out.ctx.spec, s, o)
	fn prop_origin(&self, s: &Pose, o: &JsVal) -> V3;
	/// relative(root, box): { pos, R }
	fn relative(&self, root: &JsVal, b: &JsVal) -> (V3, M3);
	fn groups_of(&self, scene: &JsVal) -> JsVal;
	/// shapeOf(part).kind, normalAt(e, p), signedDistance(e, p)
	fn shape_kind(&self, part: &JsVal) -> String;
	fn normal_at(&self, e: &JsVal, p: V3) -> V3;
	fn signed_distance(&self, e: &JsVal, p: V3) -> f64;
	/// refPoint(out, f, ref), refDistance(out, f, a, b)
	fn ref_point(&self, f: i64, r: &str) -> Option<V3>;
	fn ref_distance(&self, f: i64, a: &str, b: &str) -> Option<f64>;
	/// resolveBone(sk, name).bone
	fn resolve_bone(&self, sk: &dyn Sk, name: &str) -> Option<String>;
	/// seatsInHand(spec, o, scene, id)
	fn seats_in_hand(&self, o: &JsVal, id: &str) -> bool;
	/// keyedEntries(spec): [[id, o]]
	fn keyed_entries(&self, spec: &JsVal) -> Vec<(String, JsVal)>;
	/// curveIn(out, id): { t, q, rots }
	fn curve_in(&self, id: &str) -> JsVal;
	/// keyedPose(curve, f): { pos, R }
	fn keyed_pose(&self, curve: &JsVal, f: i64) -> (V3, M3);

	// ---- json-patch.js, bricks/fill-src.js ----
	/// applyPatch(doc, ops): the patched copy, or Err where the JS throws
	fn apply_patch(&self, doc: &JsVal, ops: &[JsVal]) -> Result<JsVal, String>;
	fn is_fill_key(&self, k: &JsVal) -> bool;

	// ---- what qa/index.js runs from the first half and the other modules ----
	fn general_checks(&self, sk: &dyn Sk, opts: &JsVal) -> Vec<Issue>;
	/// flight-checks.js contactPops(out): the map the general issues pass through (None drops one)
	fn contact_pop(&self, i: Issue) -> Option<Issue>;
	fn flight_checks(&self, checks: &JsVal, runs: &[(i64, i64)]) -> Vec<Issue>;
	fn grasp_checks(&self, sk: &dyn Sk) -> Vec<Issue>;
	fn finger_checks(&self, sk: &dyn Sk) -> Vec<Issue>;
	fn load_checks(&self, sk: &dyn Sk) -> Vec<Issue>;
	fn held_drift_issues(&self, sk: &dyn Sk) -> Vec<Issue>;
	/// goals.js goalChecks(out, goals): { issues, results }
	fn goal_checks(&self, goals: &JsVal) -> (Vec<Issue>, JsVal);
	/// arm-checks.js armWarnings(sk, out)
	fn arm_warnings(&self, sk: &dyn Sk) -> Vec<JsVal>;
	/// explain.js explainGroups(sk, out, spec, groups, { userSpec })
	fn explain_groups(&self, sk: &dyn Sk, spec: &JsVal, groups: &mut Vec<Group>, user_spec: Option<&JsVal>);
}

// ---- reading JS values ----

/// `v ?? d` for a number (a value that is not a number reads NaN, as JS arithmetic would).
pub fn nn(v: &JsVal, d: f64) -> f64 {
	if v.is_nullish() {
		d
	} else {
		v.num().unwrap_or(f64::NAN)
	}
}
/// JS truthiness.
pub fn truthy(v: &JsVal) -> bool {
	match v {
		JsVal::Undef | JsVal::Null => false,
		JsVal::Bool(b) => *b,
		JsVal::Num(n) => *n != 0.0 && !n.is_nan(),
		JsVal::Str(s) => !s.is_empty(),
		_ => true,
	}
}
/// String(v), as a template literal prints it.
pub fn js_str(v: &JsVal) -> String {
	match v {
		JsVal::Undef => "undefined".into(),
		JsVal::Null => "null".into(),
		JsVal::Bool(b) => b.to_string(),
		JsVal::Num(n) => jm::num_str(*n),
		JsVal::Str(s) => s.clone(),
		JsVal::Arr(a) => a.iter().map(|x| if x.is_nullish() { String::new() } else { js_str(x) }).collect::<Vec<_>>().join(","),
		_ => "[object Object]".into(),
	}
}
/// A number in a template literal.
pub fn ns(x: f64) -> String {
	jm::num_str(x)
}
/// x.toFixed(d)
pub fn fx(x: f64, d: usize) -> String {
	jm::to_fixed(x, d)
}
/// +x.toFixed(d)
pub fn fxn(x: f64, d: usize) -> f64 {
	fx(x, d).parse::<f64>().unwrap_or(f64::NAN)
}
/// Math.round
pub fn round(x: f64) -> f64 {
	jm::round(x)
}
/// Math.round(x * k) / k
pub fn rk(x: f64, k: f64) -> f64 {
	jm::round(x * k) / k
}
/// Object.hasOwn(o, k)
pub fn has_own(o: &JsVal, k: &str) -> bool {
	match o {
		JsVal::Obj(f) => f.iter().any(|(n, _)| n == k),
		JsVal::Arr(a) => k.parse::<usize>().is_ok_and(|i| i < a.len()),
		_ => false,
	}
}
/// Object.entries(o) (an object's own fields; [] for anything else).
pub fn entries(o: &JsVal) -> Vec<(String, JsVal)> {
	match o {
		JsVal::Obj(f) => f.iter().cloned().collect(),
		_ => Vec::new(),
	}
}
/// An object from its fields in order.
pub fn obj(pairs: Vec<(&str, JsVal)>) -> JsVal {
	JsVal::object(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}
pub fn num(x: f64) -> JsVal {
	JsVal::Num(x)
}
pub fn st(s: &str) -> JsVal {
	JsVal::Str(s.to_string())
}
/// A JS array as a slice ([] for anything else).
pub fn items(v: &JsVal) -> &[JsVal] {
	v.arr().unwrap_or(&[])
}
/// A 3x3 matrix held as three rows of three numbers.
pub fn mat(v: &JsVal) -> Option<M3> {
	let rows = v.arr()?;
	if rows.len() != 3 {
		return None;
	}
	Some([rows[0].v3()?, rows[1].v3()?, rows[2].v3()?])
}
pub fn from_mat(m: M3) -> JsVal {
	JsVal::array(m.iter().map(|r| JsVal::from_v3(*r)).collect())
}
/// A vector field (NaN where it is missing: the JS arithmetic gives NaN there).
pub fn v3_of(v: &JsVal) -> V3 {
	v.v3().unwrap_or([f64::NAN; 3])
}
/// out.baked?.[ch]?.[f]
pub fn baked_at<'a>(out: &'a dyn Out, ch: &str, f: i64) -> &'a JsVal {
	static UNDEF: JsVal = JsVal::Undef;
	if f < 0 {
		return &UNDEF;
	}
	match out.baked().get(ch) {
		JsVal::Arr(a) => a.get(f as usize).unwrap_or(&UNDEF),
		_ => &UNDEF,
	}
}
/// The object with `extra`'s fields over `base`'s ({ ...base, ...extra }).
pub fn spread(base: &JsVal, extra: &JsVal) -> JsVal {
	let mut out: Vec<(String, JsVal)> = entries(base);
	for (k, v) in entries(extra) {
		if let Some(slot) = out.iter_mut().find(|(n, _)| *n == k) {
			slot.1 = v;
		} else {
			out.push((k, v));
		}
	}
	JsVal::object(out)
}

/// qa/fmt.js m3: millimetre precision, -0 as 0.
pub fn m3(x: f64) -> f64 {
	let r = jm::round(x * 1000.0) / 1000.0;
	if r == 0.0 {
		0.0
	} else {
		r
	}
}
/// qa/fmt.js m3 as a template literal prints it.
pub fn m3s(x: f64) -> String {
	ns(m3(x))
}
/// qa/fmt.js vec: "[+0.021, 0, -0.004]".
pub fn vec(v: &[f64]) -> String {
	let parts: Vec<String> = v.iter().map(|x| {
		let r = m3(*x);
		if r > 0.0 {
			format!("+{}", ns(r))
		} else {
			ns(r)
		}
	}).collect();
	format!("[{}]", parts.join(", "))
}

/// compiler/math.js, the functions this half uses (vectors [x, y, z], row-major 3x3 acting on columns).
pub mod cm {
	use super::{M3, V3};
	use crate::math as jm;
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
	#[allow(non_snake_case)]
	pub fn T(r: M3) -> M3 {
		[[r[0][0], r[1][0], r[2][0]], [r[0][1], r[1][1], r[2][1]], [r[0][2], r[1][2], r[2][2]]]
	}
	pub fn ry(d: f64) -> M3 {
		let t = d * std::f64::consts::PI / 180.0;
		let (c, s) = (jm::cos(t), jm::sin(t));
		[[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
	}
	pub fn mat_from_quat(q: [f64; 4]) -> M3 {
		let [x, y, z, w] = q;
		[
			[1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
			[2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
			[2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
		]
	}
	/// Angle in degrees between two directions.
	pub fn angle(a: V3, b: V3) -> f64 {
		jm::acos(clamp(dot(norm(a), norm(b)), -1.0, 1.0)) * 180.0 / std::f64::consts::PI
	}
}
