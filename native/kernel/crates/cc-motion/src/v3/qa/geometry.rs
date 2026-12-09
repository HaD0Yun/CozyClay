//! qa/geometry.js: collision proxies for motion QA: body capsules on Mixamo joints, scene objects as oriented boxes
//! (base pivot = bottom centre, CozyClay convention), the head as the measured ellipsoid.
use super::host::*;
use crate::math as jm;

/// A capsule: [part, from joint, to joint, radius m].
pub type Capsule = (String, String, String, f64);

/// CAPSULES: radii fitted to the X/Y Bot skin; capsules_for scales them to a rig.
pub fn capsules() -> Vec<Capsule> {
	let c = |p: &str, a: &str, b: &str, r: f64| (p.to_string(), a.to_string(), b.to_string(), r);
	let mut out = vec![
		c("torso_lo", "Spine", "Spine2", 0.12),
		c("torso_hi", "Spine2", "Neck", 0.105),
		c("hips", "LeftUpLeg", "RightUpLeg", 0.095),
		c("neck", "Neck", "Head", 0.055),
	];
	for s in ["Left", "Right"] {
		let k = if s == "Left" { "l" } else { "r" };
		out.push(c(&format!("thigh_{k}"), &format!("{s}UpLeg"), &format!("{s}Leg"), 0.07));
		out.push(c(&format!("shin_{k}"), &format!("{s}Leg"), &format!("{s}Foot"), 0.05));
		out.push(c(&format!("uarm_{k}"), &format!("{s}Arm"), &format!("{s}ForeArm"), 0.042));
		out.push(c(&format!("farm_{k}"), &format!("{s}ForeArm"), &format!("{s}Hand"), 0.033));
		out.push(c(&format!("hand_{k}"), &format!("{s}Hand"), &format!("{s}HandMiddle3"), 0.022));
	}
	out
}

/// CAPSULES on rig sk: the radii times its girth (rigScale "girth"); CAPSULES itself on the X/Y Bot.
pub fn capsules_for(sk: &Skeleton) -> Vec<Capsule> {
	let g = rig_scale(sk, "girth");
	let all = capsules();
	if g == 1.0 {
		return all;
	}
	all.into_iter().map(|(p, a, b, r)| (p, a, b, r * g)).collect()
}

/// SELF's leg limit (m) on rig sk for `subject` ("thighs overlap": UpLeg-Leg, else "shins touch": Leg-Foot), scaled by
/// the rig's hip width (rigScale "hips").
pub fn leg_gap(sk: &Skeleton, subject: &str) -> f64 {
	(if subject == "thighs overlap" { 0.135 } else { 0.1 }) * rig_scale(sk, "hips")
}

/// segPoints(a, b, n = 9).
pub fn seg_points(a: V3, b: V3, n: usize) -> Vec<V3> {
	(0..n).map(|i| add(a, scale(sub(b, a), i as f64 / (n - 1) as f64))).collect()
}

/// A phalanx's skin radius (m) and how far the skin ends past the fingertip joint; both scale with the rig's hand.
const PHALANX: f64 = 0.009;
const TIP_PAST: f64 = 0.002;
const FINGER_NAMES: [&str; 5] = ["Thumb", "Index", "Middle", "Ring", "Pinky"];

/// The fingers of hand `side` at state s as capsules [part, a, b, radius]: each phalanx from its joint to the next,
/// part "fingers_<k>"; the last phalanx stops TIP_PAST past the tip joint. [] for a rig without finger joints.
pub fn finger_capsules(sk: &Skeleton, s: &Pose, side: &str) -> Vec<(String, V3, V3, f64)> {
	let mut out = Vec::new();
	let part = format!("fingers_{}", if side == "Left" { "l" } else { "r" });
	let k = rig_scale(sk, "hand");
	let (r, past) = (PHALANX * k, TIP_PAST * k);
	for f in FINGER_NAMES {
		let j: Vec<Option<usize>> = (1..=4).map(|i| sk.i(&format!("{side}Hand{f}{i}"))).collect();
		if j.iter().any(|x| x.is_none()) {
			return Vec::new();
		}
		let j: Vec<usize> = j.into_iter().flatten().collect();
		for i in 0..3 {
			let a = s.p[j[i]];
			let tip = s.p[j[i + 1]];
			let ab = sub(tip, a);
			let l = len(ab);
			let b = if i == 2 && l > 1e-9 { sub(tip, scale(ab, jm::min(0.9, (r - past) / l))) } else { tip };
			out.push((part.clone(), a, b, r));
		}
	}
	out
}

/// Signed distance from p to a box (negative inside).
pub fn sd_box(p: V3, b: &ObjBox) -> f64 {
	let half = b.h();
	let q = apply(&t(&b.r), sub(p, b.pos));
	let c = [0.0, half[1], 0.0];
	let d = [(q[0] - c[0]).abs() - half[0], (q[1] - c[1]).abs() - half[1], (q[2] - c[2]).abs() - half[2]];
	let outside = len([jm::max(d[0], 0.0), jm::max(d[1], 0.0), jm::max(d[2], 0.0)]);
	outside + jm::min(jm::max_of(&d), 0.0)
}

/// segDist(p1, q1, p2, q2): the least distance from 9 points along p1-q1 to segment p2-q2.
pub fn seg_dist(p1: V3, q1: V3, p2: V3, q2: V3) -> f64 {
	let mut best = f64::INFINITY;
	let d2 = sub(q2, p2);
	let dd = dot(d2, d2);
	for a in seg_points(p1, q1, 9) {
		let u = if dd < 1e-12 { 0.0 } else { clamp(dot(sub(a, p2), d2) / dd, 0.0, 1.0) };
		best = jm::min(best, len(sub(a, add(p2, scale(d2, u)))));
	}
	best
}

/// Depth (m) of point p inside the head ellipsoid, negative when outside.
pub fn head_depth(sk: &Skeleton, s: &Pose, p: V3) -> f64 {
	let head = sk.ix("Head");
	let c = bone_point(s, head, sk.landmarks.head_centre);
	let q = apply(&t(&s.r[head]), sub(p, c));
	let r = sk.landmarks.head_radii;
	let v = len([q[0] / r[0], q[1] / r[1], q[2] / r[2]]);
	(1.0 - v) * jm::min_of(&r)
}

/// The rig's standing ankle height (m).
pub fn ankle_y(sk: &Skeleton) -> f64 {
	jm::round(sk.rest_world_pos[sk.ix("LeftFoot")][1] * 1000.0) / 1000.0
}

/// A point `drop` m straight below bone b's joint at bind, carried by b (the joint itself when 0 or none).
fn below(sk: &Skeleton, s: &Pose, b: usize, drop: Option<f64>) -> V3 {
	match drop {
		Some(d) if d != 0.0 && !d.is_nan() => bone_point(s, b, apply(&t(&sk.rest_world_rot[b]), [0.0, -d, 0.0])),
		_ => s.p[b],
	}
}

/// Sole points carried by a foot: heel, ball, tip.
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
	pub fn set(&mut self, key: &str, v: V3) {
		match key {
			"heel" => self.heel = v,
			"ball" => self.ball = v,
			_ => self.tip = v,
		}
	}
}

/// Sole points carried by a foot, on the skin's sole: heel 4.5 cm behind and 0.5 cm above the bottom of the ankle at
/// bind (the rig's sole heel [back, up]); ball under the ToeBase joint at the toe pad; tip at the front edge.
pub fn sole_points(sk: &Skeleton, s: &Pose, side: &str) -> Sole {
	let p = &sk.rest_world_pos;
	let foot = sk.ix(&format!("{side}Foot"));
	let toe = sk.ix(&format!("{side}ToeBase"));
	let toe_end = sk.i(&format!("{side}Toe_End")).unwrap_or(toe);
	let [back, up] = sole_heel(sk);
	let heel_rest = [p[foot][0], up, p[foot][2] - back];
	let heel_local = apply(&t(&sk.rest_world_rot[foot]), sub(heel_rest, p[foot]));
	Sole { heel: bone_point(s, foot, heel_local), ball: below(sk, s, toe, sk.landmarks.sole_ball), tip: below(sk, s, toe_end, sk.landmarks.sole_tip) }
}

/// Outward unit normal of a box at p (the nearest face from inside, the closest direction from outside).
pub fn box_normal(p: V3, b: &ObjBox) -> V3 {
	let half = b.h();
	let mut q = apply(&t(&b.r), sub(p, b.pos));
	q[1] -= half[1];
	let d = [q[0].abs() - half[0], q[1].abs() - half[1], q[2].abs() - half[2]];
	let mut n;
	let most = jm::max_of(&d);
	if most < 0.0 {
		let i = d.iter().position(|v| *v == most).unwrap_or(0);
		n = [0.0, 0.0, 0.0];
		let sg = jm::sign(q[i]);
		n[i] = if sg == 0.0 || sg.is_nan() { 1.0 } else { sg };
	} else {
		n = [0.0; 3];
		for i in 0..3 {
			n[i] = if d[i] > 0.0 { jm::sign(q[i]) * d[i] } else { 0.0 };
		}
	}
	let l = len(n);
	apply(&b.r, if l > 1e-12 { scale(n, 1.0 / l) } else { [0.0, 1.0, 0.0] })
}

#[cfg(test)]
pub(crate) mod tests {
	use super::*;

	pub fn ident() -> M3 {
		[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
	}
	pub fn cube(pos: V3, half: V3) -> ObjBox {
		ObjBox { pos, r: ident(), half: Some(half), ignore: false }
	}

	#[test]
	fn box_distance_and_normal() {
		let b = cube([0.0, 0.0, 0.0], [0.5, 0.5, 0.5]);
		assert!((sd_box([0.0, 0.5, 0.0], &b) + 0.5).abs() < 1e-12);
		assert!((sd_box([2.0, 0.5, 0.0], &b) - 1.5).abs() < 1e-12);
		assert!((sd_box([1.5, 2.0, 0.0], &b) - 2f64.sqrt()).abs() < 1e-12);
		assert_eq!(box_normal([0.0, 0.9, 0.0], &b), [0.0, 1.0, 0.0]);
		assert_eq!(box_normal([-2.0, 0.5, 0.0], &b), [-1.0, 0.0, 0.0]);
		// the centre: every face as near, the first (x), sign 0 -> +1
		assert_eq!(box_normal([0.0, 0.5, 0.0], &b), [1.0, 0.0, 0.0]);
	}

	#[test]
	fn segments() {
		let pts = seg_points([0.0; 3], [1.0, 0.0, 0.0], 3);
		assert_eq!(pts, vec![[0.0; 3], [0.5, 0.0, 0.0], [1.0, 0.0, 0.0]]);
		let d = seg_dist([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.5, 1.0, -1.0], [0.5, 1.0, 1.0]);
		assert!((d - 1.0).abs() < 1e-12);
	}

	#[test]
	fn capsule_table() {
		let caps = capsules();
		assert_eq!(caps.len(), 14);
		assert_eq!(caps[4], ("thigh_l".to_string(), "LeftUpLeg".to_string(), "LeftLeg".to_string(), 0.07));
		assert_eq!(caps[13].0, "hand_r");
	}
}
