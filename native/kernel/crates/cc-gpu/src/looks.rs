//! Figure look: `src/lowvis/looks/index.js` (LOOKS, sizedLook), and the pieces of three.js r187 the looks are made of.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/lowvis/looks/index.js 27` (LOOKS, sizedLook)
//! - `src/lowvis/rig17.js` (JOINTS, PARENT, REST, TIPS, SOURCE_REST_QUAT, qRotate), read from `src/lowvis/rig17.json`
//! - three.js r187: `Vector3`, `Quaternion`, `Matrix4`, `Color` (sRGB to linear), `Object3D` (compose, matrixWorld,
//!   traverse), `BufferGeometry` (translate, applyQuaternion, applyMatrix4, computeVertexNormals, setFromPoints),
//!   `BoxGeometry`, `SphereGeometry`, `CylinderGeometry`, `ConeGeometry`, `CapsuleGeometry`, `EdgesGeometry`, and the
//!   materials the looks make (`MeshStandardMaterial`, `MeshBasicMaterial`, `LineBasicMaterial`).
//!
//! A look is built as three builds it: a node graph in doubles (positions, quaternions, scales, world matrices by
//! three's own arithmetic) whose geometries hold `Float32Array`s (every stored number rounded to f32 as three stores
//! it). `look` turns the posed graph into a `fragment::Fragment`.
//!
//! Measured by: module cases looks.jsonl (every look built at rest: nodes, world matrices, geometries, materials).
#![allow(clippy::too_many_arguments, clippy::needless_range_loop)]

use crate::fragment::Fragment;
use crate::measure::{same_num, CaseResult};
use cc_doc::json::{self, Value};
use cc_doc::math as m;
use std::sync::OnceLock;

// ------------------------------------------------------------------------------------------------------------------
// rig17.js

pub const JOINT_COUNT: usize = 17;
const RIG17_JSON: &str = include_str!("../../../../../src/lowvis/rig17.json");

pub struct Rig17 {
	/// JOINTS
	pub joints: Vec<String>,
	/// PARENT (-1 for Hips)
	pub parent: Vec<i64>,
	/// REST: worldPos * 0.01 (m)
	pub rest: Vec<V3>,
	/// TIPS (m)
	pub tips: Vec<(String, V3)>,
	/// SOURCE_REST_QUAT
	pub source_rest_quat: Vec<Q>,
}

impl Rig17 {
	pub fn index(&self, name: &str) -> usize {
		self.joints.iter().position(|n| n == name).unwrap_or_else(|| panic!("rig17: no joint {name}"))
	}
	pub fn rest_of(&self, name: &str) -> V3 {
		self.rest[self.index(name)]
	}
	pub fn tip(&self, name: &str) -> V3 {
		self.tips.iter().find(|(n, _)| n == name).map(|(_, p)| *p).unwrap_or_else(|| panic!("rig17: no tip {name}"))
	}
}

pub fn rig17() -> &'static Rig17 {
	static RIG: OnceLock<Rig17> = OnceLock::new();
	RIG.get_or_init(|| {
		let v = json::parse(RIG17_JSON).expect("rig17.json parses");
		let bones = v.get("bones").and_then(Value::as_arr).expect("rig17 bones");
		let nums = |x: Option<&Value>| -> Vec<f64> { x.and_then(Value::as_arr).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default() };
		let cm = 0.01;
		let joints = bones.iter().map(|b| b.get("name").and_then(Value::as_str).unwrap_or("").to_string()).collect();
		let parent = bones.iter().map(|b| b.get("parent").and_then(Value::as_f64).unwrap_or(-1.0) as i64).collect();
		let rest = bones.iter().map(|b| { let p = nums(b.get("worldPos")); [p[0] * cm, p[1] * cm, p[2] * cm] }).collect();
		let source_rest_quat = bones.iter().map(|b| { let q = nums(b.get("worldQuat")); [q[0], q[1], q[2], q[3]] }).collect();
		let tips = v.get("tips").and_then(Value::as_obj).map(|o| o.iter().map(|(k, p)| { let p = nums(Some(p)); (k.clone(), [p[0] * cm, p[1] * cm, p[2] * cm]) }).collect()).unwrap_or_default();
		Rig17 { joints, parent, rest, tips, source_rest_quat }
	})
}

/// rig17.js qRotate, term for term.
pub fn q_rotate(q: Q, v: V3) -> V3 {
	let (a0, a1, a2, a3, v0, v1, v2) = (q[0], q[1], q[2], q[3], v[0], v[1], v[2]);
	let t0 = a3 * v0 + a0 * 0.0 + a1 * v2 - a2 * v1;
	let t1 = a3 * v1 - a0 * v2 + a1 * 0.0 + a2 * v0;
	let t2 = a3 * v2 + a0 * v1 - a1 * v0 + a2 * 0.0;
	let t3 = a3 * 0.0 - a0 * v0 - a1 * v1 - a2 * v2;
	let (c0, c1, c2) = (-a0, -a1, -a2);
	[t3 * c0 + t0 * a3 + t1 * c2 - t2 * c1, t3 * c1 - t0 * c2 + t1 * a3 + t2 * c0, t3 * c2 + t0 * c1 - t1 * c0 + t2 * a3]
}

// ------------------------------------------------------------------------------------------------------------------
// three.js math (doubles, three's order of operations)

pub type V3 = [f64; 3];
pub type Q = [f64; 4];
pub type M4 = [f64; 16];

pub const IDENTITY: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
pub const Q_IDENTITY: Q = [0.0, 0.0, 0.0, 1.0];

pub fn add(a: V3, b: V3) -> V3 {
	[a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: V3, s: f64) -> V3 {
	[a[0] * s, a[1] * s, a[2] * s]
}
/// `addScaledVector(v, s)`
pub fn add_scaled(a: V3, v: V3, s: f64) -> V3 {
	[a[0] + v[0] * s, a[1] + v[1] * s, a[2] + v[2] * s]
}
pub fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
/// `crossVectors(a, b)`
pub fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn length(a: V3) -> f64 {
	m::sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2])
}
pub fn length_sq(a: V3) -> f64 {
	a[0] * a[0] + a[1] * a[1] + a[2] * a[2]
}
/// `normalize()`: `divideScalar(length() || 1)`, which is `multiplyScalar(1 / l)`.
pub fn normalize(a: V3) -> V3 {
	let l = length(a);
	let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
	scale(a, 1.0 / l)
}
pub fn distance_sq(a: V3, b: V3) -> f64 {
	let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
	dx * dx + dy * dy + dz * dz
}
pub fn distance(a: V3, b: V3) -> f64 {
	m::sqrt(distance_sq(a, b))
}
/// `Vector3.applyQuaternion` (r187).
pub fn apply_quat(v: V3, q: Q) -> V3 {
	let (vx, vy, vz) = (v[0], v[1], v[2]);
	let (qx, qy, qz, qw) = (q[0], q[1], q[2], q[3]);
	let tx = 2.0 * (qy * vz - qz * vy);
	let ty = 2.0 * (qz * vx - qx * vz);
	let tz = 2.0 * (qx * vy - qy * vx);
	[vx + qw * tx + qy * tz - qz * ty, vy + qw * ty + qz * tx - qx * tz, vz + qw * tz + qx * ty - qy * tx]
}
/// `Vector3.applyMatrix4` (with the divide by w).
pub fn apply_m4(v: V3, e: &M4) -> V3 {
	let (x, y, z) = (v[0], v[1], v[2]);
	let w = 1.0 / (e[3] * x + e[7] * y + e[11] * z + e[15]);
	[(e[0] * x + e[4] * y + e[8] * z + e[12]) * w, (e[1] * x + e[5] * y + e[9] * z + e[13]) * w, (e[2] * x + e[6] * y + e[10] * z + e[14]) * w]
}
/// `Quaternion.normalize`
pub fn q_normalize(q: Q) -> Q {
	let l = m::sqrt(q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]);
	if l == 0.0 {
		[0.0, 0.0, 0.0, 1.0]
	} else {
		let l = 1.0 / l;
		[q[0] * l, q[1] * l, q[2] * l, q[3] * l]
	}
}
/// `Quaternion.setFromUnitVectors(from, to)` (r187).
pub fn q_from_unit_vectors(f: V3, t: V3) -> Q {
	let mut r = dot(f, t) + 1.0;
	let q = if r < 1e-8 {
		r = 0.0;
		if f[0].abs() > f[2].abs() {
			[-f[1], f[0], 0.0, r]
		} else {
			[0.0, -f[2], f[1], r]
		}
	} else {
		[f[1] * t[2] - f[2] * t[1], f[2] * t[0] - f[0] * t[2], f[0] * t[1] - f[1] * t[0], r]
	};
	q_normalize(q)
}
/// `multiplyQuaternions(a, b)`
pub fn q_mul(a: Q, b: Q) -> Q {
	let (qax, qay, qaz, qaw) = (a[0], a[1], a[2], a[3]);
	let (qbx, qby, qbz, qbw) = (b[0], b[1], b[2], b[3]);
	[
		qax * qbw + qaw * qbx + qay * qbz - qaz * qby,
		qay * qbw + qaw * qby + qaz * qbx - qax * qbz,
		qaz * qbw + qaw * qbz + qax * qby - qay * qbx,
		qaw * qbw - qax * qbx - qay * qby - qaz * qbz,
	]
}
/// `Quaternion.invert` (the conjugate).
pub fn q_invert(q: Q) -> Q {
	[-q[0], -q[1], -q[2], q[3]]
}
/// `Quaternion.setFromEuler` for the order XYZ.
pub fn q_from_euler_xyz(x: f64, y: f64, z: f64) -> Q {
	let (c1, c2, c3) = (m::cos(x / 2.0), m::cos(y / 2.0), m::cos(z / 2.0));
	let (s1, s2, s3) = (m::sin(x / 2.0), m::sin(y / 2.0), m::sin(z / 2.0));
	[s1 * c2 * c3 + c1 * s2 * s3, c1 * s2 * c3 - s1 * c2 * s3, c1 * c2 * s3 + s1 * s2 * c3, c1 * c2 * c3 - s1 * s2 * s3]
}
/// `Quaternion.setFromRotationMatrix` (upper 3 x 3 of `te`, assumed unscaled).
pub fn q_from_rotation_matrix(te: &M4) -> Q {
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
/// `Matrix4.compose(position, quaternion, scale)`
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
/// `multiplyMatrices(a, b)`
pub fn m_mul(a: &M4, b: &M4) -> M4 {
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
/// `Matrix4.determinant`
pub fn m_determinant(te: &M4) -> f64 {
	let (n11, n12, n13, n14) = (te[0], te[4], te[8], te[12]);
	let (n21, n22, n23, n24) = (te[1], te[5], te[9], te[13]);
	let (n31, n32, n33, n34) = (te[2], te[6], te[10], te[14]);
	let (n41, n42, n43, n44) = (te[3], te[7], te[11], te[15]);
	let t11 = n23 * n34 - n24 * n33;
	let t12 = n22 * n34 - n24 * n32;
	let t13 = n22 * n33 - n23 * n32;
	let t21 = n21 * n34 - n24 * n31;
	let t22 = n21 * n33 - n23 * n31;
	let t23 = n21 * n32 - n22 * n31;
	n11 * (n42 * t11 - n43 * t12 + n44 * t13) - n12 * (n41 * t11 - n43 * t21 + n44 * t22) + n13 * (n41 * t12 - n42 * t21 + n44 * t23) - n14 * (n41 * t13 - n42 * t22 + n43 * t23)
}
/// `Matrix4.invert` (r187).
pub fn m_invert(te: &M4) -> M4 {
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
/// `Matrix4.determinantAffine`
pub fn m_determinant_affine(te: &M4) -> f64 {
	let (n11, n12, n13) = (te[0], te[4], te[8]);
	let (n21, n22, n23) = (te[1], te[5], te[9]);
	let (n31, n32, n33) = (te[2], te[6], te[10]);
	n11 * (n22 * n33 - n23 * n32) - n12 * (n21 * n33 - n23 * n31) + n13 * (n21 * n32 - n22 * n31)
}
/// `Matrix4.decompose` (r187) -> (position, quaternion, scale).
pub fn decompose(te: &M4) -> (V3, Q, V3) {
	let p = [te[12], te[13], te[14]];
	let det = m_determinant_affine(te);
	if det == 0.0 {
		return (p, Q_IDENTITY, [1.0; 3]);
	}
	let mut sx = length([te[0], te[1], te[2]]);
	let sy = length([te[4], te[5], te[6]]);
	let sz = length([te[8], te[9], te[10]]);
	if det < 0.0 {
		sx = -sx;
	}
	let mut r = *te;
	let (isx, isy, isz) = (1.0 / sx, 1.0 / sy, 1.0 / sz);
	r[0] *= isx;
	r[1] *= isx;
	r[2] *= isx;
	r[4] *= isy;
	r[5] *= isy;
	r[6] *= isy;
	r[8] *= isz;
	r[9] *= isz;
	r[10] *= isz;
	(p, q_from_rotation_matrix(&r), [sx, sy, sz])
}
/// `Matrix4.makeTranslation`
pub fn make_translation(x: f64, y: f64, z: f64) -> M4 {
	[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0]
}
/// `Matrix4.makeRotationFromQuaternion` (compose with no move and unit scale).
pub fn make_rotation(q: Q) -> M4 {
	compose([0.0; 3], q, [1.0; 3])
}

/// JS `Math.fround`.
pub fn f32r(x: f64) -> f64 {
	x as f32 as f64
}

// ------------------------------------------------------------------------------------------------------------------
// Color: hex strings in sRGB, held linear (three's ColorManagement with the sRGB working space conversion).

pub type Rgb = [f64; 3];

fn srgb_to_linear(c: f64) -> f64 {
	if c < 0.04045 {
		c * 0.0773993808
	} else {
		m::pow(c * 0.9478672986 + 0.0521327014, 2.4)
	}
}
/// `new Color(0xRRGGBB)` / `setHex`.
pub fn color_hex(hex: u32) -> Rgb {
	let c = |s: u32| srgb_to_linear(((hex >> s) & 255) as f64 / 255.0);
	[c(16), c(8), c(0)]
}
/// `new Color(style)` for the styles the looks are given: `#rgb`, `#rrggbb`. None for another style (a CSS name or
/// function: the JS has a table of names this port does not carry; no corpus tint uses one).
pub fn color_style(style: &str) -> Option<Rgb> {
	let h = style.trim().strip_prefix('#')?;
	if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
		return None;
	}
	match h.len() {
		3 => {
			let d = |i: usize| u32::from_str_radix(&h[i..i + 1], 16).unwrap() as f64 / 15.0;
			Some([srgb_to_linear(d(0)), srgb_to_linear(d(1)), srgb_to_linear(d(2))])
		}
		6 => Some(color_hex(u32::from_str_radix(h, 16).ok()?)),
		_ => None,
	}
}
pub fn color_mul(c: Rgb, k: f64) -> Rgb {
	[c[0] * k, c[1] * k, c[2] * k]
}
/// `Color.lerp(to, t)`
pub fn color_lerp(c: Rgb, to: Rgb, t: f64) -> Rgb {
	[c[0] + (to[0] - c[0]) * t, c[1] + (to[1] - c[1]) * t, c[2] + (to[2] - c[2]) * t]
}

// ------------------------------------------------------------------------------------------------------------------
// BufferGeometry

/// A `BufferGeometry`: attributes as three stores them (`Float32Array`), an index, groups.
#[derive(Debug, Clone, Default)]
pub struct Geometry {
	/// three's `type` (`BufferGeometry`, `BoxGeometry`, `SphereGeometry`, ...)
	pub kind: &'static str,
	pub position: Vec<f32>,
	pub normal: Option<Vec<f32>>,
	pub uv: Option<Vec<f32>>,
	pub color: Option<Vec<f32>>,
	pub index: Option<Vec<u32>>,
	/// (start, count, materialIndex)
	pub groups: Vec<(u32, u32, u32)>,
}

fn f32s(v: &[f64]) -> Vec<f32> {
	v.iter().map(|&x| x as f32).collect()
}

impl Geometry {
	pub fn new(kind: &'static str, position: &[f64], normal: Option<&[f64]>, uv: Option<&[f64]>) -> Geometry {
		Geometry { kind, position: f32s(position), normal: normal.map(f32s), uv: uv.map(f32s), ..Default::default() }
	}
	pub fn count(&self) -> usize {
		self.position.len() / 3
	}
	pub fn point(&self, i: usize) -> V3 {
		[self.position[i * 3] as f64, self.position[i * 3 + 1] as f64, self.position[i * 3 + 2] as f64]
	}
	/// `applyMatrix4`: positions by the matrix, normals by its normal matrix (and normalized).
	pub fn apply_matrix4(&mut self, mtx: &M4) -> &mut Self {
		for i in 0..self.count() {
			let p = apply_m4(self.point(i), mtx);
			for k in 0..3 {
				self.position[i * 3 + k] = p[k] as f32;
			}
		}
		if let Some(n) = self.normal.as_mut() {
			let nm = normal_matrix(mtx);
			for i in 0..n.len() / 3 {
				let v = [n[i * 3] as f64, n[i * 3 + 1] as f64, n[i * 3 + 2] as f64];
				let e = &nm;
				let (x, y, z) = (v[0], v[1], v[2]);
				let t = normalize([e[0] * x + e[3] * y + e[6] * z, e[1] * x + e[4] * y + e[7] * z, e[2] * x + e[5] * y + e[8] * z]);
				for k in 0..3 {
					n[i * 3 + k] = t[k] as f32;
				}
			}
		}
		self
	}
	pub fn translate(&mut self, x: f64, y: f64, z: f64) -> &mut Self {
		self.apply_matrix4(&make_translation(x, y, z))
	}
	pub fn apply_quaternion(&mut self, q: Q) -> &mut Self {
		self.apply_matrix4(&make_rotation(q))
	}
	/// `computeVertexNormals` then `normalizeNormals`.
	pub fn compute_vertex_normals(&mut self) {
		let n = self.count();
		let mut out = vec![0f32; n * 3];
		let p = |i: usize| self.point(i);
		let rd = |o: &Vec<f32>, i: usize| [o[i * 3] as f64, o[i * 3 + 1] as f64, o[i * 3 + 2] as f64];
		match &self.index {
			Some(index) => {
				for t in index.chunks(3) {
					let (va, vb, vc) = (t[0] as usize, t[1] as usize, t[2] as usize);
					let cb = cross(sub(p(vc), p(vb)), sub(p(va), p(vb)));
					for v in [va, vb, vc] {
						let s = add(rd(&out, v), cb);
						for k in 0..3 {
							out[v * 3 + k] = s[k] as f32;
						}
					}
				}
			}
			None => {
				let mut i = 0;
				while i < n {
					let cb = cross(sub(p(i + 2), p(i + 1)), sub(p(i), p(i + 1)));
					for v in [i, i + 1, i + 2] {
						for k in 0..3 {
							out[v * 3 + k] = cb[k] as f32;
						}
					}
					i += 3;
				}
			}
		}
		for i in 0..n {
			let v = normalize(rd(&out, i));
			for k in 0..3 {
				out[i * 3 + k] = v[k] as f32;
			}
		}
		self.normal = Some(out);
	}
	/// `new BufferGeometry().setFromPoints(points)`
	pub fn from_points(points: &[V3]) -> Geometry {
		let flat: Vec<f64> = points.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
		Geometry::new("BufferGeometry", &flat, None, None)
	}
}

/// `Matrix3.getNormalMatrix(m)`: the inverse transpose of the upper 3 x 3, row-major in `elements` order of three's
/// Matrix3 (column-major), returned as three's `elements`.
fn normal_matrix(m4: &M4) -> [f64; 9] {
	// setFromMatrix4
	let me = m4;
	let te = [me[0], me[1], me[2], me[4], me[5], me[6], me[8], me[9], me[10]];
	// Matrix3.invert
	let (n11, n21, n31, n12, n22, n32, n13, n23, n33) = (te[0], te[1], te[2], te[3], te[4], te[5], te[6], te[7], te[8]);
	let t11 = n33 * n22 - n32 * n23;
	let t12 = n32 * n13 - n33 * n12;
	let t13 = n23 * n12 - n22 * n13;
	let det = n11 * t11 + n21 * t12 + n31 * t13;
	let inv = if det == 0.0 {
		[0.0; 9]
	} else {
		let d = 1.0 / det;
		[
			t11 * d,
			(n31 * n23 - n33 * n21) * d,
			(n32 * n21 - n31 * n22) * d,
			t12 * d,
			(n33 * n11 - n31 * n13) * d,
			(n31 * n12 - n32 * n11) * d,
			t13 * d,
			(n21 * n13 - n23 * n11) * d,
			(n22 * n11 - n21 * n12) * d,
		]
	};
	// transpose
	[inv[0], inv[3], inv[6], inv[1], inv[4], inv[7], inv[2], inv[5], inv[8]]
}

/// `BoxGeometry(width, height, depth)` with one segment per side.
pub fn box_geometry(width: f64, height: f64, depth: f64) -> Geometry {
	let (mut vertices, mut normals, mut uvs, mut indices, mut groups) = (vec![], vec![], vec![], vec![], vec![]);
	let mut number_of_vertices = 0u32;
	let mut group_start = 0u32;
	// u, v, w as axis indices
	let mut plane = |u: usize, v: usize, w: usize, udir: f64, vdir: f64, width: f64, height: f64, depth: f64, mi: u32| {
		let (grid_x, grid_y) = (1u32, 1u32);
		let segment_width = width / grid_x as f64;
		let segment_height = height / grid_y as f64;
		let (width_half, height_half, depth_half) = (width / 2.0, height / 2.0, depth / 2.0);
		let (gx1, gy1) = (grid_x + 1, grid_y + 1);
		let mut vertex_counter = 0;
		let mut group_count = 0;
		for iy in 0..gy1 {
			let y = iy as f64 * segment_height - height_half;
			for ix in 0..gx1 {
				let x = ix as f64 * segment_width - width_half;
				let mut vec = [0.0; 3];
				vec[u] = x * udir;
				vec[v] = y * vdir;
				vec[w] = depth_half;
				vertices.extend_from_slice(&vec);
				let mut n = [0.0; 3];
				n[w] = if depth > 0.0 { 1.0 } else { -1.0 };
				normals.extend_from_slice(&n);
				uvs.push(ix as f64 / grid_x as f64);
				uvs.push(1.0 - iy as f64 / grid_y as f64);
				vertex_counter += 1;
			}
		}
		for iy in 0..grid_y {
			for ix in 0..grid_x {
				let a = number_of_vertices + ix + gx1 * iy;
				let b = number_of_vertices + ix + gx1 * (iy + 1);
				let c = number_of_vertices + (ix + 1) + gx1 * (iy + 1);
				let d = number_of_vertices + (ix + 1) + gx1 * iy;
				indices.extend_from_slice(&[a, b, d, b, c, d]);
				group_count += 6;
			}
		}
		groups.push((group_start, group_count, mi));
		group_start += group_count;
		number_of_vertices += vertex_counter;
	};
	plane(2, 1, 0, -1.0, -1.0, depth, height, width, 0);
	plane(2, 1, 0, 1.0, -1.0, depth, height, -width, 1);
	plane(0, 2, 1, 1.0, 1.0, width, depth, height, 2);
	plane(0, 2, 1, 1.0, -1.0, width, depth, -height, 3);
	plane(0, 1, 2, 1.0, -1.0, width, height, depth, 4);
	plane(0, 1, 2, -1.0, -1.0, width, height, -depth, 5);
	let mut g = Geometry::new("BoxGeometry", &vertices, Some(&normals), Some(&uvs));
	g.index = Some(indices);
	g.groups = groups;
	g
}

/// `SphereGeometry(radius, widthSegments, heightSegments)` (whole sphere).
pub fn sphere_geometry(radius: f64, width_segments: u32, height_segments: u32) -> Geometry {
	let ws = width_segments.max(3);
	let hs = height_segments.max(2);
	let (theta_start, theta_length, phi_start, phi_length) = (0.0, m::PI, 0.0, m::PI * 2.0);
	let theta_end = (theta_start + theta_length).min(m::PI);
	let (mut vertices, mut normals, mut uvs, mut indices) = (vec![], vec![], vec![], vec![]);
	let mut grid: Vec<Vec<u32>> = vec![];
	let mut index = 0u32;
	for iy in 0..=hs {
		let mut row = vec![];
		let v = iy as f64 / hs as f64;
		let theta = theta_start + v * theta_length;
		let y = radius * m::cos(theta);
		let ring_radius = m::sqrt(radius * radius - y * y);
		let mut u_offset = 0.0;
		if iy == 0 && theta_start == 0.0 {
			u_offset = 0.5 / ws as f64;
		} else if iy == hs && theta_end == m::PI {
			u_offset = -0.5 / ws as f64;
		}
		for ix in 0..=ws {
			let u = ix as f64 / ws as f64;
			let phi = phi_start + u * phi_length;
			let vx = [-ring_radius * m::cos(phi), y, ring_radius * m::sin(phi)];
			vertices.extend_from_slice(&vx);
			let n = normalize(vx);
			normals.extend_from_slice(&n);
			uvs.push(u + u_offset);
			uvs.push(1.0 - v);
			row.push(index);
			index += 1;
		}
		grid.push(row);
	}
	for iy in 0..hs as usize {
		for ix in 0..ws as usize {
			let a = grid[iy][ix + 1];
			let b = grid[iy][ix];
			let c = grid[iy + 1][ix];
			let d = grid[iy + 1][ix + 1];
			if iy != 0 || theta_start > 0.0 {
				indices.extend_from_slice(&[a, b, d]);
			}
			if iy != hs as usize - 1 || theta_end < m::PI {
				indices.extend_from_slice(&[b, c, d]);
			}
		}
	}
	let mut g = Geometry::new("SphereGeometry", &vertices, Some(&normals), Some(&uvs));
	g.index = Some(indices);
	g
}

/// `CylinderGeometry(radiusTop, radiusBottom, height, radialSegments)` (one height segment, closed, whole turn);
/// `ConeGeometry(radius, height, radialSegments)` is `CylinderGeometry(0, radius, ...)` with its own type.
pub fn cylinder_geometry(radius_top: f64, radius_bottom: f64, height: f64, radial_segments: u32, kind: &'static str) -> Geometry {
	let height_segments = 1u32;
	let (theta_start, theta_length) = (0.0, m::PI * 2.0);
	let (mut vertices, mut normals, mut uvs, mut indices, mut groups) = (vec![], vec![], vec![], vec![], vec![]);
	let mut index = 0u32;
	let mut index_array: Vec<Vec<u32>> = vec![];
	let half_height = height / 2.0;
	let mut group_start = 0u32;
	// torso
	{
		let mut group_count = 0;
		let slope = (radius_bottom - radius_top) / height;
		for y in 0..=height_segments {
			let mut row = vec![];
			let v = y as f64 / height_segments as f64;
			let radius = v * (radius_bottom - radius_top) + radius_top;
			for x in 0..=radial_segments {
				let u = x as f64 / radial_segments as f64;
				let theta = u * theta_length + theta_start;
				let (sin_t, cos_t) = (m::sin(theta), m::cos(theta));
				vertices.extend_from_slice(&[radius * sin_t, -v * height + half_height, radius * cos_t]);
				let n = normalize([sin_t, slope, cos_t]);
				normals.extend_from_slice(&n);
				uvs.push(u);
				uvs.push(1.0 - v);
				row.push(index);
				index += 1;
			}
			index_array.push(row);
		}
		for x in 0..radial_segments as usize {
			for y in 0..height_segments as usize {
				let a = index_array[y][x];
				let b = index_array[y + 1][x];
				let c = index_array[y + 1][x + 1];
				let d = index_array[y][x + 1];
				if radius_top > 0.0 || y != 0 {
					indices.extend_from_slice(&[a, b, d]);
					group_count += 3;
				}
				if radius_bottom > 0.0 || y != height_segments as usize - 1 {
					indices.extend_from_slice(&[b, c, d]);
					group_count += 3;
				}
			}
		}
		groups.push((group_start, group_count, 0));
		group_start += group_count;
	}
	let mut cap = |top: bool, index: &mut u32, vertices: &mut Vec<f64>, normals: &mut Vec<f64>, uvs: &mut Vec<f64>, indices: &mut Vec<u32>| {
		let center_start = *index;
		let mut group_count = 0;
		let radius = if top { radius_top } else { radius_bottom };
		let sign = if top { 1.0 } else { -1.0 };
		for _ in 1..=radial_segments {
			vertices.extend_from_slice(&[0.0, half_height * sign, 0.0]);
			normals.extend_from_slice(&[0.0, sign, 0.0]);
			uvs.extend_from_slice(&[0.5, 0.5]);
			*index += 1;
		}
		let center_end = *index;
		for x in 0..=radial_segments {
			let u = x as f64 / radial_segments as f64;
			let theta = u * theta_length + theta_start;
			let (cos_t, sin_t) = (m::cos(theta), m::sin(theta));
			vertices.extend_from_slice(&[radius * sin_t, half_height * sign, radius * cos_t]);
			normals.extend_from_slice(&[0.0, sign, 0.0]);
			uvs.push(cos_t * 0.5 + 0.5);
			uvs.push(sin_t * 0.5 * sign + 0.5);
			*index += 1;
		}
		for x in 0..radial_segments {
			let c = center_start + x;
			let i = center_end + x;
			if top {
				indices.extend_from_slice(&[i, i + 1, c]);
			} else {
				indices.extend_from_slice(&[i + 1, i, c]);
			}
			group_count += 3;
		}
		groups.push((group_start, group_count, if top { 1 } else { 2 }));
		group_start += group_count;
	};
	if radius_top > 0.0 {
		cap(true, &mut index, &mut vertices, &mut normals, &mut uvs, &mut indices);
	}
	if radius_bottom > 0.0 {
		cap(false, &mut index, &mut vertices, &mut normals, &mut uvs, &mut indices);
	}
	let mut g = Geometry::new(kind, &vertices, Some(&normals), Some(&uvs));
	g.index = Some(indices);
	g.groups = groups;
	g
}

/// `CapsuleGeometry(radius, height, capSegments, radialSegments)` (r187, one height segment).
pub fn capsule_geometry(radius: f64, height: f64, cap_segments: u32, radial_segments: u32) -> Geometry {
	let height = height.max(0.0);
	let cap_segments = cap_segments.max(1);
	let radial_segments = radial_segments.max(3);
	let height_segments = 1u32;
	let (mut vertices, mut normals, mut uvs, mut indices) = (vec![], vec![], vec![], vec![]);
	let half_height = height / 2.0;
	let cap_arc_length = (m::PI / 2.0) * radius;
	let cylinder_part_length = height;
	let total_arc_length = 2.0 * cap_arc_length + cylinder_part_length;
	let num_vertical = cap_segments * 2 + height_segments;
	let vertices_per_row = radial_segments + 1;
	for iy in 0..=num_vertical {
		let (current_arc_length, profile_y, profile_radius, normal_y);
		if iy <= cap_segments {
			let sp = iy as f64 / cap_segments as f64;
			let angle = (sp * m::PI) / 2.0;
			profile_y = -half_height - radius * m::cos(angle);
			profile_radius = radius * m::sin(angle);
			normal_y = -radius * m::cos(angle);
			current_arc_length = sp * cap_arc_length;
		} else if iy <= cap_segments + height_segments {
			let sp = (iy - cap_segments) as f64 / height_segments as f64;
			profile_y = -half_height + sp * height;
			profile_radius = radius;
			normal_y = 0.0;
			current_arc_length = cap_arc_length + sp * cylinder_part_length;
		} else {
			let sp = (iy - cap_segments - height_segments) as f64 / cap_segments as f64;
			let angle = (sp * m::PI) / 2.0;
			profile_y = half_height + radius * m::sin(angle);
			profile_radius = radius * m::cos(angle);
			normal_y = radius * m::sin(angle);
			current_arc_length = cap_arc_length + cylinder_part_length + sp * cap_arc_length;
		}
		let v = 0f64.max(1f64.min(current_arc_length / total_arc_length));
		let mut u_offset = 0.0;
		if iy == 0 {
			u_offset = 0.5 / radial_segments as f64;
		} else if iy == num_vertical {
			u_offset = -0.5 / radial_segments as f64;
		}
		for ix in 0..=radial_segments {
			let u = ix as f64 / radial_segments as f64;
			let theta = u * m::PI * 2.0;
			let (sin_t, cos_t) = (m::sin(theta), m::cos(theta));
			vertices.extend_from_slice(&[-profile_radius * cos_t, profile_y, profile_radius * sin_t]);
			let n = normalize([-profile_radius * cos_t, normal_y, profile_radius * sin_t]);
			normals.extend_from_slice(&n);
			uvs.push(u + u_offset);
			uvs.push(v);
		}
		if iy > 0 {
			let prev = (iy - 1) * vertices_per_row;
			for ix in 0..radial_segments {
				let (i1, i2, i3, i4) = (prev + ix, prev + ix + 1, iy * vertices_per_row + ix, iy * vertices_per_row + ix + 1);
				indices.extend_from_slice(&[i1, i2, i3, i2, i4, i3]);
			}
		}
	}
	let mut g = Geometry::new("CapsuleGeometry", &vertices, Some(&normals), Some(&uvs));
	g.index = Some(indices);
	g
}

/// `Triangle.getNormal(a, b, c)`
pub fn triangle_normal(a: V3, b: V3, c: V3) -> V3 {
	let t = cross(sub(c, b), sub(a, b));
	let l = length_sq(t);
	if l > 0.0 {
		scale(t, 1.0 / m::sqrt(l))
	} else {
		[0.0; 3]
	}
}

/// JS `Math.round` as an integer key.
fn js_round(x: f64) -> i64 {
	m::round(x) as i64
}

/// `EdgesGeometry(geometry, thresholdAngle)`: an insertion-ordered map of half edges, as three's `Map`.
pub fn edges_geometry(geometry: &Geometry, threshold_angle: f64) -> Geometry {
	let precision = m::pow(10.0, 4.0);
	let threshold_dot = m::cos(m::PI / 180.0 * threshold_angle);
	let index_count = geometry.index.as_ref().map(|i| i.len()).unwrap_or(geometry.count());
	// the Map: key -> slot in `order`; slot: Some((index0, index1, normal)) or None (matched)
	let mut at: std::collections::HashMap<(i64, i64, i64, i64, i64, i64), usize> = std::collections::HashMap::new();
	let mut order: Vec<Option<(usize, usize, V3)>> = vec![];
	let mut vertices: Vec<f64> = vec![];
	let mut i = 0;
	while i < index_count {
		let idx = match &geometry.index {
			Some(ix) => [ix[i] as usize, ix[i + 1] as usize, ix[i + 2] as usize],
			None => [i, i + 1, i + 2],
		};
		let tri = [geometry.point(idx[0]), geometry.point(idx[1]), geometry.point(idx[2])];
		let normal = triangle_normal(tri[0], tri[1], tri[2]);
		let hash = |v: V3| (js_round(v[0] * precision), js_round(v[1] * precision), js_round(v[2] * precision));
		let h = [hash(tri[0]), hash(tri[1]), hash(tri[2])];
		if h[0] == h[1] || h[1] == h[2] || h[2] == h[0] {
			i += 3;
			continue;
		}
		for j in 0..3 {
			let jn = (j + 1) % 3;
			let (a, b) = (h[j], h[jn]);
			let key = (a.0, a.1, a.2, b.0, b.1, b.2);
			let rev = (b.0, b.1, b.2, a.0, a.1, a.2);
			let sibling = at.get(&rev).and_then(|&s| order[s].map(|e| (s, e)));
			if let Some((slot, (_, _, sn))) = sibling {
				if dot(normal, sn) <= threshold_dot {
					vertices.extend_from_slice(&tri[j]);
					vertices.extend_from_slice(&tri[jn]);
				}
				order[slot] = None;
			} else if !at.contains_key(&key) {
				at.insert(key, order.len());
				order.push(Some((idx[j], idx[jn], normal)));
			}
		}
		i += 3;
	}
	for (i0, i1, _) in order.into_iter().flatten() {
		vertices.extend_from_slice(&geometry.point(i0));
		vertices.extend_from_slice(&geometry.point(i1));
	}
	Geometry::new("EdgesGeometry", &vertices, None, None)
}

// ------------------------------------------------------------------------------------------------------------------
// Materials

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MatKind {
	Standard,
	Basic,
	Line,
}

/// One of the looks' materials: what they set; every other property is three's default for the kind.
#[derive(Debug, Clone)]
pub struct Mat {
	pub kind: MatKind,
	pub color: Rgb,
	pub roughness: f64,
	pub metalness: f64,
	pub env_map_intensity: f64,
	pub emissive: Rgb,
	pub emissive_intensity: f64,
	/// 0 front, 1 back, 2 double
	pub side: u8,
	pub vertex_colors: bool,
	pub polygon_offset: bool,
	pub polygon_offset_factor: f64,
	pub polygon_offset_units: f64,
}

impl Mat {
	pub fn new(kind: MatKind, color: Rgb) -> Mat {
		Mat { kind, color, roughness: 1.0, metalness: 0.0, env_map_intensity: 1.0, emissive: [0.0; 3], emissive_intensity: 1.0, side: 0, vertex_colors: false, polygon_offset: false, polygon_offset_factor: 0.0, polygon_offset_units: 0.0 }
	}
	pub fn standard(color: Rgb, roughness: f64, metalness: f64) -> Mat {
		Mat { roughness, metalness, ..Mat::new(MatKind::Standard, color) }
	}
	pub fn offset(mut self, factor: f64, units: f64) -> Mat {
		self.polygon_offset = true;
		self.polygon_offset_factor = factor;
		self.polygon_offset_units = units;
		self
	}
	pub fn type_name(&self) -> &'static str {
		match self.kind {
			MatKind::Standard => "MeshStandardMaterial",
			MatKind::Basic => "MeshBasicMaterial",
			MatKind::Line => "LineBasicMaterial",
		}
	}
	/// The material as module-cases.mjs writes it: three's defaults for the kind with this material's own values.
	pub fn to_json(&self) -> Value {
		let base = match self.kind {
			MatKind::Standard => STANDARD_DEFAULTS,
			MatKind::Basic => BASIC_DEFAULTS,
			MatKind::Line => LINE_DEFAULTS,
		};
		let mut v = json::parse(base).expect("material defaults parse");
		let col = |c: Rgb| Value::obj(vec![("color", Value::Arr(c.iter().map(|&x| Value::num(x)).collect()))]);
		v.set("color", col(self.color));
		if self.kind != MatKind::Line {
			v.set("side", Value::num(self.side as f64));
			v.set("vertexColors", Value::Bool(self.vertex_colors));
			v.set("polygonOffset", Value::Bool(self.polygon_offset));
			v.set("polygonOffsetFactor", Value::num(self.polygon_offset_factor));
			v.set("polygonOffsetUnits", Value::num(self.polygon_offset_units));
		}
		if self.kind == MatKind::Standard {
			v.set("roughness", Value::num(self.roughness));
			v.set("metalness", Value::num(self.metalness));
			v.set("envMapIntensity", Value::num(self.env_map_intensity));
			v.set("emissive", col(self.emissive));
			v.set("emissiveIntensity", Value::num(self.emissive_intensity));
		}
		v
	}
	/// The draw list's material.
	pub fn to_frame(&self) -> crate::frame::Material {
		use crate::frame::{Blend, Material, MaterialBase, Side};
		let base = MaterialBase {
			opacity: 1.0,
			transparent: false,
			side: match self.side {
				1 => Side::Back,
				2 => Side::Double,
				_ => Side::Front,
			},
			blend: Blend::Normal,
			depth_test: true,
			depth_write: true,
			alpha_test: 0.0,
			vertex_colors: self.vertex_colors,
			polygon_offset: self.polygon_offset.then_some((self.polygon_offset_factor as f32, self.polygon_offset_units as f32)),
			tone_mapped: true,
			fog: true,
		};
		let color = [self.color[0] as f32, self.color[1] as f32, self.color[2] as f32];
		match self.kind {
			MatKind::Standard => Material::Standard {
				base,
				color,
				roughness: self.roughness as f32,
				metalness: self.metalness as f32,
				emissive: [self.emissive[0] as f32, self.emissive[1] as f32, self.emissive[2] as f32],
				emissive_intensity: self.emissive_intensity as f32,
				flat_shading: false,
				map: None,
				normal_map: None,
				roughness_map: None,
				env_map_intensity: self.env_map_intensity as f32,
			},
			MatKind::Basic => Material::Basic { base, color, map: None },
			MatKind::Line => Material::Line { base, color, width: 1.0 },
		}
	}
}

// three r187's constructor defaults of the three kinds, as module-cases.mjs serializes them.
const STANDARD_DEFAULTS: &str = concat!(
	r#"{"type":"MeshStandardMaterial","#,
	r#""isMaterial":true,"name":"","blending":1,"side":0,"vertexColors":false,"opacity":1,"transparent":false,"alphaHash":false,"blendSrc":204,"blendDst":205,"blendEquation":100,"blendSrcAlpha":null,"blendDstAlpha":null,"blendEquationAlpha":null,"blendColor":{"color":[0,0,0]},"blendAlpha":0,"depthFunc":3,"depthTest":true,"depthWrite":true,"stencilWriteMask":255,"stencilFunc":519,"stencilRef":0,"stencilFuncMask":255,"stencilFail":7680,"stencilZFail":7680,"stencilZPass":7680,"stencilWrite":false,"clippingPlanes":null,"clipIntersection":false,"clipShadows":false,"shadowSide":null,"colorWrite":true,"precision":null,"polygonOffset":false,"polygonOffsetFactor":0,"polygonOffsetUnits":0,"dithering":false,"alphaToCoverage":false,"premultipliedAlpha":false,"forceSinglePass":false,"allowOverride":true,"visible":true,"toneMapped":true,"userData":{},"version":0"#,
	r#","isMeshStandardMaterial":true,"defines":{"STANDARD":""},"color":{"color":[1,1,1]},"roughness":1,"metalness":0,"map":null,"lightMap":null,"lightMapIntensity":1,"aoMap":null,"aoMapIntensity":1,"emissive":{"color":[0,0,0]},"emissiveIntensity":1,"emissiveMap":null,"bumpMap":null,"bumpScale":1,"normalMap":null,"normalMapType":0,"normalScale":{"vec":[1,1]},"displacementMap":null,"displacementScale":1,"displacementBias":0,"roughnessMap":null,"metalnessMap":null,"alphaMap":null,"envMap":null,"envMapRotation":{"euler":[0,0,0,"XYZ"]},"envMapIntensity":1,"wireframe":false,"wireframeLinewidth":1,"wireframeLinecap":"round","wireframeLinejoin":"round","flatShading":false,"fog":true}"#
);
const BASIC_DEFAULTS: &str = concat!(
	r#"{"type":"MeshBasicMaterial","#,
	r#""isMaterial":true,"name":"","blending":1,"side":0,"vertexColors":false,"opacity":1,"transparent":false,"alphaHash":false,"blendSrc":204,"blendDst":205,"blendEquation":100,"blendSrcAlpha":null,"blendDstAlpha":null,"blendEquationAlpha":null,"blendColor":{"color":[0,0,0]},"blendAlpha":0,"depthFunc":3,"depthTest":true,"depthWrite":true,"stencilWriteMask":255,"stencilFunc":519,"stencilRef":0,"stencilFuncMask":255,"stencilFail":7680,"stencilZFail":7680,"stencilZPass":7680,"stencilWrite":false,"clippingPlanes":null,"clipIntersection":false,"clipShadows":false,"shadowSide":null,"colorWrite":true,"precision":null,"polygonOffset":false,"polygonOffsetFactor":0,"polygonOffsetUnits":0,"dithering":false,"alphaToCoverage":false,"premultipliedAlpha":false,"forceSinglePass":false,"allowOverride":true,"visible":true,"toneMapped":true,"userData":{},"version":0"#,
	r#","isMeshBasicMaterial":true,"color":{"color":[1,1,1]},"map":null,"lightMap":null,"lightMapIntensity":1,"aoMap":null,"aoMapIntensity":1,"specularMap":null,"alphaMap":null,"envMap":null,"envMapRotation":{"euler":[0,0,0,"XYZ"]},"combine":0,"reflectivity":1,"refractionRatio":0.98,"wireframe":false,"wireframeLinewidth":1,"wireframeLinecap":"round","wireframeLinejoin":"round","fog":true}"#
);
const LINE_DEFAULTS: &str = concat!(
	r#"{"type":"LineBasicMaterial","#,
	r#""isMaterial":true,"name":"","blending":1,"side":0,"vertexColors":false,"opacity":1,"transparent":false,"alphaHash":false,"blendSrc":204,"blendDst":205,"blendEquation":100,"blendSrcAlpha":null,"blendDstAlpha":null,"blendEquationAlpha":null,"blendColor":{"color":[0,0,0]},"blendAlpha":0,"depthFunc":3,"depthTest":true,"depthWrite":true,"stencilWriteMask":255,"stencilFunc":519,"stencilRef":0,"stencilFuncMask":255,"stencilFail":7680,"stencilZFail":7680,"stencilZPass":7680,"stencilWrite":false,"clippingPlanes":null,"clipIntersection":false,"clipShadows":false,"shadowSide":null,"colorWrite":true,"precision":null,"polygonOffset":false,"polygonOffsetFactor":0,"polygonOffsetUnits":0,"dithering":false,"alphaToCoverage":false,"premultipliedAlpha":false,"forceSinglePass":false,"allowOverride":true,"visible":true,"toneMapped":true,"userData":{},"version":0"#,
	r#","isLineBasicMaterial":true,"color":{"color":[1,1,1]},"map":null,"linewidth":1,"linecap":"round","linejoin":"round","fog":true}"#
);

// ------------------------------------------------------------------------------------------------------------------
// Object3D graph

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
	Group,
	Mesh,
	LineSegments,
	Line,
}

impl Kind {
	pub fn name(&self) -> &'static str {
		match self {
			Kind::Group => "Group",
			Kind::Mesh => "Mesh",
			Kind::LineSegments => "LineSegments",
			Kind::Line => "Line",
		}
	}
}

#[derive(Debug, Clone)]
pub struct Node {
	pub kind: Kind,
	pub position: V3,
	pub quaternion: Q,
	pub scale: V3,
	pub visible: bool,
	pub cast_shadow: bool,
	pub receive_shadow: bool,
	pub geometry: Option<usize>,
	pub material: Option<usize>,
	/// userData.hand: "Left:open", "Right:fist", ...
	pub hand: Option<String>,
	pub children: Vec<usize>,
	pub parent: Option<usize>,
}

impl Node {
	pub fn new(kind: Kind) -> Node {
		Node { kind, position: [0.0; 3], quaternion: Q_IDENTITY, scale: [1.0; 3], visible: true, cast_shadow: false, receive_shadow: false, geometry: None, material: None, hand: None, children: vec![], parent: None }
	}
}

/// A node graph with its geometries and materials (shared by index, as three shares objects).
#[derive(Debug, Clone, Default)]
pub struct Graph {
	pub nodes: Vec<Node>,
	pub geometries: Vec<Geometry>,
	pub materials: Vec<Mat>,
}

impl Graph {
	pub fn node(&mut self, kind: Kind, parent: Option<usize>) -> usize {
		let i = self.nodes.len();
		let mut n = Node::new(kind);
		n.parent = parent;
		self.nodes.push(n);
		if let Some(p) = parent {
			self.nodes[p].children.push(i);
		}
		i
	}
	pub fn geometry(&mut self, g: Geometry) -> usize {
		self.geometries.push(g);
		self.geometries.len() - 1
	}
	pub fn material(&mut self, m: Mat) -> usize {
		self.materials.push(m);
		self.materials.len() - 1
	}
	/// A drawn node with its geometry and material.
	pub fn mesh(&mut self, kind: Kind, parent: Option<usize>, geometry: usize, material: usize) -> usize {
		let i = self.node(kind, parent);
		self.nodes[i].geometry = Some(geometry);
		self.nodes[i].material = Some(material);
		i
	}
	/// three's `traverse` order from `root` (the node, then each child in order).
	pub fn traverse(&self, root: usize) -> Vec<usize> {
		let mut out = vec![];
		let mut stack = vec![root];
		while let Some(i) = stack.pop() {
			out.push(i);
			for &c in self.nodes[i].children.iter().rev() {
				stack.push(c);
			}
		}
		out
	}
	/// `updateMatrixWorld(true)` from `root` under `parent_world`: every node's matrixWorld (by node index).
	pub fn world(&self, root: usize, parent_world: Option<&M4>) -> Vec<M4> {
		let mut w = vec![IDENTITY; self.nodes.len()];
		for i in self.traverse(root) {
			let n = &self.nodes[i];
			let local = compose(n.position, n.quaternion, n.scale);
			w[i] = match n.parent {
				Some(p) if i != root => m_mul(&w[p], &local),
				_ => match parent_world {
					Some(pw) => m_mul(pw, &local),
					None => local,
				},
			};
		}
		w
	}
	/// Whether a node and all its ancestors up to `root` are visible.
	pub fn shown(&self, root: usize, i: usize) -> bool {
		let mut at = Some(i);
		while let Some(n) = at {
			if !self.nodes[n].visible {
				return false;
			}
			if n == root {
				break;
			}
			at = self.nodes[n].parent;
		}
		true
	}
}

// ------------------------------------------------------------------------------------------------------------------
// A look: { object3D, setPose }

/// What a look's `setPose` moves.
#[derive(Debug, Clone)]
pub enum Poser {
	/// parts.js createJointRig: the 17 joint groups; with hands, block.js and cube.js show one hand shape per side
	/// (`[side][0 open, 1 fist]` node lists).
	Joints { joints: Vec<usize>, hands: Option<[[Vec<usize>; 2]; 2]> },
	Stick(crate::look_stick::Stick),
	Slab(crate::look_slab::Slab),
}

#[derive(Debug, Clone)]
pub struct Look {
	pub graph: Graph,
	pub root: usize,
	pub poser: Poser,
}

impl Look {
	/// `setPose(pos, quat, frame, grip)`; `grip` `[Left, Right]` closed hands (block and cube looks).
	pub fn set_pose(&mut self, pos: &[f64], quat: &[f64], frame: usize, grip: Option<[bool; 2]>) {
		match &mut self.poser {
			Poser::Joints { joints, hands } => {
				crate::look_parts::set_joint_pose(&mut self.graph, joints, pos, quat, frame);
				if let Some(h) = hands {
					for side in 0..2 {
						let closed = grip.map(|g| g[side]).unwrap_or(false);
						for &o in &h[side][0] {
							self.graph.nodes[o].visible = !closed;
						}
						for &o in &h[side][1] {
							self.graph.nodes[o].visible = closed;
						}
					}
				}
			}
			Poser::Stick(s) => {
				let s = s.clone();
				s.set_pose(&mut self.graph, pos, quat, frame);
			}
			Poser::Slab(s) => {
				let s = s.clone();
				s.set_pose(&mut self.graph, pos, quat, frame);
			}
		}
	}
	/// The look's drawn nodes as a fragment (world matrices from `root_world`, or the root's own place).
	pub fn fragment(&self) -> Fragment {
		to_fragment(&self.graph, self.root, None)
	}
}

/// `LOOKS[name]({ tint, colour })`; None for a name LOOKS does not have.
pub fn build(name: &str, tint: Option<&str>, colour: Option<&str>) -> Option<Result<Look, String>> {
	let tint_rgb = match tint {
		None => color_style(crate::look_parts::DEFAULT_TINT).unwrap(),
		Some(t) => match color_style(t) {
			Some(c) => c,
			None => return Some(Err(format!("tint {t:?}: a colour style the port does not read"))),
		},
	};
	let colour_rgb = match colour {
		None => None,
		Some(c) => match color_style(c) {
			Some(c) => Some(c),
			None => return Some(Err(format!("colour {c:?}: a colour style the port does not read"))),
		},
	};
	Some(Ok(match name {
		"box" => crate::look_box::build(tint_rgb),
		"capsule" => crate::look_capsule::build(tint_rgb),
		"stick" => crate::look_stick::build(tint_rgb),
		"man" => crate::look_mannequin::build(crate::look_mannequin::Figure::Man, tint_rgb),
		"woman" => crate::look_mannequin::build(crate::look_mannequin::Figure::Woman, tint_rgb),
		"block" => crate::look_block::build(tint_rgb, colour_rgb),
		"cube" => crate::look_cube::build(),
		"slab" => crate::look_slab::build(tint_rgb, colour_rgb, true),
		"slab-core" => crate::look_slab::build(tint_rgb, colour_rgb, false),
		_ => return None,
	}))
}

/// The look names (`LOOKS`): box, capsule, stick, man, woman, block, cube, slab, slab-core.
pub const NAMES: [&str; 9] = ["box", "capsule", "stick", "man", "woman", "block", "cube", "slab", "slab-core"];

/// `sizedLook(look, scale)`'s setPose: the clip's arrays at `frame` taken to the look's own size (pos / scale into a
/// Float32Array), the look's root scaled.
pub fn sized_set_pose(look: &mut Look, scale_: f64, p: &[f64], q: &[f64], frame: usize, grip: Option<[bool; 2]>) {
	if scale_ == 1.0 {
		look.set_pose(p, q, frame, grip);
		return;
	}
	let n = JOINT_COUNT;
	look.graph.nodes[look.root].scale = [scale_; 3];
	let pos: Vec<f64> = (0..n * 3).map(|i| f32r(p[frame * n * 3 + i] / scale_)).collect();
	let quat: Vec<f64> = q[frame * n * 4..(frame + 1) * n * 4].to_vec();
	look.set_pose(&pos, &quat, 0, grip);
}

/// `LOOKS[name]({ tint, colour })` posed by 17 joints (`setPose`), and `sizedLook` at `scale`.
pub fn look(name: &str, tint: Option<&str>, colour: Option<&str>, scale_: f64, pos: &[f64], quat: &[f64]) -> Option<Fragment> {
	let mut l = build(name, tint, colour)?.ok()?;
	if scale_ != 1.0 {
		l.graph.nodes[l.root].scale = [scale_; 3];
	}
	sized_set_pose(&mut l, scale_, pos, quat, 0, None);
	Some(l.fragment())
}

/// Every drawn node of `root`'s graph (shown, with a geometry) as an item, in traversal order.
pub fn to_fragment(g: &Graph, root: usize, parent_world: Option<&M4>) -> Fragment {
	use crate::frame::{Item, Layer, MaterialId, Mesh, MeshId, PickId, Topology};
	let world = g.world(root, parent_world);
	let mut f = Fragment::default();
	let mut mesh_of = vec![None; g.geometries.len()];
	let mut mat_of = vec![None; g.materials.len()];
	for i in g.traverse(root) {
		let n = &g.nodes[i];
		let (Some(gi), Some(mi)) = (n.geometry, n.material) else { continue };
		if !g.shown(root, i) {
			continue;
		}
		let topology = match n.kind {
			Kind::Mesh => Topology::Triangles,
			Kind::LineSegments => Topology::Lines,
			Kind::Line => Topology::LineStrip,
			Kind::Group => continue,
		};
		let mesh = *mesh_of[gi].get_or_insert_with(|| {
			let geo = &g.geometries[gi];
			let tri = |v: &Vec<f32>| v.chunks(3).map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>();
			f.meshes.push(Mesh {
				positions: tri(&geo.position),
				normals: geo.normal.as_ref().map(tri).unwrap_or_default(),
				uvs: geo.uv.as_ref().map(|v| v.chunks(2).map(|c| [c[0], c[1]]).collect()).unwrap_or_default(),
				colors: geo.color.as_ref().map(tri).unwrap_or_default(),
				indices: geo.index.clone().unwrap_or_default(),
				topology: Some(topology),
				groups: geo.groups.clone(),
			});
			f.meshes.len() as u32 - 1
		});
		let mat = *mat_of[mi].get_or_insert_with(|| {
			f.materials.push(g.materials[mi].to_frame());
			f.materials.len() as u32 - 1
		});
		let mut transform = [0f32; 16];
		for k in 0..16 {
			transform[k] = world[i][k] as f32;
		}
		f.items.push(Item {
			mesh: MeshId(mesh),
			transform,
			materials: vec![MaterialId(mat)],
			pick: PickId(0),
			pick_sub: 0,
			visible: true,
			cast_shadow: n.cast_shadow,
			receive_shadow: n.receive_shadow,
			outline: false,
			render_order: 0,
			layer: Layer::Both,
		});
	}
	f
}

// ------------------------------------------------------------------------------------------------------------------
// The measure

/// Values the same by the pass line: numbers by `same_num`, the rest exactly; None or the first difference.
pub fn same_value(a: &Value, b: &Value, path: &str) -> Option<String> {
	match (a, b) {
		(Value::Num(x), Value::Num(y)) => (!same_num(*x, *y)).then(|| format!("{path}: {x} vs {y}")),
		(Value::Arr(x), Value::Arr(y)) => {
			if x.len() != y.len() {
				return Some(format!("{path}: length {} vs {}", x.len(), y.len()));
			}
			x.iter().zip(y).enumerate().find_map(|(i, (p, q))| same_value(p, q, &format!("{path}[{i}]")))
		}
		(Value::Obj(x), Value::Obj(y)) => {
			let mut kx: Vec<&String> = x.iter().map(|(k, _)| k).collect();
			let mut ky: Vec<&String> = y.iter().map(|(k, _)| k).collect();
			kx.sort();
			ky.sort();
			if kx != ky {
				return Some(format!("{path}: keys {kx:?} vs {ky:?}"));
			}
			x.iter().find_map(|(k, v)| same_value(v, b.get(k).unwrap(), &format!("{path}.{k}")))
		}
		_ => (a != b).then(|| format!("{path}: {} vs {}", a.to_json(), b.to_json())),
	}
}

/// A typed array as module-cases.mjs writes it, as numbers.
pub fn typed_values(v: &Value) -> Option<Vec<f64>> {
	let (kind, b) = crate::cases::typed_bytes(v)?;
	let le = |i: usize, n: usize| -> &[u8] { &b[i * n..i * n + n] };
	Some(match kind.as_str() {
		"Float32Array" => (0..b.len() / 4).map(|i| f32::from_le_bytes(le(i, 4).try_into().unwrap()) as f64).collect(),
		"Float64Array" => (0..b.len() / 8).map(|i| f64::from_le_bytes(le(i, 8).try_into().unwrap())).collect(),
		"Uint32Array" => (0..b.len() / 4).map(|i| u32::from_le_bytes(le(i, 4).try_into().unwrap()) as f64).collect(),
		"Uint16Array" => (0..b.len() / 2).map(|i| u16::from_le_bytes(le(i, 2).try_into().unwrap()) as f64).collect(),
		_ => b.iter().map(|&x| x as f64).collect(),
	})
}

fn nums_of(v: Option<&Value>) -> Vec<f64> {
	v.and_then(Value::as_arr).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default()
}

/// One geometry against its serialized record (`{ geometry: { attributes, index, groups, drawRange } }`).
pub fn same_geometry(g: &Geometry, rec: &Value) -> Option<String> {
	let rec = rec.get("geometry").unwrap_or(rec);
	let attrs = rec.get("attributes").and_then(Value::as_obj).unwrap_or(&[]);
	let mine: Vec<(&str, usize, &Vec<f32>)> = [("position", 3, Some(&g.position)), ("normal", 3, g.normal.as_ref()), ("uv", 2, g.uv.as_ref()), ("color", 3, g.color.as_ref())]
		.into_iter()
		.filter_map(|(k, n, v)| v.map(|v| (k, n, v)))
		.collect();
	let mut names: Vec<&str> = attrs.iter().map(|(k, _)| k.as_str()).collect();
	let mut my_names: Vec<&str> = mine.iter().map(|(k, _, _)| *k).collect();
	names.sort();
	my_names.sort();
	if names != my_names {
		return Some(format!("attributes {names:?} vs {my_names:?}"));
	}
	for (k, size, v) in &mine {
		let a = rec.path(&["attributes", k]).unwrap();
		if a.get("itemSize").and_then(Value::as_f64) != Some(*size as f64) {
			return Some(format!("{k}: itemSize"));
		}
		let js = typed_values(a.get("data")?).unwrap_or_default();
		let ours: Vec<f64> = v.iter().map(|&x| x as f64).collect();
		if let Some(d) = crate::measure::first_num_diff(&js, &ours) {
			return Some(format!("{k} {d}"));
		}
	}
	let js_index = rec.get("index").filter(|v| !v.is_null()).and_then(typed_values);
	let my_index = g.index.as_ref().map(|i| i.iter().map(|&x| x as f64).collect::<Vec<_>>());
	match (&js_index, &my_index) {
		(None, None) => {}
		(Some(a), Some(b)) => {
			if a != b {
				return Some(format!("index {}", crate::measure::first_num_diff(a, b).unwrap_or_else(|| "differs".into())));
			}
		}
		_ => return Some(format!("index: {} vs {}", js_index.is_some(), my_index.is_some())),
	}
	let groups: Vec<(f64, f64, f64)> = rec
		.get("groups")
		.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.map(|x| (x.get("start").and_then(Value::as_f64).unwrap_or(-1.0), x.get("count").and_then(Value::as_f64).unwrap_or(-1.0), x.get("materialIndex").and_then(Value::as_f64).unwrap_or(-1.0)))
		.collect();
	let my_groups: Vec<(f64, f64, f64)> = g.groups.iter().map(|&(s, c, mi)| (s as f64, c as f64, mi as f64)).collect();
	if groups != my_groups {
		return Some(format!("groups {groups:?} vs {my_groups:?}"));
	}
	let dr = nums_of(rec.get("drawRange"));
	if dr != [0.0, -1.0] {
		return Some(format!("drawRange {dr:?}"));
	}
	None
}

/// A built graph against module-cases' `{ object3D: [nodes in traversal order] }`.
pub fn same_graph(g: &Graph, root: usize, rec: &Value) -> Option<String> {
	let nodes = rec.get("object3D").and_then(Value::as_arr)?;
	let order = g.traverse(root);
	if nodes.len() != order.len() {
		return Some(format!("{} nodes vs {}", nodes.len(), order.len()));
	}
	let world = g.world(root, None);
	for (k, (js, &i)) in nodes.iter().zip(&order).enumerate() {
		let n = &g.nodes[i];
		let at = |what: &str| format!("node {k} ({}) {what}", n.kind.name());
		if js.get("type").and_then(Value::as_str) != Some(n.kind.name()) {
			return Some(at(&format!("type {:?}", js.get("type").and_then(Value::as_str))));
		}
		if js.get("visible").and_then(Value::as_bool) != Some(n.visible) {
			return Some(at("visible"));
		}
		if js.get("castShadow").and_then(Value::as_bool) != Some(n.cast_shadow) || js.get("receiveShadow").and_then(Value::as_bool) != Some(n.receive_shadow) {
			return Some(at("castShadow/receiveShadow"));
		}
		if let Some(d) = crate::measure::first_num_diff(&nums_of(js.get("matrixWorld")), &world[i]) {
			return Some(at(&format!("matrixWorld {d}")));
		}
		let hand = js.path(&["userData", "hand"]).and_then(Value::as_str);
		if hand != n.hand.as_deref() {
			return Some(at("userData.hand"));
		}
		match (js.get("geometry"), n.geometry) {
			(Some(rec), Some(gi)) => {
				if let Some(d) = same_geometry(&g.geometries[gi], rec) {
					return Some(at(&d));
				}
			}
			(None, None) => {}
			_ => return Some(at("geometry present")),
		}
		match (js.get("material").and_then(Value::as_arr), n.material) {
			(Some(list), Some(mi)) => {
				if list.len() != 1 {
					return Some(at("material count"));
				}
				let rec = list[0].get("material").unwrap_or(&list[0]);
				if let Some(d) = same_value(rec, &g.materials[mi].to_json(), "material") {
					return Some(at(&d));
				}
			}
			(None, None) => {}
			_ => return Some(at("material present")),
		}
	}
	None
}

/// The module against the JS original's records: module cases looks.jsonl, every look built at rest.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<CaseResult> {
	let cases = match inputs.module_cases("looks") {
		Ok(c) => c,
		Err(e) => return vec![CaseResult::differs("looks module cases", e)],
	};
	cases
		.iter()
		.enumerate()
		.map(|(i, c)| {
			let args = c.args.as_arr().unwrap_or(&[]);
			let name = args.first().and_then(Value::as_str).unwrap_or("");
			let tint = args.get(1).and_then(Value::as_str);
			let label = format!("looks[{i}] {name} {}", tint.unwrap_or("default"));
			let Some(out) = &c.out else { return CaseResult::differs(label, format!("the JS threw: {:?}", c.threw)) };
			match build(name, tint, None) {
				None => CaseResult::differs(label, "no such look"),
				Some(Err(e)) => CaseResult::differs(label, e),
				Some(Ok(look)) => match same_graph(&look.graph, look.root, out) {
					None => CaseResult::same(label),
					Some(d) => CaseResult::differs(label, d),
				},
			}
		})
		.collect()
}

/// JS `x.toFixed(digits)`: the nearest decimal, an exact tie to the larger magnitude, `-0` as `0`.
pub fn to_fixed(x: f64, digits: usize) -> String {
	if !x.is_finite() {
		return format!("{x}");
	}
	let neg = x < 0.0;
	let a = x.abs();
	let mut s = format!("{a:.digits$}");
	// an exact tie: the exact expansion ends in a 5 right after the kept digits
	let exact = format!("{a:.prec$}", prec = digits + 40);
	let tail = &exact[exact.len() - 40..];
	if tail.starts_with('5') && tail[1..].bytes().all(|b| b == b'0') {
		let up = (a * m::pow(10.0, digits as f64)).floor() + 1.0;
		let up = up / m::pow(10.0, digits as f64);
		s = format!("{up:.digits$}");
	}
	if neg {
		format!("-{s}")
	} else {
		s
	}
}

/// `Math.hypot` as the JS engine computes it (the workspace's algorithm, cc-motion `math::hypot`): NaN or infinity
/// first, then the terms scaled by the largest and summed with compensation.
pub fn js_hypot(v: &[f64]) -> f64 {
	let mut max = 0.0f64;
	let mut one_nan = false;
	for &x in v {
		let a = x.abs();
		if x.is_nan() {
			one_nan = true;
		} else if a > max {
			max = a;
		}
	}
	if max == f64::INFINITY {
		return f64::INFINITY;
	}
	if one_nan {
		return f64::NAN;
	}
	if max == 0.0 {
		return 0.0;
	}
	let mut sum = 0.0f64;
	let mut compensation = 0.0f64;
	for &x in v {
		let n = x.abs() / max;
		let summand = n * n - compensation;
		let preliminary = sum + summand;
		compensation = (preliminary - sum) - summand;
		sum = preliminary;
	}
	m::sqrt(sum) * max
}
