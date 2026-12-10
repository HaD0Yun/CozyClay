//! src/motion3/compiler/quat.js: quaternion helpers for the held-object keys and the hand-from-object solve.
//! Quaternions are [x, y, z, w]; a rotation vector is axis * radians.
use super::math::{Q4, V3};
use crate::math as jm;

pub fn qmul(a: Q4, b: Q4) -> Q4 {
	[
		a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
		a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
		a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
		a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
	]
}
pub fn qconj(q: Q4) -> Q4 {
	[-q[0], -q[1], -q[2], q[3]]
}
pub fn qdot(a: Q4, b: Q4) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
}
pub fn qnorm(q: Q4) -> Q4 {
	let l = jm::hypot(&q);
	if l > 1e-12 {
		[q[0] / l, q[1] / l, q[2] / l, q[3] / l]
	} else {
		[0.0, 0.0, 0.0, 1.0]
	}
}

/// Rotation vector of unit q, the short way round (|v| <= pi).
pub fn qlog(q: Q4) -> V3 {
	let sg = if q[3] < 0.0 { -1.0 } else { 1.0 };
	let (x, y, z, w) = (q[0] * sg, q[1] * sg, q[2] * sg, q[3] * sg);
	let s = jm::hypot3(x, y, z);
	if s < 1e-12 {
		return [2.0 * x, 2.0 * y, 2.0 * z];
	}
	let a = 2.0 * jm::atan2(s, w) / s;
	[x * a, y * a, z * a]
}

/// Unit quaternion of rotation vector v.
pub fn qexp(v: V3) -> Q4 {
	let a = jm::hypot3(v[0], v[1], v[2]);
	if a < 1e-12 {
		return qnorm([v[0] / 2.0, v[1] / 2.0, v[2] / 2.0, 1.0]);
	}
	let s = jm::sin(a / 2.0) / a;
	[v[0] * s, v[1] * s, v[2] * s, jm::cos(a / 2.0)]
}

/// Rotate vector v by unit q.
pub fn qrot(q: Q4, v: V3) -> V3 {
	let r = qmul(qmul(q, [v[0], v[1], v[2], 0.0]), qconj(q));
	[r[0], r[1], r[2]]
}

/// The shortest turn taking unit direction a onto unit direction b (half a turn about a normal of a when they are opposite).
pub fn arc_quat(a: V3, b: V3) -> Q4 {
	let w = 1.0 + a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
	if w > 1e-9 {
		return qnorm([a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0], w]);
	}
	let n = if a[0].abs() < 0.9 { [0.0, a[2], -a[1]] } else { [-a[2], 0.0, a[0]] };
	let l = jm::hypot(&n);
	[n[0] / l, n[1] / l, n[2] / l, 0.0]
}

/// The turn by `deg` degrees about unit axis `u` (right-handed).
pub fn axis_quat(u: V3, deg: f64) -> Q4 {
	let h = deg * jm::PI / 360.0;
	let s = jm::sin(h);
	[u[0] * s, u[1] * s, u[2] * s, jm::cos(h)]
}

/// a -> b by t along the short arc (t = 0: a, t = 1: b).
pub fn slerp(a: Q4, b: Q4, t: f64) -> Q4 {
	let v = qlog(qmul(qconj(a), b));
	qmul(a, qexp([v[0] * t, v[1] * t, v[2] * t]))
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn log_exp_and_slerp() {
		let q = axis_quat([0.0, 1.0, 0.0], 90.0);
		let v = qlog(q);
		assert!((v[1] - jm::PI / 2.0).abs() < 1e-12);
		let back = qexp(v);
		for i in 0..4 {
			assert!((back[i] - q[i]).abs() < 1e-12);
		}
		let half = slerp([0.0, 0.0, 0.0, 1.0], q, 0.5);
		let want = axis_quat([0.0, 1.0, 0.0], 45.0);
		for i in 0..4 {
			assert!((half[i] - want[i]).abs() < 1e-12);
		}
		let r = qrot(q, [1.0, 0.0, 0.0]);
		assert!((r[2] + 1.0).abs() < 1e-12);
		let o = arc_quat([1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]);
		assert_eq!(o[3], 0.0);
	}
}
