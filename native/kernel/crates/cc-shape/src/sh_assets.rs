//! Imported model files as the Studio reads and stands them (`src/scene-mesh-cache.js` with three.js r187's
//! `GLTFLoader` and `OBJLoader`, then `src/imported-mesh.jsx` `instantiateMesh`): the file becomes the object tree the
//! loader builds (groups, bones, meshes, lines, points, with their names, local matrices, geometries and materials),
//! and a record's stored height fits it: scaled so its box is that tall, its underside on y = 0.
//!
//! The loaders' order of floating operations is kept where a number reaches the draw: a node's matrix is decomposed
//! and composed again (`Object3D.applyMatrix4`), a world matrix is `parent.matrixWorld * matrix`, a normalized
//! integer is divided as `MathUtils.denormalize` divides it, a strip or a fan becomes triangles as
//! `toTrianglesDrawMode` makes them, an OBJ face is a fan from its first corner with a flat face normal when the file
//! gives none, and the box is `Box3.setFromObject` (not precise: each geometry's box moved by its world matrix; a
//! skinned mesh's box through its bones). Names follow `createUniqueName` and `_getNodeRef`.
//!
//! An FBX file is read by `crate::fbx` (`FBXLoader`) into the same tree.
//!
//! Not read here, and listed in PORT-sh-assets.md: what the JS loaders decode with outside code (Draco, meshopt), the
//! texture transform extension, second texture coordinates and every texture other than the base colour's (normal,
//! occlusion, metal and roughness, emissive maps). Picture bytes inside a file (PNG, JPEG) are handed out as bytes:
//! the caller decodes them.

use crate::buffer::{apply_mat4_point, mat4_multiply, Mat4, IDENTITY4};
use crate::three_quaternion::{compose, decompose};
use crate::Json;

mod pose;

/// What three.js object a node of the loaded tree is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
	Group,
	Object3D,
	Bone,
	Mesh,
	SkinnedMesh,
	LineSegments,
	Line,
	LineLoop,
	Points,
}

impl Kind {
	/// The kind as the page's draw reader names a drawable (page.js DRAW): a LineLoop is a `Line`.
	pub fn draw_name(self) -> Option<&'static str> {
		match self {
			Kind::Mesh => Some("Mesh"),
			Kind::SkinnedMesh => Some("SkinnedMesh"),
			Kind::LineSegments => Some("LineSegments"),
			Kind::Line | Kind::LineLoop => Some("Line"),
			Kind::Points => Some("Points"),
			_ => None,
		}
	}
}

/// A material as the loader makes it (the fields the draw reads). Colours are linear (three's working space).
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
	/// three's class: `MeshStandardMaterial`, `MeshPhysicalMaterial`, `MeshBasicMaterial`, `MeshPhongMaterial`,
	/// `LineBasicMaterial`, `PointsMaterial`.
	pub kind: &'static str,
	pub name: String,
	pub color: [f64; 3],
	pub opacity: f64,
	pub transparent: bool,
	pub depth_write: bool,
	pub alpha_test: f64,
	pub double_sided: bool,
	pub roughness: f64,
	pub metalness: f64,
	pub emissive: [f64; 3],
	pub emissive_intensity: f64,
	/// The base colour's texture (an index into `Model::textures`).
	pub map: Option<usize>,
	pub vertex_colors: bool,
	pub flat_shading: bool,
	pub transmission: f64,
	pub thickness: f64,
	pub ior: f64,
}

impl Material {
	/// GLTFLoader `createDefaultMaterial`: white, metalness 1, roughness 1.
	fn gltf_default() -> Material {
		Material {
			kind: "MeshStandardMaterial",
			name: String::new(),
			color: [1.0; 3],
			opacity: 1.0,
			transparent: false,
			depth_write: true,
			alpha_test: 0.0,
			double_sided: false,
			roughness: 1.0,
			metalness: 1.0,
			emissive: [0.0; 3],
			emissive_intensity: 1.0,
			map: None,
			vertex_colors: false,
			flat_shading: false,
			transmission: 0.0,
			thickness: 0.0,
			ior: 1.5,
		}
	}
	/// `new MeshPhongMaterial()` (OBJLoader with no material library): white, shininess 30.
	fn phong(name: &str, flat: bool) -> Material {
		Material { kind: "MeshPhongMaterial", name: name.to_string(), metalness: 0.0, flat_shading: flat, ..Material::gltf_default() }
	}
}

/// One geometry (a primitive) as the loader leaves it.
#[derive(Clone, Debug, Default)]
pub struct Geometry {
	/// `fromBufferAttribute(position, i)` for every vertex (f32 values widened, normalized integers divided).
	pub positions: Vec<[f64; 3]>,
	pub normals: Vec<[f64; 3]>,
	pub uvs: Vec<[f64; 2]>,
	pub colors: Vec<[f64; 3]>,
	pub index: Option<Vec<u32>>,
	/// Every attribute name the geometry carries (three's names: `position`, `normal`, `uv`, `skinIndex`, ...).
	pub attributes: Vec<&'static str>,
	/// `geometry.boundingBox` as the loader leaves it (glTF: the accessor's min / max widened by the morph targets),
	/// or `None` when it is computed later.
	pub bounding_box: Option<Box3>,
	pub morph: Vec<Vec<[f64; 3]>>,
	pub morph_relative: bool,
	/// A skinned mesh's per-vertex joints (indices into `Node::skin`) and weights (normalized as
	/// `normalizeSkinWeights` leaves them).
	pub skin_index: Vec<[u32; 4]>,
	pub skin_weight: Vec<[f64; 4]>,
	/// OBJ: one group per material when an object uses several (`addGroup(start, count, materialIndex)`).
	pub groups: Vec<(u32, u32, u32)>,
}

/// The skeleton a skinned mesh is bound to: its bones (node indices; `usize::MAX` for a bone the skeleton lacks) and
/// their inverse bind matrices, and the mesh's bind matrix (None: the identity the glTF loader binds with).
#[derive(Clone, Debug, Default)]
pub struct Skin {
	pub bones: Vec<usize>,
	pub inverses: Vec<Mat4>,
	pub bind_matrix: Option<Mat4>,
}

/// One object of the loaded tree.
#[derive(Clone, Debug)]
pub struct Node {
	pub name: String,
	pub kind: Kind,
	pub local: Mat4,
	pub children: Vec<usize>,
	pub parent: Option<usize>,
	pub geometry: Option<Geometry>,
	pub materials: Vec<Material>,
	pub skin: Option<Skin>,
	/// The object's `position`, `quaternion` and `scale` as the loader leaves them (`local` is their composition);
	/// None for an object whose local matrix is the identity it was made with.
	pub trs: Option<([f64; 3], [f64; 4], [f64; 3])>,
}

impl Node {
	fn new(kind: Kind, name: String) -> Node {
		Node { name, kind, local: IDENTITY4, children: vec![], parent: None, geometry: None, materials: vec![], skin: None, trs: None }
	}

	/// `position`, `quaternion`, `scale`.
	pub fn trs(&self) -> ([f64; 3], [f64; 4], [f64; 3]) {
		self.trs.unwrap_or_else(|| decompose(&self.local))
	}
}

/// A glTF texture: the picture it shows and its sampler (three's constants: wrap 1000 repeat, 1001 clamp, 1002
/// mirror; filters 1003 nearest, 1006 linear, 1008 linear-mipmap-linear and the other mipmap ones).
#[derive(Clone, Debug, PartialEq)]
pub struct Texture {
	pub image: usize,
	pub wrap_s: u32,
	pub wrap_t: u32,
	pub mag_filter: u32,
	pub min_filter: u32,
	/// `texture.repeat` and `texture.offset` (an FBX texture's Scaling and Translation).
	pub repeat: [f64; 2],
	pub offset: [f64; 2],
}

/// A picture inside the file: its MIME type and bytes (decoded by the caller).
#[derive(Clone, Debug)]
pub struct Image {
	pub mime: String,
	pub bytes: Vec<u8>,
}

/// A loaded file: node 0 is the root the loader answers (glTF: the scene's group; OBJ: the container group).
#[derive(Clone, Debug, Default)]
pub struct Model {
	pub nodes: Vec<Node>,
	pub textures: Vec<Texture>,
	pub images: Vec<Image>,
}

// ------------------------------------------------------------------------------------------------ boxes

/// `Math.min` / `Math.max`: a NaN wins.
fn js_min(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a < b || (a == b && a.is_sign_negative()) {
		a
	} else {
		b
	}
}
fn js_max(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a > b || (a == b && b.is_sign_negative()) {
		a
	} else {
		b
	}
}

/// A three.js `Box3` (min, max), empty as `makeEmpty` leaves it.
pub type Box3 = ([f64; 3], [f64; 3]);
pub const EMPTY: Box3 = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);

pub fn box_is_empty(b: &Box3) -> bool {
	b.1[0] < b.0[0] || b.1[1] < b.0[1] || b.1[2] < b.0[2]
}
pub fn box_expand(b: &mut Box3, p: [f64; 3]) {
	for k in 0..3 {
		b.0[k] = js_min(b.0[k], p[k]);
		b.1[k] = js_max(b.1[k], p[k]);
	}
}
pub fn box_union(b: &mut Box3, o: &Box3) {
	for k in 0..3 {
		b.0[k] = js_min(b.0[k], o.0[k]);
		b.1[k] = js_max(b.1[k], o.1[k]);
	}
}
/// `Box3.applyMatrix4`: the eight corners moved, then their box (an empty box stays as it is).
pub fn box_apply(b: &Box3, m: &Mat4) -> Box3 {
	if box_is_empty(b) {
		return *b;
	}
	let (lo, hi) = b;
	let mut out = EMPTY;
	for c in [[lo[0], lo[1], lo[2]], [lo[0], lo[1], hi[2]], [lo[0], hi[1], lo[2]], [lo[0], hi[1], hi[2]], [hi[0], lo[1], lo[2]], [hi[0], lo[1], hi[2]], [hi[0], hi[1], lo[2]], [hi[0], hi[1], hi[2]]] {
		box_expand(&mut out, apply_mat4_point(m, c));
	}
	out
}

impl Geometry {
	/// `geometry.boundingBox`, computed when the loader left none (`BufferGeometry.computeBoundingBox`).
	pub fn geometry_box(&self) -> Box3 {
		if let Some(b) = self.bounding_box {
			return b;
		}
		let mut b = EMPTY;
		if self.positions.is_empty() {
			return b;
		}
		for p in &self.positions {
			box_expand(&mut b, *p);
		}
		for target in &self.morph {
			let mut t = EMPTY;
			for p in target {
				box_expand(&mut t, *p);
			}
			if self.morph_relative {
				let lo = [b.0[0] + t.0[0], b.0[1] + t.0[1], b.0[2] + t.0[2]];
				box_expand(&mut b, lo);
				let hi = [b.1[0] + t.1[0], b.1[1] + t.1[1], b.1[2] + t.1[2]];
				box_expand(&mut b, hi);
			} else {
				box_expand(&mut b, t.0);
				box_expand(&mut b, t.1);
			}
		}
		b
	}
}

/// `Matrix4.invert`.
pub fn invert(te: &Mat4) -> Mat4 {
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
	[
		t11 * d,
		(n24 * n33 * n41 - n23 * n34 * n41 - n24 * n31 * n43 + n21 * n34 * n43 + n23 * n31 * n44 - n21 * n33 * n44) * d,
		(n22 * n34 * n41 - n24 * n32 * n41 + n24 * n31 * n42 - n21 * n34 * n42 - n22 * n31 * n44 + n21 * n32 * n44) * d,
		(n23 * n32 * n41 - n22 * n33 * n41 - n23 * n31 * n42 + n21 * n33 * n42 + n22 * n31 * n43 - n21 * n32 * n43) * d,
		t12 * d,
		(n13 * n34 * n41 - n14 * n33 * n41 + n14 * n31 * n43 - n11 * n34 * n43 - n13 * n31 * n44 + n11 * n33 * n44) * d,
		(n14 * n32 * n41 - n12 * n34 * n41 - n14 * n31 * n42 + n11 * n34 * n42 + n12 * n31 * n44 - n11 * n32 * n44) * d,
		(n12 * n33 * n41 - n13 * n32 * n41 + n13 * n31 * n42 - n11 * n33 * n42 - n12 * n31 * n43 + n11 * n32 * n43) * d,
		t13 * d,
		(n14 * n23 * n41 - n13 * n24 * n41 - n14 * n21 * n43 + n11 * n24 * n43 + n13 * n21 * n44 - n11 * n23 * n44) * d,
		(n12 * n24 * n41 - n14 * n22 * n41 + n14 * n21 * n42 - n11 * n24 * n42 - n12 * n21 * n44 + n11 * n22 * n44) * d,
		(n13 * n22 * n41 - n12 * n23 * n41 - n13 * n21 * n42 + n11 * n23 * n42 + n12 * n21 * n43 - n11 * n22 * n43) * d,
		t14 * d,
		(n13 * n24 * n31 - n14 * n23 * n31 + n14 * n21 * n33 - n11 * n24 * n33 - n13 * n21 * n34 + n11 * n23 * n34) * d,
		(n14 * n22 * n31 - n12 * n24 * n31 - n14 * n21 * n32 + n11 * n24 * n32 + n12 * n21 * n34 - n11 * n22 * n34) * d,
		(n12 * n23 * n31 - n13 * n22 * n31 + n13 * n21 * n32 - n11 * n23 * n32 - n12 * n21 * n33 + n11 * n22 * n33) * d,
	]
}

impl Model {
	/// Adds `node` under `parent`; answers its index.
	pub fn push(&mut self, parent: usize, node: Node) -> usize {
		let id = self.nodes.len();
		self.nodes.push(Node { parent: Some(parent), ..node });
		self.nodes[parent].children.push(id);
		id
	}

	/// Every node's `matrixWorld` with the root's own matrix `root` (updateMatrixWorld from the root).
	pub fn worlds(&self, root: &Mat4) -> Vec<Mat4> {
		let mut out = vec![IDENTITY4; self.nodes.len()];
		let mut stack = vec![(0usize, *root)];
		while let Some((i, w)) = stack.pop() {
			out[i] = w;
			for &c in &self.nodes[i].children {
				stack.push((c, mat4_multiply(&w, &self.nodes[c].local)));
			}
		}
		out
	}

	/// A skinned vertex `p` of node `i` through its bones (SkinnedMesh.applyBoneTransform with the attached bind
	/// mode: bindMatrix the identity the loader binds with, bindMatrixInverse the mesh's inverted matrixWorld), in
	/// the mesh's own space.
	fn bone_transform(&self, i: usize, worlds: &[Mat4], inv_world: &Mat4, v: usize, p: [f64; 3]) -> [f64; 3] {
		let g = self.nodes[i].geometry.as_ref().unwrap();
		let skin = self.nodes[i].skin.as_ref().unwrap();
		let (Some(ji), Some(jw)) = (g.skin_index.get(v), g.skin_weight.get(v)) else { return p };
		let base = match &skin.bind_matrix {
			Some(b) => apply_mat4_point(b, p),
			None => p,
		};
		let mut out = [0.0f64; 3];
		for k in 0..4 {
			let weight = jw[k];
			if weight != 0.0 {
				let b = ji[k] as usize;
				let (Some(bone), Some(inv)) = (skin.bones.get(b), skin.inverses.get(b)) else { continue };
				let Some(world) = worlds.get(*bone) else { continue };
				let m = mat4_multiply(world, inv);
				let q = apply_mat4_point(&m, base);
				out = [out[0] + q[0] * weight, out[1] + q[1] * weight, out[2] + q[2] * weight];
			}
		}
		apply_mat4_point(inv_world, out)
	}

	/// The geometry box an object of node `i` adds to `Box3.setFromObject` (not precise), in its own space: a skinned
	/// mesh's `computeBoundingBox` through its bones, else the geometry's box.
	fn local_box(&self, i: usize, worlds: &[Mat4]) -> Box3 {
		let n = &self.nodes[i];
		let g = n.geometry.as_ref().unwrap();
		if n.kind == Kind::SkinnedMesh && n.skin.is_some() {
			let inv = invert(&worlds[i]);
			let mut b = EMPTY;
			for (v, p) in g.positions.iter().enumerate() {
				box_expand(&mut b, self.bone_transform(i, worlds, &inv, v, *p));
			}
			return b;
		}
		g.geometry_box()
	}

	/// `new Box3().setFromObject(root)` with the root's own matrix `root`. `cached`: a skinned mesh keeps the box its
	/// first computation made (`SkinnedMesh.boundingBox`), as the JS's second pass reuses it.
	fn world_box(&self, root: &Mat4, cached: &mut Vec<Option<Box3>>) -> Box3 {
		let worlds = self.worlds(root);
		let mut out = EMPTY;
		for i in self.traverse() {
			if self.nodes[i].geometry.is_none() {
				continue;
			}
			let local = match cached[i] {
				Some(b) => b,
				None => {
					let b = self.local_box(i, &worlds);
					if self.nodes[i].kind == Kind::SkinnedMesh {
						cached[i] = Some(b);
					}
					b
				}
			};
			box_union(&mut out, &box_apply(&local, &worlds[i]));
		}
		out
	}

	/// Every node in `traverse` order (a node before its children).
	pub fn traverse(&self) -> Vec<usize> {
		let mut out = Vec::with_capacity(self.nodes.len());
		let mut stack = vec![0usize];
		while let Some(i) = stack.pop() {
			out.push(i);
			for &c in self.nodes[i].children.iter().rev() {
				stack.push(c);
			}
		}
		out
	}

	/// imported-mesh.jsx `instantiateMesh`'s fit: the root's position, turn and scale that make the model's box
	/// `target_height` tall (when it is a positive number and the box has a height) with its underside on y = 0. The
	/// root keeps the turn and scale the file gives it (an FBX file with Z up turns its root).
	pub fn fit(&self, target_height: f64) -> ([f64; 3], [f64; 4], [f64; 3]) {
		let mut cached = vec![None; self.nodes.len()];
		let (mut position, quaternion, mut scale) = self.nodes[0].trs();
		let mut b = self.world_box(&compose(position, quaternion, scale), &mut cached);
		let size_y = b.1[1] - b.0[1];
		if target_height.is_finite() && target_height > 0.0 && size_y > 1e-8 {
			let s = target_height / size_y;
			scale = [scale[0] * s, scale[1] * s, scale[2] * s];
			b = self.world_box(&compose(position, quaternion, scale), &mut cached);
		}
		if b.0[1].is_finite() {
			position[1] -= b.0[1];
		}
		(position, quaternion, scale)
	}

	/// `root.updateMatrixWorld(true); new Box3().setFromObject(root)` with the root's own matrix.
	pub fn bounds(&self) -> Box3 {
		self.world_box_at(&self.nodes[0].local)
	}

	/// `new Box3().setFromObject(root)` with the root's matrix `root` (each skinned box computed afresh).
	pub fn world_box_at(&self, root: &Mat4) -> Box3 {
		self.world_box(root, &mut vec![None; self.nodes.len()])
	}

	/// The positions and normals a node draws with, in its own space: a skinned mesh's vertices through its bones as
	/// they stand in the file (the bind the loader leaves), the geometry's own otherwise.
	pub fn drawn_vertices(&self, i: usize) -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
		let n = &self.nodes[i];
		let g = n.geometry.as_ref().unwrap();
		if n.kind != Kind::SkinnedMesh || n.skin.is_none() {
			return (g.positions.clone(), g.normals.clone());
		}
		let worlds = self.worlds(&IDENTITY4);
		let inv = invert(&worlds[i]);
		let positions: Vec<[f64; 3]> = g.positions.iter().enumerate().map(|(v, p)| self.bone_transform(i, &worlds, &inv, v, *p)).collect();
		let normals = g
			.normals
			.iter()
			.enumerate()
			.map(|(v, nrm)| {
				let a = self.bone_transform(i, &worlds, &inv, v, [0.0; 3]);
				let b = self.bone_transform(i, &worlds, &inv, v, *nrm);
				let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
				let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
				if l > 0.0 {
					[d[0] / l, d[1] / l, d[2] / l]
				} else {
					*nrm
				}
			})
			.collect();
		(positions, normals)
	}
}

/// `loadMeshScene`'s parse by the asset's type (`model/gltf-binary`, `model/obj`); an error where no tree is made.
pub fn load(kind: &str, bytes: &[u8]) -> Result<Model, String> {
	match kind.to_ascii_lowercase().as_str() {
		"model/obj" => Ok(parse_obj(&decode_obj_text(bytes))),
		"model/gltf-binary" => parse_gltf(bytes),
		"model/fbx" => crate::fbx::parse(bytes),
		other => Err(format!("\"{other}\" is not a model type")),
	}
}

// ------------------------------------------------------------------------------------------------ numbers in text

/// JS `parseFloat`: the longest prefix that reads as a decimal number (leading white space skipped), else NaN.
pub fn parse_float(s: &str) -> f64 {
	let t = s.trim_start_matches(js_space);
	let b = t.as_bytes();
	let mut i = 0;
	if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
		i += 1;
	}
	if t[i..].starts_with("Infinity") {
		return if b.first() == Some(&b'-') { f64::NEG_INFINITY } else { f64::INFINITY };
	}
	let start_digits = i;
	while i < b.len() && b[i].is_ascii_digit() {
		i += 1;
	}
	let mut digits = i > start_digits;
	if i < b.len() && b[i] == b'.' {
		let j = i + 1;
		let mut k = j;
		while k < b.len() && b[k].is_ascii_digit() {
			k += 1;
		}
		if k > j || digits {
			digits = digits || k > j;
			i = k;
		}
	}
	if !digits {
		return f64::NAN;
	}
	if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
		let mut k = i + 1;
		if k < b.len() && (b[k] == b'+' || b[k] == b'-') {
			k += 1;
		}
		let e0 = k;
		while k < b.len() && b[k].is_ascii_digit() {
			k += 1;
		}
		if k > e0 {
			i = k;
		}
	}
	t[..i].parse::<f64>().unwrap_or(f64::NAN)
}

/// JS `parseInt(s, 10)`: an optional sign and the leading decimal digits, else NaN.
pub fn parse_int(s: &str) -> f64 {
	let t = s.trim_start_matches(js_space);
	let b = t.as_bytes();
	let mut i = 0;
	let negative = i < b.len() && b[i] == b'-';
	if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
		i += 1;
	}
	let start = i;
	while i < b.len() && b[i].is_ascii_digit() {
		i += 1;
	}
	if i == start {
		return f64::NAN;
	}
	let v: f64 = t[start..i].parse().unwrap_or(f64::NAN);
	if negative {
		-v
	} else {
		v
	}
}

/// JS white space (`\s`, `trim`): ASCII white space, the no-break space, the byte order mark and the Unicode spaces.
fn js_space(c: char) -> bool {
	c.is_whitespace() || c == '\u{feff}'
}

/// `s.split(/\s+/)`.
fn js_split_ws(s: &str) -> Vec<String> {
	let mut out = Vec::new();
	let mut cur = String::new();
	let mut in_space = false;
	for c in s.chars() {
		if js_space(c) {
			if !in_space {
				out.push(std::mem::take(&mut cur));
				in_space = true;
			}
		} else {
			in_space = false;
			cur.push(c);
		}
	}
	out.push(cur);
	out
}

fn f32w(x: f64) -> f64 {
	x as f32 as f64
}

// ------------------------------------------------------------------------------------------------ OBJ

/// `decodeObjText(bytes)` (src/scene-mesh.js): UTF-8 with a leading byte order mark dropped.
pub fn decode_obj_text(bytes: &[u8]) -> String {
	let text = String::from_utf8_lossy(bytes);
	text.strip_prefix('\u{feff}').unwrap_or(&text).to_string()
}

#[derive(Default)]
struct ObjMaterial {
	name: String,
	smooth: bool,
	group_start: usize,
	group_end: Option<usize>,
}

#[derive(Default)]
struct ObjObject {
	name: String,
	from_declaration: bool,
	/// `geometry.type`: "Mesh", "Line" or "Points"
	kind: &'static str,
	vertices: Vec<f64>,
	normals: Vec<f64>,
	uvs: Vec<f64>,
	has_uv: bool,
	materials: Vec<ObjMaterial>,
	smooth: bool,
}

impl ObjObject {
	fn start(name: String, from_declaration: bool, previous: Option<&ObjMaterial>) -> ObjObject {
		let mut o = ObjObject { name, from_declaration, kind: "Mesh", smooth: true, ..Default::default() };
		// a new object carries the last material on (OBJLoader `startObject` with `previousMaterial.clone`)
		if let Some(p) = previous {
			o.materials.push(ObjMaterial { name: p.name.clone(), smooth: p.smooth, group_start: 0, group_end: None });
		}
		o
	}
	fn current_material(&mut self) -> Option<&mut ObjMaterial> {
		self.materials.last_mut()
	}
	/// OBJLoader `finalize`: the last material closes; materials with no vertices are dropped (but the first stays
	/// when it is the only one).
	fn finalize(&mut self) {
		let len = self.vertices.len() / 3;
		if let Some(m) = self.materials.last_mut() {
			if m.group_end.is_none() {
				m.group_end = Some(len);
			}
		}
		if self.materials.len() > 1 {
			let mut i = self.materials.len();
			while i > 0 {
				i -= 1;
				let m = &self.materials[i];
				if m.group_end.unwrap_or(0) <= m.group_start {
					self.materials.remove(i);
				}
			}
		}
		if self.materials.is_empty() {
			self.materials.push(ObjMaterial { name: String::new(), smooth: self.smooth, group_start: 0, group_end: None });
		}
	}
}

/// `OBJLoader.parse(text)`: one object per `o` / `g` (an object with an `l` line is drawn as lines, one with a `p` as
/// points, whole); faces are fans from their first corner; indices count from 1, negative ones from the end; a face
/// with no normals takes its flat face normal.
pub fn parse_obj(text: &str) -> Model {
	let mut text = text.to_string();
	if text.contains("\r\n") {
		text = text.replace("\r\n", "\n");
	}
	if text.contains("\\\n") {
		text = text.replace("\\\n", "");
	}
	let (mut vertices, mut normals, mut uvs): (Vec<f64>, Vec<f64>, Vec<f64>) = (vec![], vec![], vec![]);
	let mut objects: Vec<ObjObject> = vec![ObjObject::start(String::new(), false, None)];
	let parse_index = |value: &str, len: usize, size: usize| -> f64 {
		let index = parse_int(value);
		(if index >= 0.0 { index - 1.0 } else { index + (len / size) as f64 }) * size as f64
	};
	let at = |src: &[f64], a: f64, k: usize| -> f64 {
		let i = a + k as f64;
		if i >= 0.0 && i.fract() == 0.0 && (i as usize) < src.len() {
			src[i as usize]
		} else {
			f64::NAN
		}
	};
	for raw in text.split('\n') {
		let line = raw.trim_start_matches(js_space);
		if line.is_empty() {
			continue;
		}
		let first = line.chars().next().unwrap();
		if first == '#' {
			continue;
		}
		if first == 'v' {
			let data = js_split_ws(line);
			let num = |i: usize| data.get(i).map(|s| parse_float(s)).unwrap_or(f64::NAN);
			match data[0].as_str() {
				"v" => vertices.extend([num(1), num(2), num(3)]),
				"vn" => normals.extend([num(1), num(2), num(3)]),
				"vt" => uvs.extend([num(1), num(2)]),
				_ => {}
			}
		} else if first == 'f' {
			let line_data = line[1..].trim_matches(js_space);
			let faces: Vec<Vec<String>> = js_split_ws(line_data).into_iter().filter(|v| !v.is_empty()).map(|v| v.split('/').map(str::to_string).collect()).collect();
			if faces.is_empty() {
				continue;
			}
			let v1 = faces[0].clone();
			for j in 1..faces.len().saturating_sub(1) {
				let (v2, v3) = (faces[j].clone(), faces[j + 1].clone());
				let o = objects.last_mut().unwrap();
				let corner = |v: &Vec<String>, k: usize| v.get(k).cloned().unwrap_or_default();
				let (vl, ul, nl) = (vertices.len(), uvs.len(), normals.len());
				let ia = parse_index(&corner(&v1, 0), vl, 3);
				let ib = parse_index(&corner(&v2, 0), vl, 3);
				let ic = parse_index(&corner(&v3, 0), vl, 3);
				for a in [ia, ib, ic] {
					for k in 0..3 {
						o.vertices.push(at(&vertices, a, k));
					}
				}
				// uvs: only when every corner names one
				let (ua, ub, uc) = (corner(&v1, 1), corner(&v2, 1), corner(&v3, 1));
				if !ua.is_empty() && !ub.is_empty() && !uc.is_empty() {
					for u in [&ua, &ub, &uc] {
						let a = parse_index(u, ul, 2);
						o.uvs.push(at(&uvs, a, 0));
						o.uvs.push(at(&uvs, a, 1));
					}
					o.has_uv = true;
				} else {
					// addDefaultUV
					o.uvs.extend([0.0; 6]);
				}
				let (na, nb, nc) = (corner(&v1, 2), corner(&v2, 2), corner(&v3, 2));
				if !na.is_empty() {
					// addNormal(a, b, c): the c corner's index read as given (nb, nc parsed or the first's)
					let a = parse_index(&na, nl, 3);
					let b = if nb == na { a } else { parse_index(&nb, nl, 3) };
					let c = if nc == na { a } else { parse_index(&nc, nl, 3) };
					for x in [a, b, c] {
						for k in 0..3 {
							o.normals.push(at(&normals, x, k));
						}
					}
				} else {
					// addFaceNormal(ia, ib, ic)
					let p = |a: f64| [at(&vertices, a, 0), at(&vertices, a, 1), at(&vertices, a, 2)];
					let (pa, pb, pc) = (p(ia), p(ib), p(ic));
					let cb = [pc[0] - pb[0], pc[1] - pb[1], pc[2] - pb[2]];
					let ab = [pa[0] - pb[0], pa[1] - pb[1], pa[2] - pb[2]];
					let c = [cb[1] * ab[2] - cb[2] * ab[1], cb[2] * ab[0] - cb[0] * ab[2], cb[0] * ab[1] - cb[1] * ab[0]];
					let l = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
					let l = if l == 0.0 { 1.0 } else { l };
					let n = [c[0] / l, c[1] / l, c[2] / l];
					for _ in 0..3 {
						o.normals.extend(n);
					}
				}
			}
		} else if first == 'l' {
			let parts = js_split_ws(line[1..].trim_matches(js_space));
			let list: Vec<String> = if !line.contains('/') { parts } else { parts.iter().filter_map(|p| p.split('/').next().filter(|s| !s.is_empty()).map(str::to_string)).collect() };
			let len = vertices.len();
			let o = objects.last_mut().unwrap();
			o.kind = "Line";
			for vi in 0..list.len().saturating_sub(1) {
				for idx in [vi, vi + 1] {
					let a = parse_index(&list[idx], len, 3);
					for k in 0..3 {
						o.vertices.push(at(&vertices, a, k));
					}
				}
			}
		} else if first == 'p' {
			let parts = js_split_ws(line[1..].trim_matches(js_space));
			let len = vertices.len();
			let o = objects.last_mut().unwrap();
			o.kind = "Points";
			for p in &parts {
				let a = parse_index(p, len, 3);
				for k in 0..3 {
					o.vertices.push(at(&vertices, a, k));
				}
			}
		} else if first == 'o' || first == 'g' {
			// ( ' ' + result[ 0 ].slice( 1 ).trim() ).slice( 1 )
			let name = line[1..].trim_matches(js_space).to_string();
			let last = objects.last_mut().unwrap();
			if !last.from_declaration {
				last.name = name;
				last.from_declaration = true;
			} else {
				last.finalize();
				let previous = last.materials.last().map(|m| ObjMaterial { name: m.name.clone(), smooth: m.smooth, group_start: 0, group_end: None });
				objects.push(ObjObject::start(name, true, previous.as_ref()));
			}
		} else if line.starts_with("usemtl") {
			let name = line[6..].trim_matches(js_space).to_string();
			let o = objects.last_mut().unwrap();
			let len = o.vertices.len() / 3;
			let smooth = o.smooth;
			let previous_end = o.current_material().map(|m| {
				if m.group_end.is_none() {
					m.group_end = Some(len);
				}
				m.group_end.unwrap() <= m.group_start
			});
			// a material with no vertices yet is replaced (OBJLoader startMaterial's `previous.inherited` / cleanup)
			if previous_end == Some(true) {
				o.materials.pop();
			}
			o.materials.push(ObjMaterial { name, smooth, group_start: len, group_end: None });
		} else if first == 's' {
			let data = js_split_ws(line);
			let value = data.get(1).map(|s| s.trim().to_lowercase()).unwrap_or_default();
			let smooth = !value.is_empty() && value != "0" && value != "off";
			let o = objects.last_mut().unwrap();
			o.smooth = smooth;
			if let Some(m) = o.current_material() {
				m.smooth = smooth;
			}
		}
		// mtllib and other lines change no geometry
	}
	objects.last_mut().unwrap().finalize();
	let mut model = Model { nodes: vec![Node::new(Kind::Group, String::new())], textures: vec![], images: vec![] };
	let has_primitives = !(objects.len() == 1 && objects[0].vertices.is_empty());
	let attach = |model: &mut Model, node: Node| {
		let id = model.nodes.len();
		model.nodes.push(Node { parent: Some(0), ..node });
		model.nodes[0].children.push(id);
	};
	// OBJLoader's material cache over the whole file, by `name_smooth_vertexColors`: the first object to make a
	// material decides its class (a line object's material reused by a mesh after it stays a line material)
	let mut made: Vec<(String, Material)> = Vec::new();
	if has_primitives {
		for o in &objects {
			if o.vertices.is_empty() {
				continue;
			}
			let positions: Vec<[f64; 3]> = o.vertices.chunks(3).map(|c| [f32w(c[0]), f32w(c[1]), f32w(c[2])]).collect();
			let kind = match o.kind {
				"Line" => Kind::LineSegments,
				"Points" => Kind::Points,
				_ => Kind::Mesh,
			};
			let mut attributes = vec!["position"];
			let mut g = Geometry { positions, ..Default::default() };
			if !o.normals.is_empty() {
				g.normals = o.normals.chunks(3).map(|c| [f32w(c[0]), f32w(c[1]), f32w(c[2])]).collect();
				attributes.push("normal");
			}
			if o.has_uv {
				g.uvs = o.uvs.chunks(2).map(|c| [f32w(c[0]), f32w(c[1])]).collect();
				attributes.push("uv");
			}
			g.attributes = attributes;
			let materials: Vec<Material> = o
				.materials
				.iter()
				.map(|m| {
					let hash = format!("{}_{}_false", m.name, m.smooth);
					if let Some((_, made)) = made.iter().find(|(h, _)| *h == hash) {
						return made.clone();
					}
					let fresh = match kind {
						Kind::LineSegments => Material { kind: "LineBasicMaterial", name: m.name.clone(), metalness: 0.0, flat_shading: !m.smooth, ..Material::gltf_default() },
						Kind::Points => Material { kind: "PointsMaterial", name: m.name.clone(), metalness: 0.0, flat_shading: !m.smooth, ..Material::gltf_default() },
						_ => Material::phong(&m.name, !m.smooth),
					};
					made.push((hash, fresh.clone()));
					fresh
				})
				.collect();
			if materials.len() > 1 {
				for (mi, m) in o.materials.iter().enumerate() {
					let end = m.group_end.unwrap_or(0);
					g.groups.push((m.group_start as u32, end.saturating_sub(m.group_start) as u32, mi as u32));
				}
			}
			attach(&mut model, Node { geometry: Some(g), materials, ..Node::new(kind, o.name.clone()) });
		}
	} else if !vertices.is_empty() {
		// a file of vertices only: one Points of them all
		let positions: Vec<[f64; 3]> = vertices.chunks(3).map(|c| [f32w(c[0]), f32w(c[1]), f32w(c[2])]).collect();
		let g = Geometry { positions, attributes: vec!["position"], ..Default::default() };
		attach(&mut model, Node { geometry: Some(g), materials: vec![Material { kind: "PointsMaterial", metalness: 0.0, ..Material::gltf_default() }], ..Node::new(Kind::Points, String::new()) });
	}
	model
}

// ------------------------------------------------------------------------------------------------ glTF

struct Gltf<'a> {
	json: Json,
	bin: Option<&'a [u8]>,
	buffers: Vec<Vec<u8>>,
	/// createUniqueName's counters
	names: Vec<(String, u32)>,
	/// _markDefs: how many nodes use each mesh, and how many uses were handed out
	mesh_refs: Vec<u32>,
	mesh_uses: Vec<u32>,
	/// `_loadNodeShallow`'s names (made once per glTF node) and which nodes were reached
	node_names: Vec<Option<String>>,
	node_seen: Vec<bool>,
}

fn num(v: Option<&Json>) -> Option<f64> {
	v.and_then(Json::as_f64)
}
fn idx(v: Option<&Json>) -> Option<usize> {
	num(v).filter(|n| *n >= 0.0 && n.fract() == 0.0).map(|n| n as usize)
}
fn arr<'a>(v: Option<&'a Json>) -> &'a [Json] {
	v.and_then(Json::as_arr).unwrap_or(&[])
}

/// A `data:` URI's bytes (base64 or plain), as the loader's FileLoader reads them.
fn data_uri(uri: &str) -> Option<Vec<u8>> {
	let rest = uri.strip_prefix("data:")?;
	let (head, body) = rest.split_once(',')?;
	if head.ends_with(";base64") {
		base64(body)
	} else {
		Some(body.as_bytes().to_vec())
	}
}

/// Standard base64 (white space skipped, padding optional).
pub fn base64(text: &str) -> Option<Vec<u8>> {
	let mut out = Vec::with_capacity(text.len() * 3 / 4);
	let (mut acc, mut bits) = (0u32, 0u32);
	for c in text.bytes() {
		let v = match c {
			b'A'..=b'Z' => c - b'A',
			b'a'..=b'z' => c - b'a' + 26,
			b'0'..=b'9' => c - b'0' + 52,
			b'+' | b'-' => 62,
			b'/' | b'_' => 63,
			b'=' => break,
			b' ' | b'\n' | b'\r' | b'\t' => continue,
			_ => return None,
		} as u32;
		acc = (acc << 6) | v;
		bits += 6;
		if bits >= 8 {
			bits -= 8;
			out.push((acc >> bits) as u8);
			acc &= (1 << bits) - 1;
		}
	}
	Some(out)
}

fn u32le(b: &[u8], at: usize) -> Option<u32> {
	b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// PropertyBinding.sanitizeNodeName: white space to `_`, the reserved characters `[ ] . : /` dropped.
fn sanitize_node_name(name: &str) -> String {
	name.chars().filter(|c| !matches!(c, '[' | ']' | '.' | ':' | '/')).map(|c| if js_space(c) { '_' } else { c }).collect()
}

/// `getNormalizedComponentScale(constructor)`.
fn component_scale(component: usize) -> f64 {
	match component {
		5120 => 1.0 / 127.0,
		5121 => 1.0 / 255.0,
		5122 => 1.0 / 32767.0,
		5123 => 1.0 / 65535.0,
		_ => 1.0,
	}
}

/// `MathUtils.denormalize(value, array)`.
fn denormalize(v: f64, component: usize) -> f64 {
	match component {
		5120 => js_max(v / 127.0, -1.0),
		5121 => v / 255.0,
		5122 => js_max(v / 32767.0, -1.0),
		5123 => v / 65535.0,
		5125 => v / 4294967295.0,
		_ => v,
	}
}

/// GLTFLoader's ATTRIBUTES: a glTF attribute's three.js name (others lower-cased, as the loader leaves them).
fn attribute_name(name: &str) -> &'static str {
	match name {
		"POSITION" => "position",
		"NORMAL" => "normal",
		"TANGENT" => "tangent",
		"TEXCOORD_0" => "uv",
		"TEXCOORD_1" => "uv1",
		"TEXCOORD_2" => "uv2",
		"TEXCOORD_3" => "uv3",
		"COLOR_0" => "color",
		"WEIGHTS_0" => "skinWeight",
		"JOINTS_0" => "skinIndex",
		other => Box::leak(other.to_lowercase().into_boxed_str()),
	}
}

/// `GLTFLoader.parse`: a binary container (`glTF`, version 2, a JSON chunk and an optional BIN chunk) or a JSON text.
pub fn parse_gltf(bytes: &[u8]) -> Result<Model, String> {
	let (text, bin): (String, Option<&[u8]>) = if bytes.len() >= 12 && &bytes[0..4] == b"glTF" {
		let version = u32le(bytes, 4).unwrap_or(0);
		if version < 2 {
			return Err("Legacy binary file detected.".into());
		}
		let length = (u32le(bytes, 8).unwrap_or(0) as usize).min(bytes.len());
		let (mut at, mut text, mut bin) = (12usize, None, None);
		while at + 8 <= length {
			let chunk_length = u32le(bytes, at).unwrap() as usize;
			let chunk_type = u32le(bytes, at + 4).unwrap();
			at += 8;
			let end = (at + chunk_length).min(bytes.len());
			if chunk_type == 0x4E4F534A {
				text = Some(String::from_utf8_lossy(&bytes[at..end]).to_string());
			} else if chunk_type == 0x004E4942 {
				bin = Some(&bytes[at..end]);
			}
			at += chunk_length;
		}
		(text.ok_or("glTF-Binary: JSON content not found.")?, bin)
	} else {
		(String::from_utf8_lossy(bytes).to_string(), None)
	};
	let json = cc_doc::json::parse(&text).map_err(|e| format!("the glTF JSON does not parse: {e:?}"))?;
	let version = json.path(&["asset", "version"]).and_then(Json::as_str).unwrap_or("");
	if version.split('.').next().and_then(|s| s.parse::<u32>().ok()).unwrap_or(0) < 2 {
		return Err("THREE.GLTFLoader: Unsupported asset. glTF versions >=2.0 are supported.".into());
	}
	for ext in arr(json.get("extensionsRequired")) {
		match ext.as_str().unwrap_or("") {
			"KHR_draco_mesh_compression" | "EXT_meshopt_compression" | "KHR_meshopt_compression" => return Err(format!("{} data is not read by the kernel", ext.as_str().unwrap_or(""))),
			_ => {}
		}
	}
	let meshes = arr(json.get("meshes")).len();
	let nodes = arr(json.get("nodes")).len();
	let mut g = Gltf { json, bin, buffers: vec![], names: vec![], mesh_refs: vec![0; meshes], mesh_uses: vec![0; meshes], node_names: vec![None; nodes], node_seen: vec![false; nodes] };
	for (i, b) in arr(g.json.get("buffers")).iter().enumerate() {
		let data = match b.get("uri").and_then(Json::as_str) {
			None => g.bin.map(<[u8]>::to_vec).filter(|_| i == 0).ok_or("THREE.GLTFLoader: Binary buffer chunk not found")?,
			Some(uri) => data_uri(uri).ok_or_else(|| format!("the buffer \"{uri}\" is outside the file"))?,
		};
		g.buffers.push(data);
	}
	g.build()
}

impl Gltf<'_> {
	/// `createUniqueName(originalName)`.
	fn unique_name(&mut self, original: &str) -> String {
		let s = sanitize_node_name(original);
		if let Some(e) = self.names.iter_mut().find(|(n, _)| *n == s) {
			e.1 += 1;
			return format!("{}_{}", s, e.1);
		}
		self.names.push((s.clone(), 0));
		s
	}

	/// An accessor's values as `getX`, `getY`, ... read them: one row of `size` numbers per element, a normalized
	/// integer divided as `MathUtils.denormalize` divides it, sparse values applied.
	fn accessor(&self, index: usize) -> Result<(Vec<f64>, usize, &Json), String> {
		let a = arr(self.json.get("accessors")).get(index).ok_or_else(|| format!("no accessor {index}"))?;
		let size = match a.get("type").and_then(Json::as_str).unwrap_or("") {
			"SCALAR" => 1,
			"VEC2" => 2,
			"VEC3" => 3,
			"VEC4" => 4,
			"MAT2" => 4,
			"MAT3" => 9,
			"MAT4" => 16,
			other => return Err(format!("accessor type \"{other}\"")),
		};
		let component = idx(a.get("componentType")).unwrap_or(0);
		let normalized = a.get("normalized").and_then(Json::as_bool) == Some(true);
		let count = idx(a.get("count")).unwrap_or(0);
		let mut values = vec![0.0f64; count * size];
		if let Some(view) = idx(a.get("bufferView")) {
			let offset = idx(a.get("byteOffset")).unwrap_or(0);
			self.read(view, offset, component, size, count, normalized, &mut values, None)?;
		}
		if let Some(sparse) = a.get("sparse") {
			let n = idx(sparse.get("count")).unwrap_or(0);
			let ind = sparse.get("indices").ok_or("sparse indices")?;
			let mut at = vec![0.0f64; n];
			self.read(idx(ind.get("bufferView")).ok_or("sparse view")?, idx(ind.get("byteOffset")).unwrap_or(0), idx(ind.get("componentType")).unwrap_or(0), 1, n, false, &mut at, Some(0))?;
			let val = sparse.get("values").ok_or("sparse values")?;
			let mut vs = vec![0.0f64; n * size];
			self.read(idx(val.get("bufferView")).ok_or("sparse view")?, idx(val.get("byteOffset")).unwrap_or(0), component, size, n, normalized, &mut vs, Some(0))?;
			for (k, i) in at.iter().enumerate() {
				let i = *i as usize;
				if i < count {
					values[i * size..(i + 1) * size].copy_from_slice(&vs[k * size..(k + 1) * size]);
				}
			}
		}
		Ok((values, size, a))
	}

	#[allow(clippy::too_many_arguments)]
	fn read(&self, view: usize, offset: usize, component: usize, size: usize, count: usize, normalized: bool, out: &mut [f64], stride_override: Option<usize>) -> Result<(), String> {
		let v = arr(self.json.get("bufferViews")).get(view).ok_or_else(|| format!("no bufferView {view}"))?;
		if v.path(&["extensions", "EXT_meshopt_compression"]).is_some() {
			return Err("meshopt compressed data is not read by the kernel".into());
		}
		let buffer = self.buffers.get(idx(v.get("buffer")).unwrap_or(0)).ok_or("no buffer")?;
		let bytes_per = match component {
			5120 | 5121 => 1,
			5122 | 5123 => 2,
			5125 | 5126 => 4,
			other => return Err(format!("component type {other}")),
		};
		let start = idx(v.get("byteOffset")).unwrap_or(0) + offset;
		let stride = stride_override.filter(|s| *s > 0).or(idx(v.get("byteStride")).filter(|s| *s > 0)).unwrap_or(bytes_per * size);
		for i in 0..count {
			for k in 0..size {
				let at = start + i * stride + k * bytes_per;
				let b = buffer.get(at..at + bytes_per).ok_or("an accessor reads past its buffer")?;
				let raw = match component {
					5120 => b[0] as i8 as f64,
					5121 => b[0] as f64,
					5122 => i16::from_le_bytes([b[0], b[1]]) as f64,
					5123 => u16::from_le_bytes([b[0], b[1]]) as f64,
					5125 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
					_ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
				};
				out[i * size + k] = if normalized { denormalize(raw, component) } else { raw };
			}
		}
		Ok(())
	}

	/// The bytes of a glTF image (a buffer view or a `data:` URI) with its MIME type.
	fn image(&self, index: usize) -> Option<Image> {
		let def = arr(self.json.get("images")).get(index)?;
		if let Some(view) = idx(def.get("bufferView")) {
			let v = arr(self.json.get("bufferViews")).get(view)?;
			let buffer = self.buffers.get(idx(v.get("buffer")).unwrap_or(0))?;
			let start = idx(v.get("byteOffset")).unwrap_or(0);
			let len = idx(v.get("byteLength")).unwrap_or(0);
			let bytes = buffer.get(start..start + len)?.to_vec();
			return Some(Image { mime: def.get("mimeType").and_then(Json::as_str).unwrap_or("image/png").to_string(), bytes });
		}
		let uri = def.get("uri").and_then(Json::as_str)?;
		let mime = uri.strip_prefix("data:").and_then(|r| r.split([';', ',']).next()).unwrap_or("image/png").to_string();
		Some(Image { mime, bytes: data_uri(uri)? })
	}

	/// `loadMaterial(materialIndex)`: the class the extensions ask for and the parameters three takes from the def.
	fn material(&self, index: Option<usize>) -> Material {
		let Some(def) = index.and_then(|i| arr(self.json.get("materials")).get(i)) else {
			return Material::gltf_default();
		};
		let ext = |k: &str| def.path(&["extensions", k]);
		let unlit = ext("KHR_materials_unlit").is_some();
		let physical = ["KHR_materials_clearcoat", "KHR_materials_transmission", "KHR_materials_sheen", "KHR_materials_ior", "KHR_materials_specular", "KHR_materials_volume", "KHR_materials_iridescence", "KHR_materials_anisotropy", "KHR_materials_dispersion"].iter().any(|k| ext(k).is_some());
		let mut m = Material { kind: if unlit { "MeshBasicMaterial" } else if physical { "MeshPhysicalMaterial" } else { "MeshStandardMaterial" }, metalness: 1.0, ..Material::gltf_default() };
		m.name = def.get("name").and_then(Json::as_str).unwrap_or("").to_string();
		let pbr = def.get("pbrMetallicRoughness");
		let factor = arr(pbr.and_then(|p| p.get("baseColorFactor")));
		if factor.len() >= 4 {
			m.color = [factor[0].as_f64().unwrap_or(1.0), factor[1].as_f64().unwrap_or(1.0), factor[2].as_f64().unwrap_or(1.0)];
			m.opacity = factor[3].as_f64().unwrap_or(1.0);
		}
		m.map = idx(pbr.and_then(|p| p.path(&["baseColorTexture", "index"]))).filter(|t| *t < arr(self.json.get("textures")).len());
		if !unlit {
			m.metalness = num(pbr.and_then(|p| p.get("metallicFactor"))).unwrap_or(1.0);
			m.roughness = num(pbr.and_then(|p| p.get("roughnessFactor"))).unwrap_or(1.0);
		} else {
			m.metalness = 0.0;
			m.roughness = 1.0;
		}
		m.double_sided = def.get("doubleSided").and_then(Json::as_bool) == Some(true);
		match def.get("alphaMode").and_then(Json::as_str).unwrap_or("OPAQUE") {
			"BLEND" => {
				m.transparent = true;
				m.depth_write = false;
			}
			"MASK" => m.alpha_test = num(def.get("alphaCutoff")).unwrap_or(0.5),
			_ => {}
		}
		if !unlit {
			let e = arr(def.get("emissiveFactor"));
			if e.len() >= 3 {
				m.emissive = [e[0].as_f64().unwrap_or(0.0), e[1].as_f64().unwrap_or(0.0), e[2].as_f64().unwrap_or(0.0)];
			}
			if let Some(s) = num(ext("KHR_materials_emissive_strength").and_then(|e| e.get("emissiveStrength"))) {
				m.emissive_intensity = s;
			}
			if physical {
				m.transmission = num(ext("KHR_materials_transmission").and_then(|t| t.get("transmissionFactor"))).unwrap_or(0.0);
				m.thickness = num(ext("KHR_materials_volume").and_then(|t| t.get("thicknessFactor"))).unwrap_or(0.0);
				m.ior = num(ext("KHR_materials_ior").and_then(|t| t.get("ior"))).unwrap_or(1.5);
			}
		}
		m
	}

	/// `loadMesh(meshIndex)`: one object per primitive, named once each (createUniqueName), with its final material
	/// (assignFinalMaterial: points and lines take their own classes; no normals: flat shading; colours: vertex
	/// colours).
	fn mesh(&mut self, mesh_index: usize, skinned: bool) -> Result<Vec<Node>, String> {
		let def = arr(self.json.get("meshes")).get(mesh_index).ok_or_else(|| format!("no mesh {mesh_index}"))?.clone();
		let mut out = Vec::new();
		for p in arr(def.get("primitives")) {
			if p.path(&["extensions", "KHR_draco_mesh_compression"]).is_some() {
				return Err("Draco compressed data is not read by the kernel".into());
			}
			let mode = idx(p.get("mode")).unwrap_or(4);
			let kind = match mode {
				4 | 5 | 6 if skinned => Kind::SkinnedMesh,
				4 | 5 | 6 => Kind::Mesh,
				1 => Kind::LineSegments,
				3 => Kind::Line,
				2 => Kind::LineLoop,
				0 => Kind::Points,
				other => return Err(format!("THREE.GLTFLoader: Primitive mode unsupported: {other}")),
			};
			let mut geometry = Geometry { morph_relative: true, ..Default::default() };
			let mut names: Vec<&'static str> = vec![];
			if let Some(attrs) = p.get("attributes").and_then(Json::as_obj) {
				for (k, v) in attrs {
					let name = attribute_name(k);
					let Some(at) = idx(Some(v)) else { continue };
					let (values, size, accessor) = self.accessor(at)?;
					let vec3 = |values: &[f64]| values.chunks(size).map(|c| [c[0], c.get(1).copied().unwrap_or(0.0), c.get(2).copied().unwrap_or(0.0)]).collect::<Vec<_>>();
					match name {
						"position" => {
							geometry.positions = vec3(&values);
							geometry.bounding_box = self.bounds(accessor, p);
						}
						"normal" => geometry.normals = vec3(&values),
						"uv" => geometry.uvs = values.chunks(size).map(|c| [c[0], c.get(1).copied().unwrap_or(0.0)]).collect(),
						"color" => geometry.colors = vec3(&values),
						"skinIndex" => geometry.skin_index = values.chunks(size).map(|c| [0, 1, 2, 3].map(|k| c.get(k).copied().unwrap_or(0.0) as u32)).collect(),
						"skinWeight" => geometry.skin_weight = values.chunks(size).map(|c| [0, 1, 2, 3].map(|k| c.get(k).copied().unwrap_or(0.0))).collect(),
						_ => {}
					}
					names.push(name);
				}
			}
			geometry.attributes = names;
			geometry.index = match idx(p.get("indices")) {
				Some(i) => Some(self.accessor(i)?.0.iter().map(|v| *v as u32).collect::<Vec<u32>>()),
				None => None,
			};
			if mode == 5 || mode == 6 {
				let base: Vec<u32> = geometry.index.take().unwrap_or_else(|| (0..geometry.positions.len() as u32).collect());
				let n = base.len().saturating_sub(2);
				let mut tri = Vec::with_capacity(n * 3);
				for i in 0..n {
					if mode == 6 {
						tri.extend([base[0], base[i + 1], base[i + 2]]);
					} else if i % 2 == 0 {
						tri.extend([base[i], base[i + 1], base[i + 2]]);
					} else {
						tri.extend([base[i + 2], base[i + 1], base[i]]);
					}
				}
				geometry.index = Some(tri);
			}
			for t in arr(p.get("targets")) {
				if let Some(at) = idx(t.get("POSITION")) {
					let (values, size, _) = self.accessor(at)?;
					geometry.morph.push(values.chunks(size).map(|c| [c[0], c.get(1).copied().unwrap_or(0.0), c.get(2).copied().unwrap_or(0.0)]).collect());
				}
			}
			// SkinnedMesh.normalizeSkinWeights
			if kind == Kind::SkinnedMesh {
				for w in geometry.skin_weight.iter_mut() {
					let l = w[0].abs() + w[1].abs() + w[2].abs() + w[3].abs();
					let scale = 1.0 / l;
					if scale.is_finite() {
						*w = w.map(|x| x * scale);
					} else {
						*w = [1.0, 0.0, 0.0, 0.0];
					}
				}
			}
			let mut material = self.material(idx(p.get("material")));
			match kind {
				Kind::Points => material = Material { kind: "PointsMaterial", ..material },
				Kind::LineSegments | Kind::Line | Kind::LineLoop => material = Material { kind: "LineBasicMaterial", ..material },
				_ => {}
			}
			if !geometry.colors.is_empty() {
				material.vertex_colors = true;
			}
			if geometry.normals.is_empty() {
				material.flat_shading = true;
			}
			let mesh_name = def.get("name").and_then(Json::as_str).map(str::to_string).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("mesh_{mesh_index}"));
			let name = self.unique_name(&mesh_name);
			out.push(Node { geometry: Some(geometry), materials: vec![material], ..Node::new(kind, name) });
		}
		Ok(out)
	}

	/// `computeBounds(geometry, primitiveDef, parser)`: the POSITION accessor's min / max (normalized: scaled), widened
	/// by the largest morph displacement; `None` when min or max is missing (the box is computed later).
	fn bounds(&self, accessor: &Json, p: &Json) -> Option<Box3> {
		let (min, max) = (arr(accessor.get("min")), arr(accessor.get("max")));
		if accessor.get("min").is_none() || accessor.get("max").is_none() {
			return None;
		}
		let at = |a: &[Json], k: usize| a.get(k).and_then(Json::as_f64).unwrap_or(f64::NAN);
		let mut lo = [at(min, 0), at(min, 1), at(min, 2)];
		let mut hi = [at(max, 0), at(max, 1), at(max, 2)];
		if accessor.get("normalized").and_then(Json::as_bool) == Some(true) {
			let s = component_scale(idx(accessor.get("componentType")).unwrap_or(0));
			for k in 0..3 {
				lo[k] *= s;
				hi[k] *= s;
			}
		}
		if p.get("targets").is_some() {
			let mut displacement = [0.0f64; 3];
			for t in arr(p.get("targets")) {
				let Some(ai) = idx(t.get("POSITION")) else { continue };
				let Some(a) = arr(self.json.get("accessors")).get(ai) else { continue };
				if a.get("min").is_none() || a.get("max").is_none() {
					continue;
				}
				let (tmin, tmax) = (arr(a.get("min")), arr(a.get("max")));
				let mut v = [0.0; 3];
				for k in 0..3 {
					v[k] = js_max(at(tmin, k).abs(), at(tmax, k).abs());
				}
				if a.get("normalized").and_then(Json::as_bool) == Some(true) {
					let s = component_scale(idx(a.get("componentType")).unwrap_or(0));
					for x in &mut v {
						*x *= s;
					}
				}
				for k in 0..3 {
					displacement[k] = js_max(displacement[k], v[k]);
				}
			}
			for k in 0..3 {
				lo[k] -= displacement[k];
				hi[k] += displacement[k];
			}
		}
		Some((lo, hi))
	}

	/// `parse`: `_markDefs` (mesh references, joints as bones), every scene loaded in order (names and mesh uses run
	/// across all of them, as the loader loads them all), the chosen scene's tree answered.
	fn build(&mut self) -> Result<Model, String> {
		let nodes_json = arr(self.json.get("nodes")).to_vec();
		let mut skinned_meshes = vec![false; self.mesh_refs.len()];
		let mut is_bone = vec![false; nodes_json.len()];
		for skin in arr(self.json.get("skins")) {
			for j in arr(skin.get("joints")) {
				if let Some(j) = idx(Some(j)) {
					if j < is_bone.len() {
						is_bone[j] = true;
					}
				}
			}
		}
		for n in &nodes_json {
			if let Some(m) = idx(n.get("mesh")) {
				if m < self.mesh_refs.len() {
					self.mesh_refs[m] += 1;
					if n.get("skin").is_some() {
						skinned_meshes[m] = true;
					}
				}
			}
		}
		let scenes = arr(self.json.get("scenes")).to_vec();
		let which = idx(self.json.get("scene")).unwrap_or(0);
		let mut chosen = None;
		// node names are made as the nodes are reached (synchronously, scene by scene, depth first); mesh names
		// when each mesh has loaded, in the order the meshes were first asked for
		let mut models = Vec::new();
		let mut order: Vec<usize> = Vec::new();
		let mut per_scene: Vec<(String, Vec<(usize, Option<usize>)>)> = Vec::new();
		for scene in &scenes {
			let name = scene.get("name").and_then(Json::as_str).filter(|s| !s.is_empty()).map(|s| self.unique_name(s)).unwrap_or_default();
			let mut visited = Vec::new();
			for n in arr(scene.get("nodes")) {
				if let Some(n) = idx(Some(n)) {
					self.visit(n, None, &nodes_json, &mut visited, &mut order, 0)?;
				}
			}
			per_scene.push((name, visited));
		}
		// the meshes load: names in first-request order
		let mut loaded: Vec<Option<Vec<Node>>> = vec![None; self.mesh_refs.len()];
		for &m in &order {
			if loaded[m].is_none() {
				loaded[m] = Some(self.mesh(m, skinned_meshes[m])?);
			}
		}
		// a node's mesh object is made once (the loader caches a node): its `_instance_<n>` suffix with it
		let mut suffix_of: Vec<Option<Option<u32>>> = vec![None; nodes_json.len()];
		for (si, (scene_name, visited)) in per_scene.iter().enumerate() {
			let mut model = Model { nodes: vec![Node::new(Kind::Group, scene_name.clone())], textures: vec![], images: vec![] };
			// glTF node index -> model node index (where it is placed in this scene)
			let mut placed: Vec<Option<usize>> = vec![None; nodes_json.len()];
			for (n, parent) in visited {
				let def = &nodes_json[*n];
				let mesh = idx(def.get("mesh")).filter(|m| *m < self.mesh_refs.len());
				// the mesh's object: one primitive is the mesh itself, several are a group of them
				let mut head: Option<(Node, Vec<Node>)> = None;
				if let Some(m) = mesh {
					let mesh_objects = loaded[m].clone().unwrap_or_default();
					// _getNodeRef: a mesh used by more than one node is cloned for each use, `_instance_<n>`
					let suffix = *suffix_of[*n].get_or_insert_with(|| {
						if self.mesh_refs[m] > 1 {
							let k = self.mesh_uses[m];
							self.mesh_uses[m] += 1;
							Some(k)
						} else {
							None
						}
					});
					let mut it = mesh_objects.into_iter();
					head = if it.len() == 1 {
						let mut o = it.next().unwrap();
						if let Some(k) = suffix {
							o.name = format!("{}_instance_{}", o.name, k);
						}
						Some((o, vec![]))
					} else if it.len() > 1 {
						let mut group = Node::new(Kind::Group, String::new());
						if let Some(k) = suffix {
							group.name = format!("_instance_{k}");
						}
						Some((group, it.collect()))
					} else {
						None
					};
				}
				// _loadNodeShallow: a bone holds its objects; one object is the node; none is an Object3D
				let (mut node, held, below): (Node, Option<(Node, Vec<Node>)>, Vec<Node>) = if is_bone[*n] {
					(Node::new(Kind::Bone, String::new()), head, vec![])
				} else if let Some((h, kids)) = head {
					(h, None, kids)
				} else {
					(Node::new(Kind::Object3D, String::new()), None, vec![])
				};
				if let Some(name) = self.node_names[*n].clone() {
					node.name = name;
				}
				// Object3D.applyMatrix4 (decomposed, composed again) or the node's translation, rotation, scale
				node.local = if let Some(m) = def.get("matrix").and_then(Json::as_arr) {
					let mut e = IDENTITY4;
					for (k, v) in m.iter().take(16).enumerate() {
						e[k] = v.as_f64().unwrap_or(0.0);
					}
					let (p, q, s) = decompose(&mat4_multiply(&e, &IDENTITY4));
					node.trs = Some((p, q, s));
					compose(p, q, s)
				} else {
					let three = |key: &str, d: [f64; 3]| {
						let a = arr(def.get(key));
						if def.get(key).is_some() {
							[a.first().and_then(Json::as_f64).unwrap_or(f64::NAN), a.get(1).and_then(Json::as_f64).unwrap_or(f64::NAN), a.get(2).and_then(Json::as_f64).unwrap_or(f64::NAN)]
						} else {
							d
						}
					};
					let q = if def.get("rotation").is_some() {
						let a = arr(def.get("rotation"));
						let at = |k: usize| a.get(k).and_then(Json::as_f64).unwrap_or(f64::NAN);
						[at(0), at(1), at(2), at(3)]
					} else {
						[0.0, 0.0, 0.0, 1.0]
					};
					let (p, s) = (three("translation", [0.0; 3]), three("scale", [1.0; 3]));
					node.trs = Some((p, q, s));
					compose(p, q, s)
				};
				let parent_index = parent.and_then(|p| placed[p]).unwrap_or(0);
				let id = model.push(parent_index, node);
				placed[*n] = Some(id);
				for k in below {
					model.push(id, k);
				}
				if let Some((h, kids)) = held {
					let hid = model.push(id, h);
					for k in kids {
						model.push(hid, k);
					}
				}
				// the node's skin (the skeleton binds once the tree is built)
				if let Some(s) = idx(def.get("skin")) {
					model.nodes[id].skin = Some(Skin { bones: vec![s], inverses: vec![], bind_matrix: None });
				}
			}
			// skins: bones are the model nodes of the joints; inverse bind matrices from the accessor (or identity)
			let ids: Vec<usize> = (0..model.nodes.len()).filter(|i| model.nodes[*i].skin.is_some()).collect();
			for id in ids {
				let s = model.nodes[id].skin.take().unwrap().bones[0];
				let Some(skin) = arr(self.json.get("skins")).get(s) else { continue };
				let joints: Vec<usize> = arr(skin.get("joints")).iter().filter_map(|j| idx(Some(j))).collect();
				let inverses: Vec<Mat4> = match idx(skin.get("inverseBindMatrices")) {
					Some(a) => {
						let (values, _, _) = self.accessor(a)?;
						values.chunks(16).map(|c| {
							let mut m = IDENTITY4;
							m.copy_from_slice(&c[..16]);
							m
						}).collect()
					}
					None => vec![IDENTITY4; joints.len()],
				};
				let bones: Vec<usize> = joints.iter().map(|j| placed.get(*j).copied().flatten().unwrap_or(0)).collect();
				let skel = Skin { bones, inverses, bind_matrix: None };
				// node.traverse: every skinned mesh under the node binds the skeleton
				let mut stack = vec![id];
				while let Some(i) = stack.pop() {
					if model.nodes[i].kind == Kind::SkinnedMesh {
						model.nodes[i].skin = Some(skel.clone());
					}
					stack.extend(model.nodes[i].children.iter().copied());
				}
			}
			if si == which {
				chosen = Some(models.len());
			}
			models.push(model);
		}
		let mut model = match chosen {
			Some(i) => models.swap_remove(i),
			None => Model { nodes: vec![Node::new(Kind::Group, String::new())], textures: vec![], images: vec![] },
		};
		// textures and their pictures
		for t in arr(self.json.get("textures")) {
			let sampler = idx(t.get("sampler")).and_then(|s| arr(self.json.get("samplers")).get(s));
			let wrap = |k: &str| match idx(sampler.and_then(|s| s.get(k))).unwrap_or(10497) {
				33071 => 1001,
				33648 => 1002,
				_ => 1000,
			};
			let filter = |k: &str, d: usize| match idx(sampler.and_then(|s| s.get(k))).unwrap_or(d) {
				9728 => 1003,
				9729 => 1006,
				9984 => 1004,
				9985 => 1007,
				9986 => 1005,
				_ => 1008,
			};
			model.textures.push(Texture { image: idx(t.get("source")).unwrap_or(usize::MAX), wrap_s: wrap("wrapS"), wrap_t: wrap("wrapT"), mag_filter: filter("magFilter", 9729), min_filter: filter("minFilter", 9987), repeat: [1.0, 1.0], offset: [0.0, 0.0] });
		}
		for i in 0..arr(self.json.get("images")).len() {
			model.images.push(self.image(i).unwrap_or(Image { mime: String::new(), bytes: vec![] }));
		}
		Ok(model)
	}

	/// `loadNode` reached from a scene: the node's name made now (depth first), its mesh asked for, then its children.
	fn visit(&mut self, n: usize, parent: Option<usize>, nodes: &[Json], out: &mut Vec<(usize, Option<usize>)>, order: &mut Vec<usize>, depth: usize) -> Result<(), String> {
		if depth > 256 {
			return Err("the node tree is too deep".into());
		}
		let def = nodes.get(n).ok_or_else(|| format!("no node {n}"))?;
		out.push((n, parent));
		// a node reached again (another scene) is the loader's cached node: no new name, no new mesh request
		if self.node_seen[n] {
			for c in arr(def.get("children")) {
				if let Some(c) = idx(Some(c)) {
					self.visit(c, Some(n), nodes, out, order, depth + 1)?;
				}
			}
			return Ok(());
		}
		self.node_seen[n] = true;
		if let Some(name) = def.get("name").and_then(Json::as_str).filter(|s| !s.is_empty()) {
			self.node_names[n] = Some(self.unique_name(name));
		}
		if let Some(m) = idx(def.get("mesh")) {
			if m >= self.mesh_refs.len() {
				return Err(format!("no mesh {m}"));
			}
			order.push(m);
		}
		for c in arr(def.get("children")) {
			if let Some(c) = idx(Some(c)) {
				self.visit(c, Some(n), nodes, out, order, depth + 1)?;
			}
		}
		Ok(())
	}
}
