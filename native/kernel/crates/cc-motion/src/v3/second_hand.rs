//! Port of `src/motion3/second-hand.js` (112 lines). The second hand on a held object (C14, lane K8). While keys lead a
//! carry the right hand holds, a left hand anchored to that prop turns with the object too. The wrist stays where the
//! anchor puts it (with a fit, the palm stays where the fit puts it). The hand takes the holding hand's grip mirrored
//! across the plane of the object's axis and the holding fingers, turned about the axis to the roll its arm holds most
//! easily. Each roll is scored by the wrist's strain at the best of POLES poles, plus CLEAR per squared centimetre the
//! upper arm, the forearm or the hand goes into the torso, and DEEP per squared centimetre the hand goes past what QA
//! allows a hand. Only a hand solved after the holding hand can follow it, so the second hand is the left.
use super::edit_lanes::{ArmLandscape, Lanes, Pose};
use super::edit_vals::{entries, get, text};
use crate::math::{atan2, cos, exp, sin, PI};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, axis_rot, clamp, cross, dot, len, mul, norm, scale, sub, t, M3, V};
use cc_pose::m::motion3_compiler_skeleton::{Skeleton, State};
use std::cell::RefCell;
use std::collections::HashMap;

const ROLLS: usize = 36;
const TEMP: f64 = 0.05;
const PULL: f64 = 0.3;
const EASY: f64 = 3.0;
const SLACK: f64 = 10.0;
const POLES: usize = 36;
const CLEAR: f64 = 1.0;
const DEEP: f64 = 100.0;

fn cols(a: V, b: V, c: V) -> M3 {
	[[a[0], b[0], c[0]], [a[1], b[1], c[1]], [a[2], b[2], c[2]]]
}
fn col(r: &M3, i: usize) -> V {
	[r[0][i], r[1][i], r[2][i]]
}

/// The distance between segments p1-q1 and p2-q2 (closest points, clamped to both).
pub fn seg_seg(p1: V, q1: V, p2: V, q2: V) -> f64 {
	let (d1, d2, r) = (sub(q1, p1), sub(q2, p2), sub(p1, p2));
	let (a, e, f) = (dot(d1, d1), dot(d2, d2), dot(d2, r));
	if a < 1e-12 || e < 1e-12 {
		return len(r);
	}
	let (c, b) = (dot(d1, r), dot(d1, d2));
	let den = a * e - b * b;
	let mut tt = if den > 1e-12 { clamp((b * f - c * e) / den, 0.0, 1.0) } else { 0.0 };
	let mut u = (b * tt + f) / e;
	if u < 0.0 {
		u = 0.0;
		tt = clamp(-c / a, 0.0, 1.0);
	} else if u > 1.0 {
		u = 1.0;
		tt = clamp((b - c) / a, 0.0, 1.0);
	}
	len(sub(add(p1, scale(d1, tt)), add(p2, scale(d2, u))))
}

fn joint(sk: &Skeleton, s: &State, name: &str) -> V {
	sk.idx(name).and_then(|i| s.p.get(i).copied().flatten()).unwrap_or([f64::NAN; 3])
}
fn rot(sk: &Skeleton, s: &State, name: &str) -> M3 {
	sk.idx(name).and_then(|i| s.r.get(i).copied().flatten()).unwrap_or([[f64::NAN; 3]; 3])
}

/// The palm frame of `side` on pose s: the finger middles, axes d, l, n as columns.
fn palm_frame<L: Lanes>(l: &L, sk: &Skeleton, s: &State, side: &str) -> Pose {
	let (d, lft, n) = l.palm_axes(sk, s, side);
	Pose { pos: scale(add(joint(sk, s, &format!("{side}HandIndex2")), joint(sk, s, &format!("{side}HandMiddle2"))), 0.5), r: cols(d, lft, n) }
}

/// The left arm holding a grip at one roll: `at(th)` and the best { th, pole, cost }.
pub struct Arm<'a, L: Lanes + 'a> {
	land: Box<dyn ArmLandscape + 'a>,
	grip: &'a SecondGrip<'a, L>,
	w: V,
	pub best_th: f64,
	pub best_pole: V,
	pub best_cost: f64,
}

impl<'a, L: Lanes> Arm<'a, L> {
	/// { pv, elbow, cost } for the elbow th radians about the shoulder-wrist axis from its plane.
	pub fn at(&self, th: f64) -> (V, V, f64) {
		let (pv, elbow, cost) = self.land.at(th);
		let g = self.grip;
		let s = g.s;
		let shoulder = joint(g.sk, s, "LeftArm");
		(pv, elbow, cost + CLEAR * ((100.0 * g.into(shoulder, elbow, "uarm_l")).powi(2) + (100.0 * g.into(elbow, self.w, "farm_l")).powi(2)))
	}
}

/// `secondGrip`'s answer: the left hand's grip on a carry at this frame.
pub struct SecondGrip<'a, L: Lanes> {
	l: &'a L,
	sk: &'a Skeleton,
	s: &'a State,
	pub id: String,
	pub weight: f64,
	/// "palm" with a fit (the palm stays), else "wrist"
	pub pin: &'static str,
	/// the left palm's middle
	pub at: V,
	base: M3,
	axis: V,
	local: M3,
	local_p: V,
	wrist: V,
	knuckle: V,
	plane: L::BendPlane,
	skin: Option<L::Skin>,
	torso: Vec<(String, String, String, f64)>,
	radius: Vec<(String, f64)>,
	costs: RefCell<HashMap<u64, (f64, f64, V)>>,
}

impl<'a, L: Lanes> SecondGrip<'a, L> {
	fn radius_of(&self, part: &str) -> f64 {
		self.radius.iter().find(|(k, _)| k == part).map(|(_, r)| *r).unwrap_or(f64::NAN)
	}
	/// How deep a segment goes into the torso (m): the fitted skin when there is one, else the torso capsules.
	fn into(&self, a: V, b: V, part: &str) -> f64 {
		let bone = match part {
			"uarm_l" => "LeftArm",
			"farm_l" => "LeftForeArm",
			_ => "LeftHand",
		};
		match &self.skin {
			Some(skin) => self.l.segment_depth(skin, self.sk, self.s, self.sk.idx(bone).unwrap_or(usize::MAX), a, b),
			None => {
				let mut v = vec![0.0];
				for (_, ta, tb, rt) in &self.torso {
					v.push(self.radius_of(part) + rt - seg_seg(a, b, joint(self.sk, self.s, ta), joint(self.sk, self.s, tb)));
				}
				crate::math::max_of(&v)
			}
		}
	}
	/// The grip turned `r` radians about the axis.
	pub fn rolled(&self, r: f64) -> M3 {
		mul(&axis_rot(self.axis, r * 180.0 / PI), &self.base)
	}
	fn hand(&self, r: f64) -> M3 {
		mul(&self.rolled(r), &t(&self.local))
	}
	/// The end of the hand that moves: the palm with the wrist pinned, the wrist with the palm pinned.
	pub fn point(&self, r: f64) -> V {
		if self.pin == "wrist" {
			add(self.wrist, apply(&self.hand(r), self.local_p))
		} else {
			sub(self.at, apply(&self.hand(r), self.local_p))
		}
	}
	fn wrist_at(&self, r: f64) -> V {
		if self.pin == "wrist" {
			self.wrist
		} else {
			self.point(r)
		}
	}
	/// The left arm holding the grip at roll r.
	pub fn arm(&'a self, r: f64) -> Arm<'a, L> {
		let w = self.wrist_at(r);
		let land = self.l.landscape(self.sk, self.s, "Left", &self.hand(r), w, &self.plane);
		let miss = land.miss();
		let mut arm = Arm { land, grip: self, w, best_th: 0.0, best_pole: [0.0; 3], best_cost: f64::INFINITY };
		if let Some(&(th, cost, pole)) = self.costs.borrow().get(&r.to_bits()) {
			arm.best_th = th;
			arm.best_cost = cost;
			arm.best_pole = pole;
			return arm;
		}
		let (mut bth, mut bcost) = (0.0, f64::INFINITY);
		for i in 0..POLES {
			let th = (2.0 * PI * i as f64) / POLES as f64 - PI;
			let v = arm.at(th).2;
			if v < bcost {
				bth = th;
				bcost = v;
			}
		}
		let k = add(w, apply(&self.hand(r), self.knuckle));
		let deep = self.into(w, k, "hand_l");
		let past = crate::math::max(0.0, deep - self.l.qa_limit("body"));
		// the holding hand is done: how far this hand's capsule goes into it (QA SELF "hands overlap")
		let touch = 2.0 * self.radius_of("hand_l") - seg_seg(w, k, joint(self.sk, self.s, "RightHand"), joint(self.sk, self.s, "RightHandMiddle3"));
		let over = crate::math::max(0.0, touch - self.l.qa_limit("hands"));
		let fixed = CLEAR * ((100.0 * deep).powi(2) + (100.0 * miss).powi(2)) + if past > 0.0 { DEEP * (100.0 * past).powi(2) } else { 0.0 } + if over > 0.0 { DEEP * (100.0 * over).powi(2) } else { 0.0 };
		arm.best_th = bth;
		arm.best_pole = arm.at(bth).0;
		arm.best_cost = bcost + fixed;
		self.costs.borrow_mut().insert(r.to_bits(), (arm.best_th, arm.best_cost, arm.best_pole));
		arm
	}
	/// The cost of a roll: its arm's best, pulled lightly toward the mirror.
	pub fn cost(&'a self, r: f64) -> f64 {
		self.arm(r).best_cost + PULL * (1.0 - cos(r))
	}
	/// The easiest roll (a soft minimum over ROLLS rolls).
	pub fn softmin(&'a self) -> f64 {
		let all: Vec<(f64, f64)> = (0..ROLLS).map(|i| (2.0 * PI * i as f64) / ROLLS as f64 - PI).map(|r| (r, self.cost(r))).collect();
		let low = crate::math::min_of(&all.iter().map(|x| x.1).collect::<Vec<_>>());
		let m = all.iter().fold([0.0, 0.0], |acc, (r, v)| {
			let e = exp(-(v - low) / TEMP);
			[acc[0] + e * cos(*r), acc[1] + e * sin(*r)]
		});
		atan2(m[1], m[0])
	}
	/// The left palm frame on another pose.
	pub fn measure(&self, s2: &State) -> Pose {
		palm_frame(self.l, self.sk, s2, "Left")
	}
}

/// `secondGrip(sk, spec, id, s, c, axis)`: the left hand's grip on carry `id` at this frame, or None when the left
/// hand is not anchored to its prop. s is the pose with the holding hand done and the left arm on its plain target, c
/// the frame's channels, axis the object's +Y as drawn.
pub fn second_grip<'a, L: Lanes>(l: &'a L, sk: &'a Skeleton, spec: &Value, id: &str, s: &'a State, c: &dyn Fn(&str) -> Option<f64>, axis: V) -> Option<SecondGrip<'a, L>> {
	let o = get(get(spec, "objects"), id);
	let prop = text(get(o, "prop"));
	if text(get(get(get(spec, "props"), &prop), "hand")) != "r" {
		return None;
	}
	let weight = entries(get(spec, "anchors")).iter().fold(0.0, |sum, (name, a)| {
		sum + if text(get(a, "kind")) == "prop" && text(get(a, "prop")) == prop { crate::math::max(0.0, c(&format!("w_{name}_l")).unwrap_or(0.0)) } else { 0.0 }
	});
	if !(weight > 1e-4) {
		return None;
	}
	// the mirror of the holding palm frame across the plane of the axis and the holding fingers
	let r = palm_frame(l, sk, s, "Right").r;
	let d = col(&r, 0);
	let p = norm(cross(axis, sub(d, scale(axis, dot(d, axis)))));
	let mirror = |v: V| sub(v, scale(p, 2.0 * dot(v, p)));
	let base = cols(mirror(d), mirror(col(&r, 1)), scale(mirror(col(&r, 2)), -1.0));
	let left = palm_frame(l, sk, s, "Left");
	let h = rot(sk, s, "LeftHand");
	let wrist = joint(sk, s, "LeftHand");
	let local = mul(&t(&h), &left.r);
	let local_p = apply(&t(&h), sub(left.pos, wrist));
	// with a fit the palm (its effector) stays where the fit put it, else the wrist stays on the anchor
	let anchors = get(spec, "anchors");
	let pin = if super::edit_vals::arr(get(spec, "fits")).iter().any(|x| {
		let an = text(get(x, "anchor"));
		let a = get(anchors, &an);
		text(get(x, "side")) == "l" && text(get(a, "kind")) == "prop" && text(get(a, "prop")) == prop && c(&format!("w_{an}_l")).is_some_and(|w| w > 1e-4)
	}) {
		"palm"
	} else {
		"wrist"
	};
	let knuckle = apply(&t(&h), sub(joint(sk, s, "LeftHandMiddle3"), wrist));
	let plane = l.bend_plane(sk, s, "Left");
	let fix = get(spec, "fix");
	let skin = if fix == &Value::Bool(false) || get(fix, "self") == &Value::Bool(false) { None } else { l.body_for(sk) };
	let caps = l.capsules_for(sk);
	let torso = caps.iter().filter(|x| x.0.starts_with("torso")).cloned().collect();
	let radius = caps.iter().map(|x| (x.0.clone(), x.3)).collect();
	Some(SecondGrip { l, sk, s, id: id.to_string(), weight, pin, at: left.pos, base, axis, local, local_p, wrist, knuckle, plane, skin, torso, radius, costs: RefCell::new(HashMap::new()) })
}

/// `gripGate(grip, roll)`: how much of a grip at `roll` the arm can take: 1 while its cost is under EASY, fading by
/// SLACK past it.
pub fn grip_gate<'a, L: Lanes>(grip: &'a SecondGrip<'a, L>, roll: f64) -> f64 {
	exp(-crate::math::max(0.0, grip.cost(roll) - EASY) / SLACK)
}

/// `secondHold`'s answer: the hold for compiler/hold.js.
pub struct SecondHold {
	pub w: f64,
	pub second: String,
	pub pin: &'static str,
	pub pole: V,
	pub palm: Pose,
}

/// `secondHold(grip, w, roll, gate, pole)`: the hold of a grip at `roll` radians with the elbow toward `pole`, w the
/// keys' lead weight, gate the planned gripGate (the grip's `measure` is the grip's own method).
pub fn second_hold<'a, L: Lanes>(grip: &SecondGrip<'a, L>, w: f64, roll: f64, gate: f64, pole: V) -> SecondHold {
	SecondHold { w: w * crate::math::min(1.0, grip.weight) * gate, second: grip.id.clone(), pin: grip.pin, pole, palm: Pose { pos: grip.at, r: grip.rolled(roll) } }
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn segments_closest_distance() {
		assert_eq!(seg_seg([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.5, 1.0, 0.0], [0.5, 2.0, 0.0]), 1.0);
		assert_eq!(seg_seg([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [3.0, 0.0, 0.0]), 1.0);
		assert_eq!(seg_seg([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 3.0, 4.0], [1.0, 3.0, 4.0]), 5.0);
		// crossing
		assert_eq!(seg_seg([-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.5], [0.0, 1.0, 0.5]), 0.5);
	}
}
