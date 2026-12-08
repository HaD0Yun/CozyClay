//! The few three.js math operations the handles need (Vector3, Quaternion, Matrix4, Euler, Plane, Ray), written in
//! three.js's order of operations so float results match the page. Column-major matrices, quaternions `[x, y, z, w]`.
//!
//! JOIN NOTE: PORT-screen.md expects these from screen-camera's `camera/three_math.rs`. That module did not exist when
//! this lane was written (the lanes ran side by side), so this file holds only what the handles call; at the join it
//! is replaced by calls to `crate::camera::three_math` where that module has the same operation.

use cc_doc::math;

pub type V3 = [f64; 3];
pub type Q = [f64; 4];
pub type M4 = [f64; 16];

pub const IDENTITY: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
pub const QI: Q = [0.0, 0.0, 0.0, 1.0];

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
/// `Vector3.crossVectors(a, b)`.
pub fn cross(a: V3, b: V3) -> V3 {
	let (ax, ay, az) = (a[0], a[1], a[2]);
	let (bx, by, bz) = (b[0], b[1], b[2]);
	[ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx]
}
pub fn length(a: V3) -> f64 {
	math::sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2])
}
pub fn length_sq(a: V3) -> f64 {
	a[0] * a[0] + a[1] * a[1] + a[2] * a[2]
}
/// `Vector3.normalize()`: divideScalar(length || 1).
pub fn normalize(a: V3) -> V3 {
	let l = length(a);
	let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
	let inv = 1.0 / l;
	[a[0] * inv, a[1] * inv, a[2] * inv]
}
pub fn distance_sq(a: V3, b: V3) -> f64 {
	let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
	dx * dx + dy * dy + dz * dz
}
pub fn distance(a: V3, b: V3) -> f64 {
	math::sqrt(distance_sq(a, b))
}

/// `Vector3.applyMatrix4(m)` (with the perspective divide).
pub fn apply_m4(v: V3, e: &M4) -> V3 {
	let (x, y, z) = (v[0], v[1], v[2]);
	let w = 1.0 / (e[3] * x + e[7] * y + e[11] * z + e[15]);
	[(e[0] * x + e[4] * y + e[8] * z + e[12]) * w, (e[1] * x + e[5] * y + e[9] * z + e[13]) * w, (e[2] * x + e[6] * y + e[10] * z + e[14]) * w]
}
/// `Vector3.transformDirection(m)`.
pub fn transform_direction(v: V3, e: &M4) -> V3 {
	let (x, y, z) = (v[0], v[1], v[2]);
	normalize([e[0] * x + e[4] * y + e[8] * z, e[1] * x + e[5] * y + e[9] * z, e[2] * x + e[6] * y + e[10] * z])
}
/// `Vector3.applyQuaternion(q)`.
pub fn apply_quat(v: V3, q: Q) -> V3 {
	let (vx, vy, vz) = (v[0], v[1], v[2]);
	let (qx, qy, qz, qw) = (q[0], q[1], q[2], q[3]);
	let tx = 2.0 * (qy * vz - qz * vy);
	let ty = 2.0 * (qz * vx - qx * vz);
	let tz = 2.0 * (qx * vy - qy * vx);
	[vx + qw * tx + qy * tz - qz * ty, vy + qw * ty + qz * tx - qx * tz, vz + qw * tz + qx * ty - qy * tx]
}

/// `Matrix4.multiplyMatrices(a, b)`.
pub fn mul(a: &M4, b: &M4) -> M4 {
	let (a11, a12, a13, a14) = (a[0], a[4], a[8], a[12]);
	let (a21, a22, a23, a24) = (a[1], a[5], a[9], a[13]);
	let (a31, a32, a33, a34) = (a[2], a[6], a[10], a[14]);
	let (a41, a42, a43, a44) = (a[3], a[7], a[11], a[15]);
	let (b11, b12, b13, b14) = (b[0], b[4], b[8], b[12]);
	let (b21, b22, b23, b24) = (b[1], b[5], b[9], b[13]);
	let (b31, b32, b33, b34) = (b[2], b[6], b[10], b[14]);
	let (b41, b42, b43, b44) = (b[3], b[7], b[11], b[15]);
	let mut te = [0.0; 16];
	te[0] = a11 * b11 + a12 * b21 + a13 * b31 + a14 * b41;
	te[4] = a11 * b12 + a12 * b22 + a13 * b32 + a14 * b42;
	te[8] = a11 * b13 + a12 * b23 + a13 * b33 + a14 * b43;
	te[12] = a11 * b14 + a12 * b24 + a13 * b34 + a14 * b44;
	te[1] = a21 * b11 + a22 * b21 + a23 * b31 + a24 * b41;
	te[5] = a21 * b12 + a22 * b22 + a23 * b32 + a24 * b42;
	te[9] = a21 * b13 + a22 * b23 + a23 * b33 + a24 * b43;
	te[13] = a21 * b14 + a22 * b24 + a23 * b34 + a24 * b44;
	te[2] = a31 * b11 + a32 * b21 + a33 * b31 + a34 * b41;
	te[6] = a31 * b12 + a32 * b22 + a33 * b32 + a34 * b42;
	te[10] = a31 * b13 + a32 * b23 + a33 * b33 + a34 * b43;
	te[14] = a31 * b14 + a32 * b24 + a33 * b34 + a34 * b44;
	te[3] = a41 * b11 + a42 * b21 + a43 * b31 + a44 * b41;
	te[7] = a41 * b12 + a42 * b22 + a43 * b32 + a44 * b42;
	te[11] = a41 * b13 + a42 * b23 + a43 * b33 + a44 * b43;
	te[15] = a41 * b14 + a42 * b24 + a43 * b34 + a44 * b44;
	te
}

/// `Matrix4.invert()` (three.js's cofactor form; a zero determinant gives the zero matrix).
pub fn invert(te: &M4) -> M4 {
	let (n11, n21, n31, n41) = (te[0], te[1], te[2], te[3]);
	let (n12, n22, n32, n42) = (te[4], te[5], te[6], te[7]);
	let (n13, n23, n33, n43) = (te[8], te[9], te[10], te[11]);
	let (n14, n24, n34, n44) = (te[12], te[13], te[14], te[15]);
	let t11 = n23 * n34 * n42 - n24 * n33 * n42 + n24 * n32 * n43 - n22 * n34 * n43 - n23 * n32 * n44 + n22 * n33 * n44;
	let t12 = n14 * n33 * n42 - n13 * n34 * n42 - n14 * n32 * n43 + n12 * n34 * n43 + n13 * n32 * n44 - n12 * n33 * n44;
	let t13 = n13 * n24 * n42 - n14 * n23 * n42 + n14 * n22 * n43 - n12 * n24 * n43 - n13 * n22 * n44 + n12 * n23 * n44;
	let t14 = n14 * n23 * n32 - n13 * n24 * n32 - n14 * n22 * n33 + n12 * n24 * n33 + n13 * n22 * n34 - n12 * n23 * n34;
	let det = n11 * t11 + n21 * t12 + n31 * t13 + n41 * t14;
	if det == 0.0 {
		return [0.0; 16];
	}
	let d = 1.0 / det;
	let mut o = [0.0; 16];
	o[0] = t11 * d;
	o[1] = (n24 * n33 * n41 - n23 * n34 * n41 - n24 * n31 * n43 + n21 * n34 * n43 + n23 * n31 * n44 - n21 * n33 * n44) * d;
	o[2] = (n22 * n34 * n41 - n24 * n32 * n41 + n24 * n31 * n42 - n21 * n34 * n42 - n22 * n31 * n44 + n21 * n32 * n44) * d;
	o[3] = (n23 * n32 * n41 - n22 * n33 * n41 - n23 * n31 * n42 + n21 * n33 * n42 + n22 * n31 * n43 - n21 * n32 * n43) * d;
	o[4] = t12 * d;
	o[5] = (n13 * n34 * n41 - n14 * n33 * n41 + n14 * n31 * n43 - n11 * n34 * n43 - n13 * n31 * n44 + n11 * n33 * n44) * d;
	o[6] = (n14 * n32 * n41 - n12 * n34 * n41 - n14 * n31 * n42 + n11 * n34 * n42 + n12 * n31 * n44 - n11 * n32 * n44) * d;
	o[7] = (n12 * n33 * n41 - n13 * n32 * n41 + n13 * n31 * n42 - n11 * n33 * n42 - n12 * n31 * n43 + n11 * n32 * n43) * d;
	o[8] = t13 * d;
	o[9] = (n14 * n23 * n41 - n13 * n24 * n41 - n14 * n21 * n43 + n11 * n24 * n43 + n13 * n21 * n44 - n11 * n23 * n44) * d;
	o[10] = (n12 * n24 * n41 - n14 * n22 * n41 + n14 * n21 * n42 - n11 * n24 * n42 - n12 * n21 * n44 + n11 * n22 * n44) * d;
	o[11] = (n13 * n22 * n41 - n12 * n23 * n41 - n13 * n21 * n42 + n11 * n23 * n42 + n12 * n21 * n43 - n11 * n22 * n43) * d;
	o[12] = t14 * d;
	o[13] = (n13 * n24 * n31 - n14 * n23 * n31 + n14 * n21 * n33 - n11 * n24 * n33 - n13 * n21 * n34 + n11 * n23 * n34) * d;
	o[14] = (n14 * n22 * n31 - n12 * n24 * n31 - n14 * n21 * n32 + n11 * n24 * n32 + n12 * n21 * n34 - n11 * n22 * n34) * d;
	o[15] = (n12 * n23 * n31 - n13 * n22 * n31 + n13 * n21 * n32 - n11 * n23 * n32 - n12 * n21 * n33 + n11 * n22 * n33) * d;
	o
}

/// `Matrix4.compose(position, quaternion, scale)`.
pub fn compose(p: V3, q: Q, s: V3) -> M4 {
	let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
	let (x2, y2, z2) = (x + x, y + y, z + z);
	let (xx, xy, xz) = (x * x2, x * y2, x * z2);
	let (yy, yz, zz) = (y * y2, y * z2, z * z2);
	let (wx, wy, wz) = (w * x2, w * y2, w * z2);
	let (sx, sy, sz) = (s[0], s[1], s[2]);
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
		p[0],
		p[1],
		p[2],
		1.0,
	]
}

/// `Quaternion.setFromUnitVectors(from, to)`.
pub fn quat_from_unit_vectors(from: V3, to: V3) -> Q {
	let mut r = dot(from, to) + 1.0;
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
	quat_normalize(q)
}
pub fn quat_normalize(q: Q) -> Q {
	let l = math::sqrt(q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]);
	if l == 0.0 {
		[0.0, 0.0, 0.0, 1.0]
	} else {
		let l = 1.0 / l;
		[q[0] * l, q[1] * l, q[2] * l, q[3] * l]
	}
}
/// `Quaternion.multiplyQuaternions(a, b)`.
pub fn quat_mul(a: Q, b: Q) -> Q {
	let (qax, qay, qaz, qaw) = (a[0], a[1], a[2], a[3]);
	let (qbx, qby, qbz, qbw) = (b[0], b[1], b[2], b[3]);
	[
		qax * qbw + qaw * qbx + qay * qbz - qaz * qby,
		qay * qbw + qaw * qby + qaz * qbx - qax * qbz,
		qaz * qbw + qaw * qbz + qax * qby - qay * qbx,
		qaw * qbw - qax * qbx - qay * qby - qaz * qbz,
	]
}
/// `Quaternion.invert()` (the conjugate).
pub fn quat_invert(q: Q) -> Q {
	[-q[0], -q[1], -q[2], q[3]]
}
/// `Quaternion.setFromAxisAngle(axis, angle)` (axis assumed normalized).
pub fn quat_from_axis_angle(axis: V3, angle: f64) -> Q {
	let half = angle / 2.0;
	let s = math::sin(half);
	[axis[0] * s, axis[1] * s, axis[2] * s, math::cos(half)]
}
/// `Quaternion.setFromEuler(euler)` for the orders the handles use ("XYZ", "YXZ").
pub fn quat_from_euler(e: V3, order: &str) -> Q {
	let (x, y, z) = (e[0], e[1], e[2]);
	let (c1, c2, c3) = (math::cos(x / 2.0), math::cos(y / 2.0), math::cos(z / 2.0));
	let (s1, s2, s3) = (math::sin(x / 2.0), math::sin(y / 2.0), math::sin(z / 2.0));
	match order {
		"YXZ" => [s1 * c2 * c3 + c1 * s2 * s3, c1 * s2 * c3 - s1 * c2 * s3, c1 * c2 * s3 - s1 * s2 * c3, c1 * c2 * c3 + s1 * s2 * s3],
		_ => [s1 * c2 * c3 + c1 * s2 * s3, c1 * s2 * c3 - s1 * c2 * s3, c1 * c2 * s3 + s1 * s2 * c3, c1 * c2 * c3 - s1 * s2 * s3],
	}
}
/// `Matrix4.makeRotationFromQuaternion(q)` (compose with zero position and unit scale).
pub fn rotation_from_quat(q: Q) -> M4 {
	compose([0.0; 3], q, [1.0, 1.0, 1.0])
}

/// `Math.asin` through atan2 and sqrt (the workspace's math has no asin).
/// JOIN NOTE: replace with the workspace's asin when cc_doc::math gains one.
pub fn asin(x: f64) -> f64 {
	if x.is_nan() || x.abs() > 1.0 {
		return f64::NAN;
	}
	math::atan2(x, math::sqrt((1.0 - x) * (1.0 + x)))
}
fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
	lo.max(hi.min(v))
}

/// `Euler.setFromQuaternion(q, "XYZ")` (through the rotation matrix, as three.js does).
pub fn euler_xyz_from_quat(q: Q) -> V3 {
	let te = rotation_from_quat(q);
	let (m11, m12, m13) = (te[0], te[4], te[8]);
	let (m22, m23) = (te[5], te[9]);
	let (m32, m33) = (te[6], te[10]);
	let y = asin(clamp(m13, -1.0, 1.0));
	if m13.abs() < 0.9999999 {
		[math::atan2(-m23, m33), y, math::atan2(-m12, m11)]
	} else {
		[math::atan2(m32, m22), y, 0.0]
	}
}

/// The position part of a world matrix (`getWorldPosition`, `setFromMatrixPosition`).
pub fn position_of(m: &M4) -> V3 {
	[m[12], m[13], m[14]]
}

/// A plane `normal · p + constant = 0` (`Plane.setFromNormalAndCoplanarPoint`).
#[derive(Debug, Clone, Copy)]
pub struct Plane {
	pub normal: V3,
	pub constant: f64,
}
impl Plane {
	pub fn from_normal_and_point(normal: V3, point: V3) -> Plane {
		Plane { normal, constant: -dot(point, normal) }
	}
	pub fn distance_to_point(&self, p: V3) -> f64 {
		dot(self.normal, p) + self.constant
	}
}

/// `Ray`: origin and unit direction.
#[derive(Debug, Clone, Copy)]
pub struct Ray {
	pub origin: V3,
	pub direction: V3,
}
impl Ray {
	pub fn at(&self, t: f64) -> V3 {
		add(scale(self.direction, t), self.origin)
	}
	pub fn distance_to_plane(&self, plane: &Plane) -> Option<f64> {
		let denominator = dot(plane.normal, self.direction);
		if denominator == 0.0 {
			if plane.distance_to_point(self.origin) == 0.0 {
				return Some(0.0);
			}
			return None;
		}
		let t = -(dot(self.origin, plane.normal) + plane.constant) / denominator;
		if t >= 0.0 {
			Some(t)
		} else {
			None
		}
	}
	pub fn intersect_plane(&self, plane: &Plane) -> Option<V3> {
		self.distance_to_plane(plane).map(|t| self.at(t))
	}
	pub fn apply_m4(&self, m: &M4) -> Ray {
		Ray { origin: apply_m4(self.origin, m), direction: transform_direction(self.direction, m) }
	}
	pub fn intersect_sphere(&self, center: V3, radius: f64) -> Option<V3> {
		if radius < 0.0 {
			return None;
		}
		let v = sub(center, self.origin);
		let tca = dot(v, self.direction);
		let d2 = dot(v, v) - tca * tca;
		let radius2 = radius * radius;
		if d2 > radius2 {
			return None;
		}
		let thc = math::sqrt(radius2 - d2);
		let t0 = tca - thc;
		let t1 = tca + thc;
		if t1 < 0.0 {
			return None;
		}
		if t0 < 0.0 {
			return Some(self.at(t1));
		}
		Some(self.at(t0))
	}
	/// `Ray.intersectTriangle` (three.js r187's watertight form).
	pub fn intersect_triangle(&self, a: V3, b: V3, c: V3, backface_culling: bool) -> Option<V3> {
		let (o, d) = (self.origin, self.direction);
		let (dx, dy, dz) = (d[0], d[1], d[2]);
		let (aox, aoy, aoz) = (a[0] - o[0], a[1] - o[1], a[2] - o[2]);
		let (box_, boy, boz) = (b[0] - o[0], b[1] - o[1], b[2] - o[2]);
		let (cox, coy, coz) = (c[0] - o[0], c[1] - o[1], c[2] - o[2]);
		let (adx, ady, adz) = (dx.abs(), dy.abs(), dz.abs());
		let (dkx, dky, dkz, akx, aky, akz, bkx, bky, bkz, ckx, cky, ckz);
		if adx >= ady && adx >= adz {
			dkz = dx;
			akz = aox;
			bkz = box_;
			ckz = cox;
			if dx >= 0.0 {
				(dkx, dky, akx, aky, bkx, bky, ckx, cky) = (dy, dz, aoy, aoz, boy, boz, coy, coz);
			} else {
				(dkx, dky, akx, aky, bkx, bky, ckx, cky) = (dz, dy, aoz, aoy, boz, boy, coz, coy);
			}
		} else if ady >= adz {
			dkz = dy;
			akz = aoy;
			bkz = boy;
			ckz = coy;
			if dy >= 0.0 {
				(dkx, dky, akx, aky, bkx, bky, ckx, cky) = (dz, dx, aoz, aox, boz, box_, coz, cox);
			} else {
				(dkx, dky, akx, aky, bkx, bky, ckx, cky) = (dx, dz, aox, aoz, box_, boz, cox, coz);
			}
		} else {
			dkz = dz;
			akz = aoz;
			bkz = boz;
			ckz = coz;
			if dz >= 0.0 {
				(dkx, dky, akx, aky, bkx, bky, ckx, cky) = (dx, dy, aox, aoy, box_, boy, cox, coy);
			} else {
				(dkx, dky, akx, aky, bkx, bky, ckx, cky) = (dy, dx, aoy, aox, boy, box_, coy, cox);
			}
		}
		if dkz == 0.0 {
			return None;
		}
		let (sx, sy, sz) = (dkx / dkz, dky / dkz, 1.0 / dkz);
		let (ax, ay) = (akx - sx * akz, aky - sy * akz);
		let (bx, by) = (bkx - sx * bkz, bky - sy * bkz);
		let (cx, cy) = (ckx - sx * ckz, cky - sy * ckz);
		let u = cx * by - cy * bx;
		let v = ax * cy - ay * cx;
		let w = bx * ay - by * ax;
		if backface_culling {
			if u < 0.0 || v < 0.0 || w < 0.0 {
				return None;
			}
		} else if (u < 0.0 || v < 0.0 || w < 0.0) && (u > 0.0 || v > 0.0 || w > 0.0) {
			return None;
		}
		let det = u + v + w;
		if det == 0.0 {
			return None;
		}
		let t_scaled = sz * (u * akz + v * bkz + w * ckz);
		if if det > 0.0 { t_scaled < 0.0 } else { t_scaled > 0.0 } {
			return None;
		}
		Some(self.at(t_scaled / det))
	}
}

/// What a camera gives the handles: its world matrix, its projection, and the inverses three.js keeps.
#[derive(Debug, Clone)]
pub struct Eye {
	pub world: M4,
	pub world_inverse: M4,
	pub projection: M4,
	pub projection_inverse: M4,
	pub quaternion: Q,
	pub perspective: bool,
}
impl Eye {
	pub fn of(cam: &crate::types::CamState) -> Eye {
		Eye {
			world: cam.world,
			world_inverse: invert(&cam.world),
			projection: cam.projection,
			projection_inverse: invert(&cam.projection),
			quaternion: cam.quaternion,
			perspective: cam.kind != "OrthographicCamera",
		}
	}
	pub fn position(&self) -> V3 {
		position_of(&self.world)
	}
	/// `camera.getWorldDirection()`: -Z of the world matrix, normalized.
	pub fn direction(&self) -> V3 {
		let e = &self.world;
		normalize([-e[8], -e[9], -e[10]])
	}
	/// `Vector3.project(camera)`.
	pub fn project(&self, p: V3) -> V3 {
		apply_m4(apply_m4(p, &self.world_inverse), &self.projection)
	}
	/// `Vector3.unproject(camera)`.
	pub fn unproject(&self, p: V3) -> V3 {
		apply_m4(apply_m4(p, &self.projection_inverse), &self.world)
	}
	/// `Raycaster.setFromCamera(ndc, camera)`.
	pub fn ray(&self, ndc: [f64; 2]) -> Ray {
		if self.perspective {
			let origin = self.position();
			let direction = normalize(sub(self.unproject([ndc[0], ndc[1], 0.5]), origin));
			Ray { origin, direction }
		} else {
			let origin = self.unproject([ndc[0], ndc[1], self.projection[14]]);
			let direction = transform_direction([0.0, 0.0, -1.0], &self.world);
			Ray { origin, direction }
		}
	}
}
