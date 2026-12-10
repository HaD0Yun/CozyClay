//! src/motion3/compiler/compile.js: motion spec -> baked frames. Deterministic and pure: the same spec and scene give
//! the same frames.
//!
//! spec = { schema: "cozyclay.motion-spec.v1", fps, frames, keys, anchors, props, fits, objects, generators, checks }
//!   keys: [{ f, set: { channel: value }, step?: [channel] }]; hand mix: hand_<l|r> blended with w_<anchor>_<l|r>
//!   weights (anchors.rs); fits move the wrist so the effector lands on the anchor whenever that weight is on;
//!   objects: hinge, carry, switch, follow, free (../object-pose.js, ../carried.js, ../free-motion.js); generators
//!   (walk.rs); fix (../fix/); flow (channels.rs); idle (idle.rs).
//! ctx = { sk, scene }: the JS's ctx and out (out.ctx) are one value here, `Out`, whose `ctx` holds what the compiler's
//! modules and the fixes share; the JS's ctx callbacks (objectPose, objectHand, restingAt, carrySpan, solvedAt,
//! weightAt, objectsAt) are its methods.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use super::anchors::{arm_reach, measure_props, resolve_anchor};
use super::auto::{auto_layer, smooth};
use super::channels::{bake_channels, channels_at, flow_options, Baked, Key};
use super::finger_close::{carry_fingers, held_for, Grasped};
use super::grip::grip_hand;
use super::head_lead::lead_head;
use super::head_steady::steady_head;
use super::hold::Held;
use super::idle::{busy_hands, idle_layer, with_idle, IdleFrame};
use super::limbs::Weights;
use super::math::{add, apply, axis_rot, dot, len, norm, scale, sub, M3, V3};
use super::overlap::hand_busy;
use super::pose::{pose, side_name, Ch, Chans, Diag, PoseHooks, Res};
use super::seam::{self, HoldHook, Now, TimeMap, WristBody};
use super::skeleton::{Skeleton, State};
use super::socket_grip::{grasp_anchor, GraspPlan};
use super::walk::expand_generators;
use crate::js::JsVal;
use crate::math as jm;

/// how far past the straight arm a grasp fit's wrist target may end before it counts as wound up (solveFrame), m
const REACH_SLACK: f64 = 0.02;

// ---- JS values the compiler reads ----

/// A JS [x, y, z] (a missing component: NaN), or None when it is no array.
pub fn v3_of(v: &JsVal) -> Option<V3> {
	match v {
		JsVal::Arr(a) => Some([a.first().and_then(JsVal::num).unwrap_or(f64::NAN), a.get(1).and_then(JsVal::num).unwrap_or(f64::NAN), a.get(2).and_then(JsVal::num).unwrap_or(f64::NAN)]),
		JsVal::Typed(_, a) => Some([a.first().copied().unwrap_or(f64::NAN), a.get(1).copied().unwrap_or(f64::NAN), a.get(2).copied().unwrap_or(f64::NAN)]),
		_ => None,
	}
}
/// A JS row-major [[...], [...], [...]].
pub fn m3_of(v: &JsVal) -> Option<M3> {
	let r = |i: usize| v3_of(v.get(&i.to_string()));
	match v {
		JsVal::Arr(_) => Some([r(0)?, r(1)?, r(2)?]),
		_ => None,
	}
}
pub fn v3_js(v: V3) -> JsVal {
	JsVal::from_v3(v)
}
pub fn m3_js(m: &M3) -> JsVal {
	JsVal::array(m.iter().map(|r| JsVal::from_v3(*r)).collect())
}
/// { ...a, ...b } of two objects (a non-object adds nothing).
pub fn spread(a: &JsVal, b: &JsVal) -> JsVal {
	let mut fields: Vec<(String, JsVal)> = match a {
		JsVal::Obj(f) => f.0.as_ref().clone(),
		_ => Vec::new(),
	};
	if let JsVal::Obj(f) = b {
		for (k, v) in f.iter() {
			match fields.iter_mut().find(|(n, _)| n == k) {
				Some(slot) => slot.1 = v.clone(),
				None => fields.push((k.clone(), v.clone())),
			}
		}
	}
	JsVal::object(fields)
}
/// { ...o, [k]: v }
pub fn with_field(o: &JsVal, k: &str, v: JsVal) -> JsVal {
	spread(o, &JsVal::object(vec![(k.to_string(), v)]))
}
/// JS truthiness of a value.
pub fn truthy(v: &JsVal) -> bool {
	match v {
		JsVal::Undef | JsVal::Null => false,
		JsVal::Bool(b) => *b,
		JsVal::Num(x) => *x != 0.0 && !x.is_nan(),
		JsVal::Str(s) => !s.is_empty(),
		_ => true,
	}
}
/// The entries of an object (none for anything else), in its order.
pub fn entries(v: &JsVal) -> Vec<(String, JsVal)> {
	match v {
		JsVal::Obj(f) => f.0.as_ref().clone(),
		_ => Vec::new(),
	}
}

// ---- the compile ----

/// A solved frame: { s, diag, c }.
#[derive(Clone, Debug)]
pub struct Solved {
	pub s: State,
	pub diag: Diag,
	pub c: Chans,
}

/// A frame-keyed map of the fixes' per-frame offsets (ctx.push and the like): Map<f, value>.
pub type FrameMap<T> = HashMap<u64, T>;
fn fkey(f: f64) -> u64 {
	(f + 0.0).to_bits()
}

/// What the compiler's modules and the fixes share (compile.js ctx).
pub struct Ctx {
	pub sk: Rc<Skeleton>,
	pub spec: JsVal,
	pub scene: JsVal,
	pub grasp: bool,
	pub soft_reach: bool,
	/// [l, r] auto-fix offsets by frame (fix/).
	pub push: RefCell<[FrameMap<V3>; 2]>,
	pub swivel: RefCell<[FrameMap<f64>; 2]>,
	pub skin_push: RefCell<[FrameMap<V3>; 2]>,
	/// { out, bend } (deg) by frame (fix/self-moves.js).
	pub fk_arm: RefCell<[FrameMap<(f64, f64)>; 2]>,
	/// fix.self's body (body.js wristBody), None when fix.self is off.
	pub keep_out: Option<WristBody>,
	pub frame_count: usize,
	/// anchors.rs: the socket each grasp anchor took, picked once per compile.
	pub sockets: RefCell<HashMap<String, Option<JsVal>>>,
	/// support_hold.rs: the support face each support anchor took.
	pub supports: RefCell<HashMap<String, super::support_hold::Support>>,
	/// anchors.rs rimHold: the rim spot each hand holds, in the rim's own axes (keys in insertion order).
	pub rims: RefCell<Vec<(String, (V3, V3))>>,
	/// socket_grip.rs plannedGrasp: per bake.
	pub grasp_plans: RefCell<HashMap<String, Option<GraspPlan>>>,
	/// socket_grip.rs keepSocketTurn: per bake.
	pub socket_turns: RefCell<HashMap<String, Option<M3>>>,
	pub nest: Cell<usize>,
	/// [l, r] busyHands (idle.rs).
	pub busy: RefCell<[Option<Vec<f64>>; 2]>,
	pub idle: RefCell<Option<Vec<Option<IdleFrame>>>>,
	pub tracks: RefCell<Option<Rc<Tracks>>>,
	pub hold: RefCell<Option<Rc<dyn HoldHook>>>,
}

/// The compile's answer and state (compile.js out, with ctx inside).
pub struct Out {
	pub ctx: Ctx,
	pub fps: f64,
	pub frame_count: usize,
	/// the first frame solved (opts.window)
	pub f0: usize,
	/// out.frames[i] is frame f0 + i
	pub frames: RefCell<Vec<Option<Rc<Solved>>>>,
	pub keys: RefCell<Rc<Vec<Key>>>,
	pub baked: RefCell<Rc<Baked>>,
	pub auto: RefCell<Option<JsVal>>,
	pub time_map: RefCell<Option<TimeMap>>,
	pub fixed: RefCell<JsVal>,
}

/// The scene boxes by frame (objectTracks): every body where it is (all) and the obstacles (the carried ones dropped).
pub struct Tracks {
	map: RefCell<Option<TimeMap>>,
	cache: RefCell<HashMap<u64, Rc<JsVal>>>,
	kept: RefCell<HashMap<u64, Rc<JsVal>>>,
	/// support_hold.rs: per-bake caches keyed on the tracks (the JS's WeakMaps on ctx.objectsAt and its poses).
	pub gaps: RefCell<HashMap<(u64, String), f64>>,
	pub lifts: RefCell<HashMap<String, f64>>,
}

fn same_map(a: &Option<TimeMap>, b: &Option<TimeMap>) -> bool {
	match (a, b) {
		(None, None) => true,
		(Some(x), Some(y)) => Rc::ptr_eq(x, y),
		_ => false,
	}
}

impl Tracks {
	fn new(map: Option<TimeMap>) -> Tracks {
		Tracks { map: RefCell::new(map), cache: RefCell::new(HashMap::new()), kept: RefCell::new(HashMap::new()), gaps: RefCell::new(HashMap::new()), lifts: RefCell::new(HashMap::new()) }
	}
	fn check_map(&self, out: &Out) {
		// a retime maps free keys and falls too: frames read before it are read again
		let now = out.time_map.borrow().clone();
		if !same_map(&self.map.borrow(), &now) {
			*self.map.borrow_mut() = now;
			self.cache.borrow_mut().clear();
			self.kept.borrow_mut().clear();
			self.gaps.borrow_mut().clear();
		}
	}
	/// all(f): every scene body at frame f ({ id: box }).
	pub fn all(&self, out: &Out, f: f64) -> Res<Rc<JsVal>> {
		self.check_map(out);
		if let Some(v) = self.cache.borrow().get(&fkey(f)) {
			return Ok(v.clone());
		}
		let env = seam::env();
		let (spec, scene) = (&out.ctx.spec, &out.ctx.scene);
		let mut fields = Vec::new();
		for (id, o) in entries(scene.get("objects")) {
			let mut chain = vec![id.clone()];
			if let Some(a) = o.get("ancestors").arr() {
				chain.extend(a.iter().filter_map(|x| x.str().map(String::from)));
			}
			let mover = chain.into_iter().find(|k| env.moves_record(spec.get("objects").get(k)));
			let entry = mover.as_ref().map(|m| spec.get("objects").get(m).clone()).unwrap_or(JsVal::Undef);
			let b = if !truthy(&entry) {
				o.clone()
			} else if env.is_carried(&entry) || env.is_follow(&entry) {
				with_field(&o, "carried", JsVal::Str(mover.clone().unwrap()))
			} else if env.is_free(&entry) {
				let m = mover.clone().unwrap();
				let base = match scene.get("objects").get(&m) {
					JsVal::Undef | JsVal::Null => env.group_of(scene, &m),
					x => x.clone(),
				};
				let swung = env.free_swung_at(spec, scene, self.map.borrow().as_ref(), &m, f)?;
				spread(&o, &env.compose(&swung, &env.relative(&base, &o)))
			} else {
				spread(&o, &env.hinge_pose(&entry, &o, &out.baked.borrow(), f))
			};
			fields.push((id, b));
		}
		let v = Rc::new(JsVal::object(fields));
		self.cache.borrow_mut().insert(fkey(f), v.clone());
		Ok(v)
	}
	/// obstacles(f): the bodies at f but the carried ones.
	pub fn obstacles(&self, out: &Out, f: f64) -> Res<Rc<JsVal>> {
		self.check_map(out);
		if let Some(v) = self.kept.borrow().get(&fkey(f)) {
			return Ok(v.clone());
		}
		let all = self.all(out, f)?;
		let v = Rc::new(JsVal::object(entries(&all).into_iter().filter(|(_, b)| !truthy(b.get("carried"))).collect()));
		self.kept.borrow_mut().insert(fkey(f), v.clone());
		Ok(v)
	}
}

impl Out {
	/// ctx.objectPose(id, f, now) (object-pose.js objectPoseAt).
	pub fn object_pose(&self, id: &str, f: f64, now: Option<&Now>) -> Res<JsVal> {
		seam::env().object_pose_at(self, id, f, now)
	}
	/// ctx.objectHand(id, f) (object-pose.js handOf).
	pub fn object_hand(&self, id: &str, f: f64) -> Res<Option<String>> {
		seam::env().hand_of(self, id, f)
	}
	/// ctx.restingAt(id, f).
	pub fn resting_at(&self, id: &str, f: f64) -> Res<JsVal> {
		seam::env().resting_at(self, id, f)
	}
	/// ctx.carrySpan(o) -> [grab, release].
	pub fn carry_span(&self, o: &JsVal) -> (f64, f64) {
		seam::env().span_of(self, o)
	}
	/// ctx.solvedAt(f) (object-pose.js frameAt).
	pub fn solved_at(&self, f: f64) -> Res<Option<Rc<Solved>>> {
		seam::env().frame_at(self, f)
	}
	/// ctx.weightAt(ch, f) = out.baked[ch][f] (None: undefined).
	pub fn weight_at(&self, ch: &str, f: f64) -> Option<f64> {
		if f < 0.0 || f.fract() != 0.0 {
			return None;
		}
		let b = self.baked.borrow();
		b.get(ch).and_then(|v| v.get(f as usize)).map(|x| x.as_num().unwrap_or(f64::NAN))
	}
	/// ctx.objectsAt(f): every body at f (None before the first bake).
	pub fn objects_at(&self, f: f64) -> Res<Option<Rc<JsVal>>> {
		let t = self.ctx.tracks.borrow().clone();
		match t {
			Some(t) => t.all(self, f).map(Some),
			None => Ok(None),
		}
	}
	/// out.objectsAt(f): the obstacles at frame f0 + f.
	pub fn obstacles_at(&self, f: f64) -> Res<Option<Rc<JsVal>>> {
		let t = self.ctx.tracks.borrow().clone();
		match t {
			Some(t) => t.obstacles(self, f + self.f0 as f64).map(Some),
			None => Ok(None),
		}
	}
	/// out.frames[f - f0], when solved.
	pub fn frame(&self, f: usize) -> Option<Rc<Solved>> {
		f.checked_sub(self.f0).and_then(|i| self.frames.borrow().get(i).cloned().flatten())
	}
}

fn effector_point(sk: &Skeleton, s: &State, diag: &Diag, eff: &JsVal) -> Option<V3> {
	if truthy(eff.get("prop")) {
		let prop = eff.get("prop").str().map(String::from).unwrap_or_else(|| super::overlap::prop_key(eff.get("prop")));
		return diag.prop(&prop, &super::overlap::prop_key(eff.get("point")));
	}
	let js: Vec<String> = match eff.get("joints").arr() {
		Some(a) if !eff.get("joints").is_nullish() => a.iter().map(|x| x.str().unwrap_or("").to_string()).collect(),
		_ => vec!["RightHandIndex2".into(), "RightHandMiddle2".into()],
	};
	let sum = js.iter().fold([0.0, 0.0, 0.0], |a, j| add(a, s.p[sk.i(j)]));
	Some(scale(sum, 1.0 / js.len() as f64))
}

/// hooksFor(ctx, c, f, inFit, lead, fitSide): the pose hooks of one solve. `lead` false solves without the object keys;
/// a fit's own hand is solved without them (the keys override it).
pub struct Hooks<'a> {
	out: &'a Out,
	c: &'a Chans,
	f: f64,
	in_fit: bool,
	lead: bool,
	fit_side: Option<String>,
}

fn side_slot(k: &str) -> usize {
	if k == "l" {
		0
	} else {
		1
	}
}

impl Hooks<'_> {
	fn ik_free(&self, k: &str) -> f64 {
		let env = seam::env();
		(1.0 - env.fit_weight(&self.out.ctx.spec, self.c, k)) * jm::min(1.0, jm::max(0.0, self.c.or(&format!("armw_{k}"), 0.0)))
	}
}

impl PoseHooks for Hooks<'_> {
	fn fk_arm(&mut self, k: &str) -> Option<(f64, f64)> {
		if self.in_fit {
			return None;
		}
		self.out.ctx.fk_arm.borrow()[side_slot(k)].get(&fkey(self.f)).copied()
	}
	fn has_hand_target(&self) -> bool {
		true
	}
	fn hand_target(&mut self, k: &str, s: &State, diag: &mut Diag) -> Res<Option<V3>> {
		let out = self.out;
		let sk = &out.ctx.sk;
		let c = self.c;
		diag.frame = Some(self.f);
		let fk_hand = s.p[sk.i(if k == "l" { "LeftHand" } else { "RightHand" })];
		let mut terms: Vec<(f64, V3)> = Vec::new();
		for (ch, w) in &c.0 {
			let Some(rest) = ch.strip_prefix("w_") else { continue };
			let Some(name) = rest.strip_suffix("_l").or_else(|| rest.strip_suffix("_r")) else { continue };
			if name.is_empty() || &rest[rest.len() - 1..] != k {
				continue;
			}
			let w = w.as_num().unwrap_or(f64::NAN);
			if !(w > 1e-6) {
				continue;
			}
			let p = resolve_anchor(out, name, s, diag, c, Some(k))?;
			terms.push((w, add(p, c.v3_or(&format!("fit_{name}_{k}"), [0.0, 0.0, 0.0]))));
		}
		let mut tot = terms.iter().fold(0.0, |a, (w, _)| a + w);
		if tot > 1.0 {
			for t in terms.iter_mut() {
				t.0 /= tot;
			}
			tot = 1.0;
		}
		let mut target = scale(c.v3_or(&format!("hand_{k}"), fk_hand), 1.0 - tot);
		for (w, p) in &terms {
			target = add(target, scale(*p, *w));
		}
		// Between targets, arc around the torso instead of cutting through it.
		let mut ts = vec![0.0];
		ts.extend(terms.iter().map(|(w, _)| smooth(jm::min(1.0, jm::min(*w, 1.0 - w) * 3.0))));
		let trans = jm::max_of(&ts);
		if trans > 0.0 {
			let a = s.p[sk.i("Spine")];
			let b = s.p[sk.i("Neck")];
			let u = sub(b, a);
			let t = jm::min(1.0, jm::max(0.0, dot(sub(target, a), u) / dot(u, u)));
			let q = add(a, scale(u, t));
			let r = match out.ctx.spec.get("detourRadius") {
				JsVal::Undef | JsVal::Null => 0.25,
				v => v.num().unwrap_or(f64::NAN),
			};
			let dv = sub(target, q);
			let d = len(dv);
			if d < r {
				let fwd = apply(&axis_rot([0.0, 1.0, 0.0], c.or("yaw", 0.0)), [0.0, 0.0, 1.0]);
				let dir = norm(add(if d > 1e-6 { scale(dv, 1.0 / d) } else { fwd }, scale(fwd, 0.6)));
				target = add(target, scale(sub(add(q, scale(dir, r)), target), trans));
			}
		}
		Ok(Some(target))
	}
	fn keep_out(&mut self, k: &str, s: &State, target: V3) -> Res<Option<V3>> {
		let Some(wb) = (if self.in_fit { None } else { self.out.ctx.keep_out.clone() }) else { return Ok(None) };
		let env = seam::env();
		let free = self.ik_free(k);
		let mut target = target;
		let mut i = 0;
		while i < 2 && free > 1e-3 {
			let Some(moved) = env.keep_out(&wb, &self.out.ctx.sk, s, target, env.hand_clear()) else { break };
			target = add(target, scale(sub(moved, target), free));
			i += 1;
		}
		Ok(Some(target))
	}
	fn push(&mut self, k: &str) -> Option<V3> {
		if self.in_fit {
			return None;
		}
		self.out.ctx.push.borrow()[side_slot(k)].get(&fkey(self.f)).copied()
	}
	fn sag(&mut self, k: &str, s: &State, target: V3) -> Res<Option<V3>> {
		if self.in_fit {
			return Ok(None);
		}
		let w = self.ik_free(k);
		seam::env().sag_of(self.out, k, self.f, s, target, w)
	}
	fn skin_push(&mut self, k: &str) -> Option<V3> {
		if self.in_fit {
			return None;
		}
		self.out.ctx.skin_push.borrow()[side_slot(k)].get(&fkey(self.f)).copied()
	}
	fn soft_reach(&self) -> bool {
		self.out.ctx.soft_reach
	}
	fn fold_free(&self) -> bool {
		self.in_fit
	}
	fn finger_weights(&mut self, k: &str) -> Res<Option<Weights>> {
		if self.in_fit || !self.out.ctx.grasp {
			return Ok(None);
		}
		carry_fingers(self.out, self.c, self.f, k)
	}
	fn hold(&mut self, k: &str, s: &State) -> Res<Option<Held>> {
		if !self.lead {
			return Ok(None);
		}
		let hook = self.out.ctx.hold.borrow().clone();
		let Some(hook) = hook else { return Ok(None) };
		if self.fit_side.as_deref() == Some(k) {
			return Ok(None);
		}
		hook.lead(self.out, k, self.f, s, self.c)
	}
	fn grip(&mut self, k: &str, s: &mut State, diag: &mut Diag) -> Res<()> {
		if self.in_fit {
			return Ok(());
		}
		grip_hand(self.out, s, side_name(k), k, self.c, self.f, diag)
	}
	fn swivel(&mut self, k: &str) -> Option<f64> {
		self.out.ctx.swivel.borrow()[side_slot(k)].get(&fkey(self.f)).copied()
	}
	fn held_shapes(&mut self, k: &str, s: &State) -> Res<Option<Grasped>> {
		if self.in_fit || !self.out.ctx.grasp {
			return Ok(None);
		}
		held_for(self.out, self.c, self.f, k, Some(s))
	}
	fn after_arm(&mut self, k: &str, s: &State, diag: &mut Diag) -> Res<()> {
		measure_props(self.out, k, s, diag);
		Ok(())
	}
}

pub fn hooks_for<'a>(out: &'a Out, c: &'a Chans, f: f64, in_fit: bool, lead: bool, fit_side: Option<&str>) -> Hooks<'a> {
	Hooks { out, c, f, in_fit, lead, fit_side: fit_side.map(String::from) }
}

/// One frame with every active fit solved (fits run in spec order); lead false leaves the object keys out.
pub fn solve_frame(out: &Out, c0: &Chans, f: f64, lead: bool) -> Res<Solved> {
	let ctx = &out.ctx;
	let sk = &ctx.sk;
	let fi = if f >= 0.0 && f.fract() == 0.0 { Some(f as usize) } else { None };
	let mut c = with_idle(c0, ctx.idle.borrow().as_ref(), fi.unwrap_or(usize::MAX));
	// a working hand keeps its forearm's slant (pose.js arm_hang)
	for (si, k) in ["l", "r"].iter().enumerate() {
		if let Some(busy) = &ctx.busy.borrow()[si] {
			c.set(&format!("hangoff_{k}"), Ch::Num(fi.and_then(|i| busy.get(i).copied()).unwrap_or(f64::NAN)));
		}
	}
	for fit in ctx.spec.get("fits").arr().unwrap_or(&[]) {
		let anchor = super::overlap::prop_key(fit.get("anchor"));
		let side = super::overlap::prop_key(fit.get("side"));
		let wch = format!("w_{anchor}_{side}");
		if !(c.raw(&wch) > 1e-4) {
			continue;
		}
		let mut full = c.clone();
		full.set(&wch, Ch::Num(1.0));
		full.set(&format!("armw_{side}"), Ch::Num(1.0));
		let others: Vec<String> = full.0.iter().map(|(k, _)| k.clone()).filter(|ch| *ch != wch && ch.starts_with("w_") && ch.len() >= 4 + side.len() && ch.ends_with(&format!("_{side}"))).collect();
		for ch in others {
			full.set(&ch, Ch::Num(0.0));
		}
		// each pass adds what the effector still misses; a grasp fit whose wrist target ends past the straight arm aims
		// instead at the anchor by the hand's own wrist-to-effector offset of its best pass
		let mut corr = [0.0, 0.0, 0.0];
		let mut best: Option<(f64, V3)> = None;
		let mut last: Option<(V3, V3)> = None;
		let grasp = grasp_anchor(&ctx.spec, &anchor);
		let sname = side_name(&side);
		let shoulder = sk.i(&format!("{sname}Arm"));
		let wrist_at = sk.i(&format!("{sname}Hand"));
		let fch = format!("fit_{anchor}_{side}");
		for _ in 0..6 {
			full.set(&fch, Ch::Vec(corr.to_vec()));
			let (s, diag) = {
				let mut hooks = hooks_for(out, &full, f, true, lead, Some(&side));
				pose(sk, &full, &mut hooks)?
			};
			let eff = effector_point(sk, &s, &diag, fit.get("effector"));
			let goal = add(resolve_anchor(out, &anchor, &s, &diag, &full, Some(&side))?, v3_of(fit.get("offset")).unwrap_or([0.0, 0.0, 0.0]));
			let Some(eff) = eff else { break };
			let miss = sub(goal, eff);
			let err = len(miss);
			if grasp && best.map(|b| err < b.0).unwrap_or(true) {
				best = Some((err, sub(s.p[wrist_at], eff)));
			}
			last = Some((goal, s.p[shoulder]));
			corr = add(corr, miss);
		}
		if let (true, Some(best), Some(last)) = (grasp, best, last) {
			if len(sub(add(last.0, corr), last.1)) > arm_reach(sk, &side) + REACH_SLACK {
				corr = best.1;
			}
		}
		c.set(&fch, Ch::Vec(corr.to_vec()));
	}
	let (s, mut diag) = {
		let mut hooks = hooks_for(out, &c, f, false, lead, None);
		pose(sk, &c, &mut hooks)?
	};
	// readers of the solved frame (refs, checks, hints) resolve its anchors at f, IK arms or not
	diag.frame = Some(f);
	Ok(Solved { s, diag, c })
}

/// The compile's engine as the fixes drive it: rebake(keys), solve(frames), all().
pub trait Engine {
	fn rebake(&self, keys: Vec<Key>) -> Res<()>;
	fn solve(&self, frames: &[usize]) -> Res<()>;
	fn all(&self) -> Vec<usize>;
	fn out(&self) -> &Out;
}

struct CompileEngine<'a> {
	out: &'a Out,
	a: usize,
	b: usize,
}

impl Engine for CompileEngine<'_> {
	fn rebake(&self, keys: Vec<Key>) -> Res<()> {
		let out = self.out;
		let ctx = &out.ctx;
		let spec = &ctx.spec;
		let keys = Rc::new(keys);
		*out.keys.borrow_mut() = keys.clone();
		let label = spec.get("label").str().map(String::from).unwrap_or_else(|| if spec.get("label").is_nullish() { String::new() } else { super::vocab::stringify(spec.get("label")).unwrap_or_default() });
		let flow = flow_options(spec.get("flow"), &label, hand_busy(spec));
		let mut baked = bake_channels(&keys, out.frame_count, &flow);
		ctx.socket_turns.borrow_mut().clear();
		ctx.grasp_plans.borrow_mut().clear();
		steady_head(&mut baked, &keys, out.frame_count);
		lead_head(&mut baked, &keys, out.frame_count, flow.head_lead);
		*ctx.busy.borrow_mut() = busy_hands(&baked, spec, out.frame_count, out.fps);
		*out.baked.borrow_mut() = Rc::new(baked);
		*ctx.tracks.borrow_mut() = Some(Rc::new(Tracks::new(out.time_map.borrow().clone())));
		// the walk's rules outside the walk and the gaze to spec.look (auto.rs): before the idle layer reads the holds
		let auto = auto_layer(out)?;
		*out.auto.borrow_mut() = auto;
		// a held pose breathes and shifts its weight (idle.rs): offsets solveFrame adds
		let idle = idle_layer(&out.baked.borrow(), spec, &ctx.sk, out.frame_count);
		*ctx.idle.borrow_mut() = idle;
		Ok(())
	}
	fn solve(&self, frames: &[usize]) -> Res<()> {
		let out = self.out;
		for &f in frames {
			if f >= self.a && f <= self.b {
				let c = channels_at(&out.baked.borrow(), f);
				let solved = solve_frame(out, &c, f as f64, true)?;
				let mut fr = out.frames.borrow_mut();
				let i = f - self.a;
				if fr.len() <= i {
					fr.resize(i + 1, None);
				}
				fr[i] = Some(Rc::new(solved));
			}
		}
		Ok(())
	}
	fn all(&self) -> Vec<usize> {
		(self.a..=self.b).collect()
	}
	fn out(&self) -> &Out {
		self.out
	}
}

/// compileMotion's options: window [a, b] solves only those frames; keys replaces the generator expansion; fixes
/// false skips the auto-fix pass; self_repair false runs fix.self without its repair pass.
#[derive(Clone, Debug)]
pub struct CompileOpts {
	pub window: Option<(f64, f64)>,
	pub keys: Option<Vec<Key>>,
	pub fixes: bool,
	pub self_repair: bool,
}
impl Default for CompileOpts {
	fn default() -> Self {
		CompileOpts { window: None, keys: None, fixes: true, self_repair: true }
	}
}

pub fn compile_motion(spec: &JsVal, sk: Rc<Skeleton>, scene: &JsVal, opts: CompileOpts) -> Res<Out> {
	if spec.get("schema").str() != Some("cozyclay.motion-spec.v1") {
		return Err("MOTION_SPEC_INVALID: schema must be cozyclay.motion-spec.v1".into());
	}
	let frame_count = jm::round(spec.get("frames").num().unwrap_or(f64::NAN));
	if !(frame_count >= 1.0 && frame_count <= 20000.0) {
		return Err("MOTION_SPEC_INVALID: frames must be 1..20000".into());
	}
	let n = frame_count as usize;
	let env = seam::env();
	let fix = env.fix_options(spec.get("fix"));
	let (a, b) = match opts.window {
		Some((x, y)) => (jm::max(0.0, x), jm::min(frame_count - 1.0, y)),
		None => (0.0, frame_count - 1.0),
	};
	let (a, b) = (a as usize, b as usize);
	let ctx = Ctx {
		keep_out: if truthy(fix.get("self")) { env.wrist_body(&sk) } else { None },
		sk,
		spec: spec.clone(),
		scene: scene.clone(),
		grasp: truthy(fix.get("grasp")),
		soft_reach: truthy(fix.get("reach")),
		push: RefCell::new([HashMap::new(), HashMap::new()]),
		swivel: RefCell::new([HashMap::new(), HashMap::new()]),
		skin_push: RefCell::new([HashMap::new(), HashMap::new()]),
		fk_arm: RefCell::new([HashMap::new(), HashMap::new()]),
		frame_count: n,
		sockets: RefCell::new(HashMap::new()),
		supports: RefCell::new(HashMap::new()),
		rims: RefCell::new(Vec::new()),
		grasp_plans: RefCell::new(HashMap::new()),
		socket_turns: RefCell::new(HashMap::new()),
		nest: Cell::new(0),
		busy: RefCell::new([None, None]),
		idle: RefCell::new(None),
		tracks: RefCell::new(None),
		hold: RefCell::new(None),
	};
	let out = Out {
		ctx,
		fps: spec.get("fps").num().unwrap_or(if spec.get("fps").is_nullish() { 30.0 } else { f64::NAN }),
		frame_count: n,
		f0: a,
		frames: RefCell::new(Vec::new()),
		keys: RefCell::new(Rc::new(Vec::new())),
		baked: RefCell::new(Rc::new(Baked::default())),
		auto: RefCell::new(None),
		time_map: RefCell::new(None),
		fixed: RefCell::new(JsVal::object(vec![])),
	};
	let hold = env.hold_hook(&out);
	*out.ctx.hold.borrow_mut() = hold;
	let engine = CompileEngine { out: &out, a, b };
	let keys = match opts.keys {
		Some(k) => k,
		None => expand_generators(spec, &out.ctx.sk)?,
	};
	engine.rebake(keys)?;
	engine.solve(&engine.all())?;
	let fixed = if opts.fixes { env.apply_fixes(&out, &fix, &engine, opts.window.is_none(), opts.self_repair)? } else { JsVal::object(vec![]) };
	*out.fixed.borrow_mut() = fixed;
	// a retime maps the key frames only once it is done: solve the keyed frames again on the final map
	if out.ctx.hold.borrow().is_some() && out.time_map.borrow().is_some() {
		engine.solve(&engine.all())?;
	}
	Ok(out)
}
