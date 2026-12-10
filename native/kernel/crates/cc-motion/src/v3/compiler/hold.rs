//! src/motion3/compiler/hold.js: the hand follows a held object (C14). After the plain arm, the wrist target and the
//! hand's orientation are solved so the grip (the prop's palm frame) lands on the pose the object keys ask for; the
//! whole arm turns the object (arm_orient.rs) and what the arm or the wrist cannot do is left as a residual.
use super::arm_orient::{comfort_price, shoulder_price, swivel, wrist_need, landscape, Landscape, SwivelOpts, Turns, ELBOW_REST, FOREARM_SHARE, WRIST_LIMITS};
use super::limbs::{asked_fold, carried, palm_axes, reach_at, two_bone, Stop, ARM_CHAIN, ELBOW_FOLD};
use super::math::{add, angle, apply, axis_rot, dot, len, mat_from_quat, mul, norm, quat_from_mat, scale, sub, t, M3, V3};
use super::pose::Diag;
use super::quat::slerp;
use super::seam;
use super::skeleton::{rotate_subtree, Skeleton, State};
use super::wrist_clamp::clamp_to;
use crate::js::JsVal;
use crate::math as jm;

const ITERATIONS: usize = 3;
const REACH_PRICE: f64 = 1.0;
const STRAIGHT: f64 = 0.005;
const ROLL_MARGIN: f64 = 0.15;
const BODY_PRICE: f64 = 4.0;

/// A frame in the world: { pos, R }.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose3 {
	pub pos: V3,
	pub r: M3,
}

/// What a held object asks of a hand (hold.js held): blend weight, the palm frame the keys ask for, how to measure it on
/// a pose, the planned elbow pole, the second hand's object, what stays put, and the comfort pricing.
pub struct Held {
	pub w: f64,
	pub palm: Pose3,
	pub measure: Box<dyn Fn(&State) -> Pose3>,
	pub pole: Option<V3>,
	pub second: Option<String>,
	pub pin: Option<String>,
	pub comfort: bool,
}

/// Turn the hand (and its fingers) about the wrist so its world rotation is `goal`, as far as the limits let it.
pub fn orient(sk: &Skeleton, s: &mut State, side: &str, h: usize, fa: usize, goal: &M3) -> Turns {
	let ax_t = scale(sub(s.p[h], s.p[fa]), 1.0 / len(sub(s.p[h], s.p[fa])));
	let neutral = mul(&s.r[fa], &mul(&t(&sk.rest_world_rot[fa]), &sk.rest_world_rot[h]));
	let need = wrist_need(&neutral, goal, ax_t, apply(&mul(&neutral, &t(&s.r[h])), palm_axes(sk, s, side).l));
	let got = Turns { twist: clamp_to(need.twist, WRIST_LIMITS.twist), flex: clamp_to(need.flex, WRIST_LIMITS.flex), dev: clamp_to(need.dev, WRIST_LIMITS.dev) };
	let want = mul(&mul(&axis_rot(add(scale(need.ax_f, got.flex), scale(need.ax_d, got.dev)), jm::hypot2(got.flex, got.dev)), &axis_rot(ax_t, got.twist)), &neutral);
	let pfa = s.p[fa];
	rotate_subtree(sk, s, fa, pfa, &axis_rot(ax_t, FOREARM_SHARE * got.twist));
	let ph = s.p[h];
	let turn = mul(&want, &t(&s.r[h]));
	rotate_subtree(sk, s, h, ph, &turn);
	need.into()
}

/// The bend direction the channels gave the arm of `side` on pose s, what its swivel turns from.
pub fn bend_plane(sk: &Skeleton, s: &State, side: &str) -> V3 {
	let a = sk.i(&format!("{side}Arm"));
	let bend = sub(s.p[sk.i(&format!("{side}ForeArm"))], scale(add(s.p[a], s.p[sk.i(&format!("{side}Hand"))]), 0.5));
	if len(bend) > STRAIGHT {
		bend
	} else {
		carried(sk, s, a, ELBOW_REST)
	}
}

/// aimArm's answer: the hand's goal rotation, the bend direction, and the wrist target for a hand rotation.
pub struct Aim {
	pub goal: M3,
	pub plane: V3,
	from: V3,
	local_p: V3,
	palm_pos: V3,
	w: f64,
	pin: Option<String>,
}
impl Aim {
	fn grip(&self, r: &M3) -> V3 {
		sub(self.palm_pos, apply(r, self.local_p))
	}
	/// wristAt(R): pin "wrist": where it is; "palm": where the palm stays put; else blended by w.
	pub fn wrist_at(&self, r: &M3) -> V3 {
		match self.pin.as_deref() {
			Some("wrist") => self.from,
			Some("palm") => self.grip(r),
			_ => add(self.from, scale(sub(self.grip(r), self.from), self.w)),
		}
	}
}

/// What holding `palm` with weight w needs on pose s (hold.js aimArm).
pub fn aim_arm(sk: &Skeleton, s: &State, side: &str, palm: &Pose3, now: &Pose3, w: f64, pin: Option<&str>) -> Aim {
	let h = sk.i(&format!("{side}Hand"));
	// the palm frame in the hand bone's frame: fixed for this frame's finger curl
	let local_r = mul(&t(&s.r[h]), &now.r);
	let local_p = apply(&t(&s.r[h]), sub(now.pos, s.p[h]));
	let goal = mat_from_quat(slerp(quat_from_mat(&s.r[h]), quat_from_mat(&mul(&palm.r, &t(&local_r))), w));
	Aim { goal, plane: bend_plane(sk, s, side), from: s.p[h], local_p, palm_pos: palm.pos, w, pin: pin.map(String::from) }
}

/// holdHand: the hand of `side` follows `held` (see the module doc); diag.hold_<k> says what it needed and missed.
pub fn hold_hand(sk: &Skeleton, s: &mut State, side: &str, held: &Held, rest_bend: V3, diag: &mut Diag, k: &str) {
	let a = sk.i(&format!("{side}Arm"));
	let fa = sk.i(&format!("{side}ForeArm"));
	let h = sk.i(&format!("{side}Hand"));
	let w = held.w;
	let aim = aim_arm(sk, s, side, &held.palm, &(held.measure)(s), w, held.pin.as_deref());
	let arm = swivel(sk, s, side, &aim.goal, aim.wrist_at(&aim.goal), aim.plane, rest_bend, SwivelOpts { toward: held.pole, w, margin: 0.0, comfort: held.comfort });
	let mut miss = 0.0;
	let mut fold = 0.0;
	let mut need = Turns::default();
	for i in 0..ITERATIONS {
		let wt = aim.wrist_at(if i > 0 { &s.r[h] } else { &aim.goal });
		fold = asked_fold(sk, s, side, wt, ARM_CHAIN);
		miss = two_bone(sk, s, a, fa, h, wt, arm.pole, rest_bend, Some(Stop::Elbow));
		need = orient(sk, s, side, h, fa, &aim.goal);
	}
	let mut fields = vec![
		("w".to_string(), JsVal::Num(w)),
		("miss".to_string(), JsVal::Num(jm::max(0.0, miss))),
		("twist".to_string(), JsVal::Num(need.twist)),
		("flex".to_string(), JsVal::Num(need.flex)),
		("dev".to_string(), JsVal::Num(need.dev)),
		("swivel".to_string(), JsVal::Num(swung_from(s, a, fa, h, aim.plane))),
	];
	if fold > ELBOW_FOLD {
		fields.push(("fold".into(), JsVal::Num(fold)));
	}
	if let Some(second) = &held.second {
		fields.push(("second".into(), JsVal::Str(second.clone())));
	}
	diag.set(&format!("hold_{k}"), JsVal::object(fields));
	let key = format!("arm_miss_{k}");
	let was = diag.num(&key).unwrap_or(f64::NAN);
	diag.set(&key, JsVal::Num(was * (1.0 - w)));
}

/// The swivel landscape holdHand searches for `held` on pose s: what ../hold-plan.js plans the elbow's path on.
pub fn hold_landscape(sk: &Skeleton, s: &State, side: &str, held: &Held) -> Landscape {
	let aim = aim_arm(sk, s, side, &held.palm, &(held.measure)(s), held.w, None);
	landscape(sk, s, side, &aim.goal, aim.wrist_at(&aim.goal), aim.plane, ELBOW_REST, 0.0, held.comfort)
}

/// The arm's cost of holding the palm frame `palm` on pose s (the plain arm of `side`, `now` its palm frame there).
pub fn hold_cost(sk: &Skeleton, s: &State, side: &str, palm: &Pose3, now: &Pose3, shoulder: bool) -> f64 {
	let aim = aim_arm(sk, s, side, palm, now, 1.0, None);
	let w = aim.wrist_at(&aim.goal);
	let arm = swivel(sk, s, side, &aim.goal, w, aim.plane, ELBOW_REST, SwivelOpts { margin: ROLL_MARGIN, ..Default::default() });
	let sp = s.p[sk.i(&format!("{side}Arm"))];
	let la = len(sub(s.p[sk.i(&format!("{side}ForeArm"))], sp));
	let lb = len(sub(s.p[sk.i(&format!("{side}Hand"))], s.p[sk.i(&format!("{side}ForeArm"))]));
	let fold = jm::max(0.0, reach_at(la, lb, ELBOW_FOLD) - len(sub(w, sp)));
	let base = if shoulder {
		let arm2 = swivel(sk, s, side, &aim.goal, w, aim.plane, ELBOW_REST, SwivelOpts { comfort: true, ..Default::default() });
		comfort_price(&arm2.need, 8.0, 400.0) + shoulder_price(sp, arm2.elbow) + into_body(sk, s, side, sp, arm2.elbow, w)
	} else {
		arm.cost
	};
	base + REACH_PRICE * (jm::pow(arm.miss * 100.0, 2.0) + jm::pow(fold * 100.0, 2.0))
}

/// BODY_PRICE per squared centimetre the upper arm or the forearm at elbow E and wrist W goes into the body.
fn into_body(sk: &Skeleton, s: &State, side: &str, sp: V3, e: V3, w: V3) -> f64 {
	let env = seam::env();
	match env.body_for(sk) {
		Some(body) => {
			let d1 = env.segment_depth(&body, sk, s, sk.i(&format!("{side}Arm")), sp, e);
			let d2 = env.segment_depth(&body, sk, s, sk.i(&format!("{side}ForeArm")), e, w);
			BODY_PRICE * jm::pow(jm::max(d1, d2) * 100.0, 2.0)
		}
		None => 0.0,
	}
}

/// Degrees the elbow swung about the shoulder-wrist axis from the bend direction `plane` the channels gave.
fn swung_from(s: &State, a: usize, fa: usize, h: usize, plane: V3) -> f64 {
	let u = norm(sub(s.p[h], s.p[a]));
	let off = |v: V3| sub(v, scale(u, dot(v, u)));
	angle(off(sub(s.p[fa], s.p[a])), off(plane))
}
