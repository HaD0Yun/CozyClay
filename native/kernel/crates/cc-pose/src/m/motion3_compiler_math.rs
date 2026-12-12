//! Port of `src/motion3/compiler/math.js` (72 lines at 7ce50923), lane pose-rig: the motion3 compiler's small vector,
//! 3x3 and quaternion helpers. Vectors are [x, y, z]; matrices are row arrays [[..], [..], [..]] acting on column
//! vectors (R v); quaternions are three.js order [x, y, z, w].
//!
//! The typed functions are in `r3` (what Rust callers use); the functions at the top keep the stubs' signatures (the
//! calls across lanes, PORT-pose.md) and take and give the JS values (`TVal`) the trace check runs on. Transcendentals
//! through `cc_doc::math` (the workspace's libm); `Math.hypot` of three terms is `cc_doc::math::hypot3`.
use crate::trace::{self, Call, Res, TVal};

pub mod r3 {
	use cc_doc::math as m;

	pub type V = [f64; 3];
	pub type M3 = [[f64; 3]; 3];
	pub type Q4 = [f64; 4];

	/// JS `Math.min` / `Math.max`: a NaN on either side gives NaN.
	pub fn js_min(a: f64, b: f64) -> f64 {
		if a.is_nan() || b.is_nan() {
			f64::NAN
		} else if a < b || (a == b && a.is_sign_negative()) {
			a
		} else {
			b
		}
	}
	pub fn js_max(a: f64, b: f64) -> f64 {
		if a.is_nan() || b.is_nan() {
			f64::NAN
		} else if a > b || (a == b && b.is_sign_negative()) {
			a
		} else {
			b
		}
	}

	pub fn add(a: V, b: V) -> V {
		[a[0] + b[0], a[1] + b[1], a[2] + b[2]]
	}
	pub fn sub(a: V, b: V) -> V {
		[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
	}
	pub fn scale(a: V, s: f64) -> V {
		[a[0] * s, a[1] * s, a[2] * s]
	}
	pub fn dot(a: V, b: V) -> f64 {
		a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
	}
	pub fn cross(a: V, b: V) -> V {
		[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
	}
	/// `Math.hypot(a[0], a[1], a[2])`.
	pub fn len(a: V) -> f64 {
		m::hypot3(a[0], a[1], a[2])
	}
	pub fn dist(a: V, b: V) -> f64 {
		len(sub(a, b))
	}
	pub fn norm(a: V) -> V {
		let l = len(a);
		if l > 1e-12 {
			[a[0] / l, a[1] / l, a[2] / l]
		} else {
			[0.0, 0.0, 0.0]
		}
	}
	/// `Math.min(hi, Math.max(lo, x))`.
	pub fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
		js_min(hi, js_max(lo, x))
	}
	fn rad(d: f64) -> f64 {
		d * m::PI / 180.0
	}
	fn deg(r: f64) -> f64 {
		r * 180.0 / m::PI
	}
	pub fn i3() -> M3 {
		[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
	}
	pub fn mul(a: &M3, b: &M3) -> M3 {
		let mut c = [[0.0; 3]; 3];
		for i in 0..3 {
			for j in 0..3 {
				c[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
			}
		}
		c
	}
	pub fn apply(r: &M3, v: V) -> V {
		[r[0][0] * v[0] + r[0][1] * v[1] + r[0][2] * v[2], r[1][0] * v[0] + r[1][1] * v[1] + r[1][2] * v[2], r[2][0] * v[0] + r[2][1] * v[1] + r[2][2] * v[2]]
	}
	/// `T`: the transpose.
	pub fn t(r: &M3) -> M3 {
		[[r[0][0], r[1][0], r[2][0]], [r[0][1], r[1][1], r[2][1]], [r[0][2], r[1][2], r[2][2]]]
	}
	fn cols(a: V, b: V, c: V) -> M3 {
		[[a[0], b[0], c[0]], [a[1], b[1], c[1]], [a[2], b[2], c[2]]]
	}
	pub fn rx(d: f64) -> M3 {
		let t = rad(d);
		let (c, s) = (m::cos(t), m::sin(t));
		[[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
	}
	pub fn ry(d: f64) -> M3 {
		let t = rad(d);
		let (c, s) = (m::cos(t), m::sin(t));
		[[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
	}
	pub fn rz(d: f64) -> M3 {
		let t = rad(d);
		let (c, s) = (m::cos(t), m::sin(t));
		[[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
	}
	/// Rotation by `d` degrees about the unit-normalised axis `ax` (Rodrigues).
	pub fn axis_rot(ax: V, d: f64) -> M3 {
		let [x, y, z] = norm(ax);
		let t = rad(d);
		let (c, s) = (m::cos(t), m::sin(t));
		let k = 1.0 - c;
		[[c + x * x * k, x * y * k - z * s, x * z * k + y * s], [y * x * k + z * s, c + y * y * k, y * z * k - x * s], [z * x * k - y * s, z * y * k + x * s, c + z * z * k]]
	}
	/// The orthonormal frame whose first column is d and second lies toward p.
	fn frame(d: V, p: V) -> M3 {
		let a = norm(d);
		let mut b = sub(p, scale(a, dot(p, a)));
		if len(b) < 1e-9 {
			b = sub([0.0, 1.0, 0.0], scale(a, a[1]));
			if len(b) < 1e-9 {
				b = sub([1.0, 0.0, 0.0], scale(a, a[0]));
			}
		}
		let b = norm(b);
		cols(a, b, cross(a, b))
	}
	/// The rotation taking frame (d0, p0) onto frame (d1, p1).
	pub fn align(d0: V, p0: V, d1: V, p1: V) -> M3 {
		mul(&frame(d1, p1), &t(&frame(d0, p0)))
	}
	pub fn quat_from_mat(r: &M3) -> Q4 {
		let (m00, m11, m22) = (r[0][0], r[1][1], r[2][2]);
		let tr = m00 + m11 + m22;
		let (x, y, z, w);
		if tr > 0.0 {
			let s = 0.5 / m::sqrt(tr + 1.0);
			w = 0.25 / s;
			x = (r[2][1] - r[1][2]) * s;
			y = (r[0][2] - r[2][0]) * s;
			z = (r[1][0] - r[0][1]) * s;
		} else if m00 > m11 && m00 > m22 {
			let s = 2.0 * m::sqrt(1.0 + m00 - m11 - m22);
			w = (r[2][1] - r[1][2]) / s;
			x = 0.25 * s;
			y = (r[0][1] + r[1][0]) / s;
			z = (r[0][2] + r[2][0]) / s;
		} else if m11 > m22 {
			let s = 2.0 * m::sqrt(1.0 + m11 - m00 - m22);
			w = (r[0][2] - r[2][0]) / s;
			x = (r[0][1] + r[1][0]) / s;
			y = 0.25 * s;
			z = (r[1][2] + r[2][1]) / s;
		} else {
			let s = 2.0 * m::sqrt(1.0 + m22 - m00 - m11);
			w = (r[1][0] - r[0][1]) / s;
			x = (r[0][2] + r[2][0]) / s;
			y = (r[1][2] + r[2][1]) / s;
			z = 0.25 * s;
		}
		// Math.hypot of four terms
		let l = m::hypot(m::hypot3(x, y, z), w);
		[x / l, y / l, z / l, w / l]
	}
	pub fn mat_from_quat(q: Q4) -> M3 {
		let [x, y, z, w] = q;
		[
			[1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
			[2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
			[2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
		]
	}
	/// The angle in degrees between two directions (`Math.acos` as atan2 of the sine and the cosine).
	pub fn angle(a: V, b: V) -> f64 {
		let c = clamp(dot(norm(a), norm(b)), -1.0, 1.0);
		deg(m::atan2(m::sqrt((1.0 - c) * (1.0 + c)), c))
	}
}

use r3::{M3, Q4, V};

// ---- JS values in and out (the trace check, and callers that still hold JS values) ----

/// A JS number array as a vector (missing entries NaN).
pub fn v_of(a: &TVal) -> V {
	[a.at(0).num(), a.at(1).num(), a.at(2).num()]
}
pub fn q_of(a: &TVal) -> Q4 {
	[a.at(0).num(), a.at(1).num(), a.at(2).num(), a.at(3).num()]
}
pub fn m3_of(a: &TVal) -> M3 {
	[v_of(a.at(0)), v_of(a.at(1)), v_of(a.at(2))]
}
pub fn v_tval(v: V) -> TVal {
	TVal::Arr(v.iter().map(|x| TVal::Num(*x)).collect())
}
pub fn q_tval(q: Q4) -> TVal {
	TVal::Arr(q.iter().map(|x| TVal::Num(*x)).collect())
}
pub fn m3_tval(r: &M3) -> TVal {
	TVal::Arr(r.iter().map(|row| v_tval(*row)).collect())
}

/// `norm` (motion3/compiler/math.js).
pub fn norm(a: &TVal) -> TVal {
	v_tval(r3::norm(v_of(a)))
}
/// `mul`.
pub fn mul(a: &TVal, b: &TVal) -> TVal {
	m3_tval(&r3::mul(&m3_of(a), &m3_of(b)))
}
/// `rx`.
pub fn rx(d: f64) -> TVal {
	m3_tval(&r3::rx(d))
}
/// `ry`.
pub fn ry(d: f64) -> TVal {
	m3_tval(&r3::ry(d))
}
/// `rz`.
pub fn rz(d: f64) -> TVal {
	m3_tval(&r3::rz(d))
}
/// `axisRot`.
pub fn axis_rot(ax: &TVal, d: f64) -> TVal {
	m3_tval(&r3::axis_rot(v_of(ax), d))
}
/// `quatFromMat`.
pub fn quat_from_mat(r: &TVal) -> TVal {
	q_tval(r3::quat_from_mat(&m3_of(r)))
}
/// `matFromQuat`.
pub fn mat_from_quat(arg0: &TVal) -> TVal {
	m3_tval(&r3::mat_from_quat(q_of(arg0)))
}
/// `add`.
pub fn add(a: &TVal, b: &TVal) -> TVal {
	v_tval(r3::add(v_of(a), v_of(b)))
}
/// `sub`.
pub fn sub(a: &TVal, b: &TVal) -> TVal {
	v_tval(r3::sub(v_of(a), v_of(b)))
}
/// `scale`.
pub fn scale(a: &TVal, s: f64) -> TVal {
	v_tval(r3::scale(v_of(a), s))
}
/// `dot`.
pub fn dot(a: &TVal, b: &TVal) -> f64 {
	r3::dot(v_of(a), v_of(b))
}
/// `cross`.
pub fn cross(a: &TVal, b: &TVal) -> TVal {
	v_tval(r3::cross(v_of(a), v_of(b)))
}
/// `len`.
pub fn len(a: &TVal) -> f64 {
	r3::len(v_of(a))
}
/// `dist`. Not traced (no run reached it): checked by a unit test from the JS.
pub fn dist(a: &TVal, b: &TVal) -> TVal {
	TVal::Num(r3::dist(v_of(a), v_of(b)))
}
/// `clamp`.
pub fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
	r3::clamp(x, lo, hi)
}
/// `I3`. Not traced.
pub fn i3() -> TVal {
	m3_tval(&r3::i3())
}
/// `apply`.
pub fn apply(r: &TVal, v: &TVal) -> TVal {
	v_tval(r3::apply(&m3_of(r), v_of(v)))
}
/// `T`. Not traced.
pub fn t(r: &TVal) -> TVal {
	m3_tval(&r3::t(&m3_of(r)))
}
/// `align`. Not traced.
pub fn align(d0: &TVal, p0: &TVal, d1: &TVal, p1: &TVal) -> TVal {
	m3_tval(&r3::align(v_of(d0), v_of(p0), v_of(d1), v_of(p1)))
}
/// `angle`. Not traced.
pub fn angle(a: &TVal, b: &TVal) -> TVal {
	TVal::Num(r3::angle(v_of(a), v_of(b)))
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("norm", |c: &mut Call| -> Res<TVal> { Ok(norm(c.arg(0))) }),
	("mul", |c: &mut Call| -> Res<TVal> { Ok(mul(c.arg(0), c.arg(1))) }),
	("rx", |c: &mut Call| -> Res<TVal> { Ok(rx(trace::num(c.arg(0)))) }),
	("ry", |c: &mut Call| -> Res<TVal> { Ok(ry(trace::num(c.arg(0)))) }),
	("rz", |c: &mut Call| -> Res<TVal> { Ok(rz(trace::num(c.arg(0)))) }),
	("axisRot", |c: &mut Call| -> Res<TVal> { Ok(axis_rot(c.arg(0), trace::num(c.arg(1)))) }),
	("quatFromMat", |c: &mut Call| -> Res<TVal> { Ok(quat_from_mat(c.arg(0))) }),
	("matFromQuat", |c: &mut Call| -> Res<TVal> { Ok(mat_from_quat(c.arg(0))) }),
	("add", |c: &mut Call| -> Res<TVal> { Ok(add(c.arg(0), c.arg(1))) }),
	("sub", |c: &mut Call| -> Res<TVal> { Ok(sub(c.arg(0), c.arg(1))) }),
	("scale", |c: &mut Call| -> Res<TVal> { Ok(scale(c.arg(0), trace::num(c.arg(1)))) }),
	("dot", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(dot(c.arg(0), c.arg(1)))) }),
	("cross", |c: &mut Call| -> Res<TVal> { Ok(cross(c.arg(0), c.arg(1))) }),
	("len", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(len(c.arg(0)))) }),
	("clamp", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(clamp(trace::num(c.arg(0)), trace::num(c.arg(1)), trace::num(c.arg(2))))) }),
	("apply", |c: &mut Call| -> Res<TVal> { Ok(apply(c.arg(0), c.arg(1))) }),
	("dist", |c: &mut Call| -> Res<TVal> { Ok(dist(c.arg(0), c.arg(1))) }),
	("I3", |_: &mut Call| -> Res<TVal> { Ok(i3()) }),
	("T", |c: &mut Call| -> Res<TVal> { Ok(t(c.arg(0))) }),
	("align", |c: &mut Call| -> Res<TVal> { Ok(align(c.arg(0), c.arg(1), c.arg(2), c.arg(3))) }),
	("angle", |c: &mut Call| -> Res<TVal> { Ok(angle(c.arg(0), c.arg(1))) }),
];

#[cfg(test)]
mod tests {
	use super::r3::*;

	/// The functions no run reached, against values worked out from the JS by hand.
	#[test]
	fn unreached_from_the_js() {
		assert_eq!(dist([1.0, 2.0, 2.0], [0.0, 0.0, 0.0]), 3.0);
		assert_eq!(t(&[[1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 9.0]]), [[1.0, 4.0, 7.0], [2.0, 5.0, 8.0], [3.0, 6.0, 9.0]]);
		assert_eq!(i3(), [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
		assert!((angle([1.0, 0.0, 0.0], [0.0, 2.0, 0.0]) - 90.0).abs() < 1e-12);
		assert!((angle([1.0, 0.0, 0.0], [1.0, 0.0, 0.0])).abs() < 1e-12);
		assert!((angle([1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]) - 180.0).abs() < 1e-12);
		// align: frame (x, toward y) onto frame (y, toward -x) is a quarter turn about z
		let r = align([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]);
		let want = rz(90.0);
		for i in 0..3 {
			for j in 0..3 {
				assert!((r[i][j] - want[i][j]).abs() < 1e-12, "{r:?}");
			}
		}
		// a degenerate second direction falls back to world up, then world x
		let r = align([0.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 0.0]);
		assert!((r[0][0] - 1.0).abs() < 1e-12 && (r[1][1] - 1.0).abs() < 1e-12);
		assert_eq!(clamp(f64::NAN, 0.0, 1.0).is_nan(), true);
	}
}
