//! src/lowvis/studio/first-hit.js (126 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. firstHit answers a function, so it has no
//! trace of its own: it is checked through tops.js objectTops (tests: studio_tops over the generated tops traces).
//!
//! The three.js pieces the JS reads are ported here as three.js 0.187 computes them (Matrix4 compose, decompose, invert,
//! multiply; Vector3 applyMatrix4, transformDirection, applyQuaternion; Ray recast, intersectSphere, intersectBox,
//! intersectTriangle; Sphere and Box3 applyMatrix4; BufferGeometry computeBoundingBox, computeBoundingSphere; Mesh.raycast
//! and _computeIntersections without morph or skin). A three.js tree comes as a plain value (`Node`, tops.rs).
#![allow(clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::math as m;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::{Res, Thrown};

pub type V3 = [f64; 3];
pub type Q4 = [f64; 4];
/// A three.js Matrix4's elements (column major).
pub type M4 = [f64; 16];

pub const IDENTITY: M4 = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];
pub const FRONT: i32 = 0;
pub const BACK: i32 = 1;

fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn len(a: V3) -> f64 {
	m::sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2])
}
/// Vector3.normalize: divideScalar(length || 1), which multiplies by 1 / length.
pub fn normalize(a: V3) -> V3 {
	let l = len(a);
	let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
	let k = 1.0 / l;
	[a[0] * k, a[1] * k, a[2] * k]
}
pub fn dist_sq(a: V3, b: V3) -> f64 {
	let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
	dx * dx + dy * dy + dz * dz
}
pub fn dist(a: V3, b: V3) -> f64 {
	m::sqrt(dist_sq(a, b))
}
/// Vector3.applyMatrix4 (with its divide by w).
pub fn apply_m4(v: V3, e: &M4) -> V3 {
	let [x, y, z] = v;
	let w = 1.0 / (e[3] * x + e[7] * y + e[11] * z + e[15]);
	[(e[0] * x + e[4] * y + e[8] * z + e[12]) * w, (e[1] * x + e[5] * y + e[9] * z + e[13]) * w, (e[2] * x + e[6] * y + e[10] * z + e[14]) * w]
}
/// Vector3.transformDirection.
pub fn transform_direction(v: V3, e: &M4) -> V3 {
	let [x, y, z] = v;
	normalize([e[0] * x + e[4] * y + e[8] * z, e[1] * x + e[5] * y + e[9] * z, e[2] * x + e[6] * y + e[10] * z])
}
/// Vector3.applyQuaternion.
pub fn apply_quat(v: V3, q: Q4) -> V3 {
	let [vx, vy, vz] = v;
	let [qx, qy, qz, qw] = q;
	let tx = 2.0 * (qy * vz - qz * vy);
	let ty = 2.0 * (qz * vx - qx * vz);
	let tz = 2.0 * (qx * vy - qy * vx);
	[vx + qw * tx + qy * tz - qz * ty, vy + qw * ty + qz * tx - qx * tz, vz + qw * tz + qx * ty - qy * tx]
}
/// Matrix4.multiplyMatrices(a, b).
pub fn mul(ae: &M4, be: &M4) -> M4 {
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
	te
}
/// Matrix4.invert (all zeros where the determinant is 0).
pub fn invert(te: &M4) -> M4 {
	let (n11, n21, n31, n41) = (te[0], te[1], te[2], te[3]);
	let (n12, n22, n32, n42) = (te[4], te[5], te[6], te[7]);
	let (n13, n23, n33, n43) = (te[8], te[9], te[10], te[11]);
	let (n14, n24, n34, n44) = (te[12], te[13], te[14], te[15]);
	let t1 = n11 * n22 - n21 * n12;
	let t2 = n11 * n32 - n31 * n12;
	let t3 = n11 * n42 - n41 * n12;
	let t4 = n21 * n32 - n31 * n22;
	let t5 = n21 * n42 - n41 * n22;
	let t6 = n31 * n42 - n41 * n32;
	let t7 = n13 * n24 - n23 * n14;
	let t8 = n13 * n34 - n33 * n14;
	let t9 = n13 * n44 - n43 * n14;
	let t10 = n23 * n34 - n33 * n24;
	let t11 = n23 * n44 - n43 * n24;
	let t12 = n33 * n44 - n43 * n34;
	let det = t1 * t12 - t2 * t11 + t3 * t10 + t4 * t9 - t5 * t8 + t6 * t7;
	if det == 0.0 {
		return [0.0; 16];
	}
	let d = 1.0 / det;
	[
		(n22 * t12 - n32 * t11 + n42 * t10) * d,
		(n31 * t11 - n21 * t12 - n41 * t10) * d,
		(n24 * t6 - n34 * t5 + n44 * t4) * d,
		(n33 * t5 - n23 * t6 - n43 * t4) * d,
		(n32 * t9 - n12 * t12 - n42 * t8) * d,
		(n11 * t12 - n31 * t9 + n41 * t8) * d,
		(n34 * t3 - n14 * t6 - n44 * t2) * d,
		(n13 * t6 - n33 * t3 + n43 * t2) * d,
		(n12 * t11 - n22 * t9 + n42 * t7) * d,
		(n21 * t9 - n11 * t11 - n41 * t7) * d,
		(n14 * t5 - n24 * t3 + n44 * t1) * d,
		(n23 * t3 - n13 * t5 - n43 * t1) * d,
		(n22 * t8 - n12 * t10 - n32 * t7) * d,
		(n11 * t10 - n21 * t8 + n31 * t7) * d,
		(n24 * t2 - n14 * t4 - n34 * t1) * d,
		(n13 * t4 - n23 * t2 + n33 * t1) * d,
	]
}
/// Matrix4.compose(position, quaternion, scale).
pub fn compose(p: V3, q: Q4, s: V3) -> M4 {
	let [x, y, z, w] = q;
	let (x2, y2, z2) = (x + x, y + y, z + z);
	let (xx, xy, xz) = (x * x2, x * y2, x * z2);
	let (yy, yz, zz) = (y * y2, y * z2, z * z2);
	let (wx, wy, wz) = (w * x2, w * y2, w * z2);
	let [sx, sy, sz] = s;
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
/// Quaternion.setFromRotationMatrix.
fn quat_of_rotation(te: &M4) -> Q4 {
	let (m11, m12, m13) = (te[0], te[4], te[8]);
	let (m21, m22, m23) = (te[1], te[5], te[9]);
	let (m31, m32, m33) = (te[2], te[6], te[10]);
	let trace = m11 + m22 + m33;
	if trace > 0.0 {
		let s = 0.5 / m::sqrt(trace + 1.0);
		[(m32 - m23) * s, (m13 - m31) * s, (m21 - m12) * s, 0.25 / s]
	} else if m11 > m22 && m11 > m33 {
		let s = 2.0 * m::sqrt(1.0 + m11 - m22 - m33);
		[0.25 * s, (m12 + m21) / s, (m13 + m31) / s, (m32 - m23) / s]
	} else if m22 > m33 {
		let s = 2.0 * m::sqrt(1.0 + m22 - m11 - m33);
		[(m12 + m21) / s, 0.25 * s, (m23 + m32) / s, (m13 - m31) / s]
	} else {
		let s = 2.0 * m::sqrt(1.0 + m33 - m11 - m22);
		[(m13 + m31) / s, (m23 + m32) / s, 0.25 * s, (m21 - m12) / s]
	}
}
/// Matrix4.decompose -> (position, quaternion, scale).
pub fn decompose(te: &M4) -> (V3, Q4, V3) {
	let p = [te[12], te[13], te[14]];
	let (n11, n12, n13) = (te[0], te[4], te[8]);
	let (n21, n22, n23) = (te[1], te[5], te[9]);
	let (n31, n32, n33) = (te[2], te[6], te[10]);
	let det = n11 * (n22 * n33 - n23 * n32) - n12 * (n21 * n33 - n23 * n31) + n13 * (n21 * n32 - n22 * n31);
	if det == 0.0 {
		return (p, [0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0]);
	}
	let mut sx = len([te[0], te[1], te[2]]);
	let sy = len([te[4], te[5], te[6]]);
	let sz = len([te[8], te[9], te[10]]);
	if det < 0.0 {
		sx = -sx;
	}
	let mut m1 = *te;
	let (ix, iy, iz) = (1.0 / sx, 1.0 / sy, 1.0 / sz);
	m1[0] *= ix;
	m1[1] *= ix;
	m1[2] *= ix;
	m1[4] *= iy;
	m1[5] *= iy;
	m1[6] *= iy;
	m1[8] *= iz;
	m1[9] *= iz;
	m1[10] *= iz;
	(p, quat_of_rotation(&m1), [sx, sy, sz])
}
/// Euler.setFromQuaternion(q, "XYZ") in radians.
pub fn euler_xyz(q: Q4) -> V3 {
	let te = compose([0.0; 3], q, [1.0, 1.0, 1.0]);
	let (m11, m12, m13) = (te[0], te[4], te[8]);
	let (m22, m23) = (te[5], te[9]);
	let (m32, m33) = (te[6], te[10]);
	let y = m::asin(m::clamp(m13, -1.0, 1.0));
	if m13.abs() < 0.9999999 {
		[m::atan2(-m23, m33), y, m::atan2(-m12, m11)]
	} else {
		[m::atan2(m32, m22), y, 0.0]
	}
}
fn max_scale_on_axis(te: &M4) -> f64 {
	let x = te[0] * te[0] + te[1] * te[1] + te[2] * te[2];
	let y = te[4] * te[4] + te[5] * te[5] + te[6] * te[6];
	let z = te[8] * te[8] + te[9] * te[9] + te[10] * te[10];
	m::sqrt(m::max_of(&[x, y, z]))
}

/// A three.js Box3: (min, max).
#[derive(Clone, Copy, Debug)]
pub struct Box3 {
	pub min: V3,
	pub max: V3,
}
impl Box3 {
	pub fn empty() -> Box3 {
		Box3 { min: [f64::INFINITY; 3], max: [f64::NEG_INFINITY; 3] }
	}
	pub fn is_empty(&self) -> bool {
		self.max[0] < self.min[0] || self.max[1] < self.min[1] || self.max[2] < self.min[2]
	}
	pub fn expand(&mut self, p: V3) {
		for i in 0..3 {
			self.min[i] = m::min(self.min[i], p[i]);
			self.max[i] = m::max(self.max[i], p[i]);
		}
	}
	pub fn union(&mut self, b: &Box3) {
		for i in 0..3 {
			self.min[i] = m::min(self.min[i], b.min[i]);
			self.max[i] = m::max(self.max[i], b.max[i]);
		}
	}
	pub fn center(&self) -> V3 {
		if self.is_empty() {
			[0.0; 3]
		} else {
			[(self.min[0] + self.max[0]) * 0.5, (self.min[1] + self.max[1]) * 0.5, (self.min[2] + self.max[2]) * 0.5]
		}
	}
	pub fn size(&self) -> V3 {
		if self.is_empty() {
			[0.0; 3]
		} else {
			[self.max[0] - self.min[0], self.max[1] - self.min[1], self.max[2] - self.min[2]]
		}
	}
	pub fn apply_m4(&self, e: &M4) -> Box3 {
		if self.is_empty() {
			return *self;
		}
		let (a, b) = (self.min, self.max);
		let pts = [[a[0], a[1], a[2]], [a[0], a[1], b[2]], [a[0], b[1], a[2]], [a[0], b[1], b[2]], [b[0], a[1], a[2]], [b[0], a[1], b[2]], [b[0], b[1], a[2]], [b[0], b[1], b[2]]];
		let mut out = Box3::empty();
		for p in pts {
			out.expand(apply_m4(p, e));
		}
		out
	}
}

/// A three.js Ray.
#[derive(Clone, Copy, Debug)]
pub struct Ray {
	pub origin: V3,
	pub direction: V3,
}
impl Ray {
	pub fn at(&self, t: f64) -> V3 {
		let (o, d) = (self.origin, self.direction);
		[o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t]
	}
	fn recast(&self, t: f64) -> Ray {
		Ray { origin: self.at(t), direction: self.direction }
	}
	fn apply_m4(&self, e: &M4) -> Ray {
		Ray { origin: apply_m4(self.origin, e), direction: transform_direction(self.direction, e) }
	}
	fn intersect_sphere(&self, center: V3, radius: f64) -> Option<V3> {
		if radius < 0.0 {
			return None;
		}
		let v = [center[0] - self.origin[0], center[1] - self.origin[1], center[2] - self.origin[2]];
		let tca = dot(v, self.direction);
		let d2 = dot(v, v) - tca * tca;
		let radius2 = radius * radius;
		if d2 > radius2 {
			return None;
		}
		let thc = m::sqrt(radius2 - d2);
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
	fn intersects_box(&self, b: &Box3) -> bool {
		let inv = [1.0 / self.direction[0], 1.0 / self.direction[1], 1.0 / self.direction[2]];
		let o = self.origin;
		let (mut tmin, mut tmax) = if inv[0] >= 0.0 { ((b.min[0] - o[0]) * inv[0], (b.max[0] - o[0]) * inv[0]) } else { ((b.max[0] - o[0]) * inv[0], (b.min[0] - o[0]) * inv[0]) };
		let (tymin, tymax) = if inv[1] >= 0.0 { ((b.min[1] - o[1]) * inv[1], (b.max[1] - o[1]) * inv[1]) } else { ((b.max[1] - o[1]) * inv[1], (b.min[1] - o[1]) * inv[1]) };
		if tmin > tymax || tymin > tmax {
			return false;
		}
		if tymin > tmin || tmin.is_nan() {
			tmin = tymin;
		}
		if tymax < tmax || tmax.is_nan() {
			tmax = tymax;
		}
		let (tzmin, tzmax) = if inv[2] >= 0.0 { ((b.min[2] - o[2]) * inv[2], (b.max[2] - o[2]) * inv[2]) } else { ((b.max[2] - o[2]) * inv[2], (b.min[2] - o[2]) * inv[2]) };
		if tmin > tzmax || tzmin > tmax {
			return false;
		}
		if tzmin > tmin || tmin.is_nan() {
			tmin = tzmin;
		}
		if tzmax < tmax || tmax.is_nan() {
			tmax = tzmax;
		}
		let _ = tmin;
		!(tmax < 0.0)
	}
	/// Ray.intersectTriangle (three.js 0.187's watertight test).
	pub fn intersect_triangle(&self, a: V3, b: V3, c: V3, backface_culling: bool) -> Option<V3> {
		let o = self.origin;
		let [dx, dy, dz] = self.direction;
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

/// What a mesh's material is to Mesh.raycast: none (undefined), one side, or one side per group's material.
#[derive(Clone, Debug)]
pub enum Material {
	None,
	One(i32),
	Many(Vec<Option<i32>>),
}

/// A drawn three.js mesh as Mesh.raycast and tops.js read it: its geometry (positions, index, draw range, groups and the
/// bounds it holds), its material's side(s), its world matrix and layers.
#[derive(Clone, Debug)]
pub struct Mesh {
	pub position: Vec<f64>,
	pub index: Option<Vec<f64>>,
	pub draw_start: f64,
	pub draw_count: f64,
	pub groups: Vec<(f64, f64, usize)>,
	pub bounding_box: Option<Box3>,
	pub bounding_sphere: Option<(V3, f64)>,
	pub material: Material,
	pub matrix_world: M4,
	pub layers: u32,
	pub name: String,
	pub sculpt_part: JsVal,
}
impl Mesh {
	pub fn count(&self) -> usize {
		self.position.len() / 3
	}
	/// getVertexPosition (no morph, no skin): an index past the attribute reads NaN, as a typed array's undefined does.
	pub fn vertex(&self, i: f64) -> V3 {
		if !(i >= 0.0) || i.fract() != 0.0 || (i as usize) >= self.count() {
			return [f64::NAN; 3];
		}
		let k = i as usize * 3;
		[self.position[k], self.position[k + 1], self.position[k + 2]]
	}
	/// index.getX(i) (undefined, as NaN, past its end).
	pub fn index_x(&self, i: usize) -> f64 {
		match &self.index {
			Some(ix) => ix.get(i).copied().unwrap_or(f64::NAN),
			None => i as f64,
		}
	}
	fn tri(&self, i: usize) -> [V3; 3] {
		[self.vertex(self.index_x(i)), self.vertex(self.index_x(i + 1)), self.vertex(self.index_x(i + 2))]
	}
	/// BufferGeometry.computeBoundingBox (no morph).
	pub fn compute_box(&self) -> Box3 {
		let mut b = Box3::empty();
		for i in 0..self.count() {
			b.expand([self.position[3 * i], self.position[3 * i + 1], self.position[3 * i + 2]]);
		}
		b
	}
	pub fn ensure_box(&mut self) -> Box3 {
		if self.bounding_box.is_none() {
			self.bounding_box = Some(self.compute_box());
		}
		self.bounding_box.unwrap()
	}
	/// BufferGeometry.computeBoundingSphere (no morph).
	pub fn ensure_sphere(&mut self) -> (V3, f64) {
		if self.bounding_sphere.is_none() {
			let center = self.compute_box().center();
			let mut r2: f64 = 0.0;
			for i in 0..self.count() {
				r2 = m::max(r2, dist_sq(center, [self.position[3 * i], self.position[3 * i + 1], self.position[3 * i + 2]]));
			}
			self.bounding_sphere = Some((center, m::sqrt(r2)));
		}
		self.bounding_sphere.unwrap()
	}
	/// The range of starts _computeIntersections steps for one draw range (and group).
	fn range(&self, g_start: f64, g_count: f64) -> (usize, usize) {
		let total = match &self.index {
			Some(ix) => ix.len() as f64,
			None => self.count() as f64,
		};
		let start = m::max(g_start, self.draw_start);
		let end = m::min(total, m::min(g_start + g_count, self.draw_start + self.draw_count));
		(start.max(0.0) as usize, if end > 0.0 { end as usize } else { 0 })
	}
	/// Mesh.checkIntersection for the triangle starting at index position i, its material's side given.
	fn check(&self, side: i32, ray: &Ray, local: &Ray, i: usize, intersects: &mut Vec<(f64, V3)>) {
		let [a, b, c] = self.tri(i);
		let hit = if side == BACK { local.intersect_triangle(c, b, a, true) } else { local.intersect_triangle(a, b, c, side == FRONT) };
		let Some(point) = hit else { return };
		let world = apply_m4(point, &self.matrix_world);
		let distance = dist(ray.origin, world);
		// near 0, far Infinity
		if distance < 0.0 || distance > f64::INFINITY {
			return;
		}
		intersects.push((distance, world));
	}
	/// Mesh.raycast (raycaster near 0, far Infinity).
	pub fn raycast(&mut self, ray: &Ray, intersects: &mut Vec<(f64, V3)>) {
		if matches!(self.material, Material::None) {
			return;
		}
		let (center, radius) = self.ensure_sphere();
		let (c, r) = (apply_m4(center, &self.matrix_world), radius * max_scale_on_axis(&self.matrix_world));
		let recast = ray.recast(0.0);
		if !(dist_sq(recast.origin, c) <= r * r) {
			let Some(at) = recast.intersect_sphere(c, r) else { return };
			if dist_sq(recast.origin, at) > f64::INFINITY {
				return;
			}
		}
		let local = ray.apply_m4(&invert(&self.matrix_world));
		if let Some(b) = self.bounding_box {
			if !local.intersects_box(&b) {
				return;
			}
		}
		self.compute_intersections(ray, &local, intersects);
	}
	fn compute_intersections(&self, ray: &Ray, local: &Ray, intersects: &mut Vec<(f64, V3)>) {
		match &self.material {
			Material::None => {}
			Material::One(side) => {
				let (start, end) = self.range(0.0, f64::INFINITY);
				let mut i = start;
				while i < end {
					self.check(*side, ray, local, i, intersects);
					i += 3;
				}
			}
			Material::Many(sides) => {
				for &(g_start, g_count, mi) in &self.groups {
					let side = sides.get(mi).copied().flatten().unwrap_or(FRONT);
					let (start, end) = self.range(g_start, g_count);
					let mut j = start;
					while j < end {
						self.check(side, ray, local, j, intersects);
						j += 3;
					}
				}
			}
		}
	}
}

// The shadow of a triangle is widened by this much (metres in the mesh's own frame, times its size).
const MARGIN: f64 = 1e-6;
// A triangle whose shadow is thinner than this is a line to three.js's test.
const THIN: f64 = 1e-6;
// A ray that starts farther from a mesh than this many times its size is left to three.js.
const FAR: f64 = 1e3;
const MAX_CELLS: f64 = 128.0;

/// shadowGrid's answer: the triangle starts (index-buffer positions) of one mesh, in a grid of their shadows along dir.
struct Grid {
	dir: V3,
	far: f64,
	e1: V3,
	e2: V3,
	u0: f64,
	u1: f64,
	v0: f64,
	v1: f64,
	pad: f64,
	du: f64,
	dv: f64,
	cells: usize,
	grid: Vec<Vec<usize>>,
	always: Vec<usize>,
	thin: Vec<(usize, f64, f64, f64, f64, f64)>,
}
fn cell_of(x: f64, lo: f64, d: f64, cells: usize) -> f64 {
	m::min(cells as f64 - 1.0, m::max(0.0, m::floor((x - lo) / d)))
}
fn shadow_grid(mesh: &Mesh, dir: V3) -> Grid {
	let (start, end) = mesh.range(0.0, f64::INFINITY);
	let e1 = normalize(cross(if dir[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }, dir));
	let e2 = normalize(cross(dir, e1));
	let n = if end > start { (end - start + 2) / 3 } else { 0 };
	let mut boxes = vec![0.0f64; n * 4];
	let mut always = Vec::new();
	let mut thin = Vec::new();
	let (mut u0, mut u1, mut v0, mut v1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
	let mut k = 0;
	let mut i = start;
	while i < end {
		let [a, b, c] = mesh.tri(i);
		let (ua, ub, uc, va, vb, vc) = (dot(a, e1), dot(b, e1), dot(c, e1), dot(a, e2), dot(b, e2), dot(c, e2));
		let (lo, hi, lo2, hi2) = (m::min_of(&[ua, ub, uc]), m::max_of(&[ua, ub, uc]), m::min_of(&[va, vb, vc]), m::max_of(&[va, vb, vc]));
		boxes[k * 4] = lo;
		boxes[k * 4 + 1] = hi;
		boxes[k * 4 + 2] = lo2;
		boxes[k * 4 + 3] = hi2;
		if lo.is_finite() && hi.is_finite() && lo2.is_finite() && hi2.is_finite() {
			u0 = m::min(u0, lo);
			u1 = m::max(u1, hi);
			v0 = m::min(v0, lo2);
			v1 = m::max(v1, hi2);
			let ab = (ub - ua) * (ub - ua) + (vb - va) * (vb - va);
			let bc = (uc - ub) * (uc - ub) + (vc - vb) * (vc - vb);
			let ca = (ua - uc) * (ua - uc) + (va - vc) * (va - vc);
			let longest = m::max_of(&[ab, bc, ca]);
			if !(((ub - ua) * (vc - va) - (uc - ua) * (vb - va)).abs() > THIN * longest) {
				let side = m::sqrt(longest);
				let (pu, pv, qu, qv) = if longest == ab { (ua, va, ub, vb) } else if longest == bc { (ub, vb, uc, vc) } else { (uc, vc, ua, va) };
				if side > 0.0 {
					thin.push((i, pu, pv, (qu - pu) / side, (qv - pv) / side, side));
				} else {
					boxes[k * 4] = f64::NAN;
				}
			}
		}
		i += 3;
		k += 1;
	}
	let size = if u0.is_finite() { m::max_of(&[u1 - u0, v1 - v0, 1.0]) } else { 1.0 };
	let pad = MARGIN * size;
	let cells = m::max(1.0, m::min(MAX_CELLS, m::ceil(m::sqrt(n as f64 / 4.0)))) as usize;
	let or1 = |x: f64| if x == 0.0 || x.is_nan() { 1.0 } else { x };
	let du = if u0.is_finite() { or1((u1 - u0 + 2.0 * pad) / cells as f64) } else { 1.0 };
	let dv = if v0.is_finite() { or1((v1 - v0 + 2.0 * pad) / cells as f64) } else { 1.0 };
	let mut grid = vec![Vec::new(); cells * cells];
	let mut k = 0;
	let mut i = start;
	while i < end {
		let (lo, hi, lo2, hi2) = (boxes[k * 4], boxes[k * 4 + 1], boxes[k * 4 + 2], boxes[k * 4 + 3]);
		if !(lo.is_finite() && hi.is_finite() && lo2.is_finite() && hi2.is_finite()) {
			always.push(i);
		} else {
			let ca = cell_of(lo - pad, u0 - pad, du, cells) as usize;
			let cb = cell_of(hi + pad, u0 - pad, du, cells) as usize;
			let cc = cell_of(lo2 - pad, v0 - pad, dv, cells) as usize;
			let cd = cell_of(hi2 + pad, v0 - pad, dv, cells) as usize;
			for x in ca..=cb {
				for y in cc..=cd {
					grid[x * cells + y].push(i);
				}
			}
		}
		i += 3;
		k += 1;
	}
	Grid { dir, far: FAR * size, e1, e2, u0, u1, v0, v1, pad, du, dv, cells, grid, always, thin }
}
impl Grid {
	/// The triangles a ray whose foot is (u, v) may cross, in the order three.js tests them.
	fn triangles(&self, u: f64, v: f64) -> Vec<usize> {
		let pad = self.pad;
		let inside = self.u0.is_finite() && u >= self.u0 - pad && u <= self.u1 + pad && v >= self.v0 - pad && v <= self.v1 + pad;
		let cell: &[usize] = if inside {
			let x = cell_of(u, self.u0 - pad, self.du, self.cells) as usize;
			let y = cell_of(v, self.v0 - pad, self.dv, self.cells) as usize;
			&self.grid[x * self.cells + y]
		} else {
			&[]
		};
		let mut lined: Option<Vec<usize>> = None;
		for &(t, pu, pv, du, dv, side) in &self.thin {
			let (x, y) = (u - pu, v - pv);
			let along = x * du + y * dv;
			let off = y * du - x * dv;
			if off.abs() <= pad + 2.0 * THIN * (along.abs() + side) {
				lined.get_or_insert_with(Vec::new).push(t);
			}
		}
		if self.always.is_empty() && lined.is_none() {
			return cell.to_vec();
		}
		let mut all: Vec<usize> = cell.iter().copied().chain(self.always.iter().copied()).chain(lined.unwrap_or_default()).collect();
		all.sort_unstable();
		all.dedup();
		all
	}
}

/// firstHit(meshes): raycaster.intersectObjects(meshes, false)[0] for rays that share one direction (near 0, far
/// Infinity, layer 0), as { distance, point }.
pub struct FirstHit {
	pub meshes: Vec<Mesh>,
	grids: Vec<Option<Grid>>,
}
impl FirstHit {
	pub fn new(meshes: Vec<Mesh>) -> FirstHit {
		let grids = meshes.iter().map(|_| None).collect();
		FirstHit { meshes, grids }
	}
	pub fn hit(&mut self, ray: &Ray) -> Option<(f64, V3)> {
		let mut intersects: Vec<(f64, V3)> = Vec::new();
		for k in 0..self.meshes.len() {
			let mesh = &mut self.meshes[k];
			// Raycaster intersect(): layers.test (the raycaster's layer 0)
			if mesh.layers & 1 == 0 {
				continue;
			}
			if matches!(mesh.material, Material::Many(_)) {
				mesh.raycast(ray, &mut intersects);
				continue;
			}
			let Material::One(side) = mesh.material else { continue };
			let (center, radius) = mesh.ensure_sphere();
			let (c, r) = (apply_m4(center, &mesh.matrix_world), radius * max_scale_on_axis(&mesh.matrix_world));
			let recast = ray.recast(0.0);
			if !(dist_sq(recast.origin, c) <= r * r) {
				let Some(at) = recast.intersect_sphere(c, r) else { continue };
				if dist_sq(recast.origin, at) > f64::INFINITY {
					continue;
				}
			}
			let inverse = invert(&mesh.matrix_world);
			let local = ray.apply_m4(&inverse);
			if let Some(b) = mesh.bounding_box {
				if !local.intersects_box(&b) {
					continue;
				}
			}
			if self.grids[k].is_none() {
				self.grids[k] = Some(shadow_grid(mesh, local.direction));
			}
			let grid = self.grids[k].as_ref().unwrap();
			if grid.dir != local.direction {
				mesh.compute_intersections(ray, &local, &mut intersects);
				continue;
			}
			if !(dist(local.origin, center) <= grid.far) {
				mesh.compute_intersections(ray, &local, &mut intersects);
				continue;
			}
			for i in grid.triangles(dot(local.origin, grid.e1), dot(local.origin, grid.e2)) {
				mesh.check(side, ray, &local, i, &mut intersects);
			}
		}
		// Raycaster ascSort (a stable sort)
		intersects.sort_by(|p, q| p.0.partial_cmp(&q.0).unwrap_or(std::cmp::Ordering::Equal));
		intersects.into_iter().next()
	}
}

/// `firstHit(meshes)`: answers a function; the port is `FirstHit` (no trace of its own).
pub fn first_hit(_meshes: &JsVal) -> Res<JsVal> {
	Err(Thrown::Other("studio/first-hit.firstHit answers a function: use FirstHit".into()))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![("firstHit", |call: &mut Call| {
		let meshes: JsVal = call.arg(0);
		let result_ = first_hit(&meshes);
		call.done(result_)
	})]
}
