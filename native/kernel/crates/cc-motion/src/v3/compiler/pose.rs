//! src/motion3/compiler/pose.js: one frame of the body, channel values -> world-space bone state. Conventions: metres,
//! +Y up, yaw 0 faces +Z, positive yaw turns toward +X, the character's left is +X at yaw 0. Body-frame vectors (poles,
//! body-local targets) are rotated by the root yaw only (or the tilt frame, tiltFrame).
//! The JS ran this on a WebAssembly module (pose-wasm.js, pose-rs.wasm) bit for bit with its JS path; here it is the
//! JS path itself (poseJs), and the hooks are a trait (PoseHooks): a hook the JS leaves out answers None.
use std::cell::RefCell;
use std::collections::HashMap;

use super::arm_orient::ELBOW_REST;
use super::finger_close::{close_on_shape, Grasped};
use super::hold::{hold_hand, Held};
use super::limbs::{asked_fold, fingers, limit_fold, orient_foot, palm_axes, rig_key, swivel_elbow, two_bone, wrist, PalmAxes, Stop, Tilt, Weights, ARM_CHAIN, ELBOW_FOLD, KNEE_FOLD, LEG_CHAIN};
use super::math::{add, apply, mul, norm, rx, ry, rz, scale, sub, V3};
use super::seam;
use super::skeleton::{rest_state, rotate_subtree, Skeleton, State};
use super::wrist_clamp::clamp_wrist;
use crate::js::JsVal;
use crate::math as jm;

/// Result of a call that may throw (the JS Error's message).
pub type Res<T> = Result<T, String>;

/// SIDES: the side letter's bone prefix.
pub fn side_name(k: &str) -> &'static str {
	if k == "l" {
		"Left"
	} else {
		"Right"
	}
}
/// Object.entries(SIDES): l, r.
pub const SIDE_KEYS: [&str; 2] = ["l", "r"];

/// How much of an auto-fix elbow turn an arm at IK weight w takes (fix/self.js plans with the same).
pub fn turn_weight(w: f64) -> f64 {
	let x = jm::min(1.0, jm::max(0.0, w));
	x * x * (3.0 - 2.0 * x)
}
const KNEE_REST: V3 = [0.0, 0.0, 1.0];

/// One channel's value at a frame: a number, a number array (a point, a pole) or { preset: weight }.
#[derive(Clone, Debug, PartialEq)]
pub enum Ch {
	Num(f64),
	Vec(Vec<f64>),
	Map(Weights),
}
impl Ch {
	/// A spec value as a channel value (JSON null reads as 0, as JS arithmetic does; anything else not a number: NaN).
	pub fn from_js(v: &JsVal) -> Ch {
		match v {
			JsVal::Num(x) => Ch::Num(*x),
			JsVal::Arr(a) => Ch::Vec(a.iter().map(|x| x.num().unwrap_or(f64::NAN)).collect()),
			JsVal::Typed(_, a) => Ch::Vec(a.clone()),
			JsVal::Obj(fields) => Ch::Map(fields.iter().map(|(k, x)| (k.clone(), x.num().unwrap_or(f64::NAN))).collect()),
			JsVal::Null => Ch::Num(0.0),
			JsVal::Bool(b) => Ch::Num(if *b { 1.0 } else { 0.0 }),
			_ => Ch::Num(f64::NAN),
		}
	}
	pub fn to_js(&self) -> JsVal {
		match self {
			Ch::Num(x) => JsVal::Num(*x),
			Ch::Vec(v) => JsVal::array(v.iter().map(|x| JsVal::Num(*x)).collect()),
			Ch::Map(m) => JsVal::object(m.iter().map(|(k, x)| (k.clone(), JsVal::Num(*x))).collect()),
		}
	}
	pub fn as_num(&self) -> Option<f64> {
		match self {
			Ch::Num(x) => Some(*x),
			_ => None,
		}
	}
	/// [x[0], x[1], x[2]] of an array (a missing component: NaN).
	pub fn as_v3(&self) -> Option<V3> {
		match self {
			Ch::Vec(v) => Some([v.first().copied().unwrap_or(f64::NAN), v.get(1).copied().unwrap_or(f64::NAN), v.get(2).copied().unwrap_or(f64::NAN)]),
			_ => None,
		}
	}
	/// JS truthiness: a number other than 0 and NaN; any array or object.
	pub fn truthy(&self) -> bool {
		match self {
			Ch::Num(x) => *x != 0.0 && !x.is_nan(),
			_ => true,
		}
	}
}

/// A frame's channel dict, in the order the JS object holds its keys.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chans(pub Vec<(String, Ch)>);
impl Chans {
	pub fn get(&self, k: &str) -> Option<&Ch> {
		self.0.iter().find(|(n, _)| n == k).map(|(_, v)| v)
	}
	/// c[k] = v, keeping the key's place when it is there.
	pub fn set(&mut self, k: &str, v: Ch) {
		match self.0.iter_mut().find(|(n, _)| n == k) {
			Some(slot) => slot.1 = v,
			None => self.0.push((k.to_string(), v)),
		}
	}
	pub fn remove(&mut self, k: &str) {
		self.0.retain(|(n, _)| n != k);
	}
	/// num(c[k], d): the value when it is a finite number, else d.
	pub fn num(&self, k: &str, d: f64) -> f64 {
		match self.get(k) {
			Some(Ch::Num(x)) if x.is_finite() => *x,
			_ => d,
		}
	}
	/// c[k] ?? d as a number (an absent key: d; a present non-number: NaN).
	pub fn or(&self, k: &str, d: f64) -> f64 {
		match self.get(k) {
			None => d,
			Some(Ch::Num(x)) => *x,
			Some(_) => f64::NAN,
		}
	}
	/// c[k] as JS compares it with a number: NaN when absent or not a number.
	pub fn raw(&self, k: &str) -> f64 {
		self.or(k, f64::NAN)
	}
	/// v3(c[k], d): an array's first three, else d.
	pub fn v3_or(&self, k: &str, d: V3) -> V3 {
		self.get(k).and_then(Ch::as_v3).unwrap_or(d)
	}
	pub fn v3(&self, k: &str) -> Option<V3> {
		self.get(k).and_then(Ch::as_v3)
	}
	pub fn truthy(&self, k: &str) -> bool {
		self.get(k).is_some_and(Ch::truthy)
	}
	pub fn weights(&self, k: &str) -> Option<Weights> {
		match self.get(k) {
			Some(Ch::Map(m)) => Some(m.clone()),
			_ => None,
		}
	}
	pub fn to_js(&self) -> JsVal {
		JsVal::object(self.0.iter().map(|(k, v)| (k.clone(), v.to_js())).collect())
	}
}

/// The points of a prop held by a hand on a solved pose (anchors.js measureProps): each named point, the origin and the
/// palm axes.
#[derive(Clone, Debug, PartialEq)]
pub struct PropPoints {
	pub points: Vec<(String, V3)>,
	pub origin: V3,
	pub axes: PalmAxes,
}
impl PropPoints {
	/// pts[name]: a named point, or the origin.
	pub fn get(&self, name: &str) -> Option<V3> {
		self.points.iter().find(|(k, _)| k == name).map(|(_, v)| *v).or(if name == "origin" { Some(self.origin) } else { None })
	}
}

/// What the pose and its hooks report about a frame (diag): the frame, the held props' points and every other entry
/// (leg_miss_<k>, arm_fold_<k>, hold_<k>, grip_<k>, socket_<k>, closed_<k>, reach_over_<k> ...) as the JS writes them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diag {
	pub frame: Option<f64>,
	pub props: Vec<(String, PropPoints)>,
	pub vals: Vec<(String, JsVal)>,
}
impl Diag {
	pub fn get(&self, k: &str) -> &JsVal {
		static UNDEF: JsVal = JsVal::Undef;
		self.vals.iter().find(|(n, _)| n == k).map(|(_, v)| v).unwrap_or(&UNDEF)
	}
	pub fn num(&self, k: &str) -> Option<f64> {
		self.get(k).num()
	}
	pub fn set(&mut self, k: &str, v: JsVal) {
		match self.vals.iter_mut().find(|(n, _)| n == k) {
			Some(slot) => slot.1 = v,
			None => self.vals.push((k.to_string(), v)),
		}
	}
	pub fn set_num(&mut self, k: &str, v: f64) {
		self.set(k, JsVal::Num(v));
	}
	pub fn prop(&self, prop: &str, point: &str) -> Option<V3> {
		self.props.iter().find(|(n, _)| n == prop).and_then(|(_, p)| p.get(point))
	}
	pub fn set_prop(&mut self, name: &str, pts: PropPoints) {
		match self.props.iter_mut().find(|(n, _)| n == name) {
			Some(slot) => slot.1 = pts,
			None => self.props.push((name.to_string(), pts)),
		}
	}
}

/// The hooks pose() calls (pose.js hooks); each answers None (or does nothing) where the JS leaves the hook out.
pub trait PoseHooks {
	fn arm_order(&self) -> Option<[&'static str; 2]> {
		None
	}
	/// fkArm(side) -> { out, bend } (deg).
	fn fk_arm(&mut self, _k: &str) -> Option<(f64, f64)> {
		None
	}
	fn has_hand_target(&self) -> bool {
		false
	}
	/// handTarget(side, s, diag) -> the world wrist target before the FK/IK blend (None: the FK hand).
	fn hand_target(&mut self, _k: &str, _s: &State, _diag: &mut Diag) -> Res<Option<V3>> {
		Ok(None)
	}
	/// keepOut(side, s, target) -> target kept out of the body; None where the hook is left out.
	fn keep_out(&mut self, _k: &str, _s: &State, _target: V3) -> Res<Option<V3>> {
		Ok(None)
	}
	fn push(&mut self, _k: &str) -> Option<V3> {
		None
	}
	fn sag(&mut self, _k: &str, _s: &State, _target: V3) -> Res<Option<V3>> {
		Ok(None)
	}
	fn skin_push(&mut self, _k: &str) -> Option<V3> {
		None
	}
	fn soft_reach(&self) -> bool {
		false
	}
	fn fold_free(&self) -> bool {
		false
	}
	fn finger_weights(&mut self, _k: &str) -> Res<Option<Weights>> {
		Ok(None)
	}
	fn hold(&mut self, _k: &str, _s: &State) -> Res<Option<Held>> {
		Ok(None)
	}
	fn grip(&mut self, _k: &str, _s: &mut State, _diag: &mut Diag) -> Res<()> {
		Ok(())
	}
	fn swivel(&mut self, _k: &str) -> Option<f64> {
		None
	}
	fn held_shapes(&mut self, _k: &str, _s: &State) -> Res<Option<Grasped>> {
		Ok(None)
	}
	fn after_arm(&mut self, _k: &str, _s: &State, _diag: &mut Diag) -> Res<()> {
		Ok(())
	}
}
/// A pose with no hooks.
pub struct NoHooks;
impl PoseHooks for NoHooks {}

/// Split a body-frame rotation over a chain of bones (k shares), each turning about its own joint.
fn spread(sk: &Skeleton, s: &mut State, bones: &[&str], yaw: f64, pitch: f64, roll: f64, k: f64) {
	for name in bones {
		let b = sk.i(name);
		let pb = s.p[b];
		rotate_subtree(sk, s, b, pb, &mul(&ry(yaw / k), &mul(&rx(pitch / k), &rz(roll / k))));
	}
}

// Soft reach (spec.fix.reach): a wrist target up to 5 cm beyond the arm's reach is pulled onto the reach sphere
// through a C1 soft knee; the overshoot is recorded. Farther targets stay for QA (REACH).
const SOFT_KNEE: f64 = 0.99;
const SOFT_MAX: f64 = 0.9995;
pub const REACH_FIX_MAX: f64 = 0.05;
#[allow(clippy::too_many_arguments)]
fn soft_reach(s: &State, a: usize, fa: usize, h: usize, target: V3, diag: &mut Diag, k: &str) -> V3 {
	let r = super::math::len(sub(s.p[fa], s.p[a])) + super::math::len(sub(s.p[h], s.p[fa]));
	let v = sub(target, s.p[a]);
	let d = super::math::len(v);
	let k0 = SOFT_KNEE * r;
	let w = (SOFT_MAX - SOFT_KNEE) * r;
	if d <= k0 || d - SOFT_MAX * r > REACH_FIX_MAX {
		return target;
	}
	let dc = k0 + w * (1.0 - jm::exp(-(d - k0) / w));
	diag.set_num(&format!("reach_over_{k}"), jm::max(0.0, d - SOFT_MAX * r));
	add(s.p[a], scale(v, dc / d))
}

// arm_hang: a free FK forearm hangs plumb from the elbow; a rig whose thigh comes near stops HANG_BACK degrees short of
// the first angle that brings its forearm or hand within HANG_CLEAR of the skin standing. Once per rig and rest.
const HANG_CLEAR: f64 = 0.095;
const HANG_BACK: f64 = 2.0;
thread_local! {
	static HANGS: RefCell<HashMap<(usize, String, u64), f64>> = RefCell::new(HashMap::new());
}
fn hang_of(sk: &Skeleton, down: f64) -> f64 {
	let (addr, model) = rig_key(sk);
	let key = (addr, model, down.to_bits());
	if let Some(v) = HANGS.with(|m| m.borrow().get(&key).copied()) {
		return v;
	}
	let full = (90.0 - down) * jm::min(1.0, jm::max(0.0, (down - 45.0) / 27.0));
	let env = seam::env();
	let wb = env.wrist_body(sk);
	let clear_at = |h: f64, wb: &seam::WristBody| -> bool {
		let mut s = rest_state(sk);
		[("Left", -1.0), ("Right", 1.0)].iter().all(|&(side, sg)| {
			let a = sk.i(&format!("{side}Arm"));
			let fa = sk.i(&format!("{side}ForeArm"));
			let hd = sk.i(&format!("{side}Hand"));
			let tip = sk.i(&format!("{side}HandMiddle1"));
			let pa = s.p[a];
			rotate_subtree(sk, &mut s, a, pa, &rz(sg * down));
			let pfa = s.p[fa];
			rotate_subtree(sk, &mut s, fa, pfa, &rz(sg * h));
			let mut pts: Vec<V3> = [0.5, 0.75, 1.0].iter().map(|t| add(s.p[fa], scale(sub(s.p[hd], s.p[fa]), *t))).collect();
			pts.push(s.p[tip]);
			pts.iter().all(|p| env.body_distance(wb, &s, *p) >= HANG_CLEAR)
		})
	};
	let mut hang = full;
	if let Some(wb) = &wb {
		if full > 0.0 {
			let mut h = 0.0;
			while h <= full {
				if !clear_at(h, wb) {
					hang = jm::max(0.0, h - HANG_BACK);
					break;
				}
				h += 0.5;
			}
		}
	}
	HANGS.with(|m| m.borrow_mut().insert(key, hang));
	hang
}

const TILT_FROM: f64 = 60.0;
const TILT_FULL: f64 = 120.0;
fn wrap180(a: f64) -> f64 {
	a - 360.0 * jm::round(a / 360.0)
}
/// The frame the knee and elbow poles and the feet are read in once the whole body turns well past upright; None under
/// TILT_FROM degrees (the poles turn with the yaw only).
pub fn tilt_frame(yaw: f64, pitch: f64, roll: f64) -> Option<Tilt> {
	let p = wrap180(pitch);
	let r = wrap180(roll);
	let u = (jm::max(p.abs(), r.abs()) - TILT_FROM) / (TILT_FULL - TILT_FROM);
	// NaN passes on, as in the JS (`u <= 0` is false): a frame of NaNs
	if u <= 0.0 {
		return None;
	}
	let w = if u >= 1.0 { 1.0 } else { u * u * (3.0 - 2.0 * u) };
	Some(Tilt { yaw, r: mul(&ry(yaw), &mul(&rx(p * w), &rz(r * w))) })
}

/// One frame: channels -> (s, diag).
pub fn pose(sk: &Skeleton, c: &Chans, hooks: &mut dyn PoseHooks) -> Res<(State, Diag)> {
	let mut s = rest_state(sk);
	let mut diag = Diag::default();
	let env = seam::env();
	// Base: arms down from the bind T-pose (body frame, before everything else).
	let down = c.num("arm_rest", 72.0);
	let ah = c.num("arm_hang", 0.0);
	let hang = if ah != 0.0 { ah * hang_of(sk, down) } else { ah };
	for (side, sg, k) in [("Left", -1.0, "l"), ("Right", 1.0, "r")] {
		let a = sk.i(&format!("{side}Arm"));
		let fa = sk.i(&format!("{side}ForeArm"));
		let h = hang * (1.0 - jm::min(1.0, jm::max(0.0, c.num(&format!("armw_{k}"), 0.0) + c.num(&format!("hangoff_{k}"), 0.0))));
		let out = hooks.fk_arm(k).map(|x| x.0).unwrap_or(0.0);
		let pa = s.p[a];
		rotate_subtree(sk, &mut s, a, pa, &rz(sg * (down - out)));
		if h != 0.0 && !h.is_nan() {
			let pfa = s.p[fa];
			rotate_subtree(sk, &mut s, fa, pfa, &rz(sg * h));
		}
	}
	// FK arm swing (forward +) and elbow bend, body frame.
	for k in SIDE_KEYS {
		let side = side_name(k);
		let bd = c.num(&format!("abend_{k}"), 0.0) + hooks.fk_arm(k).map(|x| x.1).unwrap_or(0.0);
		let sw = c.num(&format!("aswing_{k}"), 0.0);
		let fa = sk.i(&format!("{side}ForeArm"));
		let a = sk.i(&format!("{side}Arm"));
		// an FK bend past the fold eases to its stop like the IK (limbs.js elbowFold)
		if bd != 0.0 && !bd.is_nan() {
			let pfa = s.p[fa];
			rotate_subtree(sk, &mut s, fa, pfa, &rx(-bd));
			limit_fold(sk, &mut s, side);
		}
		if sw != 0.0 {
			let pa = s.p[a];
			rotate_subtree(sk, &mut s, a, pa, &rx(-sw));
		}
	}
	spread(sk, &mut s, &["Neck", "Head"], c.num("head_yaw", 0.0), c.num("head_pitch", 0.0), c.num("head_roll", 0.0), 2.0);
	let (sy, sp, sr) = (c.num("spine_yaw", 0.0), c.num("spine_pitch", 0.0), c.num("spine_roll", 0.0));
	// on a rig whose Spine1 is a marker (no joint there) Spine turns Spine1's share too
	let spine1_marker = sk.markers > 0 && sk.idx("Spine1").map(|j| sk.subtree[j].is_empty()).unwrap_or(true);
	spread(sk, &mut s, if spine1_marker { &["Spine", "Spine"] } else { &["Spine", "Spine1"] }, sy, sp, sr, 3.0);
	spread(sk, &mut s, &["Spine2"], c.num("chest_yaw", sy), c.num("chest_pitch", sp), c.num("chest_roll", sr), 3.0);
	// Root: turn about the hips joint, then put the hips at `root`.
	let hips = sk.i("Hips");
	let yaw = c.num("yaw", 0.0);
	let ph = s.p[hips];
	rotate_subtree(sk, &mut s, hips, ph, &mul(&ry(yaw), &mul(&rx(c.num("pitch", 0.0)), &rz(c.num("roll", 0.0)))));
	let shift = sub(c.v3_or("root", s.p[hips]), s.p[hips]);
	for j in 0..s.p.len() {
		s.p[j] = add(s.p[j], shift);
	}
	let tilt = tilt_frame(yaw, c.num("pitch", 0.0), c.num("roll", 0.0));
	let body = tilt.map(|tl| tl.r).unwrap_or_else(|| ry(yaw));
	// Legs: two-bone IK to the ankle targets, the knee no further folded than its stop, then aim the feet.
	for k in SIDE_KEYS {
		let side = side_name(k);
		if !c.truthy(&format!("foot_{k}")) {
			continue;
		}
		let target = c.v3_or(&format!("foot_{k}"), [0.0, 0.0, 0.0]);
		let miss = two_bone(
			sk,
			&mut s,
			sk.i(&format!("{side}UpLeg")),
			sk.i(&format!("{side}Leg")),
			sk.i(&format!("{side}Foot")),
			target,
			apply(&body, c.v3_or(&format!("knee_{k}"), KNEE_REST)),
			KNEE_REST,
			Some(Stop::Knee),
		);
		diag.set_num(&format!("leg_miss_{k}"), miss);
		let fold = asked_fold(sk, &s, side, target, LEG_CHAIN);
		if fold > KNEE_FOLD {
			diag.set_num(&format!("leg_fold_{k}"), fold);
		}
		orient_foot(sk, &mut s, side, c.num(&format!("fyaw_{k}"), yaw), c.num(&format!("fpitch_{k}"), 0.0), tilt.as_ref());
	}
	// Arms: blend the FK hand toward the hook's target, poles blended the same way.
	for k in hooks.arm_order().unwrap_or(["r", "l"]) {
		let side = side_name(k);
		let w = c.num(&format!("armw_{k}"), 0.0);
		let a = sk.i(&format!("{side}Arm"));
		let fa = sk.i(&format!("{side}ForeArm"));
		let h = sk.i(&format!("{side}Hand"));
		let pole_ik = norm(apply(&body, c.v3_or(&format!("elbow_{k}"), [0.0, -1.0, -0.3])));
		diag.set_num(&format!("arm_miss_{k}"), 0.0);
		if w > 1e-4 && hooks.has_hand_target() {
			let fk_hand = s.p[h];
			let goal = hooks.hand_target(k, &s, &mut diag)?.unwrap_or(fk_hand);
			let mut target = add(fk_hand, scale(sub(goal, fk_hand), w));
			if let Some(kept) = hooks.keep_out(k, &s, target)? {
				target = kept;
			}
			if let Some(push) = hooks.push(k) {
				target = add(target, push);
			}
			// what the hand carries weighs it down (load.js)
			if let Some(sag) = hooks.sag(k, &s, target)? {
				target = add(target, sag);
			}
			// the self fix's push rides the IK as far as the arm is on it
			if let Some(skin) = hooks.skin_push(k) {
				target = add(target, scale(skin, turn_weight(w)));
			}
			if hooks.soft_reach() {
				target = soft_reach(&s, a, fa, h, target, &mut diag, k);
			}
			let pole_fk = norm(sub(s.p[fa], scale(add(s.p[a], fk_hand), 0.5)));
			let pole = add(scale(pole_fk, 1.0 - w), scale(pole_ik, w));
			let fold_free = hooks.fold_free();
			let miss = two_bone(sk, &mut s, a, fa, h, target, pole, ELBOW_REST, if fold_free { None } else { Some(Stop::Elbow) });
			diag.set_num(&format!("arm_miss_{k}"), miss);
			// the IK moved the arm in place: grid centres the keepOut above cached for s are stale (body.js)
			env.forget_centres(&s);
			let fold = asked_fold(sk, &s, side, target, ARM_CHAIN);
			if fold > ELBOW_FOLD && !fold_free {
				diag.set_num(&format!("arm_fold_{k}"), fold);
			}
		}
		wrist(sk, &mut s, side, c.num(&format!("wtwist_{k}"), 0.0), c.num(&format!("wflex_{k}"), 0.0));
		let fw = match hooks.finger_weights(k)? {
			Some(w) => Some(w),
			None => c.weights(&format!("fingers_{k}")),
		};
		fingers(sk, &mut s, side, fw.as_ref());
		let held = hooks.hold(k, &s)?;
		// a keyed carry's hand follows its object; else a fit's hand takes a grip on the body under its anchor (grip.js)
		if held.as_ref().map(|x| x.w < 1.0).unwrap_or(true) {
			hooks.grip(k, &mut s, &mut diag)?;
		}
		if let Some(held) = &held {
			hold_hand(sk, &mut s, side, held, ELBOW_REST, &mut diag, k);
		}
		// after a held object's grip; an arm coming in from FK turns no more than its IK weight
		if let Some(turn) = hooks.swivel(k) {
			if turn != 0.0 && !turn.is_nan() {
				swivel_elbow(sk, &mut s, side, turn * turn_weight(w));
				if held.is_none() {
					clamp_wrist(sk, &mut s, side);
				}
			}
		}
		if let Some(grasped) = hooks.held_shapes(k, &s)? {
			let touched = close_on_shape(sk, &mut s, side, &grasped);
			diag.set(&format!("closed_{k}"), JsVal::array(touched.into_iter().map(|x| JsVal::Str(x.to_string())).collect()));
		}
		hooks.after_arm(k, &s, &mut diag)?;
		env.forget_centres(&s);
	}
	Ok((s, diag))
}

/// The palm axes of a side by letter (a shorthand the hooks use).
pub fn palm_of(sk: &Skeleton, s: &State, k: &str) -> PalmAxes {
	palm_axes(sk, s, side_name(k))
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn tilt_eases_in() {
		assert!(tilt_frame(0.0, 30.0, 0.0).is_none());
		let t = tilt_frame(10.0, 180.0, 0.0).unwrap();
		assert_eq!(t.yaw, 10.0);
		let half = tilt_frame(0.0, 90.0, 0.0).unwrap();
		// u = 0.5: w = 0.5, a 45 degree pitch
		assert!((half.r[1][1] - jm::cos(jm::PI / 4.0)).abs() < 1e-12);
		assert_eq!(turn_weight(0.5), 0.5);
		assert_eq!(turn_weight(2.0), 1.0);
	}
}
