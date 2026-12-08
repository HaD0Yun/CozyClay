//! The three.js pieces the draw is built from, in three.js r187's order of operations so the numbers come out the
//! same: Vector3, Quaternion, Euler, Matrix4 (compose, multiply, decompose), Color (sRGB in and out), and a small
//! Object3D graph whose traversal and world matrices are three.js's (`updateMatrixWorld`, `traverse`).
//! (screen-camera's `camera/three_math.rs` carries the camera side of three.js; the join may merge the two.)

use cc_doc::json::Value;
use cc_doc::math;

pub type V3 = [f64; 3];
pub type Q = [f64; 4];
pub type M4 = [f64; 16];

pub const IDENTITY: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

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
/// Vector3.crossVectors.
pub fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn length(a: V3) -> f64 {
	math::sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2])
}
pub fn length_sq(a: V3) -> f64 {
	a[0] * a[0] + a[1] * a[1] + a[2] * a[2]
}
/// Vector3.divideScalar: multiplyScalar(1 / s).
pub fn div(a: V3, s: f64) -> V3 {
	scale(a, 1.0 / s)
}
/// Vector3.normalize: divideScalar(length || 1).
pub fn normalize(a: V3) -> V3 {
	let l = length(a);
	div(a, if l == 0.0 || l.is_nan() { 1.0 } else { l })
}
/// Vector3.addScaledVector.
pub fn add_scaled(a: V3, b: V3, s: f64) -> V3 {
	[a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s]
}
pub fn distance_sq(a: V3, b: V3) -> f64 {
	let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
	dx * dx + dy * dy + dz * dz
}
/// Vector3.applyMatrix4 (with the projective divide).
pub fn apply_m4(v: V3, e: &M4) -> V3 {
	let (x, y, z) = (v[0], v[1], v[2]);
	let w = 1.0 / (e[3] * x + e[7] * y + e[11] * z + e[15]);
	[(e[0] * x + e[4] * y + e[8] * z + e[12]) * w, (e[1] * x + e[5] * y + e[9] * z + e[13]) * w, (e[2] * x + e[6] * y + e[10] * z + e[14]) * w]
}
/// Vector3.applyQuaternion.
pub fn apply_quat(v: V3, q: Q) -> V3 {
	let (vx, vy, vz) = (v[0], v[1], v[2]);
	let (qx, qy, qz, qw) = (q[0], q[1], q[2], q[3]);
	let tx = 2.0 * (qy * vz - qz * vy);
	let ty = 2.0 * (qz * vx - qx * vz);
	let tz = 2.0 * (qx * vy - qy * vx);
	[vx + qw * tx + qy * tz - qz * ty, vy + qw * ty + qz * tx - qx * tz, vz + qw * tz + qx * ty - qy * tx]
}

/// Quaternion.multiplyQuaternions(a, b).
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
/// Quaternion.invert (the conjugate).
pub fn q_invert(q: Q) -> Q {
	[-q[0], -q[1], -q[2], q[3]]
}
/// Quaternion.normalize.
pub fn q_normalize(q: Q) -> Q {
	let l = math::sqrt(q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]);
	if l == 0.0 {
		return [0.0, 0.0, 0.0, 1.0];
	}
	let l = 1.0 / l;
	[q[0] * l, q[1] * l, q[2] * l, q[3] * l]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
	Xyz,
	Yxz,
}

/// Quaternion.setFromEuler.
pub fn q_from_euler(e: V3, order: Order) -> Q {
	let (x, y, z) = (e[0], e[1], e[2]);
	let (c1, c2, c3) = (math::cos(x / 2.0), math::cos(y / 2.0), math::cos(z / 2.0));
	let (s1, s2, s3) = (math::sin(x / 2.0), math::sin(y / 2.0), math::sin(z / 2.0));
	match order {
		Order::Xyz => [s1 * c2 * c3 + c1 * s2 * s3, c1 * s2 * c3 - s1 * c2 * s3, c1 * c2 * s3 + s1 * s2 * c3, c1 * c2 * c3 - s1 * s2 * s3],
		Order::Yxz => [s1 * c2 * c3 + c1 * s2 * s3, c1 * s2 * c3 - s1 * c2 * s3, c1 * c2 * s3 - s1 * s2 * c3, c1 * c2 * c3 + s1 * s2 * s3],
	}
}

/// Quaternion.setFromUnitVectors.
pub fn q_from_unit_vectors(from: V3, to: V3) -> Q {
	let mut r = dot(from, to) + 1.0;
	let q = if r < f64::EPSILON {
		r = 0.0;
		if from[0].abs() > from[2].abs() {
			[-from[1], from[0], 0.0, r]
		} else {
			[0.0, -from[2], from[1], r]
		}
	} else {
		[from[1] * to[2] - from[2] * to[1], from[2] * to[0] - from[0] * to[2], from[0] * to[1] - from[1] * to[0], r]
	};
	q_normalize(q)
}

/// Quaternion.setFromRotationMatrix.
pub fn q_from_rotation(te: &M4) -> Q {
	let (m11, m12, m13) = (te[0], te[4], te[8]);
	let (m21, m22, m23) = (te[1], te[5], te[9]);
	let (m31, m32, m33) = (te[2], te[6], te[10]);
	let trace = m11 + m22 + m33;
	if trace > 0.0 {
		let s = 0.5 / math::sqrt(trace + 1.0);
		[(m32 - m23) * s, (m13 - m31) * s, (m21 - m12) * s, 0.25 / s]
	} else if m11 > m22 && m11 > m33 {
		let s = 2.0 * math::sqrt(1.0 + m11 - m22 - m33);
		[0.25 * s, (m12 + m21) / s, (m13 + m31) / s, (m32 - m23) / s]
	} else if m22 > m33 {
		let s = 2.0 * math::sqrt(1.0 + m22 - m11 - m33);
		[(m12 + m21) / s, 0.25 * s, (m23 + m32) / s, (m13 - m31) / s]
	} else {
		let s = 2.0 * math::sqrt(1.0 + m33 - m11 - m22);
		[(m13 + m31) / s, (m23 + m32) / s, 0.25 * s, (m21 - m12) / s]
	}
}

/// Matrix4.compose.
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

/// Matrix4.multiplyMatrices(a, b).
pub fn mul(a: &M4, b: &M4) -> M4 {
	let mut t = [0.0; 16];
	for row in 0..4 {
		for col in 0..4 {
			t[col * 4 + row] = a[row] * b[col * 4] + a[4 + row] * b[col * 4 + 1] + a[8 + row] * b[col * 4 + 2] + a[12 + row] * b[col * 4 + 3];
		}
	}
	t
}

/// Matrix4.decompose: position, quaternion, scale.
pub fn decompose(te: &M4) -> (V3, Q, V3) {
	let position = [te[12], te[13], te[14]];
	let (n11, n12, n13) = (te[0], te[4], te[8]);
	let (n21, n22, n23) = (te[1], te[5], te[9]);
	let (n31, n32, n33) = (te[2], te[6], te[10]);
	let det = n11 * (n22 * n33 - n23 * n32) - n12 * (n21 * n33 - n23 * n31) + n13 * (n21 * n32 - n22 * n31);
	if det == 0.0 {
		return (position, [0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0]);
	}
	let mut sx = length([te[0], te[1], te[2]]);
	let sy = length([te[4], te[5], te[6]]);
	let sz = length([te[8], te[9], te[10]]);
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
	(position, q_from_rotation(&m), [sx, sy, sz])
}

/// Matrix3 normal matrix of `m` (getNormalMatrix: the inverse transpose of the upper 3 x 3), as three.js computes it.
pub fn normal_matrix(m: &M4) -> [f64; 9] {
	// Matrix3.setFromMatrix4 then invert then transpose
	let te = [m[0], m[1], m[2], m[4], m[5], m[6], m[8], m[9], m[10]];
	let (n11, n21, n31) = (te[0], te[1], te[2]);
	let (n12, n22, n32) = (te[3], te[4], te[5]);
	let (n13, n23, n33) = (te[6], te[7], te[8]);
	let t11 = n33 * n22 - n32 * n23;
	let t12 = n32 * n13 - n33 * n12;
	let t13 = n23 * n12 - n22 * n13;
	let det = n11 * t11 + n21 * t12 + n31 * t13;
	if det == 0.0 {
		return [0.0; 9];
	}
	let d = 1.0 / det;
	let inv = [
		t11 * d,
		(n31 * n23 - n33 * n21) * d,
		(n32 * n21 - n31 * n22) * d,
		t12 * d,
		(n33 * n11 - n31 * n13) * d,
		(n31 * n12 - n32 * n11) * d,
		t13 * d,
		(n21 * n13 - n23 * n11) * d,
		(n22 * n11 - n21 * n12) * d,
	];
	// transpose
	[inv[0], inv[3], inv[6], inv[1], inv[4], inv[7], inv[2], inv[5], inv[8]]
}

/// Vector3.applyMatrix3 then normalize (a normal through the normal matrix).
pub fn apply_normal(v: V3, e: &[f64; 9]) -> V3 {
	let (x, y, z) = (v[0], v[1], v[2]);
	normalize([e[0] * x + e[3] * y + e[6] * z, e[1] * x + e[4] * y + e[7] * z, e[2] * x + e[5] * y + e[8] * z])
}

// ---------------------------------------------------------------------------------------------------------------
// Color: three.js keeps linear sRGB; `set("#rrggbb")` converts from sRGB, `getHexString` back.

pub fn srgb_to_linear(c: f64) -> f64 {
	if c < 0.04045 {
		c * 0.0773993808
	} else {
		math::pow(c * 0.9478672986 + 0.0521327014, 2.4)
	}
}
pub fn linear_to_srgb(c: f64) -> f64 {
	if c < 0.0031308 {
		c * 12.92
	} else {
		1.055 * math::pow(c, 0.41666) - 0.055
	}
}

/// A three.js Color (linear components).
pub type Rgb = [f64; 3];

/// Color.setHex of a 24-bit number, from sRGB.
pub fn color_hex(hex: u32) -> Rgb {
	let c = |s: u32| srgb_to_linear(((hex >> s) & 255) as f64 / 255.0);
	[c(16), c(8), c(0)]
}

/// Color.setStyle of `#rgb`, `#rrggbb` or `rgb(r,g,b)` (sRGB); None when the style is not one of those.
pub fn color_style(style: &str) -> Option<Rgb> {
	let s = style.trim();
	if let Some(hex) = s.strip_prefix('#') {
		return match hex.len() {
			3 => {
				let d: Vec<u32> = hex.chars().map(|c| c.to_digit(16)).collect::<Option<_>>()?;
				Some([srgb_to_linear(d[0] as f64 / 15.0), srgb_to_linear(d[1] as f64 / 15.0), srgb_to_linear(d[2] as f64 / 15.0)])
			}
			6 => u32::from_str_radix(hex, 16).ok().map(color_hex),
			_ => None,
		};
	}
	if let Some(body) = s.strip_prefix("rgb(").and_then(|b| b.strip_suffix(')')) {
		let parts: Vec<f64> = body.split(',').map(|p| p.trim().parse::<f64>()).collect::<Result<_, _>>().ok()?;
		if parts.len() == 3 {
			return Some([srgb_to_linear(parts[0].min(255.0) / 255.0), srgb_to_linear(parts[1].min(255.0) / 255.0), srgb_to_linear(parts[2].min(255.0) / 255.0)]);
		}
	}
	None
}

/// Color.getHex: sRGB bytes of the linear colour.
pub fn hex_of(c: Rgb) -> u32 {
	let b = |v: f64| (math::round(linear_to_srgb(v) * 255.0)).clamp(0.0, 255.0) as u32;
	(b(c[0]) << 16) | (b(c[1]) << 8) | b(c[2])
}
/// Color.getHexString.
pub fn hex_string(c: Rgb) -> String {
	format!("{:06x}", hex_of(c))
}
/// Color.getStyle: `rgb(r,g,b)` of the sRGB components.
pub fn style_of(c: Rgb) -> String {
	let b = |v: f64| math::round(linear_to_srgb(v) * 255.0) as i64;
	format!("rgb({},{},{})", b(c[0]), b(c[1]), b(c[2]))
}
/// Color.lerp.
pub fn color_lerp(a: Rgb, b: Rgb, t: f64) -> Rgb {
	[a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

// ---------------------------------------------------------------------------------------------------------------
// The scene graph

/// What a node draws: nothing (a group), a mesh-like drawable, or a light.
#[derive(Debug, Clone)]
pub enum Draws {
	Group,
	/// `kind` as the oracle names it (Mesh, LineSegments, Line, Points, Sprite, InstancedMesh, SkinnedMesh); the
	/// geometry by index into the graph's geometries; the three.js material type names and their JS parameters.
	Item { kind: &'static str, geometry: usize, materials: Vec<Mat> },
	Light(LightNode),
}

/// A material as the JS makes it: its three.js type, and the program the picture group registers it under with the
/// JS parameters (the picture group's materials replace these).
#[derive(Debug, Clone)]
pub struct Mat {
	pub kind: &'static str,
	pub program: String,
	pub params: Vec<(String, Value)>,
}

impl Mat {
	pub fn new(kind: &'static str, program: &str, params: Vec<(&str, Value)>) -> Mat {
		Mat { kind, program: program.to_string(), params: params.into_iter().map(|(k, v)| (k.to_string(), v)).collect() }
	}
	pub fn param(&self, key: &str) -> Option<&Value> {
		self.params.iter().find(|(k, _)| k == key).map(|(_, v)| v)
	}
}

#[derive(Debug, Clone)]
pub struct LightNode {
	pub kind: &'static str,
	pub color: Rgb,
	pub intensity: f64,
	pub ground: Option<Rgb>,
	pub cast_shadow: bool,
	pub distance: Option<f64>,
	pub angle: Option<f64>,
	pub penumbra: Option<f64>,
	pub decay: Option<f64>,
	/// The target's own world matrix (a target not in the graph keeps its local matrix as its world).
	pub target: Option<M4>,
}

#[derive(Debug, Clone)]
pub struct Node {
	pub name: String,
	pub position: V3,
	pub quaternion: Q,
	pub scale: V3,
	/// When set, the local matrix is this instead of compose(position, quaternion, scale).
	pub matrix: Option<M4>,
	pub visible: bool,
	pub layers: u32,
	/// userData marks the oracle reads (`sceneObjectId`, `characterPick`, `emptyPick`, ...), in insertion order.
	pub user: Vec<(String, Value)>,
	pub cast_shadow: bool,
	pub receive_shadow: bool,
	pub render_order: i32,
	pub draws: Draws,
	pub children: Vec<usize>,
	pub parent: Option<usize>,
}

impl Node {
	pub fn group() -> Node {
		Node {
			name: String::new(),
			position: [0.0; 3],
			quaternion: [0.0, 0.0, 0.0, 1.0],
			scale: [1.0; 3],
			matrix: None,
			visible: true,
			layers: 1,
			user: Vec::new(),
			cast_shadow: false,
			receive_shadow: false,
			render_order: 0,
			draws: Draws::Group,
			children: Vec::new(),
			parent: None,
		}
	}
	pub fn item(kind: &'static str, geometry: usize, materials: Vec<Mat>) -> Node {
		Node { draws: Draws::Item { kind, geometry, materials }, ..Node::group() }
	}
	pub fn at(mut self, p: V3) -> Node {
		self.position = p;
		self
	}
	/// `rotation={[x, y, z]}` (Euler XYZ).
	pub fn rot(mut self, e: V3) -> Node {
		self.quaternion = q_from_euler(e, Order::Xyz);
		self
	}
	pub fn mark(mut self, key: &str, v: Value) -> Node {
		self.user.push((key.to_string(), v));
		self
	}
	pub fn shadows(mut self, cast: bool, receive: bool) -> Node {
		self.cast_shadow = cast;
		self.receive_shadow = receive;
		self
	}
	pub fn local(&self) -> M4 {
		self.matrix.unwrap_or_else(|| compose(self.position, self.quaternion, self.scale))
	}
}

/// A scene graph and its geometries (shared by index, as three.js shares a BufferGeometry).
#[derive(Debug, Clone, Default)]
pub struct Graph {
	pub nodes: Vec<Node>,
	pub geometries: Vec<crate::scene::three_geometry::Geometry>,
	/// Which part of the App's Canvas each child of the scene root is (`lights`, `floor`, `props`, `skin`, `cast`).
	pub parts: Vec<(usize, &'static str)>,
}

impl Graph {
	pub fn new() -> Graph {
		Graph { nodes: vec![Node::group()], geometries: Vec::new(), parts: Vec::new() }
	}
	pub const ROOT: usize = 0;
	pub fn add(&mut self, parent: usize, mut node: Node) -> usize {
		node.parent = Some(parent);
		let id = self.nodes.len();
		self.nodes.push(node);
		self.nodes[parent].children.push(id);
		id
	}
	pub fn geometry(&mut self, g: crate::scene::three_geometry::Geometry) -> usize {
		self.geometries.push(g);
		self.geometries.len() - 1
	}
	/// matrixWorld of a node: parent.matrixWorld x matrix up the chain, as updateMatrixWorld computes it.
	pub fn world(&self, id: usize) -> M4 {
		let node = &self.nodes[id];
		match node.parent {
			None => node.local(),
			Some(p) => mul(&self.world(p), &node.local()),
		}
	}
	/// Every node in three.js `traverse` order (depth first, a node before its children).
	pub fn traverse(&self) -> Vec<usize> {
		let mut out = Vec::with_capacity(self.nodes.len());
		let mut stack = vec![Graph::ROOT];
		while let Some(id) = stack.pop() {
			out.push(id);
			for &c in self.nodes[id].children.iter().rev() {
				stack.push(c);
			}
		}
		out
	}
	/// Visible up the chain (page.js `shown`).
	pub fn shown(&self, id: usize) -> bool {
		let mut at = Some(id);
		while let Some(i) = at {
			if !self.nodes[i].visible {
				return false;
			}
			at = self.nodes[i].parent;
		}
		true
	}
	/// The owner marks of a node: per key the nearest ancestor's (page.js `ownerOf`).
	pub fn owner(&self, id: usize, keys: &[&str]) -> Value {
		let mut marks: Vec<(String, Value)> = Vec::new();
		let mut at = Some(id);
		while let Some(i) = at {
			for k in keys {
				if marks.iter().any(|(m, _)| m == k) {
					continue;
				}
				if let Some((_, v)) = self.nodes[i].user.iter().find(|(m, _)| m == k) {
					if !v.is_null() {
						marks.push((k.to_string(), v.clone()));
					}
				}
			}
			at = self.nodes[i].parent;
		}
		// page.js walks node to root per key order; the key set is what is compared
		Value::Obj(marks)
	}
}

/// Matrix4.invert.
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

impl Graph {
	/// Names the scene root's children added since the last call as `part`.
	pub fn mark_part(&mut self, part: &'static str) {
		let known: Vec<usize> = self.parts.iter().map(|(n, _)| *n).collect();
		let fresh: Vec<usize> = self.nodes[Graph::ROOT].children.iter().copied().filter(|c| !known.contains(c)).collect();
		self.parts.extend(fresh.into_iter().map(|c| (c, part)));
	}
	/// The part of the Canvas a node is drawn by.
	pub fn part_of(&self, id: usize) -> &'static str {
		let mut at = id;
		while let Some(p) = self.nodes[at].parent {
			if p == Graph::ROOT {
				break;
			}
			at = p;
		}
		self.parts.iter().find(|(n, _)| *n == at).map_or("", |(_, p)| p)
	}
}
