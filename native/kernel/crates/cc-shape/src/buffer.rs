//! The three.js geometry and matrix operations the shape maker calls (map, shared by every lane): a
//! `BufferGeometry` as [`Geometry`] and the `Matrix4` operations on [`Mat4`].
//!
//! Ported from three.js r187 (`src/core/BufferGeometry.js`, `src/core/BufferAttribute.js`, `src/math/Matrix4.js`,
//! `Matrix3.js`, `Vector3.js`, `Box3.js`, `examples/jsm/utils/BufferGeometryUtils.js` `mergeGeometries`). The order of
//! every floating operation follows the JS line for line, and every value an attribute stores goes through `f32`
//! at the point the JS writes it into a `Float32Array`, so the stored numbers are the JS's numbers.

/// A three.js `Matrix4.elements`: column-major (`m[col * 4 + row]`), float64 as in JS.
pub type Mat4 = [f64; 16];

pub const IDENTITY4: Mat4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// One `BufferAttribute`: item size, `normalized`, and the stored values (every sculpt attribute is a Float32Array).
#[derive(Clone, Debug, PartialEq)]
pub struct Attribute {
	pub size: usize,
	pub normalized: bool,
	pub array: Vec<f32>,
}

impl Attribute {
	pub fn new(size: usize, array: Vec<f32>) -> Attribute {
		Attribute { size, normalized: false, array }
	}
	/// `attribute.count`.
	pub fn count(&self) -> usize {
		if self.size == 0 { 0 } else { self.array.len() / self.size }
	}
	/// `getComponent(i, k)` as the double JS reads.
	pub fn get(&self, i: usize, k: usize) -> f64 {
		self.array[i * self.size + k] as f64
	}
	/// `setComponent(i, k, v)`: the value is stored as float32.
	pub fn set(&mut self, i: usize, k: usize, v: f64) {
		self.array[i * self.size + k] = v as f32;
	}
	/// `Vector3.fromBufferAttribute(attribute, i)`.
	pub fn xyz(&self, i: usize) -> [f64; 3] {
		[self.get(i, 0), self.get(i, 1), self.get(i, 2)]
	}
	/// `setXYZ(i, x, y, z)`.
	pub fn set_xyz(&mut self, i: usize, v: [f64; 3]) {
		let at = i * self.size;
		self.array[at] = v[0] as f32;
		self.array[at + 1] = v[1] as f32;
		self.array[at + 2] = v[2] as f32;
	}
}

/// A material group (`geometry.groups`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group {
	pub start: usize,
	pub count: usize,
	pub material_index: usize,
}

/// An axis-aligned box (`Box3`), float64.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box3 {
	pub min: [f64; 3],
	pub max: [f64; 3],
}

impl Box3 {
	/// `makeEmpty()`.
	pub fn empty() -> Box3 {
		Box3 { min: [f64::INFINITY; 3], max: [f64::NEG_INFINITY; 3] }
	}
	/// `isEmpty()`.
	pub fn is_empty(&self) -> bool {
		self.max[0] < self.min[0] || self.max[1] < self.min[1] || self.max[2] < self.min[2]
	}
	/// `expandByPoint(p)`.
	pub fn expand(&mut self, p: [f64; 3]) {
		for k in 0..3 {
			self.min[k] = self.min[k].min(p[k]);
			self.max[k] = self.max[k].max(p[k]);
		}
	}
}

/// A `BufferGeometry`: named attributes in the order they were set, an optional index, groups and draw range.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Geometry {
	pub attributes: Vec<(String, Attribute)>,
	pub index: Option<Vec<u32>>,
	pub groups: Vec<Group>,
	/// `drawRange`: start and count (`None`: Infinity).
	pub draw_range: (usize, Option<usize>),
}

impl Geometry {
	pub fn new() -> Geometry {
		Geometry::default()
	}
	pub fn attribute(&self, name: &str) -> Option<&Attribute> {
		self.attributes.iter().find(|(n, _)| n == name).map(|(_, a)| a)
	}
	pub fn attribute_mut(&mut self, name: &str) -> Option<&mut Attribute> {
		self.attributes.iter_mut().find(|(n, _)| n == name).map(|(_, a)| a)
	}
	/// `setAttribute(name, attribute)`: replaces in place, or appends (JS object key order).
	pub fn set_attribute(&mut self, name: &str, attribute: Attribute) {
		match self.attributes.iter_mut().find(|(n, _)| n == name) {
			Some(slot) => slot.1 = attribute,
			None => self.attributes.push((name.to_string(), attribute)),
		}
	}
	pub fn delete_attribute(&mut self, name: &str) {
		self.attributes.retain(|(n, _)| n != name);
	}
	pub fn has_attribute(&self, name: &str) -> bool {
		self.attribute(name).is_some()
	}
	/// `addGroup(start, count, materialIndex)`.
	pub fn add_group(&mut self, start: usize, count: usize, material_index: usize) {
		self.groups.push(Group { start, count, material_index });
	}

	/// `applyMatrix4(matrix)`: positions by the matrix (with the perspective divide), normals by its normal matrix
	/// (normalized), tangents as directions.
	pub fn apply_matrix4(&mut self, m: &Mat4) -> &mut Geometry {
		if let Some(position) = self.attribute_mut("position") {
			for i in 0..position.count() {
				let v = apply_mat4_point(m, position.xyz(i));
				position.set_xyz(i, v);
			}
		}
		if self.has_attribute("normal") {
			let n = normal_matrix(m);
			let normal = self.attribute_mut("normal").unwrap();
			for i in 0..normal.count() {
				let v = normalize(apply_mat3(&n, normal.xyz(i)));
				normal.set_xyz(i, v);
			}
		}
		if let Some(tangent) = self.attribute_mut("tangent") {
			for i in 0..tangent.count() {
				let v = transform_direction(m, tangent.xyz(i));
				tangent.set_xyz(i, v);
			}
		}
		self
	}
	/// `scale(x, y, z)`: `applyMatrix4(makeScale(x, y, z))`.
	pub fn scale(&mut self, x: f64, y: f64, z: f64) -> &mut Geometry {
		let m = [x, 0.0, 0.0, 0.0, 0.0, y, 0.0, 0.0, 0.0, 0.0, z, 0.0, 0.0, 0.0, 0.0, 1.0];
		self.apply_matrix4(&m)
	}
	/// `translate(x, y, z)`: `applyMatrix4(makeTranslation(x, y, z))`.
	pub fn translate(&mut self, x: f64, y: f64, z: f64) -> &mut Geometry {
		let m = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0];
		self.apply_matrix4(&m)
	}

	/// `computeVertexNormals()`: area-weighted face normals summed per vertex (stored as float32 after every add,
	/// as the JS stores them), then `normalizeNormals()`.
	pub fn compute_vertex_normals(&mut self) {
		let Some(position) = self.attribute("position").cloned() else { return };
		let count = position.count();
		let mut normal = match self.attribute("normal") {
			Some(n) if n.count() == count => {
				let mut n = n.clone();
				for v in n.array.iter_mut() {
					*v = 0.0;
				}
				n
			}
			_ => Attribute::new(3, vec![0.0; count * 3]),
		};
		let face = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| {
			let cb = sub(c, b);
			let ab = sub(a, b);
			cross(cb, ab)
		};
		match &self.index {
			Some(index) => {
				let mut i = 0;
				while i + 2 < index.len() {
					let (va, vb, vc) = (index[i] as usize, index[i + 1] as usize, index[i + 2] as usize);
					let cb = face(position.xyz(va), position.xyz(vb), position.xyz(vc));
					for v in [va, vb, vc] {
						let n = normal.xyz(v);
						normal.set_xyz(v, [n[0] + cb[0], n[1] + cb[1], n[2] + cb[2]]);
					}
					i += 3;
				}
			}
			None => {
				let mut i = 0;
				while i + 2 < count {
					let cb = face(position.xyz(i), position.xyz(i + 1), position.xyz(i + 2));
					for v in [i, i + 1, i + 2] {
						normal.set_xyz(v, cb);
					}
					i += 3;
				}
			}
		}
		for i in 0..normal.count() {
			let v = normalize(normal.xyz(i));
			normal.set_xyz(i, v);
		}
		self.set_attribute("normal", normal);
	}

	/// `toNonIndexed()`: every attribute read through the index; groups kept. A geometry without an index is
	/// returned as it is (the JS warns and returns itself).
	pub fn to_non_indexed(&self) -> Geometry {
		let Some(index) = &self.index else { return self.clone() };
		let mut out = Geometry::new();
		for (name, a) in &self.attributes {
			let mut array = Vec::with_capacity(index.len() * a.size);
			for &i in index {
				let at = i as usize * a.size;
				array.extend_from_slice(&a.array[at..at + a.size]);
			}
			out.set_attribute(name, Attribute { size: a.size, normalized: a.normalized, array });
		}
		for g in &self.groups {
			out.add_group(g.start, g.count, g.material_index);
		}
		out
	}

	/// `computeBoundingBox()` over the positions (an empty box without them).
	pub fn bounding_box(&self) -> Box3 {
		let mut b = Box3::empty();
		if let Some(p) = self.attribute("position") {
			for i in 0..p.count() {
				b.expand(p.xyz(i));
			}
		}
		b
	}
}

/// `BufferGeometryUtils.mergeGeometries(geometries, false)`: the attributes of the first geometry, concatenated, the
/// indices offset by the vertices before them. `None` where the JS returns null (index on some only, a different set
/// of attributes, or an attribute of another item size or normalized flag).
pub fn merge_geometries(geometries: &[Geometry]) -> Option<Geometry> {
	let first = geometries.first()?;
	let indexed = first.index.is_some();
	let used: Vec<&str> = first.attributes.iter().map(|(n, _)| n.as_str()).collect();
	let mut lists: Vec<(String, Vec<&Attribute>)> = Vec::new();
	for g in geometries {
		if indexed != g.index.is_some() {
			return None;
		}
		let mut count = 0;
		for (name, a) in &g.attributes {
			if !used.contains(&name.as_str()) {
				return None;
			}
			match lists.iter_mut().find(|(n, _)| n == name) {
				Some((_, list)) => list.push(a),
				None => lists.push((name.clone(), vec![a])),
			}
			count += 1;
		}
		if count != used.len() {
			return None;
		}
	}
	let mut out = Geometry::new();
	if indexed {
		let mut offset = 0u32;
		let mut index = Vec::new();
		for g in geometries {
			for &i in g.index.as_ref().unwrap() {
				index.push(i + offset);
			}
			offset += g.attribute("position").map(|p| p.count()).unwrap_or(0) as u32;
		}
		out.index = Some(index);
	}
	for (name, list) in lists {
		let (size, normalized) = (list[0].size, list[0].normalized);
		let mut array = Vec::new();
		for a in &list {
			if a.size != size || a.normalized != normalized {
				return None;
			}
			array.extend_from_slice(&a.array);
		}
		out.set_attribute(&name, Attribute { size, normalized, array });
	}
	Some(out)
}

// ---- Matrix4 and vectors

/// `Matrix4.multiplyMatrices(a, b)`: a × b.
pub fn mat4_multiply(a: &Mat4, b: &Mat4) -> Mat4 {
	let (a11, a12, a13, a14) = (a[0], a[4], a[8], a[12]);
	let (a21, a22, a23, a24) = (a[1], a[5], a[9], a[13]);
	let (a31, a32, a33, a34) = (a[2], a[6], a[10], a[14]);
	let (a41, a42, a43, a44) = (a[3], a[7], a[11], a[15]);
	let (b11, b12, b13, b14) = (b[0], b[4], b[8], b[12]);
	let (b21, b22, b23, b24) = (b[1], b[5], b[9], b[13]);
	let (b31, b32, b33, b34) = (b[2], b[6], b[10], b[14]);
	let (b41, b42, b43, b44) = (b[3], b[7], b[11], b[15]);
	let mut t = [0.0; 16];
	t[0] = a11 * b11 + a12 * b21 + a13 * b31 + a14 * b41;
	t[4] = a11 * b12 + a12 * b22 + a13 * b32 + a14 * b42;
	t[8] = a11 * b13 + a12 * b23 + a13 * b33 + a14 * b43;
	t[12] = a11 * b14 + a12 * b24 + a13 * b34 + a14 * b44;
	t[1] = a21 * b11 + a22 * b21 + a23 * b31 + a24 * b41;
	t[5] = a21 * b12 + a22 * b22 + a23 * b32 + a24 * b42;
	t[9] = a21 * b13 + a22 * b23 + a23 * b33 + a24 * b43;
	t[13] = a21 * b14 + a22 * b24 + a23 * b34 + a24 * b44;
	t[2] = a31 * b11 + a32 * b21 + a33 * b31 + a34 * b41;
	t[6] = a31 * b12 + a32 * b22 + a33 * b32 + a34 * b42;
	t[10] = a31 * b13 + a32 * b23 + a33 * b33 + a34 * b43;
	t[14] = a31 * b14 + a32 * b24 + a33 * b34 + a34 * b44;
	t[3] = a41 * b11 + a42 * b21 + a43 * b31 + a44 * b41;
	t[7] = a41 * b12 + a42 * b22 + a43 * b32 + a44 * b42;
	t[11] = a41 * b13 + a42 * b23 + a43 * b33 + a44 * b43;
	t[15] = a41 * b14 + a42 * b24 + a43 * b34 + a44 * b44;
	t
}

/// `m.premultiply(p)`: p × m.
pub fn mat4_premultiply(m: &Mat4, p: &Mat4) -> Mat4 {
	mat4_multiply(p, m)
}

/// `Matrix4.invert()` (all zeros when the determinant is 0, as the JS).
pub fn mat4_invert(te: &Mat4) -> Mat4 {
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

/// `Matrix3.getNormalMatrix(m)`: the inverse transpose of m's upper 3 × 3 (`Matrix3.elements`, column-major).
pub fn normal_matrix(me: &Mat4) -> [f64; 9] {
	// setFromMatrix4: te[col * 3 + row] = me[col * 4 + row]
	let te = [me[0], me[1], me[2], me[4], me[5], me[6], me[8], me[9], me[10]];
	let (n11, n21, n31) = (te[0], te[1], te[2]);
	let (n12, n22, n32) = (te[3], te[4], te[5]);
	let (n13, n23, n33) = (te[6], te[7], te[8]);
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

/// `Vector3.applyMatrix4(m)` (with the divide by w).
pub fn apply_mat4_point(e: &Mat4, [x, y, z]: [f64; 3]) -> [f64; 3] {
	let w = 1.0 / (e[3] * x + e[7] * y + e[11] * z + e[15]);
	[(e[0] * x + e[4] * y + e[8] * z + e[12]) * w, (e[1] * x + e[5] * y + e[9] * z + e[13]) * w, (e[2] * x + e[6] * y + e[10] * z + e[14]) * w]
}

/// `Vector3.applyMatrix3(m)`.
pub fn apply_mat3(e: &[f64; 9], [x, y, z]: [f64; 3]) -> [f64; 3] {
	[e[0] * x + e[3] * y + e[6] * z, e[1] * x + e[4] * y + e[7] * z, e[2] * x + e[5] * y + e[8] * z]
}

/// `Vector3.transformDirection(m)`: the upper 3 × 3 applied, then normalized.
pub fn transform_direction(e: &Mat4, [x, y, z]: [f64; 3]) -> [f64; 3] {
	normalize([e[0] * x + e[4] * y + e[8] * z, e[1] * x + e[5] * y + e[9] * z, e[2] * x + e[6] * y + e[10] * z])
}

/// `Vector3.normalize()`: times `1 / (length || 1)` (a multiply by the reciprocal, as `divideScalar` does).
pub fn normalize(v: [f64; 3]) -> [f64; 3] {
	let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
	let s = 1.0 / if length == 0.0 || length.is_nan() { 1.0 } else { length };
	[v[0] * s, v[1] * s, v[2] * s]
}

pub fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `Vector3.cross` (crossVectors(a, b)).
pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
