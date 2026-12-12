//! src/motion3/compiler/math.js: small vector / 3x3 / quaternion helpers. Vectors are [x, y, z]; matrices are
//! row-major [[...],[...],[...]] acting on column vectors (R v); quaternions are [x, y, z, w]. Every operation keeps
//! the JS's order of floating-point steps; sin, cos, acos, sqrt and hypot are the JS engine's (crate::math).
use crate::math as jm;

pub type V3 = [f64; 3];
pub type V = V3;
pub type M3 = [[f64; 3]; 3];
pub type Q4 = [f64; 4];

pub fn add(a: V3, b: V3) -> V3 {
	[a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: V3, s: f64) -> V3 {
	[a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn len(a: V3) -> f64 {
	jm::hypot3(a[0], a[1], a[2])
}
pub fn dist(a: V3, b: V3) -> f64 {
	len(sub(a, b))
}
pub fn norm(a: V3) -> V3 {
	let l = len(a);
	if l > 1e-12 {
		[a[0] / l, a[1] / l, a[2] / l]
	} else {
		[0.0, 0.0, 0.0]
	}
}
/// Math.min(hi, Math.max(lo, x)).
pub fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
	jm::min(hi, jm::max(lo, x))
}
pub fn rad(d: f64) -> f64 {
	d * jm::PI / 180.0
}
pub fn deg(r: f64) -> f64 {
	r * 180.0 / jm::PI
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
pub fn apply(r: &M3, v: V3) -> V3 {
	[
		r[0][0] * v[0] + r[0][1] * v[1] + r[0][2] * v[2],
		r[1][0] * v[0] + r[1][1] * v[1] + r[1][2] * v[2],
		r[2][0] * v[0] + r[2][1] * v[1] + r[2][2] * v[2],
	]
}
/// T(R): the transpose.
pub fn t(r: &M3) -> M3 {
	[[r[0][0], r[1][0], r[2][0]], [r[0][1], r[1][1], r[2][1]], [r[0][2], r[1][2], r[2][2]]]
}
pub fn cols(a: V3, b: V3, c: V3) -> M3 {
	[[a[0], b[0], c[0]], [a[1], b[1], c[1]], [a[2], b[2], c[2]]]
}
/// Column i of M.
pub fn col(m: &M3, i: usize) -> V3 {
	[m[0][i], m[1][i], m[2][i]]
}

pub fn rx(d: f64) -> M3 {
	let th = rad(d);
	let (c, s) = (jm::cos(th), jm::sin(th));
	[[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}
pub fn ry(d: f64) -> M3 {
	let th = rad(d);
	let (c, s) = (jm::cos(th), jm::sin(th));
	[[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}
pub fn rz(d: f64) -> M3 {
	let th = rad(d);
	let (c, s) = (jm::cos(th), jm::sin(th));
	[[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}

/// Rotation by `d` degrees about unit-normalised axis `ax` (Rodrigues).
pub fn axis_rot(ax: V3, d: f64) -> M3 {
	let [x, y, z] = norm(ax);
	let th = rad(d);
	let (c, s) = (jm::cos(th), jm::sin(th));
	let k = 1.0 - c;
	[
		[c + x * x * k, x * y * k - z * s, x * z * k + y * s],
		[y * x * k + z * s, c + y * y * k, y * z * k - x * s],
		[z * x * k - y * s, z * y * k + x * s, c + z * z * k],
	]
}

/// Orthonormal frame whose first column is d and second lies toward p.
fn frame(d: V3, p: V3) -> M3 {
	let a = norm(d);
	let mut b = sub(p, scale(a, dot(p, a)));
	if len(b) < 1e-9 {
		b = sub([0.0, 1.0, 0.0], scale(a, a[1]));
		if len(b) < 1e-9 {
			b = sub([1.0, 0.0, 0.0], scale(a, a[0]));
		}
	}
	b = norm(b);
	cols(a, b, cross(a, b))
}

/// Rotation taking frame (d0, p0) onto frame (d1, p1).
pub fn align(d0: V3, p0: V3, d1: V3, p1: V3) -> M3 {
	mul(&frame(d1, p1), &t(&frame(d0, p0)))
}

pub fn quat_from_mat(r: &M3) -> Q4 {
	let (m00, m11, m22) = (r[0][0], r[1][1], r[2][2]);
	let tr = m00 + m11 + m22;
	let (x, y, z, w);
	if tr > 0.0 {
		let s = 0.5 / jm::sqrt(tr + 1.0);
		w = 0.25 / s;
		x = (r[2][1] - r[1][2]) * s;
		y = (r[0][2] - r[2][0]) * s;
		z = (r[1][0] - r[0][1]) * s;
	} else if m00 > m11 && m00 > m22 {
		let s = 2.0 * jm::sqrt(1.0 + m00 - m11 - m22);
		w = (r[2][1] - r[1][2]) / s;
		x = 0.25 * s;
		y = (r[0][1] + r[1][0]) / s;
		z = (r[0][2] + r[2][0]) / s;
	} else if m11 > m22 {
		let s = 2.0 * jm::sqrt(1.0 + m11 - m00 - m22);
		w = (r[0][2] - r[2][0]) / s;
		x = (r[0][1] + r[1][0]) / s;
		y = 0.25 * s;
		z = (r[1][2] + r[2][1]) / s;
	} else {
		let s = 2.0 * jm::sqrt(1.0 + m22 - m00 - m11);
		w = (r[1][0] - r[0][1]) / s;
		x = (r[0][2] + r[2][0]) / s;
		y = (r[1][2] + r[2][1]) / s;
		z = 0.25 * s;
	}
	let l = jm::hypot(&[x, y, z, w]);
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

/// Angle in degrees between two directions.
pub fn angle(a: V3, b: V3) -> f64 {
	deg(jm::acos(clamp(dot(norm(a), norm(b)), -1.0, 1.0)))
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn rotations_and_quaternions() {
		let r = mul(&ry(30.0), &rx(20.0));
		let q = quat_from_mat(&r);
		let back = mat_from_quat(q);
		for i in 0..3 {
			for j in 0..3 {
				assert!((back[i][j] - r[i][j]).abs() < 1e-12);
			}
		}
		assert!((angle([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]) - 90.0).abs() < 1e-12);
		let a = align([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]);
		let v = apply(&a, [1.0, 0.0, 0.0]);
		assert!((v[2] - 1.0).abs() < 1e-12);
		assert_eq!(norm([0.0, 0.0, 0.0]), [0.0, 0.0, 0.0]);
		let r = axis_rot([0.0, 0.0, 2.0], 90.0);
		let v = apply(&r, [1.0, 0.0, 0.0]);
		assert!((v[1] - 1.0).abs() < 1e-12 && v[0].abs() < 1e-12);
	}
}
