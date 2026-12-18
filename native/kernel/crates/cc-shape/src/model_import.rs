//! Imported model files read as the Studio's loaders read them (`src/scene-mesh-cache.js`): a glTF binary as three.js
//! r187's `GLTFLoader` builds its scene, an OBJ text as its `OBJLoader` does. Only what the drawn-shape measures read
//! is kept (`src/solid-shape.js`): every object that carries a geometry (meshes, lines, points) with its world matrix,
//! its positions as `fromBufferAttribute` reads them, its index, its bounding box as the loader leaves it, and the
//! material fields a sight line looks at (transmission, colour, roughness, transparent, opacity).
//!
//! The loaders' order of floating operations is kept: a node's matrix is decomposed and composed again
//! (`Object3D.applyMatrix4`), a world matrix is `parent.matrixWorld * matrix`, a normalized integer is divided as
//! `MathUtils.denormalize` divides it, a strip or a fan becomes triangles as `toTrianglesDrawMode` makes them, and an
//! OBJ face is a fan from its first corner. A node with `EXT_mesh_gpu_instancing` holds instanced meshes (each copy's
//! matrix stored as Float32), and a skinned mesh's box is its skinned vertices' box as `SkinnedMesh.computeBoundingBox`
//! gives it (the attached bind mode: back through the inverse of its world matrix). An FBX file is read by
//! `crate::fbx` (`FBXLoader`) and handed over here (`fbx::scene_of`). What the JS loaders decode with outside code
//! (Draco, meshopt) is not read here: such a file is refused, and the measures then stand in the record's box, as
//! they do for a model whose file has not loaded.

use crate::buffer::{apply_mat4_point, mat4_invert, mat4_multiply, Mat4, IDENTITY4};
use crate::three_quaternion::{compose, decompose};
use crate::Json;

/// What kind of three.js object a node is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
	/// `Mesh` (and `SkinnedMesh`): drawn as triangles.
	Mesh,
	/// `LineSegments`, `Line`, `LineLoop`.
	Line,
	/// `Points`.
	Points,
}

/// The material fields `solid-shape.js` reads (`seeThroughMaterial`). `None` is a field the JS material does not have.
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
	pub transmission: Option<f64>,
	/// Linear RGB (three's working colour space).
	pub color: Option<[f64; 3]>,
	pub roughness: Option<f64>,
	pub transparent: bool,
	pub opacity: f64,
}

impl Material {
	/// `MeshPhongMaterial` (OBJLoader), `LineBasicMaterial`, `PointsMaterial`: white, opaque, no transmission or roughness.
	fn plain() -> Material {
		Material { transmission: None, color: Some([1.0, 1.0, 1.0]), roughness: None, transparent: false, opacity: 1.0 }
	}
}

/// One object of the loaded scene that carries a geometry.
#[derive(Clone, Debug)]
pub struct Object {
	pub kind: Kind,
	/// `matrixWorld` after `updateMatrixWorld(true)` on the scene root.
	pub world: Mat4,
	/// `fromBufferAttribute(position, i)` for every vertex.
	pub positions: Vec<[f64; 3]>,
	pub index: Option<Vec<u32>>,
	/// `geometry.boundingBox` as the loader leaves it (glTF: from the accessor's min / max), or `None` when it is
	/// computed later (`computeBoundingBox`).
	pub bounding_box: Option<([f64; 3], [f64; 3])>,
	/// The morph targets' positions (`morphAttributes.position`), relative (glTF) or not.
	pub morph: Vec<Vec<[f64; 3]>>,
	pub morph_relative: bool,
	/// One per material of the object (an array material has several).
	pub materials: Vec<Material>,
	/// An `InstancedMesh`'s copies (`EXT_mesh_gpu_instancing`): each matrix as `setMatrixAt` stores it (Float32).
	pub instances: Option<Vec<Mat4>>,
	/// A `SkinnedMesh`'s skin: its box is the skinned vertices' box (`SkinnedMesh.computeBoundingBox`).
	pub skin: Option<Skin>,
}

/// A skinned mesh's vertex joints and weights (`skinIndex`, `skinWeight` after `normalizeSkinWeights`) and, once the
/// scene is built, each bone's `matrixWorld * boneInverse` (None while the mesh is not bound to a skeleton).
#[derive(Clone, Debug)]
pub struct Skin {
	pub joints: Vec<[f64; 4]>,
	pub weights: Vec<[f64; 4]>,
	pub bones: Option<Vec<Mat4>>,
	/// The mesh's bind matrix (`SkinnedMesh.bindMatrix`; None: the identity the glTF loader binds with).
	pub bind: Option<Mat4>,
}

/// A loaded file: its scene root's position (`scene.position`) and the objects that carry a geometry.
#[derive(Clone, Debug, Default)]
pub struct Scene {
	pub root_position: [f64; 3],
	pub objects: Vec<Object>,
}

/// `loadMeshScene`'s parse by the asset's type (`model/gltf-binary`, `model/obj`); an error where no scene is made.
pub fn load(kind: &str, bytes: &[u8]) -> Result<Scene, String> {
	match kind.to_ascii_lowercase().as_str() {
		"model/obj" => Ok(parse_obj(&decode_obj_text(bytes))),
		"model/gltf-binary" => parse_gltf(bytes),
		"model/fbx" => crate::fbx::parse(bytes).map(|m| crate::fbx::scene_of(&m)),
		other => Err(format!("\"{other}\" is not a model type")),
	}
}

// ------------------------------------------------------------------------------------------------ helpers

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
	let corners = [
		[lo[0], lo[1], lo[2]],
		[lo[0], lo[1], hi[2]],
		[lo[0], hi[1], lo[2]],
		[lo[0], hi[1], hi[2]],
		[hi[0], lo[1], lo[2]],
		[hi[0], lo[1], hi[2]],
		[hi[0], hi[1], lo[2]],
		[hi[0], hi[1], hi[2]],
	];
	let mut out = EMPTY;
	for c in corners {
		box_expand(&mut out, apply_mat4_point(m, c));
	}
	out
}

impl Object {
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

impl Object {
	/// The box `Box3.expandByObject` takes before the world matrix: a skinned mesh's or an instanced mesh's own
	/// (`computeBoundingBox`), else the geometry's.
	pub fn object_box(&self) -> Box3 {
		if let Some(Skin { joints, weights, bones: Some(bones), bind }) = &self.skin {
			// SkinnedMesh.computeBoundingBox: getVertexPosition (applyBoneTransform with an identity bind matrix; the
			// attached bind mode makes bindMatrixInverse the inverse of the mesh's world matrix at updateMatrixWorld)
			let bind_inverse = mat4_invert(&self.world);
			let mut b = EMPTY;
			for (i, v) in self.positions.iter().enumerate() {
				let v = match bind {
					Some(b) => apply_mat4_point(b, *v),
					None => *v,
				};
				let base = [v[0], v[1], v[2], 1.0];
				let mut t = [0.0f64; 3];
				for k in 0..4 {
					let w = weights.get(i).map_or(0.0, |w| w[k]);
					if w != 0.0 {
						let bone = joints.get(i).map_or(0.0, |j| j[k]);
						let m = bones.get(bone as usize).copied().unwrap_or([f64::NAN; 16]);
						let x = m[0] * base[0] + m[4] * base[1] + m[8] * base[2] + m[12] * base[3];
						let y = m[1] * base[0] + m[5] * base[1] + m[9] * base[2] + m[13] * base[3];
						let z = m[2] * base[0] + m[6] * base[1] + m[10] * base[2] + m[14] * base[3];
						t = [t[0] + x * w, t[1] + y * w, t[2] + z * w];
					}
				}
				box_expand(&mut b, apply_mat4_point(&bind_inverse, t));
			}
			return b;
		}
		let g = self.geometry_box();
		match &self.instances {
			Some(list) => {
				// InstancedMesh.computeBoundingBox: the geometry's box moved by each instance's matrix, joined
				let mut b = EMPTY;
				for m in list {
					box_union(&mut b, &box_apply(&g, m));
				}
				b
			}
			None => g,
		}
	}
}

impl Scene {
	/// `new Box3().setFromObject(scene)` (not precise): every object's box moved by its world matrix, joined.
	pub fn world_box(&self) -> Box3 {
		let mut out = EMPTY;
		for o in &self.objects {
			box_union(&mut out, &box_apply(&o.object_box(), &o.world));
		}
		out
	}
}

fn at4(c: &[f64], k: usize) -> f64 {
	c.get(k).copied().unwrap_or(0.0)
}

/// `MathUtils.normalize(value, array)` then the typed array's store, read back as `getX` reads it.
fn store(v: f64, component: usize, normalized: bool) -> f64 {
	let int = |x: f64, bits: u32, signed: bool| -> f64 {
		// ToInt8 / ToUint8 / ...: truncated, then wrapped modulo 2^bits
		if !x.is_finite() {
			return 0.0;
		}
		let m = 2f64.powi(bits as i32);
		let mut r = x.trunc().rem_euclid(m);
		if signed && r >= m / 2.0 {
			r -= m;
		}
		r
	};
	let raw = match (component, normalized) {
		(5126, _) => return v as f32 as f64,
		(5121, true) => int((v * 255.0 + 0.5).floor(), 8, false),
		(5123, true) => int((v * 65535.0 + 0.5).floor(), 16, false),
		(5120, true) => int((v * 127.0 + 0.5).floor(), 8, true),
		(5122, true) => int((v * 32767.0 + 0.5).floor(), 16, true),
		(5125, true) => int((v * 4294967295.0 + 0.5).floor(), 32, false),
		(5121, false) => int(v, 8, false),
		(5123, false) => int(v, 16, false),
		(5120, false) => int(v, 8, true),
		(5122, false) => int(v, 16, true),
		(5125, false) => int(v, 32, false),
		_ => v,
	};
	if normalized {
		denormalize(raw, component)
	} else {
		raw
	}
}

/// `SkinnedMesh.normalizeSkinWeights` for one vertex: divided by its Manhattan length (1, 0, 0, 0 when that is 0).
fn normalize_weight(v: [f64; 4], component: usize, normalized: bool) -> [f64; 4] {
	let scale = 1.0 / (v[0].abs() + v[1].abs() + v[2].abs() + v[3].abs());
	let n = if scale != f64::INFINITY { [v[0] * scale, v[1] * scale, v[2] * scale, v[3] * scale] } else { [1.0, 0.0, 0.0, 0.0] };
	n.map(|x| store(x, component, normalized))
}

/// JS `parseFloat`: the longest prefix that reads as a decimal number (leading white space skipped), else NaN.
pub fn parse_float(s: &str) -> f64 {
	let t = s.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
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
	let t = s.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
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

// ------------------------------------------------------------------------------------------------ OBJ

/// `decodeObjText(bytes)` (src/scene-mesh.js): UTF-8 with a leading byte order mark dropped.
pub fn decode_obj_text(bytes: &[u8]) -> String {
	let text = String::from_utf8_lossy(bytes);
	text.strip_prefix('\u{feff}').unwrap_or(&text).to_string()
}

#[derive(Default)]
struct ObjObject {
	kind: Option<Kind>,
	from_declaration: bool,
	vertices: Vec<f64>,
}

/// `OBJLoader.parse(text)`: one object per `o` / `g` (an object with an `l` line is drawn as lines, one with a `p` as
/// points, whole); faces are fans from their first corner; indices count from 1, negative ones from the end.
pub fn parse_obj(text: &str) -> Scene {
	let mut text = text.to_string();
	if text.contains("\r\n") {
		text = text.replace("\r\n", "\n");
	}
	if text.contains("\\\n") {
		text = text.replace("\\\n", "");
	}
	let mut vertices: Vec<f64> = Vec::new();
	let mut objects: Vec<ObjObject> = vec![ObjObject { from_declaration: false, ..Default::default() }];
	let vertex_index = |value: &str, len: usize| -> f64 {
		let index = parse_int(value);
		(if index >= 0.0 { index - 1.0 } else { index + (len / 3) as f64 }) * 3.0
	};
	let push = |dst: &mut Vec<f64>, src: &[f64], a: f64| {
		for k in 0..3 {
			let at = a + k as f64;
			let v = if at >= 0.0 && at.fract() == 0.0 && (at as usize) < src.len() { src[at as usize] } else { f64::NAN };
			dst.push(v);
		}
	};
	let split_ws = |s: &str| -> Vec<String> { js_split_ws(s) };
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
			let data = split_ws(line);
			if data[0] == "v" {
				let at = |i: usize| data.get(i).map(|s| parse_float(s)).unwrap_or(f64::NAN);
				vertices.extend([at(1), at(2), at(3)]);
			}
		} else if first == 'f' {
			let line_data = line[1..].trim_matches(js_space);
			let faces: Vec<Vec<String>> = split_ws(line_data).into_iter().filter(|v| !v.is_empty()).map(|v| v.split('/').map(str::to_string).collect()).collect();
			if faces.is_empty() {
				continue;
			}
			let v1 = &faces[0];
			for j in 1..faces.len().saturating_sub(1) {
				let (v2, v3) = (&faces[j], &faces[j + 1]);
				let len = vertices.len();
				let o = objects.last_mut().unwrap();
				for v in [v1, v2, v3] {
					let a = vertex_index(&v[0], len);
					push(&mut o.vertices, &vertices, a);
				}
			}
		} else if first == 'l' {
			let parts = split_ws(line[1..].trim_matches(js_space));
			let list: Vec<String> = if !line.contains('/') { parts } else { parts.iter().filter_map(|p| p.split('/').next().filter(|s| !s.is_empty()).map(str::to_string)).collect() };
			let len = vertices.len();
			let o = objects.last_mut().unwrap();
			o.kind = Some(Kind::Line);
			for vi in 0..list.len().saturating_sub(1) {
				push(&mut o.vertices, &vertices, vertex_index(&list[vi], len));
				push(&mut o.vertices, &vertices, vertex_index(&list[vi + 1], len));
			}
		} else if first == 'p' {
			let parts = split_ws(line[1..].trim_matches(js_space));
			let len = vertices.len();
			let o = objects.last_mut().unwrap();
			o.kind = Some(Kind::Points);
			for p in &parts {
				push(&mut o.vertices, &vertices, vertex_index(p, len));
			}
		} else if first == 'o' || first == 'g' {
			// state.startObject(name): the start object (not declared) takes the name; else a new object
			let last = objects.last_mut().unwrap();
			if !last.from_declaration {
				last.from_declaration = true;
			} else {
				objects.push(ObjObject { from_declaration: true, ..Default::default() });
			}
		}
		// usemtl, mtllib, s and other lines change no geometry
	}
	let mut scene = Scene::default();
	let has_primitives = !(objects.len() == 1 && objects[0].vertices.is_empty());
	let as_points = |v: &[f64]| v.chunks(3).map(|c| [c[0] as f32 as f64, c[1] as f32 as f64, c[2] as f32 as f64]).collect::<Vec<_>>();
	if has_primitives {
		for o in &objects {
			if o.vertices.is_empty() {
				continue;
			}
			scene.objects.push(Object {
				kind: o.kind.unwrap_or(Kind::Mesh),
				world: IDENTITY4,
				positions: as_points(&o.vertices),
				index: None,
				bounding_box: None,
				morph: vec![],
				morph_relative: false,
				materials: vec![Material::plain()],
				instances: None,
				skin: None,
			});
		}
	} else if !vertices.is_empty() {
		scene.objects.push(Object { kind: Kind::Points, world: IDENTITY4, positions: as_points(&vertices), index: None, bounding_box: None, morph: vec![], morph_relative: false, materials: vec![Material::plain()], instances: None, skin: None });
	}
	scene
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

// ------------------------------------------------------------------------------------------------ glTF

/// What the node walk collects besides the objects: each node's first world matrix and the skinned objects to bind.
struct Walk {
	worlds: Vec<Option<Mat4>>,
	skins: Vec<(usize, usize)>,
}

struct Gltf<'a> {
	json: Json,
	bin: Option<&'a [u8]>,
	buffers: Vec<Vec<u8>>,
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

/// `GLTFLoader.parse`: a binary container (`glTF`, version 2, a JSON chunk and an optional BIN chunk) or a JSON text.
pub fn parse_gltf(bytes: &[u8]) -> Result<Scene, String> {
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
	let mut g = Gltf { json, bin, buffers: vec![] };
	for (i, b) in arr(g.json.get("buffers")).iter().enumerate() {
		let data = match b.get("uri").and_then(Json::as_str) {
			None => g.bin.map(<[u8]>::to_vec).filter(|_| i == 0).ok_or("THREE.GLTFLoader: Binary buffer chunk not found")?,
			Some(uri) => data_uri(uri).ok_or_else(|| format!("the buffer \"{uri}\" is outside the file"))?,
		};
		g.buffers.push(data);
	}
	g.scene()
}

impl Gltf<'_> {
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

	fn material(&self, index: Option<usize>) -> Material {
		// createDefaultMaterial: a white MeshStandardMaterial, roughness 1, opaque
		let Some(def) = index.and_then(|i| arr(self.json.get("materials")).get(i)) else {
			return Material { transmission: None, color: Some([1.0, 1.0, 1.0]), roughness: Some(1.0), transparent: false, opacity: 1.0 };
		};
		let pbr = def.get("pbrMetallicRoughness");
		let factor = arr(pbr.and_then(|p| p.get("baseColorFactor")));
		let (color, opacity) = if factor.len() >= 4 { ([factor[0].as_f64().unwrap_or(1.0), factor[1].as_f64().unwrap_or(1.0), factor[2].as_f64().unwrap_or(1.0)], factor[3].as_f64().unwrap_or(1.0)) } else { ([1.0, 1.0, 1.0], 1.0) };
		let transparent = def.get("alphaMode").and_then(Json::as_str) == Some("BLEND");
		let unlit = def.path(&["extensions", "KHR_materials_unlit"]).is_some();
		if unlit {
			return Material { transmission: None, color: Some(color), roughness: None, transparent, opacity };
		}
		let roughness = num(pbr.and_then(|p| p.get("roughnessFactor"))).unwrap_or(1.0);
		let transmission = def.path(&["extensions", "KHR_materials_transmission"]).map(|t| num(t.get("transmissionFactor")));
		// a physical material when an extension asks for one (transmission starts at 0 there)
		let transmission = match transmission {
			Some(Some(f)) => Some(f),
			Some(None) => Some(0.0),
			None => None,
		};
		Material { transmission, color: Some(color), roughness: Some(roughness), transparent, opacity }
	}

	/// `loadMesh(meshIndex)`: one object per primitive. skinned: a skinned node uses this mesh (`_markDefs`).
	fn mesh(&self, mesh_index: usize, skinned: bool) -> Result<Vec<Object>, String> {
		let def = arr(self.json.get("meshes")).get(mesh_index).ok_or_else(|| format!("no mesh {mesh_index}"))?;
		let mut out = Vec::new();
		for p in arr(def.get("primitives")) {
			if p.path(&["extensions", "KHR_draco_mesh_compression"]).is_some() {
				return Err("Draco compressed data is not read by the kernel".into());
			}
			let mode = idx(p.get("mode")).unwrap_or(4);
			let kind = match mode {
				4 | 5 | 6 => Kind::Mesh,
				1 | 2 | 3 => Kind::Line,
				0 => Kind::Points,
				other => return Err(format!("THREE.GLTFLoader: Primitive mode unsupported: {other}")),
			};
			let mut positions = Vec::new();
			let mut bounding_box = None;
			if let Some(at) = idx(p.path(&["attributes", "POSITION"])) {
				let (values, size, accessor) = self.accessor(at)?;
				positions = values.chunks(size).map(|c| [c[0], c.get(1).copied().unwrap_or(0.0), c.get(2).copied().unwrap_or(0.0)]).collect();
				bounding_box = self.bounds(accessor, p);
			}
			let mut index = match idx(p.get("indices")) {
				Some(i) => Some(self.accessor(i)?.0.iter().map(|v| *v as u32).collect::<Vec<u32>>()),
				None => None,
			};
			if mode == 5 || mode == 6 {
				let base: Vec<u32> = index.take().unwrap_or_else(|| (0..positions.len() as u32).collect());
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
				index = Some(tri);
			}
			let mut morph = Vec::new();
			for t in arr(p.get("targets")) {
				if let Some(at) = idx(t.get("POSITION")) {
					let (values, size, _) = self.accessor(at)?;
					morph.push(values.chunks(size).map(|c| [c[0], c.get(1).copied().unwrap_or(0.0), c.get(2).copied().unwrap_or(0.0)]).collect());
				}
			}
			let material = match kind {
				Kind::Mesh => self.material(idx(p.get("material"))),
				_ => Material { transmission: None, ..self.material(idx(p.get("material"))) },
			};
			// a SkinnedMesh when a skinned node uses this mesh and the primitive has both skin attributes
			let skin = match (kind, skinned, idx(p.path(&["attributes", "JOINTS_0"])), idx(p.path(&["attributes", "WEIGHTS_0"]))) {
				(Kind::Mesh, true, Some(j), Some(w)) => {
					let joints = self.accessor(j)?.0.chunks(4).map(|c| [c[0], at4(c, 1), at4(c, 2), at4(c, 3)]).collect();
					let (values, size, accessor) = self.accessor(w)?;
					let component = idx(accessor.get("componentType")).unwrap_or(0);
					let normalized = accessor.get("normalized").and_then(Json::as_bool) == Some(true);
					let weights = values.chunks(size.max(1)).map(|c| normalize_weight([c[0], at4(c, 1), at4(c, 2), at4(c, 3)], component, normalized)).collect();
					Some(Skin { joints, weights, bones: None, bind: None })
				}
				_ => None,
			};
			out.push(Object { kind, world: IDENTITY4, positions, index, bounding_box, morph, morph_relative: true, materials: vec![material], instances: None, skin });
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
		let targets = arr(p.get("targets"));
		if p.get("targets").is_some() {
			let mut displacement = [0.0f64; 3];
			for t in targets {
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

	/// `loadScene(sceneIndex)`: the nodes under the scene root, their world matrices.
	fn scene(&self) -> Result<Scene, String> {
		let scenes = arr(self.json.get("scenes"));
		let which = idx(self.json.get("scene")).unwrap_or(0);
		let mut out = Scene::default();
		let Some(scene) = scenes.get(which) else {
			return Ok(out);
		};
		let mut meshes: Vec<Option<Vec<Object>>> = vec![None; arr(self.json.get("meshes")).len()];
		let mut walk = Walk { worlds: vec![None; arr(self.json.get("nodes")).len()], skins: vec![] };
		for n in arr(scene.get("nodes")) {
			if let Some(n) = idx(Some(n)) {
				self.node(n, &IDENTITY4, &mut meshes, &mut out.objects, &mut walk, 0)?;
			}
		}
		// Skeleton(bones, boneInverses) bound with an identity bind matrix: each bone's world (a joint outside the scene
		// keeps an identity world) times its inverse bind matrix (the accessor's array as it is; identity when none)
		for (object, skin) in walk.skins {
			let def = arr(self.json.get("skins")).get(skin).ok_or_else(|| format!("no skin {skin}"))?;
			let inverses = match idx(def.get("inverseBindMatrices")) {
				Some(a) => Some(self.accessor(a)?.0),
				None => None,
			};
			let mut bones = Vec::new();
			for (i, j) in arr(def.get("joints")).iter().enumerate() {
				let Some(j) = idx(Some(j)).filter(|j| *j < walk.worlds.len()) else { continue };
				let mut inverse = IDENTITY4;
				if let Some(values) = &inverses {
					for (k, e) in inverse.iter_mut().enumerate() {
						*e = values.get(i * 16 + k).copied().unwrap_or(f64::NAN);
					}
				}
				bones.push(mat4_multiply(&walk.worlds[j].unwrap_or(IDENTITY4), &inverse));
			}
			if let Some(s) = out.objects[object].skin.as_mut() {
				s.bones = Some(bones);
			}
		}
		Ok(out)
	}

	/// `GLTFMeshGpuInstancing.createNodeMesh`: each copy's `compose(p, q, s)` (an attribute that is missing keeps the
	/// value it had), stored as Float32; None when the node is not instanced or a primitive is not triangles.
	fn instances(&self, def: &Json, mesh: usize) -> Result<Option<Vec<Mat4>>, String> {
		let Some(ext) = def.path(&["extensions", "EXT_mesh_gpu_instancing"]) else { return Ok(None) };
		let prims = arr(arr(self.json.get("meshes")).get(mesh).and_then(|m| m.get("primitives")));
		if prims.iter().any(|p| !matches!(idx(p.get("mode")), None) && !matches!(idx(p.get("mode")), Some(4 | 5 | 6))) {
			return Ok(None);
		}
		let Some(cc_doc::json::Value::Obj(attributes)) = ext.get("attributes") else { return Ok(None) };
		if attributes.is_empty() {
			return Ok(None);
		}
		let mut read: Vec<(String, Vec<f64>, usize)> = Vec::new();
		let mut count = None;
		for (key, at) in attributes {
			let a = idx(Some(at)).ok_or_else(|| format!("instancing accessor {key}"))?;
			let (values, size, accessor) = self.accessor(a)?;
			count.get_or_insert(idx(accessor.get("count")).unwrap_or(0));
			read.push((key.clone(), values, size));
		}
		let count = count.unwrap_or(0);
		let get = |key: &str| read.iter().find(|(k, _, _)| k == key).map(|(_, v, s)| (v, *s));
		let (mut p, mut q, mut s) = ([0.0; 3], [0.0, 0.0, 0.0, 1.0], [1.0; 3]);
		let mut out = Vec::with_capacity(count);
		for i in 0..count {
			let at = |v: &Vec<f64>, size: usize, k: usize| if k < size { v.get(i * size + k).copied().unwrap_or(f64::NAN) } else { 0.0 };
			if let Some((v, n)) = get("TRANSLATION") {
				p = [at(v, n, 0), at(v, n, 1), at(v, n, 2)];
			}
			if let Some((v, n)) = get("ROTATION") {
				q = [at(v, n, 0), at(v, n, 1), at(v, n, 2), at(v, n, 3)];
			}
			if let Some((v, n)) = get("SCALE") {
				s = [at(v, n, 0), at(v, n, 1), at(v, n, 2)];
			}
			out.push(compose(p, q, s).map(|e| e as f32 as f64));
		}
		Ok(Some(out))
	}

	fn node(&self, index: usize, parent: &Mat4, meshes: &mut Vec<Option<Vec<Object>>>, out: &mut Vec<Object>, walk: &mut Walk, depth: usize) -> Result<(), String> {
		if depth > 256 {
			return Err("the node tree is too deep".into());
		}
		let def = arr(self.json.get("nodes")).get(index).ok_or_else(|| format!("no node {index}"))?;
		// Object3D.applyMatrix4 (decomposed, composed again) or the node's translation, rotation, scale
		let local = if let Some(m) = def.get("matrix").and_then(Json::as_arr) {
			let mut e = IDENTITY4;
			for (k, v) in m.iter().take(16).enumerate() {
				e[k] = v.as_f64().unwrap_or(0.0);
			}
			let (p, q, s) = decompose(&mat4_multiply(&e, &IDENTITY4));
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
			let q = {
				let a = arr(def.get("rotation"));
				if def.get("rotation").is_some() {
					let at = |k: usize| a.get(k).and_then(Json::as_f64).unwrap_or(f64::NAN);
					[at(0), at(1), at(2), at(3)]
				} else {
					[0.0, 0.0, 0.0, 1.0]
				}
			};
			compose(three("translation", [0.0; 3]), q, three("scale", [1.0; 3]))
		};
		let world = mat4_multiply(parent, &local);
		if walk.worlds.get(index).is_some_and(Option::is_none) {
			walk.worlds[index] = Some(world);
		}
		if let Some(m) = idx(def.get("mesh")) {
			if m >= meshes.len() {
				return Err(format!("no mesh {m}"));
			}
			if meshes[m].is_none() {
				// _markDefs: a mesh any skinned node uses is made a SkinnedMesh
				let skinned = arr(self.json.get("nodes")).iter().any(|n| idx(n.get("mesh")) == Some(m) && n.get("skin").is_some());
				meshes[m] = Some(self.mesh(m, skinned)?);
			}
			let instances = self.instances(def, m)?;
			let skin = if instances.is_none() { idx(def.get("skin")) } else { None };
			let objects = meshes[m].as_ref().unwrap();
			// one primitive: the node is the mesh; several: a group of meshes at the node, each at identity. An instanced
			// node's meshes are InstancedMeshes (no skin); a skinned node binds the skinned meshes it holds.
			for o in objects {
				let w = if objects.len() == 1 { world } else { mat4_multiply(&world, &IDENTITY4) };
				let own_skin = if instances.is_some() { None } else { o.skin.clone() };
				if own_skin.is_some() {
					if let Some(k) = skin {
						walk.skins.push((out.len(), k));
					}
				}
				out.push(Object { world: w, instances: instances.clone(), skin: own_skin, ..o.clone() });
			}
		}
		for c in arr(def.get("children")) {
			if let Some(c) = idx(Some(c)) {
				self.node(c, &world, meshes, out, walk, depth + 1)?;
			}
		}
		Ok(())
	}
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

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn parse_float_reads_prefixes_as_js() {
		assert_eq!(parse_float("1.5abc"), 1.5);
		assert_eq!(parse_float("  -2e3"), -2000.0);
		assert_eq!(parse_float(".5"), 0.5);
		assert_eq!(parse_float("5."), 5.0);
		assert!(parse_float("abc").is_nan());
		assert!(parse_float("").is_nan());
		assert_eq!(parse_int("-3/1/1"), -3.0);
		assert!(parse_int("/2").is_nan());
	}

	#[test]
	fn obj_quads_become_fans() {
		let s = parse_obj("v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nf 1 2 3 4\n");
		assert_eq!(s.objects.len(), 1);
		assert_eq!(s.objects[0].positions.len(), 6);
		assert_eq!(s.objects[0].kind, Kind::Mesh);
	}
}
