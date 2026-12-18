//! qa/com.js: balance measurements on one frame's pose: the mass-weighted centre of mass of the body and the support
//! polygon of the feet on the ground. QA's BALANCE check and observations.balance (style.js) and the BALANCE hint
//! (hints-contact.js) all read them from here.
//!   centre of mass   the segment-mass-weighted average of the segment midpoints (SEGMENT_FRACTIONS); a skeleton
//!                    missing a segment bone falls back to the average of the hips, the spine and the head.
//!   support polygon  the 2D convex hull (x, z) of the sole points of the feet on the ground (ground.js); while the
//!                    hips travel every foot counts (a step is about to land).
//!   margin           how far the centre of mass's ground projection sits inside the polygon (m), < 0 outside it.
use super::ground::ground_sole;
use super::host::*;
use crate::math as jm;

/// Segment mass fractions of total body mass (Dempster, WADC TR 55-159, 1955, as tabulated by Winter): [id, start,
/// end, mass]; each sits at the midpoint of its two joints. They sum to 1.
pub const SEGMENT_FRACTIONS: [(&str, &str, &str, f64); 11] = [
	("pelvis", "Hips", "Spine1", 0.142),
	("torso", "Spine1", "Neck", 0.355),
	("head", "Neck", "Head", 0.081),
	("leftUpperArm", "LeftArm", "LeftForeArm", 0.028),
	("leftForeArmHand", "LeftForeArm", "LeftHand", 0.022),
	("rightUpperArm", "RightArm", "RightForeArm", 0.028),
	("rightForeArmHand", "RightForeArm", "RightHand", 0.022),
	("leftThigh", "LeftUpLeg", "LeftLeg", 0.100),
	("leftShankFoot", "LeftLeg", "LeftFoot", 0.061),
	("rightThigh", "RightUpLeg", "RightLeg", 0.100),
	("rightShankFoot", "RightLeg", "RightFoot", 0.061),
];

/// The joints whose plain average stands in for the centre of mass on a skeleton missing a segment bone.
const TRUNK: [&str; 4] = ["Hips", "Spine1", "Spine2", "Head"];

/// Mass-weighted centre of mass of pose s, or None when sk lacks a segment bone.
pub fn center_of_mass(sk: &Skeleton, s: &Pose) -> Option<V3> {
	let mut c = [0.0; 3];
	let mut total = 0.0;
	for (_, start, end, mass) in SEGMENT_FRACTIONS {
		let a = s.p.get(sk.i(start)?)?;
		let b = s.p.get(sk.i(end)?)?;
		for k in 0..3 {
			c[k] += mass * (a[k] + b[k]) / 2.0;
		}
		total += mass;
	}
	Some([c[0] / total, c[1] / total, c[2] / total])
}

/// centerOfMass, or the average of the hips, the spine and the head where the skeleton cannot give it.
pub fn body_centre(sk: &Skeleton, s: &Pose) -> V3 {
	if let Some(com) = center_of_mass(sk, s) {
		return com;
	}
	let js: Vec<usize> = TRUNK.iter().filter_map(|j| sk.i(j)).collect();
	let n = js.len() as f64;
	let mut out = [0.0; 3];
	for (k, o) in out.iter_mut().enumerate() {
		*o = js.iter().fold(0.0, |acc, j| acc + s.p[*j][k]) / n;
	}
	out
}

fn cross2(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
	(a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

/// The JS sort comparator `a[0] - b[0] || a[1] - b[1]` (a stable sort).
pub fn by_xz(a: &[f64; 2], b: &[f64; 2]) -> std::cmp::Ordering {
	let d = a[0] - b[0];
	let d = if d != 0.0 && !d.is_nan() { d } else { a[1] - b[1] };
	d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
}

/// Convex hull of 2D points [x, z], counter-clockwise in (x, z), collinear points dropped (monotone chain).
pub fn convex_hull(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
	let mut p = points.to_vec();
	p.sort_by(by_xz);
	if p.len() < 3 {
		return p;
	}
	let half = |list: &mut dyn Iterator<Item = [f64; 2]>| {
		let mut h: Vec<[f64; 2]> = Vec::new();
		for q in list {
			while h.len() >= 2 && cross2(h[h.len() - 2], h[h.len() - 1], q) <= 1e-12 {
				h.pop();
			}
			h.push(q);
		}
		h.pop();
		h
	};
	let mut out = half(&mut p.iter().copied());
	out.extend(half(&mut p.iter().rev().copied()));
	out
}

/// Nearest point to c on segment a-b (2D).
fn on_segment(c: [f64; 2], a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
	let d = [b[0] - a[0], b[1] - a[1]];
	let l2 = d[0] * d[0] + d[1] * d[1];
	let t = if l2 > 0.0 { jm::max(0.0, jm::min(1.0, ((c[0] - a[0]) * d[0] + (c[1] - a[1]) * d[1]) / l2)) } else { 0.0 };
	[a[0] + t * d[0], a[1] + t * d[1]]
}

/// Where 2D point c sits against the convex polygon of points: (margin, near). near is the nearest point of the
/// polygon's boundary; margin is the distance to it, > 0 inside, < 0 outside (one or two points have no inside).
pub fn support_margin(c: [f64; 2], points: &[[f64; 2]]) -> (f64, [f64; 2]) {
	let h = convex_hull(points);
	let mut near = h.first().copied().unwrap_or([f64::NAN; 2]);
	let mut best = f64::INFINITY;
	let n = if h.len() > 1 { h.len() } else { 1 };
	for i in 0..n {
		let q = if h.len() > 1 { on_segment(c, h[i], h[(i + 1) % h.len()]) } else { h.first().copied().unwrap_or([f64::NAN; 2]) };
		let d = jm::hypot2(q[0] - c[0], q[1] - c[1]);
		if d < best {
			best = d;
			near = q;
		}
	}
	let inside = h.len() >= 3 && h.iter().enumerate().all(|(i, a)| cross2(*a, h[(i + 1) % h.len()], c) >= 0.0);
	(if inside { best } else { -best }, near)
}

/// balanceAt's answer on a frame with a foot down.
#[derive(Clone, Debug)]
pub struct Balance {
	pub margin: f64,
	pub com: V3,
	pub near: [f64; 2],
	pub feet: Vec<[f64; 2]>,
	pub ground: Vec<f64>,
	pub facing: [f64; 2],
}

/// Balance at frame index i of out: None ("air") with no foot on the ground, else the centre of mass, its margin
/// against the support polygon and the polygon's nearest point.
pub fn balance_at(out: &dyn Out, i: usize) -> Option<Balance> {
	let f = out.frames();
	let sk = out.sk();
	let hips = sk.ix("Hips");
	let p = &f[i].s.p;
	let moving = i > 0 && i < f.len() - 1 && jm::hypot2(f[i + 1].s.p[hips][0] - f[i - 1].s.p[hips][0], f[i + 1].s.p[hips][2] - f[i - 1].s.p[hips][2]) / 2.0 > 0.006;
	let mut feet = Vec::new();
	let mut ground = Vec::new();
	for side in ["Left", "Right"] {
		let sp = ground_sole(out, i, side);
		if !moving && jm::min(sp.get("heel")[1], sp.get("ball")[1]) >= 0.02 {
			continue;
		}
		for key in ["heel", "ball", "tip"] {
			let q = sp.get(key);
			feet.push([q[0], q[2]]);
			ground.push(sp.ground_of(key));
		}
	}
	if feet.is_empty() {
		return None;
	}
	let com = body_centre(sk, &f[i].s);
	let (margin, near) = support_margin([com[0], com[2]], &feet);
	Some(Balance { margin, com, near, feet, ground, facing: facing(p, sk) })
}

/// The body's horizontal forward [x, z] from the hip axis (left hip minus right hip, turned a quarter about up).
fn facing(p: &[V3], sk: &Skeleton) -> [f64; 2] {
	let (l, r) = (sk.ix("LeftUpLeg"), sk.ix("RightUpLeg"));
	let sx = p[l][0] - p[r][0];
	let sz = p[l][2] - p[r][2];
	let h = jm::hypot2(sx, sz);
	let h = if h == 0.0 || h.is_nan() { 1.0 } else { h };
	[-sz / h, sx / h]
}

/// Words for where the centre of mass is off the support polygon: "0.12 m ahead of the feet (toward +Z)".
pub fn offset_words(b: &Balance) -> String {
	let o = [b.com[0] - b.near[0], b.com[2] - b.near[1]];
	let [fx, fz] = b.facing;
	let ahead = o[0] * fx + o[1] * fz;
	let left = o[0] * fz - o[1] * fx;
	let side = if ahead.abs() >= left.abs() {
		if ahead >= 0.0 {
			"ahead of"
		} else {
			"behind"
		}
	} else if left >= 0.0 {
		"left of"
	} else {
		"right of"
	};
	let axis = if o[0].abs() >= o[1].abs() { format!("{}X", if o[0] >= 0.0 { "+" } else { "-" }) } else { format!("{}Z", if o[1] >= 0.0 { "+" } else { "-" }) };
	format!("{} m {side} the feet (toward {axis})", jm::to_fixed(-b.margin, 2))
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn hull_and_margin() {
		let sq = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0], [0.5, 0.5], [0.5, 0.0]];
		assert_eq!(convex_hull(&sq), vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
		let (m, near) = support_margin([0.5, 0.2], &sq);
		assert!((m - 0.2).abs() < 1e-12);
		assert_eq!(near, [0.5, 0.0]);
		let (m, near) = support_margin([2.0, 0.5], &sq);
		assert!((m + 1.0).abs() < 1e-12);
		assert_eq!(near, [1.0, 0.5]);
		let (m, _) = support_margin([0.0, 3.0], &[[0.0, 0.0]]);
		assert_eq!(m, -3.0);
	}
	#[test]
	fn words() {
		let b = Balance { margin: -0.123, com: [0.0, 1.0, 0.2], near: [0.0, 0.077], feet: vec![], ground: vec![], facing: [0.0, 1.0] };
		assert_eq!(offset_words(&b), "0.12 m ahead of the feet (toward +Z)");
	}
}
