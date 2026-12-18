//! src/motion3/compiler/wrist-clamp.js: the wrist an elbow turn leaves. A wrist the turn takes past its limits stops
//! there and the hand turns on with the elbow for the rest; a wrist left within its limits is not touched.
use super::arm_orient::{wrist_need, Turns, WRIST_LIMITS};
use super::limbs::palm_axes;
use super::math::{add, apply, axis_rot, mul, norm, scale, sub, t};
use super::skeleton::{rotate_subtree, Skeleton, State};
use crate::math as jm;

pub fn clamp_to(v: f64, [lo, hi]: [f64; 2]) -> f64 {
	jm::min(hi, jm::max(lo, v))
}

/// clampWrist(sk, s, side): the hand of `side` turned back within WRIST_LIMITS on its forearm (the hand alone: the
/// forearm bone keeps its turn). Returns (need, got) in degrees when it turned the hand, None when it was within them.
pub fn clamp_wrist(sk: &Skeleton, s: &mut State, side: &str) -> Option<(Turns, Turns)> {
	let h = sk.i(&format!("{side}Hand"));
	let fa = sk.i(&format!("{side}ForeArm"));
	let rw = &sk.rest_world_rot;
	let ax_t = norm(sub(s.p[h], s.p[fa]));
	let neutral = mul(&s.r[fa], &mul(&t(&rw[fa]), &rw[h]));
	let need = wrist_need(&neutral, &s.r[h], ax_t, apply(&mul(&neutral, &t(&s.r[h])), palm_axes(sk, s, side).l));
	let got = Turns { twist: clamp_to(need.twist, WRIST_LIMITS.twist), flex: clamp_to(need.flex, WRIST_LIMITS.flex), dev: clamp_to(need.dev, WRIST_LIMITS.dev) };
	if (need.twist - got.twist).abs() < 1e-6 && (need.flex - got.flex).abs() < 1e-6 && (need.dev - got.dev).abs() < 1e-6 {
		return None;
	}
	let want = mul(&mul(&axis_rot(add(scale(need.ax_f, got.flex), scale(need.ax_d, got.dev)), jm::hypot2(got.flex, got.dev)), &axis_rot(ax_t, got.twist)), &neutral);
	let ph = s.p[h];
	let turn = mul(&want, &t(&s.r[h]));
	rotate_subtree(sk, s, h, ph, &turn);
	Some((need.into(), got))
}

#[cfg(test)]
mod tests {
	use super::super::skeleton::{rest_state, x_bot};
	use super::*;
	#[test]
	fn clamps_only_past_limits() {
		assert_eq!(clamp_to(100.0, [-85.0, 85.0]), 85.0);
		let sk = x_bot();
		let mut s = rest_state(sk);
		assert!(clamp_wrist(sk, &mut s, "Right").is_none());
		let h = sk.i("RightHand");
		let fa = sk.i("RightForeArm");
		let ax = sub(s.p[h], s.p[fa]);
		let ph = s.p[h];
		rotate_subtree(sk, &mut s, h, ph, &axis_rot(ax, 120.0));
		let (need, got) = clamp_wrist(sk, &mut s, "Right").unwrap();
		assert!((need.twist.abs() - 120.0).abs() < 1e-6);
		assert_eq!(got.twist.abs(), 85.0);
		assert!(clamp_wrist(sk, &mut s, "Right").is_none());
	}
}
