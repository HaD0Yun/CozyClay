//! src/motion3/compiler/quat.js: quaternion helpers, three.js order [x, y, z, w]; a rotation vector is axis * radians.
use super::math::{Q4 as Q, V as V3};
use cc_doc::math as m;

pub fn qmul(a: Q, b: Q) -> Q {
	[
		a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
		a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
		a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
		a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
	]
}
pub fn qconj(q: Q) -> Q {
	[-q[0], -q[1], -q[2], q[3]]
}
pub fn qdot(a: Q, b: Q) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
}
pub fn qnorm(q: Q) -> Q {
	let l = m::hypot_of(&q);
	if l > 1e-12 {
		[q[0] / l, q[1] / l, q[2] / l, q[3] / l]
	} else {
		[0.0, 0.0, 0.0, 1.0]
	}
}

/// Rotation vector of unit q, the short way round (|v| <= pi).
pub fn qlog(q: Q) -> V3 {
	let sg = if q[3] < 0.0 { -1.0 } else { 1.0 };
	let (x, y, z, w) = (q[0] * sg, q[1] * sg, q[2] * sg, q[3] * sg);
	let s = m::hypot3(x, y, z);
	if s < 1e-12 {
		return [2.0 * x, 2.0 * y, 2.0 * z];
	}
	let a = 2.0 * m::atan2(s, w) / s;
	[x * a, y * a, z * a]
}

/// Unit quaternion of rotation vector v.
pub fn qexp(v: V3) -> Q {
	let a = m::hypot3(v[0], v[1], v[2]);
	if a < 1e-12 {
		return qnorm([v[0] / 2.0, v[1] / 2.0, v[2] / 2.0, 1.0]);
	}
	let s = m::sin(a / 2.0) / a;
	[v[0] * s, v[1] * s, v[2] * s, m::cos(a / 2.0)]
}

/// Rotate vector v by unit q.
pub fn qrot(q: Q, v: V3) -> V3 {
	let r = qmul(qmul(q, [v[0], v[1], v[2], 0.0]), qconj(q));
	[r[0], r[1], r[2]]
}

/// The shortest turn taking unit direction a onto unit direction b (half a turn about a normal of a when opposite).
pub fn arc_quat(a: V3, b: V3) -> Q {
	let w = 1.0 + a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
	if w > 1e-9 {
		return qnorm([a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0], w]);
	}
	let n = if a[0].abs() < 0.9 { [0.0, a[2], -a[1]] } else { [-a[2], 0.0, a[0]] };
	let l = m::hypot_of(&n);
	[n[0] / l, n[1] / l, n[2] / l, 0.0]
}

/// The turn by `deg` degrees about unit axis `u` (right-handed).
pub fn axis_quat(u: V3, deg: f64) -> Q {
	let h = deg * m::PI / 360.0;
	let s = m::sin(h);
	[u[0] * s, u[1] * s, u[2] * s, m::cos(h)]
}

/// a -> b by t along the short arc (t = 0: a, t = 1: b).
pub fn slerp(a: Q, b: Q, t: f64) -> Q {
	let v = qlog(qmul(qconj(a), b));
	qmul(a, qexp([v[0] * t, v[1] * t, v[2] * t]))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn turns_as_the_js() {
		let q = axis_quat([0.0, 1.0, 0.0], 90.0);
		let v = qrot(q, [1.0, 0.0, 0.0]);
		assert!((v[2] + 1.0).abs() < 1e-12 && v[0].abs() < 1e-12);
		let back = qexp(qlog(q));
		assert!(qdot(back, q) > 1.0 - 1e-12);
		assert_eq!(arc_quat([1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]), [0.0, 0.0, 1.0, 0.0]);
		let h = slerp([0.0, 0.0, 0.0, 1.0], q, 0.5);
		assert!((h[1] - m::sin(m::PI / 8.0)).abs() < 1e-12);
	}
}
