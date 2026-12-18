//! qa/inertia.js. Whole-body angular momentum about the centre of mass, for the flight checks (qa/flight-checks.js SPIN)
//! and the spin fix (fix/spin.js). The segments, their masses and their centres are com.js SEGMENT_FRACTIONS (one COM
//! model); this file adds each segment's own moment of inertia beside it.
//!   inertia    each segment is a body symmetric about its long axis (the line from its start joint to its end joint):
//!              I = m l^2 [kt^2 (1 - u u^T) + kl^2 u u^T], u the axis, l the rig's own segment length (rest pose), kt
//!              the transverse radius of gyration (the mean of the sagittal and the transverse one) and kl the
//!              longitudinal one, both as fractions of l. The radii are de Leva (1996), "Adjustments to
//!              Zatsiorsky-Seluyanov's segment inertia parameters", J. Biomech. 29(9):1223-1230, Table 4 (males): head
//!              30.3/31.5/26.1 %, upper and middle trunk (thorax) 50.5/32.0/46.5 and 48.2/38.3/46.8 % of their own
//!              lengths, which the whole trunk's 32.8/30.6/16.9 % gives over the rig's Spine1-Neck length, lower trunk
//!              (pelvis) 61.5/55.1/58.7 %, upper arm 28.5/26.9/15.8 %, forearm 27.6/26.5/12.1 %, thigh 32.9/32.9/14.9 %,
//!              shank 25.5/24.9/10.3 %. The hand rides on the forearm and the foot on the shank (com.js), so those
//!              segments take the forearm's and the shank's radii.
//!   momentum   L = sum_i [ m_i (r_i - c) x (v_i - v_c) + I_i w_i ] about the centre of mass c, with central finite
//!              differences at the take's fps (r_i the segment's centre, v its velocity, w_i the angular velocity of its
//!              start bone's world turn, s.R). BODY_MASS kg (the physics bench's body, DEF.bodyMass) scales it.
//! Pure: frames in, numbers out. (The JS keeps each rig's segments in a WeakMap; they are made again per call here:
//! the same numbers.)
use super::seam_b::{cm, Frame, Pose, Sk, M3, V3};
use crate::math as jm;

/// kg: the body the momentum is measured for (a 70 kg adult).
const BODY_MASS: f64 = 70.0;

/// de Leva (1996) radii of gyration [transverse, longitudinal] as fractions of the segment's length, by
/// SEGMENT_FRACTIONS id.
fn gyration(id: &str) -> [f64; 2] {
	match id {
		"pelvis" => [(0.615 + 0.551) / 2.0, 0.587],
		"torso" => [(0.328 + 0.306) / 2.0, 0.169],
		"head" => [(0.303 + 0.315) / 2.0, 0.261],
		"leftUpperArm" | "rightUpperArm" => [(0.285 + 0.269) / 2.0, 0.158],
		"leftForeArmHand" | "rightForeArmHand" => [(0.276 + 0.265) / 2.0, 0.121],
		"leftThigh" | "rightThigh" => [0.329, 0.149],
		"leftShankFoot" | "rightShankFoot" => [(0.255 + 0.249) / 2.0, 0.103],
		_ => [f64::NAN, f64::NAN],
	}
}

struct Seg {
	a: usize,
	b: usize,
	m: f64,
	kt2: f64,
	kl2: f64,
}

/// The segments of skeleton sk: { a, b (joint indexes), m (kg), kt2, kl2 (m^2: (k l)^2) } | None when sk lacks a bone.
fn segments_of(sk: &dyn Sk) -> Option<Vec<Seg>> {
	let fr = sk.segment_fractions();
	if !fr.iter().all(|(_, s, e, _)| sk.index(s).is_some() && sk.index(e).is_some()) {
		return None;
	}
	Some(fr.iter().map(|(id, s, e, mass)| {
		let (a, b) = (sk.index(s).unwrap(), sk.index(e).unwrap());
		let l = cm::len(cm::sub(sk.rest_world_pos(b), sk.rest_world_pos(a)));
		let [kt, kl] = gyration(id);
		Seg { a, b, m: mass * BODY_MASS, kt2: (kt * l) * (kt * l), kl2: (kl * l) * (kl * l) }
	}).collect())
}

/// The rotation vector (axis * angle, rad) of rotation matrix D.
pub fn rotation_vector(d: M3) -> V3 {
	let v = [d[2][1] - d[1][2], d[0][2] - d[2][0], d[1][0] - d[0][1]];
	let s = cm::len(v) / 2.0;
	let c = (d[0][0] + d[1][1] + d[2][2] - 1.0) / 2.0;
	let th = jm::atan2(s, jm::max(-1.0, jm::min(1.0, c)));
	if s < 1e-12 {
		cm::scale(v, 0.5)
	} else {
		cm::scale(v, th / (2.0 * s))
	}
}

fn centre(s: &Pose, g: &Seg) -> V3 {
	cm::scale(cm::add(s.p[g.a], s.p[g.b]), 0.5)
}

/// Inertia tensor (kg m^2) of segment g at pose s about its own centre: m [kt^2 (1 - u u^T) + kl^2 u u^T].
fn seg_inertia(s: &Pose, g: &Seg) -> M3 {
	let d = cm::sub(s.p[g.b], s.p[g.a]);
	let l0 = cm::len(d);
	let l = if l0 == 0.0 || l0.is_nan() { 1.0 } else { l0 };
	let u = cm::scale(d, 1.0 / l);
	let mut j = [[0.0; 3]; 3];
	for i in 0..3 {
		for k in 0..3 {
			j[i][k] = g.m * (g.kt2 * ((if i == k { 1.0 } else { 0.0 }) - u[i] * u[k]) + g.kl2 * u[i] * u[k]);
		}
	}
	j
}

/// Centre of mass (m) of pose s by the segments' masses (the same point as com.js centerOfMass).
fn com_of(segs: &[Seg], s: &Pose) -> V3 {
	cm::scale(segs.iter().fold([0.0, 0.0, 0.0], |acc, g| cm::add(acc, cm::scale(centre(s, g), g.m))), 1.0 / BODY_MASS)
}

/// The body's momentum at a pose: L (kg m^2/s, about the centre of mass), J (the whole-body inertia tensor about it,
/// kg m^2), c (m).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Momentum {
	pub l: V3,
	pub j: M3,
	pub c: V3,
}

/// The body's momentum at pose `s` between the poses `before` and `after` (dt s apart in all: two frames for a central
/// difference), or None when sk lacks a segment bone.
fn momentum_at(sk: &dyn Sk, before: &Pose, s: &Pose, after: &Pose, dt: f64) -> Option<Momentum> {
	let segs = segments_of(sk)?;
	let c = com_of(&segs, s);
	let vc = cm::scale(cm::sub(com_of(&segs, after), com_of(&segs, before)), 1.0 / dt);
	let mut l = [0.0, 0.0, 0.0];
	let mut j = [[0.0; 3]; 3];
	for g in &segs {
		let r = cm::sub(centre(s, g), c);
		let v = cm::sub(cm::scale(cm::sub(centre(after, g), centre(before, g)), 1.0 / dt), vc);
		let w = cm::scale(rotation_vector(cm::mul(after.r[g.a], cm::T(before.r[g.a]))), 1.0 / dt);
		let jg = seg_inertia(s, g);
		let rr = cm::dot(r, r);
		l = cm::add(cm::add(l, cm::scale(cm::cross(r, v), g.m)), [cm::dot(jg[0], w), cm::dot(jg[1], w), cm::dot(jg[2], w)]);
		for i in 0..3 {
			for k in 0..3 {
				j[i][k] += jg[i][k] + g.m * ((if i == k { rr } else { 0.0 }) - r[i] * r[k]);
			}
		}
	}
	Some(Momentum { l, j, c })
}

/// momentumAt for frame index f of frames F (central difference at fps), or None at either end of the take.
pub fn momentum_of(sk: &dyn Sk, frames: &[Frame], f: i64, fps: f64) -> Option<Momentum> {
	if f < 1 || f > frames.len() as i64 - 2 {
		return None;
	}
	let f = f as usize;
	momentum_at(sk, &frames[f - 1].s, &frames[f].s, &frames[f + 1].s, 2.0 / fps)
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn rotation_vectors() {
		// a quarter turn about y
		let r = cm::ry(90.0);
		let v = rotation_vector(r);
		assert!(v[0].abs() < 1e-12 && (v[1] - std::f64::consts::FRAC_PI_2).abs() < 1e-12 && v[2].abs() < 1e-12);
		assert_eq!(rotation_vector([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]), [0.0, 0.0, 0.0]);
	}
}
