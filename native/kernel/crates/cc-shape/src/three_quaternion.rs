//! three.js r187 `src/math/Quaternion.js` (setFromAxisAngle, setFromUnitVectors, multiply, setFromRotationMatrix)
//! and `Matrix4.compose` / `decompose`. Lane shapes-surface.

use crate::buffer::Mat4;

/// `[x, y, z, w]`.
pub type Quat = [f64; 4];

/// `Quaternion.setFromAxisAngle(axis, angle)`.
pub fn from_axis_angle(axis: [f64; 3], angle: f64) -> Quat {
	let half = angle / 2.0;
	let s = cc_doc::math::sin(half);
	[axis[0] * s, axis[1] * s, axis[2] * s, cc_doc::math::cos(half)]
}

/// `Quaternion.normalize()`.
pub fn normalize(q: Quat) -> Quat {
	let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
	if l == 0.0 {
		return [0.0, 0.0, 0.0, 1.0];
	}
	let l = 1.0 / l;
	[q[0] * l, q[1] * l, q[2] * l, q[3] * l]
}

/// `Quaternion.setFromUnitVectors(from, to)`.
pub fn from_unit_vectors(from: [f64; 3], to: [f64; 3]) -> Quat {
	let mut r = from[0] * to[0] + from[1] * to[1] + from[2] * to[2] + 1.0;
	let q = if r < 1e-8 {
		r = 0.0;
		if from[0].abs() > from[2].abs() {
			[-from[1], from[0], 0.0, r]
		} else {
			[0.0, -from[2], from[1], r]
		}
	} else {
		[from[1] * to[2] - from[2] * to[1], from[2] * to[0] - from[0] * to[2], from[0] * to[1] - from[1] * to[0], r]
	};
	normalize(q)
}

/// `a.multiply(b)` (`multiplyQuaternions(a, b)`).
pub fn multiply(a: Quat, b: Quat) -> Quat {
	let [qax, qay, qaz, qaw] = a;
	let [qbx, qby, qbz, qbw] = b;
	[
		qax * qbw + qaw * qbx + qay * qbz - qaz * qby,
		qay * qbw + qaw * qby + qaz * qbx - qax * qbz,
		qaz * qbw + qaw * qbz + qax * qby - qay * qbx,
		qaw * qbw - qax * qbx - qay * qby - qaz * qbz,
	]
}

/// `Quaternion.setFromRotationMatrix(m)` (the upper 3 x 3 of a column-major `Matrix4.elements`).
pub fn from_rotation_matrix(te: &Mat4) -> Quat {
	let (m11, m12, m13) = (te[0], te[4], te[8]);
	let (m21, m22, m23) = (te[1], te[5], te[9]);
	let (m31, m32, m33) = (te[2], te[6], te[10]);
	let trace = m11 + m22 + m33;
	if trace > 0.0 {
		let s = 0.5 / (trace + 1.0).sqrt();
		[(m32 - m23) * s, (m13 - m31) * s, (m21 - m12) * s, 0.25 / s]
	} else if m11 > m22 && m11 > m33 {
		let s = 2.0 * (1.0 + m11 - m22 - m33).sqrt();
		[0.25 * s, (m12 + m21) / s, (m13 + m31) / s, (m32 - m23) / s]
	} else if m22 > m33 {
		let s = 2.0 * (1.0 + m22 - m11 - m33).sqrt();
		[(m12 + m21) / s, 0.25 * s, (m23 + m32) / s, (m13 - m31) / s]
	} else {
		let s = 2.0 * (1.0 + m33 - m11 - m22).sqrt();
		[(m13 + m31) / s, (m23 + m32) / s, 0.25 * s, (m21 - m12) / s]
	}
}

/// `Matrix4.compose(position, quaternion, scale)`.
pub fn compose(position: [f64; 3], q: Quat, scale: [f64; 3]) -> Mat4 {
	let [x, y, z, w] = q;
	let (x2, y2, z2) = (x + x, y + y, z + z);
	let (xx, xy, xz) = (x * x2, x * y2, x * z2);
	let (yy, yz, zz) = (y * y2, y * z2, z * z2);
	let (wx, wy, wz) = (w * x2, w * y2, w * z2);
	let [sx, sy, sz] = scale;
	[
		(1.0 - (yy + zz)) * sx,
		(xy + wz) * sx,
		(xz - wy) * sx,
		0.0,
		(xy - wz) * sy,
		(1.0 - (xx + zz)) * sy,
		(yz + wx) * sy,
		0.0,
		(xz + wy) * sz,
		(yz - wx) * sz,
		(1.0 - (xx + yy)) * sz,
		0.0,
		position[0],
		position[1],
		position[2],
		1.0,
	]
}

/// `Matrix4.decompose(position, quaternion, scale)`.
pub fn decompose(te: &Mat4) -> ([f64; 3], Quat, [f64; 3]) {
	let position = [te[12], te[13], te[14]];
	let (n11, n12, n13) = (te[0], te[4], te[8]);
	let (n21, n22, n23) = (te[1], te[5], te[9]);
	let (n31, n32, n33) = (te[2], te[6], te[10]);
	let det = n11 * (n22 * n33 - n23 * n32) - n12 * (n21 * n33 - n23 * n31) + n13 * (n21 * n32 - n22 * n31);
	if det == 0.0 {
		return (position, [0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0]);
	}
	let length = |a: f64, b: f64, c: f64| (a * a + b * b + c * c).sqrt();
	let mut sx = length(te[0], te[1], te[2]);
	let sy = length(te[4], te[5], te[6]);
	let sz = length(te[8], te[9], te[10]);
	if det < 0.0 {
		sx = -sx;
	}
	let mut m = *te;
	let (ix, iy, iz) = (1.0 / sx, 1.0 / sy, 1.0 / sz);
	m[0] *= ix;
	m[1] *= ix;
	m[2] *= ix;
	m[4] *= iy;
	m[5] *= iy;
	m[6] *= iy;
	m[8] *= iz;
	m[9] *= iz;
	m[10] *= iz;
	(position, from_rotation_matrix(&m), [sx, sy, sz])
}
