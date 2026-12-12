//! The three.js (r187) math classes the screen group needs, in three.js's order of operations so float results match
//! the page: Vector3, Quaternion, Matrix4 (column-major), Euler (order YXZ), Spherical, MathUtils.clamp and the
//! perspective and orthographic projections with a view offset. Other lanes call these (`crate::camera::three_math`)
//! and copy nothing. Transcendentals come from `cc_doc::math`; `asin` and `acos`, which it does not have, are written
//! over its `atan2` and `sqrt` (a few ulp from the C library's, far inside the oracle's 1e-5).
#![allow(dead_code)]

use cc_doc::math;

pub const DEG2RAD: f64 = math::PI / 180.0;

/// `MathUtils.clamp`.
pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
	min.max(max.min(value))
}

/// JS `Math.max(a, b)` (NaN wins, as in JS).
pub fn js_max(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else {
		a.max(b)
	}
}

/// JS `Math.min(a, b)` (NaN wins, as in JS).
pub fn js_min(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else {
		a.min(b)
	}
}

pub fn asin(x: f64) -> f64 {
	if x.is_nan() || x.abs() > 1.0 {
		return f64::NAN;
	}
	math::atan2(x, math::sqrt((1.0 - x) * (1.0 + x)))
}

pub fn acos(x: f64) -> f64 {
	if x.is_nan() || x.abs() > 1.0 {
		return f64::NAN;
	}
	math::atan2(math::sqrt((1.0 - x) * (1.0 + x)), x)
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vector3 {
	pub x: f64,
	pub y: f64,
	pub z: f64,
}

impl Vector3 {
	pub const fn new(x: f64, y: f64, z: f64) -> Vector3 {
		Vector3 { x, y, z }
	}
	pub fn from_arr(a: [f64; 3]) -> Vector3 {
		Vector3::new(a[0], a[1], a[2])
	}
	pub fn to_arr(self) -> [f64; 3] {
		[self.x, self.y, self.z]
	}
	pub fn add(self, v: Vector3) -> Vector3 {
		Vector3::new(self.x + v.x, self.y + v.y, self.z + v.z)
	}
	pub fn sub(self, v: Vector3) -> Vector3 {
		Vector3::new(self.x - v.x, self.y - v.y, self.z - v.z)
	}
	pub fn multiply_scalar(self, s: f64) -> Vector3 {
		Vector3::new(self.x * s, self.y * s, self.z * s)
	}
	/// `addScaledVector(v, s)`: `this.x += v.x * s`.
	pub fn add_scaled_vector(self, v: Vector3, s: f64) -> Vector3 {
		Vector3::new(self.x + v.x * s, self.y + v.y * s, self.z + v.z * s)
	}
	pub fn dot(self, v: Vector3) -> f64 {
		self.x * v.x + self.y * v.y + self.z * v.z
	}
	pub fn cross(self, v: Vector3) -> Vector3 {
		let (ax, ay, az) = (self.x, self.y, self.z);
		let (bx, by, bz) = (v.x, v.y, v.z);
		Vector3::new(ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx)
	}
	pub fn length_sq(self) -> f64 {
		self.x * self.x + self.y * self.y + self.z * self.z
	}
	pub fn length(self) -> f64 {
		math::sqrt(self.x * self.x + self.y * self.y + self.z * self.z)
	}
	/// `divideScalar(this.length() || 1)`: `multiplyScalar(1 / s)`.
	pub fn normalize(self) -> Vector3 {
		let l = self.length();
		let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
		self.multiply_scalar(1.0 / l)
	}
	pub fn distance_to(self, v: Vector3) -> f64 {
		let (dx, dy, dz) = (self.x - v.x, self.y - v.y, self.z - v.z);
		math::sqrt(dx * dx + dy * dy + dz * dz)
	}
	/// `lerpVectors(v1, v2, alpha)`: `v1 + (v2 - v1) * alpha`.
	pub fn lerp_vectors(v1: Vector3, v2: Vector3, alpha: f64) -> Vector3 {
		Vector3::new(v1.x + (v2.x - v1.x) * alpha, v1.y + (v2.y - v1.y) * alpha, v1.z + (v2.z - v1.z) * alpha)
	}
	/// `setFromSphericalCoords(radius, phi, theta)`.
	pub fn from_spherical(s: Spherical) -> Vector3 {
		let sin_phi_radius = math::sin(s.phi) * s.radius;
		Vector3::new(sin_phi_radius * math::sin(s.theta), math::cos(s.phi) * s.radius, sin_phi_radius * math::cos(s.theta))
	}
	/// `applyQuaternion(q)`.
	pub fn apply_quaternion(self, q: Quaternion) -> Vector3 {
		let (vx, vy, vz) = (self.x, self.y, self.z);
		let (qx, qy, qz, qw) = (q.x, q.y, q.z, q.w);
		let tx = 2.0 * (qy * vz - qz * vy);
		let ty = 2.0 * (qz * vx - qx * vz);
		let tz = 2.0 * (qx * vy - qy * vx);
		Vector3::new(vx + qw * tx + qy * tz - qz * ty, vy + qw * ty + qz * tx - qx * tz, vz + qw * tz + qx * ty - qy * tx)
	}
	/// `applyMatrix4(m)` (with the perspective divide).
	pub fn apply_matrix4(self, m: &Matrix4) -> Vector3 {
		let (x, y, z) = (self.x, self.y, self.z);
		let e = &m.e;
		let w = 1.0 / (e[3] * x + e[7] * y + e[11] * z + e[15]);
		Vector3::new((e[0] * x + e[4] * y + e[8] * z + e[12]) * w, (e[1] * x + e[5] * y + e[9] * z + e[13]) * w, (e[2] * x + e[6] * y + e[10] * z + e[14]) * w)
	}
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quaternion {
	pub x: f64,
	pub y: f64,
	pub z: f64,
	pub w: f64,
}

impl Default for Quaternion {
	fn default() -> Self {
		Quaternion { x: 0.0, y: 0.0, z: 0.0, w: 1.0 }
	}
}

impl Quaternion {
	pub fn from_arr(a: [f64; 4]) -> Quaternion {
		Quaternion { x: a[0], y: a[1], z: a[2], w: a[3] }
	}
	pub fn to_arr(self) -> [f64; 4] {
		[self.x, self.y, self.z, self.w]
	}
	/// `setFromEuler(euler)` for any of three.js's orders.
	pub fn from_euler(e: Euler) -> Quaternion {
		let (x, y, z) = (e.x, e.y, e.z);
		let (c1, c2, c3) = (math::cos(x / 2.0), math::cos(y / 2.0), math::cos(z / 2.0));
		let (s1, s2, s3) = (math::sin(x / 2.0), math::sin(y / 2.0), math::sin(z / 2.0));
		let (qx, qy, qz, qw) = match e.order {
			EulerOrder::XYZ => (s1 * c2 * c3 + c1 * s2 * s3, c1 * s2 * c3 - s1 * c2 * s3, c1 * c2 * s3 + s1 * s2 * c3, c1 * c2 * c3 - s1 * s2 * s3),
			EulerOrder::YXZ => (s1 * c2 * c3 + c1 * s2 * s3, c1 * s2 * c3 - s1 * c2 * s3, c1 * c2 * s3 - s1 * s2 * c3, c1 * c2 * c3 + s1 * s2 * s3),
		};
		Quaternion { x: qx, y: qy, z: qz, w: qw }
	}
	/// `setFromRotationMatrix(m)` (the upper 3x3 of `m`, unscaled).
	pub fn from_rotation_matrix(m: &Matrix4) -> Quaternion {
		let te = &m.e;
		let (m11, m12, m13) = (te[0], te[4], te[8]);
		let (m21, m22, m23) = (te[1], te[5], te[9]);
		let (m31, m32, m33) = (te[2], te[6], te[10]);
		let trace = m11 + m22 + m33;
		if trace > 0.0 {
			let s = 0.5 / math::sqrt(trace + 1.0);
			Quaternion { w: 0.25 / s, x: (m32 - m23) * s, y: (m13 - m31) * s, z: (m21 - m12) * s }
		} else if m11 > m22 && m11 > m33 {
			let s = 2.0 * math::sqrt(1.0 + m11 - m22 - m33);
			Quaternion { w: (m32 - m23) / s, x: 0.25 * s, y: (m12 + m21) / s, z: (m13 + m31) / s }
		} else if m22 > m33 {
			let s = 2.0 * math::sqrt(1.0 + m22 - m11 - m33);
			Quaternion { w: (m13 - m31) / s, x: (m12 + m21) / s, y: 0.25 * s, z: (m23 + m32) / s }
		} else {
			let s = 2.0 * math::sqrt(1.0 + m33 - m11 - m22);
			Quaternion { w: (m21 - m12) / s, x: (m13 + m31) / s, y: (m23 + m32) / s, z: 0.25 * s }
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EulerOrder {
	XYZ,
	YXZ,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Euler {
	pub x: f64,
	pub y: f64,
	pub z: f64,
	pub order: EulerOrder,
}

impl Euler {
	pub fn new(x: f64, y: f64, z: f64, order: EulerOrder) -> Euler {
		Euler { x, y, z, order }
	}
	/// `setFromRotationMatrix(m, order)`.
	pub fn from_rotation_matrix(m: &Matrix4, order: EulerOrder) -> Euler {
		let te = &m.e;
		let (m11, m12, m13) = (te[0], te[4], te[8]);
		let (m21, m22, m23) = (te[1], te[5], te[9]);
		let (m31, m32, m33) = (te[2], te[6], te[10]);
		match order {
			EulerOrder::XYZ => {
				let y = asin(clamp(m13, -1.0, 1.0));
				let (x, z) = if m13.abs() < 0.9999999 { (math::atan2(-m23, m33), math::atan2(-m12, m11)) } else { (math::atan2(m32, m22), 0.0) };
				Euler::new(x, y, z, order)
			}
			EulerOrder::YXZ => {
				let x = asin(-clamp(m23, -1.0, 1.0));
				let (y, z) = if m23.abs() < 0.9999999 { (math::atan2(m13, m33), math::atan2(m21, m22)) } else { (math::atan2(-m31, m11), 0.0) };
				Euler::new(x, y, z, order)
			}
		}
	}
	/// `setFromQuaternion(q, order)`.
	pub fn from_quaternion(q: Quaternion, order: EulerOrder) -> Euler {
		Euler::from_rotation_matrix(&Matrix4::make_rotation_from_quaternion(q), order)
	}
}

/// `Spherical` (radius, phi from +y, theta around +y from +z).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spherical {
	pub radius: f64,
	pub phi: f64,
	pub theta: f64,
}

impl Spherical {
	/// `setFromVector3(v)` / `setFromCartesianCoords`.
	pub fn from_vector3(v: Vector3) -> Spherical {
		let radius = math::sqrt(v.x * v.x + v.y * v.y + v.z * v.z);
		if radius == 0.0 {
			Spherical { radius, phi: 0.0, theta: 0.0 }
		} else {
			Spherical { radius, theta: math::atan2(v.x, v.z), phi: acos(clamp(v.y / radius, -1.0, 1.0)) }
		}
	}
}

/// A column-major 4x4 matrix (`Matrix4.elements`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix4 {
	pub e: [f64; 16],
}

impl Default for Matrix4 {
	fn default() -> Self {
		Matrix4::identity()
	}
}

impl Matrix4 {
	pub fn identity() -> Matrix4 {
		Matrix4 { e: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0] }
	}
	/// `compose(position, quaternion, scale)`.
	pub fn compose(p: Vector3, q: Quaternion, s: Vector3) -> Matrix4 {
		let (x, y, z, w) = (q.x, q.y, q.z, q.w);
		let (x2, y2, z2) = (x + x, y + y, z + z);
		let (xx, xy, xz) = (x * x2, x * y2, x * z2);
		let (yy, yz, zz) = (y * y2, y * z2, z * z2);
		let (wx, wy, wz) = (w * x2, w * y2, w * z2);
		let (sx, sy, sz) = (s.x, s.y, s.z);
		Matrix4 {
			e: [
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
				p.x,
				p.y,
				p.z,
				1.0,
			],
		}
	}
	/// `makeRotationFromQuaternion(q)`: compose at the origin with unit scale.
	pub fn make_rotation_from_quaternion(q: Quaternion) -> Matrix4 {
		Matrix4::compose(Vector3::default(), q, Vector3::new(1.0, 1.0, 1.0))
	}
	/// `multiplyMatrices(a, b)`: `a * b`.
	pub fn multiply(a: &Matrix4, b: &Matrix4) -> Matrix4 {
		let ae = &a.e;
		let be = &b.e;
		let (a11, a12, a13, a14) = (ae[0], ae[4], ae[8], ae[12]);
		let (a21, a22, a23, a24) = (ae[1], ae[5], ae[9], ae[13]);
		let (a31, a32, a33, a34) = (ae[2], ae[6], ae[10], ae[14]);
		let (a41, a42, a43, a44) = (ae[3], ae[7], ae[11], ae[15]);
		let (b11, b12, b13, b14) = (be[0], be[4], be[8], be[12]);
		let (b21, b22, b23, b24) = (be[1], be[5], be[9], be[13]);
		let (b31, b32, b33, b34) = (be[2], be[6], be[10], be[14]);
		let (b41, b42, b43, b44) = (be[3], be[7], be[11], be[15]);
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
		Matrix4 { e: te }
	}
	/// `invert()` (three.js's cofactor order; zero matrix when singular).
	pub fn invert(&self) -> Matrix4 {
		let te = &self.e;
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
			return Matrix4 { e: [0.0; 16] };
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
		Matrix4 { e: o }
	}
	/// `makePerspective(left, right, top, bottom, near, far)` (WebGL clip space, depth not reversed).
	pub fn make_perspective(left: f64, right: f64, top: f64, bottom: f64, near: f64, far: f64) -> Matrix4 {
		let x = 2.0 * near / (right - left);
		let y = 2.0 * near / (top - bottom);
		let a = (right + left) / (right - left);
		let b = (top + bottom) / (top - bottom);
		let c = -(far + near) / (far - near);
		let d = (-2.0 * far * near) / (far - near);
		Matrix4 { e: [x, 0.0, 0.0, 0.0, 0.0, y, 0.0, 0.0, a, b, c, -1.0, 0.0, 0.0, d, 0.0] }
	}
	/// `makeOrthographic(left, right, top, bottom, near, far)` (WebGL clip space).
	pub fn make_orthographic(left: f64, right: f64, top: f64, bottom: f64, near: f64, far: f64) -> Matrix4 {
		let w = 1.0 / (right - left);
		let h = 1.0 / (top - bottom);
		let p = 1.0 / (far - near);
		let x = (right + left) * w;
		let y = (top + bottom) * h;
		let z = (far + near) * p;
		let z_inv = -2.0 * p;
		Matrix4 { e: [2.0 * w, 0.0, 0.0, 0.0, 0.0, 2.0 * h, 0.0, 0.0, 0.0, 0.0, z_inv, 0.0, -x, -y, -z, 1.0] }
	}
}

/// A camera's `view` (setViewOffset): fullWidth, fullHeight, offsetX, offsetY, width, height.
pub type ViewOffset = [f64; 6];

/// `PerspectiveCamera.updateProjectionMatrix()` (filmOffset 0).
pub fn perspective_projection(fov: f64, aspect: f64, near: f64, far: f64, zoom: f64, view: Option<ViewOffset>) -> Matrix4 {
	let mut top = near * math::tan(DEG2RAD * 0.5 * fov) / zoom;
	let mut height = 2.0 * top;
	let mut width = aspect * height;
	let mut left = -0.5 * width;
	if let Some(v) = view {
		let (full_width, full_height) = (v[0], v[1]);
		left += v[2] * width / full_width;
		top -= v[3] * height / full_height;
		width *= v[4] / full_width;
		height *= v[5] / full_height;
	}
	Matrix4::make_perspective(left, left + width, top, top - height, near, far)
}

/// `OrthographicCamera.updateProjectionMatrix()`; `bounds` left, right, top, bottom.
pub fn orthographic_projection(bounds: [f64; 4], near: f64, far: f64, zoom: f64, view: Option<ViewOffset>) -> Matrix4 {
	let [b_left, b_right, b_top, b_bottom] = bounds;
	let dx = (b_right - b_left) / (2.0 * zoom);
	let dy = (b_top - b_bottom) / (2.0 * zoom);
	let cx = (b_right + b_left) / 2.0;
	let cy = (b_top + b_bottom) / 2.0;
	let mut left = cx - dx;
	let mut right = cx + dx;
	let mut top = cy + dy;
	let mut bottom = cy - dy;
	if let Some(v) = view {
		let scale_w = (b_right - b_left) / v[0] / zoom;
		let scale_h = (b_top - b_bottom) / v[1] / zoom;
		left += scale_w * v[2];
		right = left + scale_w * v[4];
		top -= scale_h * v[3];
		bottom = top - scale_h * v[5];
	}
	Matrix4::make_orthographic(left, right, top, bottom, near, far)
}

/// `Object3D.lookAt(target)` for a camera (or light): the quaternion that points -z from `eye` at `target`, `up` kept.
pub fn camera_look_at_quaternion(eye: Vector3, target: Vector3, up: Vector3) -> Quaternion {
	// Matrix4.lookAt(eye, target, up)
	let mut z = eye.sub(target);
	if z.length_sq() == 0.0 {
		z.z = 1.0;
	}
	z = z.normalize();
	let mut x = up.cross(z);
	if x.length_sq() == 0.0 {
		if up.z.abs() == 1.0 {
			z.x += 0.0001;
		} else {
			z.z += 0.0001;
		}
		z = z.normalize();
		x = up.cross(z);
	}
	x = x.normalize();
	let y = z.cross(x);
	let mut m = Matrix4::identity();
	m.e[0] = x.x;
	m.e[4] = y.x;
	m.e[8] = z.x;
	m.e[1] = x.y;
	m.e[5] = y.y;
	m.e[9] = z.y;
	m.e[2] = x.z;
	m.e[6] = y.z;
	m.e[10] = z.z;
	Quaternion::from_rotation_matrix(&m)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn yxz_round_trip() {
		let q = Quaternion::from_euler(Euler::new(-0.3, 2.4, 0.0, EulerOrder::YXZ));
		let e = Euler::from_quaternion(q, EulerOrder::YXZ);
		assert!((e.x + 0.3).abs() < 1e-14 && (e.y - 2.4).abs() < 1e-14 && e.z.abs() < 1e-14);
	}

	#[test]
	fn perspective_matches_a_recorded_page_camera() {
		// the editor camera of a recorded state: fov 55, aspect 1600/913, view offset (31, 99.5) of 1600 x 913
		let p = perspective_projection(55.0, 1.7524644030668126, 0.1, 100.0, 1.0, Some([1600.0, 913.0, 31.0, 99.5, 1600.0, 913.0]));
		let want = [1.0961604262029216, 0.0, 0.0, 0.0, 0.0, 1.9209821269711662, 0.0, 0.0, 0.03874999999999998, -0.2179627601314348, -1.002002002002002, -1.0, 0.0, 0.0, -0.20020020020020018, 0.0];
		for (a, b) in p.e.iter().zip(want) {
			assert!((a - b).abs() <= 1e-12 * 1f64.max(b.abs()), "{a} {b}");
		}
	}
}
