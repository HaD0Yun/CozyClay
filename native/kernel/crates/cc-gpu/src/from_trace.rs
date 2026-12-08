//! The JS original's draw (a capture's dump) as a draw list.
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `tools/oracle/picture/page-hook.js` (the record's shape)
//! - `node_modules/three/src/renderers/WebGLRenderer.js` (which nodes three draws: shown, on a layer the camera sees)
//!
//! Measured by: every capture converts; one item per shown drawable node on the camera's layers (one per instance of an
//! instanced mesh), with its mesh's vertex count.
//!
//! What a dump holds that `frame.rs` has no field for is carried in what the file has (PORT-FULL.md):
//! - a material that is not visible: the program [`HIDDEN`] (order.rs skips it);
//! - `allowOverride: false`: a `Param::Bool(false)` named `allowOverride` on a `Material::Program`;
//! - three's `LineMaterial` (Line2 fat lines): the program `LineMaterial` with its uniforms, the segments as a
//!   `Topology::Lines` mesh (instanceStart / instanceEnd as point pairs);
//! - `PointsMaterial`: the program `PointsMaterial`; a page `ShaderMaterial`: a program named by what it is
//!   ([`program_name`]) with its uniforms;
//! - an instanced mesh: one item per instance (matrixWorld x instanceMatrix);
//! - a texture of float texels: clamped to 0..1 into RGBA8, rows as the frame's convention (top down);
//! and the rest is named in [`Extra::notes`] (counted) so a caller sees what the list could not say.
use crate::frame::*;
use crate::trace::{nums, Capture, GeometryRec, MaterialRec, Node, TextureRec};
use cc_doc::json::Value;
use std::collections::HashMap;

/// The program a material that three would not draw (`material.visible === false`) is carried as.
pub const HIDDEN: &str = "three:hidden";

/// What a dump holds that `frame.rs` has no field for, carried beside the list (named in PORT-PICTURE.md "Interface
/// needs"), and which dump node each item came from (for the check).
#[derive(Debug, Clone, Default)]
pub struct Extra {
	pub notes: Vec<String>,
	/// per item: the dump node id it was made from
	pub item_nodes: Vec<u32>,
	/// the renderer's clear colour and alpha (three's `setClearColor`)
	pub clear: [f32; 4],
	/// `scene.backgroundIntensity`, `scene.backgroundBlurriness`
	pub background_intensity: f32,
	pub background_blurriness: f32,
	/// `scene.userData.finishLook` as JSON (null: the look off)
	pub finish_look: Option<Value>,
	/// the target three drew into: its texture type (1009 bytes, 1016 half floats), colour space, `isXRRenderTarget`
	pub target_type: u32,
	pub target_srgb: bool,
	pub target_xr: bool,
	/// the scene's override material (render-passes.js) by its three type
	pub override_kind: Option<String>,
}

impl Extra {
	fn note(&mut self, what: impl Into<String>) {
		let what = what.into();
		if let Some(n) = self.notes.iter_mut().find(|n| n.split(" (x").next() == Some(what.as_str())) {
			let count: u32 = n.rsplit(" (x").next().and_then(|c| c.trim_end_matches(')').parse().ok()).unwrap_or(1);
			*n = format!("{what} (x{})", count + 1);
		} else {
			self.notes.push(format!("{what} (x1)"));
		}
	}
}

fn f3(v: &[f64]) -> [f32; 3] {
	[v.first().copied().unwrap_or(0.0) as f32, v.get(1).copied().unwrap_or(0.0) as f32, v.get(2).copied().unwrap_or(0.0) as f32]
}
fn m16(m: &[f64; 16]) -> Mat4 {
	let mut o = [0f32; 16];
	for i in 0..16 {
		o[i] = m[i] as f32;
	}
	o
}

/// An attribute's elements as numbers, a normalised integer attribute scaled to 0..1 (or -1..1) as WebGL reads it.
fn attribute_values(cap: &Capture, a: &crate::trace::Attribute) -> Vec<f64> {
	let v = a.data.values(&cap.run).unwrap_or_default();
	if !a.normalized {
		return v;
	}
	let scale = match a.data.array.as_str() {
		"Uint8Array" | "Uint8ClampedArray" => 255.0,
		"Int8Array" => 127.0,
		"Uint16Array" => 65535.0,
		"Int16Array" => 32767.0,
		"Uint32Array" => 4294967295.0,
		"Int32Array" => 2147483647.0,
		_ => 1.0,
	};
	v.into_iter().map(|x| (x / scale).max(-1.0)).collect()
}

fn vecs3(vals: &[f64], item: usize, count: usize) -> Vec<Vec3> {
	(0..count).map(|i| [vals.get(i * item).copied().unwrap_or(0.0) as f32, if item > 1 { vals.get(i * item + 1).copied().unwrap_or(0.0) as f32 } else { 0.0 }, if item > 2 { vals.get(i * item + 2).copied().unwrap_or(0.0) as f32 } else { 0.0 }]).collect()
}

/// A geometry as a mesh of `topology`, with three's draw range applied to what is drawn (`drawRange` cuts the index
/// or vertex list; the groups keep their own ranges, as three intersects them with the draw range at draw time).
fn mesh_of(cap: &Capture, g: &GeometryRec, topology: Topology, extra: &mut Extra) -> Mesh {
	let count = g.attribute("position").map(|a| a.count as usize).unwrap_or(0);
	let positions = g.attribute("position").map(|a| vecs3(&attribute_values(cap, a), a.item_size as usize, a.count as usize)).unwrap_or_default();
	let normals = g.attribute("normal").map(|a| vecs3(&attribute_values(cap, a), a.item_size as usize, a.count as usize)).unwrap_or_default();
	let uvs = g
		.attribute("uv")
		.map(|a| {
			let v = attribute_values(cap, a);
			let n = a.item_size as usize;
			(0..a.count as usize).map(|i| [v.get(i * n).copied().unwrap_or(0.0) as f32, v.get(i * n + 1).copied().unwrap_or(0.0) as f32]).collect()
		})
		.unwrap_or_default();
	let colors = g.attribute("color").map(|a| vecs3(&attribute_values(cap, a), a.item_size as usize, a.count as usize)).unwrap_or_default();
	if g.attribute("color").is_some_and(|a| a.item_size == 4) {
		extra.note("vertex colour alpha (itemSize 4) dropped: frame::Mesh colours are RGB");
	}
	let mut indices: Vec<u32> = g.index.as_ref().and_then(|b| b.values(&cap.run).ok()).map(|v| v.into_iter().map(|x| x as u32).collect()).unwrap_or_default();
	let (start, cnt) = g.draw_range;
	if start != 0 || cnt >= 0 {
		let total = if indices.is_empty() { count } else { indices.len() };
		let s = (start.max(0) as usize).min(total);
		let e = if cnt < 0 { total } else { (s + cnt as usize).min(total) };
		if indices.is_empty() {
			indices = (s as u32..e as u32).collect();
		} else {
			indices = indices[s..e].to_vec();
		}
		if !g.groups.is_empty() {
			extra.note("draw range with geometry groups: groups kept whole");
		}
	}
	Mesh { positions, normals, uvs, colors, indices, topology: Some(topology), groups: g.groups.clone() }
}

/// The texture as frame's RGBA8, rows top down: an image (flipY) as recorded, a data texture or a read-back (row 0
/// at v = 0) reversed; float texels clamped to 0..1.
fn texture_of(cap: &Capture, t: &TextureRec, extra: &mut Extra) -> Option<Texture> {
	let (w, h, blob) = t.texels()?;
	let vals = blob.values(&cap.run).ok()?;
	let rec = &t.rec;
	let srgb = rec.str("colorSpace") == Some("srgb");
	let format = rec.num("format").unwrap_or(1023.0) as u32;
	let channels = match format {
		1023 => 4,
		1022 => 3,
		1030 | 1028 => 2,
		_ => 1,
	};
	let channels = if blob.length >= (w * h * 4) as usize { 4 } else { channels };
	let float = matches!(blob.array.as_str(), "Float32Array" | "Float64Array");
	let half = blob.array == "Uint16Array" && rec.num("type") == Some(1016.0);
	if float || half {
		extra.note("float texture clamped into RGBA8");
	}
	let mut rgba = vec![0u8; (w * h * 4) as usize];
	for i in 0..(w * h) as usize {
		for c in 0..4 {
			let v = if c < channels {
				let x = vals.get(i * channels + c).copied().unwrap_or(0.0);
				if half {
					crate::trace::half_to_f64(x as u16)
				} else if float {
					x
				} else {
					x / 255.0
				}
			} else if c == 3 {
				1.0
			} else if channels == 1 {
				// LuminanceFormat / RedFormat: red only
				if format == 1024 { vals.get(i).copied().unwrap_or(0.0) / 255.0 } else { 0.0 }
			} else {
				0.0
			};
			rgba[i * 4 + c] = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
		}
	}
	let bottom_up = rec.get("image").and_then(|i| i.get("rowsBottomUp")).and_then(Value::as_bool).unwrap_or(false);
	let flip_y = rec.bool("flipY").unwrap_or(false);
	// GL row 0 is the recorded row 0 for a read-back (rows bottom up) and for an upload without flipY, the last
	// recorded row with flipY; frame's rows are top down (GL's last row first)
	if bottom_up || !flip_y {
		crate::measure::flip_rows(&mut rgba, w, h);
	}
	let wrap = |k: &str| match rec.num(k).unwrap_or(1001.0) as u32 {
		1000 => Wrap::Repeat,
		1002 => Wrap::Mirror,
		_ => Wrap::Clamp,
	};
	let filter = match (rec.num("magFilter").unwrap_or(1006.0) as u32, rec.num("minFilter").unwrap_or(1008.0) as u32) {
		(1003, _) => Filter::Nearest,
		(_, 1008) | (_, 1005) | (_, 1007) | (_, 1004) if rec.bool("generateMipmaps").unwrap_or(false) => Filter::Mipmap,
		_ => Filter::Linear,
	};
	let v2 = |k: &str, d: [f32; 2]| {
		let n = nums(rec.get(k));
		if n.len() == 2 { [n[0] as f32, n[1] as f32] } else { d }
	};
	if v2("center", [0.0, 0.0]) != [0.0, 0.0] {
		extra.note("texture centre dropped: frame::Texture has no centre");
	}
	Some(Texture { width: w, height: h, rgba, srgb, wrap: [wrap("wrapS"), wrap("wrapT")], filter, repeat: v2("repeat", [1.0, 1.0]), offset: v2("offset", [0.0, 0.0]), rotation: rec.num("rotation").unwrap_or(0.0) as f32 })
}

/// The name a page `ShaderMaterial` is carried under: what made it, read from its uniforms and program.
pub fn program_name(m: &MaterialRec) -> String {
	let has = |k: &str| m.uniform(k).is_some();
	let vs = m.rec.str("vertexShader").unwrap_or("");
	if has("uCover") && has("uNear") && has("uRange") && has("uCurve") {
		return "render-passes.js depth".into();
	}
	if vs.contains("iPos") || vs.contains("rA0") {
		return "effects/effect-meshes.js".into();
	}
	if vs.contains("aTroikaGlyph") || vs.contains("troika") {
		return "troika text".into();
	}
	format!("ShaderMaterial {}", m.rec.raw.path(&["props", "name"]).and_then(Value::as_str).unwrap_or(""))
}

fn param_of(v: &Value) -> Option<Param> {
	if let Some(x) = v.as_f64() {
		return Some(Param::Float(x as f32));
	}
	if let Some(b) = v.as_bool() {
		return Some(Param::Bool(b));
	}
	if let Some(c) = v.get("color") {
		return Some(Param::Vec3(f3(&nums(Some(c)))));
	}
	if let Some(vv) = v.get("vec") {
		let n = nums(Some(vv));
		return Some(match n.len() {
			2 => Param::Vec2([n[0] as f32, n[1] as f32]),
			3 => Param::Vec3(f3(&n)),
			_ => Param::Vec4([n.first().copied().unwrap_or(0.0) as f32, n.get(1).copied().unwrap_or(0.0) as f32, n.get(2).copied().unwrap_or(0.0) as f32, n.get(3).copied().unwrap_or(0.0) as f32]),
		});
	}
	if let Some(mm) = v.get("mat") {
		let n = nums(Some(mm));
		if n.len() == 16 {
			let mut o = [0f32; 16];
			for i in 0..16 {
				o[i] = n[i] as f32;
			}
			return Some(Param::Mat4(o));
		}
		return Some(Param::Floats(n.iter().map(|x| *x as f32).collect()));
	}
	if let Some(a) = v.as_arr() {
		return Some(Param::Floats(a.iter().filter_map(Value::as_f64).map(|x| x as f32).collect()));
	}
	None
}

struct Converter<'a> {
	cap: &'a Capture,
	list: DrawList,
	extra: Extra,
	materials: HashMap<String, MaterialId>,
	meshes: HashMap<(String, u8), MeshId>,
	textures: HashMap<String, Option<TextureId>>,
}

impl<'a> Converter<'a> {
	fn texture(&mut self, t: Option<TextureRec>) -> Option<TextureId> {
		let t = t?;
		if let Some(id) = self.textures.get(&t.uuid) {
			return *id;
		}
		let id = texture_of(self.cap, &t, &mut self.extra).map(|tex| {
			self.list.textures.push(tex);
			TextureId(self.list.textures.len() as u32 - 1)
		});
		if id.is_none() {
			self.extra.note(format!("texture without texels ({})", t.class));
		}
		self.textures.insert(t.uuid.clone(), id);
		id
	}

	fn material(&mut self, m: &MaterialRec) -> Material {
		let n = |k: &str, d: f64| m.num(k).unwrap_or(d) as f32;
		let b = |k: &str, d: bool| m.bool(k).unwrap_or(d);
		let blend = match m.num("blending").unwrap_or(1.0) as u32 {
			0 => Blend::None,
			2 => Blend::Additive,
			4 => Blend::Multiply,
			1 => Blend::Normal,
			x => {
				self.extra.note(format!("blending {x} drawn as normal"));
				Blend::Normal
			}
		};
		let base = MaterialBase {
			opacity: n("opacity", 1.0),
			transparent: b("transparent", false),
			side: match m.num("side").unwrap_or(0.0) as u32 {
				1 => Side::Back,
				2 => Side::Double,
				_ => Side::Front,
			},
			blend,
			depth_test: b("depthTest", true),
			depth_write: b("depthWrite", true),
			alpha_test: n("alphaTest", 0.0),
			vertex_colors: b("vertexColors", false),
			polygon_offset: b("polygonOffset", false).then(|| (n("polygonOffsetFactor", 0.0), n("polygonOffsetUnits", 0.0))),
			tone_mapped: b("toneMapped", true),
			fog: b("fog", true),
		};
		let color = |k: &str| m.color(k).map(|c| [c[0] as f32, c[1] as f32, c[2] as f32]).unwrap_or([1.0, 1.0, 1.0]);
		if m.num("depthFunc").is_some_and(|f| f != 3.0) {
			self.extra.note("depthFunc other than LessEqual drawn as LessEqual");
		}
		if !b("visible", true) {
			return Material::Program { base, program: HIDDEN.into(), uniforms: vec![] };
		}
		let allow = b("allowOverride", true);
		let mut out = match m.kind.as_str() {
			"MeshStandardMaterial" => Material::Standard {
				base,
				color: color("color"),
				roughness: n("roughness", 1.0),
				metalness: n("metalness", 0.0),
				emissive: m.color("emissive").map(|c| f3(&c)).unwrap_or([0.0; 3]),
				emissive_intensity: n("emissiveIntensity", 1.0),
				flat_shading: b("flatShading", false),
				map: self.texture(m.texture("map")),
				normal_map: self.texture(m.texture("normalMap")),
				roughness_map: self.texture(m.texture("roughnessMap")),
				env_map_intensity: n("envMapIntensity", 1.0),
			},
			"MeshPhysicalMaterial" => Material::Physical {
				base,
				color: color("color"),
				roughness: n("roughness", 1.0),
				metalness: n("metalness", 0.0),
				emissive: m.color("emissive").map(|c| f3(&c)).unwrap_or([0.0; 3]),
				emissive_intensity: n("emissiveIntensity", 1.0),
				flat_shading: b("flatShading", false),
				map: self.texture(m.texture("map")),
				clearcoat: n("clearcoat", 0.0),
				clearcoat_roughness: n("clearcoatRoughness", 0.0),
				transmission: n("transmission", 0.0),
				thickness: n("thickness", 0.0),
				ior: n("ior", 1.5),
				sheen: n("sheen", 0.0),
				sheen_color: m.color("sheenColor").map(|c| f3(&c)).unwrap_or([0.0; 3]),
			},
			"MeshBasicMaterial" => Material::Basic { base, color: color("color"), map: self.texture(m.texture("map")) },
			"MeshNormalMaterial" => Material::Normal { base, flat_shading: b("flatShading", false) },
			"MeshMatcapMaterial" => Material::Matcap { base, color: color("color"), matcap: self.texture(m.texture("matcap")) },
			"LineBasicMaterial" => Material::Line { base, color: color("color"), width: n("linewidth", 1.0) },
			"SpriteMaterial" => Material::Sprite { base, color: color("color"), map: self.texture(m.texture("map")), size_attenuation: b("sizeAttenuation", true) },
			"PointsMaterial" => Material::Program {
				base,
				program: "PointsMaterial".into(),
				uniforms: vec![("color".into(), Param::Vec3(color("color"))), ("size".into(), Param::Float(n("size", 1.0))), ("sizeAttenuation".into(), Param::Bool(b("sizeAttenuation", true)))],
			},
			"LineMaterial" => {
				let mut u: Vec<(String, Param)> = vec![];
				for (k, v) in m.rec.raw.get("uniforms").and_then(Value::as_obj).unwrap_or(&[]) {
					if let Some(p) = param_of(v) {
						u.push((k.clone(), p));
					}
				}
				for k in ["worldUnits", "dashed", "alphaToCoverage"] {
					u.push((k.into(), Param::Bool(b(k, false))));
				}
				if let Some(c) = m.color("color") {
					u.push(("color".into(), Param::Vec3(f3(&c))));
				}
				u.push(("linewidth".into(), Param::Float(n("linewidth", 1.0))));
				Material::Program { base, program: "LineMaterial".into(), uniforms: u }
			}
			_ => {
				let mut u: Vec<(String, Param)> = vec![];
				for (k, v) in m.rec.raw.get("uniforms").and_then(Value::as_obj).unwrap_or(&[]) {
					if let Some(t) = v.get("texture") {
						let id = self.texture(Some(TextureRec::from(t)));
						if let Some(id) = id {
							u.push((k.clone(), Param::Texture(id)));
						}
						continue;
					}
					if let Some(p) = param_of(v) {
						u.push((k.clone(), p));
					}
				}
				let program = if m.kind == "ShaderMaterial" || m.kind == "RawShaderMaterial" { program_name(m) } else { m.kind.clone() };
				Material::Program { base, program, uniforms: u }
			}
		};
		if !allow {
			match &mut out {
				Material::Program { uniforms, .. } => uniforms.push(("allowOverride".into(), Param::Bool(false))),
				_ => self.extra.note("allowOverride false on a built-in material: not carried"),
			}
		}
		out
	}

	fn material_id(&mut self, uuid: &str) -> Option<MaterialId> {
		if let Some(id) = self.materials.get(uuid) {
			return Some(*id);
		}
		let m = self.cap.material(uuid)?.clone();
		let mat = self.material(&m);
		self.list.materials.push(mat);
		let id = MaterialId(self.list.materials.len() as u32 - 1);
		self.materials.insert(uuid.into(), id);
		Some(id)
	}

	fn mesh_id(&mut self, node: &Node) -> Option<MeshId> {
		let uuid = node.geometry.clone()?;
		let (topology, key) = match node.kind.as_str() {
			"LineSegments" | "LineSegments2" | "Line2" | "Wireframe" => (Topology::Lines, 1u8),
			"Line" => (Topology::LineStrip, 2),
			"LineLoop" => (Topology::LineStrip, 3),
			"Points" => (Topology::Points, 4),
			_ => (Topology::Triangles, 0),
		};
		let fat = matches!(node.kind.as_str(), "Line2" | "LineSegments2");
		let key = (uuid.clone(), if fat { 5 } else { key });
		if let Some(id) = self.meshes.get(&key) {
			return Some(*id);
		}
		let g = self.cap.geometry(&uuid)?.clone();
		let mut mesh = if fat {
			// LineSegmentsGeometry: one instance per segment, instanceStart / instanceEnd its two points
			let s = g.attribute("instanceStart").map(|a| attribute_values(self.cap, a)).unwrap_or_default();
			let e = g.attribute("instanceEnd").map(|a| attribute_values(self.cap, a)).unwrap_or_default();
			let n = s.len().min(e.len()) / 3;
			let mut positions = Vec::with_capacity(n * 2);
			for i in 0..n {
				positions.push([s[i * 3] as f32, s[i * 3 + 1] as f32, s[i * 3 + 2] as f32]);
				positions.push([e[i * 3] as f32, e[i * 3 + 1] as f32, e[i * 3 + 2] as f32]);
			}
			let colors = match (g.attribute("instanceColorStart").map(|a| attribute_values(self.cap, a)), g.attribute("instanceColorEnd").map(|a| attribute_values(self.cap, a))) {
				(Some(cs), Some(ce)) => (0..n).flat_map(|i| [[cs[i * 3] as f32, cs[i * 3 + 1] as f32, cs[i * 3 + 2] as f32], [ce[i * 3] as f32, ce[i * 3 + 1] as f32, ce[i * 3 + 2] as f32]]).collect(),
				_ => vec![],
			};
			if g.attribute("instanceDistanceStart").is_some() {
				self.extra.note("fat line distances (dashes) dropped");
			}
			Mesh { positions, colors, topology: Some(Topology::Lines), ..Default::default() }
		} else {
			mesh_of(self.cap, &g, topology, &mut self.extra)
		};
		if key.1 == 3 {
			// LineLoop: three draws the loop closed
			let first = if mesh.indices.is_empty() { 0 } else { mesh.indices[0] };
			if mesh.indices.is_empty() {
				mesh.indices = (0..mesh.positions.len() as u32).collect();
			}
			mesh.indices.push(first);
		}
		for (name, a) in &g.attributes {
			if a.instanced && !fat {
				self.extra.note(format!("instanced attribute {name} dropped"));
			}
		}
		self.list.meshes.push(mesh);
		let id = MeshId(self.list.meshes.len() as u32 - 1);
		self.meshes.insert(key, id);
		Some(id)
	}
}

fn background_of(conv: &mut Converter, scene: &crate::trace::Rec) -> Background {
	match scene.get("background") {
		Some(b) if b.get("color").is_some() => Background::Color(f3(&nums(b.get("color")))),
		Some(b) if b.get("texture").is_some() => {
			let t = TextureRec::from(b.get("texture").unwrap());
			let mapping = t.rec.num("mapping").unwrap_or(300.0) as u32;
			if t.class == "CubeTexture" || t.rec.bool("isCubeTexture") == Some(true) || mapping == 306 {
				conv.extra.note("cube texture background: frame::Background has no cube texture");
				return Background::None;
			}
			match conv.texture(Some(t)) {
				Some(id) => Background::Texture { texture: id, equirect: mapping == 303 || mapping == 304 },
				None => Background::None,
			}
		}
		_ => Background::None,
	}
}

fn light_of(node: &Node, extra: &mut Extra) -> Option<Light> {
	let l = node.light.as_ref()?;
	let color = f3(&nums(l.get("color")));
	let intensity = l.num("intensity").unwrap_or(1.0) as f32;
	let m = &node.matrix_world;
	let position = [m[12] as f32, m[13] as f32, m[14] as f32];
	let target = f3(&nums(l.get("target")));
	let shadow = if node.cast_shadow {
		l.get("shadow").map(|s| {
			let c = s.get("camera");
			let g = |k: &str, d: f64| c.and_then(|c| c.get(k)).and_then(Value::as_f64).unwrap_or(d) as f32;
			let r = |k: &str, d: f64| s.get(k).and_then(Value::as_f64).unwrap_or(d) as f32;
			Shadow { map_size: nums(s.get("mapSize")).first().copied().unwrap_or(512.0) as u32, bias: r("bias", 0.0), normal_bias: r("normalBias", 0.0), radius: r("radius", 1.0), ortho: [g("left", -5.0), g("right", 5.0), g("top", 5.0), g("bottom", -5.0)], near: g("near", 0.5), far: g("far", 500.0) }
		})
	} else {
		None
	};
	let n = |k: &str, d: f64| l.num(k).unwrap_or(d) as f32;
	Some(match node.kind.as_str() {
		"AmbientLight" => Light::Ambient { color, intensity },
		"HemisphereLight" => {
			let up = [m[12], m[13], m[14]];
			let len = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt();
			Light::Hemisphere { sky: color, ground: f3(&nums(l.get("groundColor"))), intensity, up: if len > 0.0 { [(up[0] / len) as f32, (up[1] / len) as f32, (up[2] / len) as f32] } else { [0.0, 1.0, 0.0] } }
		}
		"DirectionalLight" => Light::Directional { color, intensity, position, target, shadow },
		"PointLight" => Light::Point { color, intensity, position, distance: n("distance", 0.0), decay: n("decay", 2.0), shadow },
		"SpotLight" => Light::Spot { color, intensity, position, target, distance: n("distance", 0.0), angle: n("angle", std::f64::consts::PI / 3.0), penumbra: n("penumbra", 0.0), decay: n("decay", 2.0), shadow },
		k => {
			extra.note(format!("light {k} not carried"));
			return None;
		}
	})
}

/// The capture's first scene draw as the list the renderer draws: every node three would draw (shown and on a layer
/// the camera sees), its mesh, world matrix and material, the lights, the camera, the look (tone mapping, exposure,
/// output encoding, shadows, background, fog, environment), and the finish (as [`Extra::finish_look`]; picture-finish
/// gives its passes).
pub fn draw_list(capture: &Capture) -> Result<(DrawList, Extra), String> {
	let dump = capture.dump.as_ref().ok_or("the capture has no scene dump")?;
	let cam = &dump.camera;
	let layers = cam.num("layers").unwrap_or(1.0) as u32;
	let world = crate::trace::m4(cam.get("matrixWorld"));
	let projection = if cam.str("type") == Some("OrthographicCamera") {
		Projection::Orthographic { left: cam.num("left").unwrap_or(-1.0) as f32, right: cam.num("right").unwrap_or(1.0) as f32, top: cam.num("top").unwrap_or(1.0) as f32, bottom: cam.num("bottom").unwrap_or(-1.0) as f32, near: cam.num("near").unwrap_or(0.1) as f32, far: cam.num("far").unwrap_or(2000.0) as f32, zoom: cam.num("zoom").unwrap_or(1.0) as f32 }
	} else {
		Projection::Perspective { fov_y_deg: cam.num("fov").unwrap_or(50.0) as f32, aspect: cam.num("aspect").unwrap_or(1.0) as f32, near: cam.num("near").unwrap_or(0.1) as f32, far: cam.num("far").unwrap_or(2000.0) as f32, zoom: cam.num("zoom").unwrap_or(1.0) as f32 }
	};
	let r = &dump.renderer;
	let shadows = match r.get("shadowMap") {
		Some(s) if s.get("enabled").and_then(Value::as_bool) == Some(true) => match s.get("type").and_then(Value::as_f64).unwrap_or(1.0) as u32 {
			0 => ShadowKind::Basic,
			2 => ShadowKind::PcfSoft,
			3 => ShadowKind::Vsm,
			_ => ShadowKind::Pcf,
		},
		_ => ShadowKind::Off,
	};
	let fog = dump.scene.get("fog").filter(|f| !f.is_null()).map(|f| {
		let color = f3(&nums(f.get("color")));
		if f.get("kind").and_then(Value::as_str) == Some("exp2") {
			Fog::Exp2 { color, density: f.get("density").and_then(Value::as_f64).unwrap_or(0.00025) as f32 }
		} else {
			Fog::Linear { color, near: f.get("near").and_then(Value::as_f64).unwrap_or(1.0) as f32, far: f.get("far").and_then(Value::as_f64).unwrap_or(1000.0) as f32 }
		}
	});
	let target = dump.target.as_ref();
	let list = DrawList {
		meshes: vec![],
		textures: vec![],
		materials: vec![],
		items: vec![],
		lights: vec![],
		camera: Camera { world: m16(&world), projection, lens: None, frame_aspect: None },
		look: Look {
			tone_mapping: crate::output::tone_mapping_of(r.num("toneMapping").unwrap_or(0.0)),
			exposure: r.num("toneMappingExposure").unwrap_or(1.0) as f32,
			srgb_output: r.str("outputColorSpace") == Some("srgb"),
			shadows,
			background: Background::None,
			environment: None,
			environment_intensity: dump.scene.num("environmentIntensity").unwrap_or(1.0) as f32,
			fog,
			samples: target.and_then(|t| t.num("samples")).unwrap_or(0.0).max(1.0) as u32,
			pixel_ratio: r.num("pixelRatio").unwrap_or(1.0) as f32,
			letterbox: [0.0; 3],
			passes: vec![],
		},
		overlays: vec![],
		layer: Layer::PictureOnly,
		ext: Default::default(),
	};
	let cc = nums(r.get("clearColor"));
	let mut conv = Converter {
		cap: capture,
		list,
		extra: Extra {
			clear: [cc.first().copied().unwrap_or(0.0) as f32, cc.get(1).copied().unwrap_or(0.0) as f32, cc.get(2).copied().unwrap_or(0.0) as f32, r.num("clearAlpha").unwrap_or(1.0) as f32],
			background_intensity: dump.scene.num("backgroundIntensity").unwrap_or(1.0) as f32,
			background_blurriness: dump.scene.num("backgroundBlurriness").unwrap_or(0.0) as f32,
			finish_look: dump.scene.get("finishLook").filter(|f| !f.is_null()).cloned(),
			target_type: target.and_then(|t| t.num("type")).unwrap_or(1009.0) as u32,
			target_srgb: target.and_then(|t| t.str("colorSpace")) == Some("srgb"),
			target_xr: target.and_then(|t| t.bool("xr")).unwrap_or(false),
			override_kind: dump.scene.get("overrideMaterial").and_then(|o| o.get("type")).and_then(Value::as_str).map(String::from),
			..Default::default()
		},
		materials: HashMap::new(),
		meshes: HashMap::new(),
		textures: HashMap::new(),
	};
	conv.list.look.background = background_of(&mut conv, &dump.scene);
	// the finish look (stage-capture.jsx: only without an override material) as the list's screen pass; its whole
	// setting stays in Extra::finish_look for picture-finish
	if let (Some(f), None) = (&conv.extra.finish_look, &conv.extra.override_kind) {
		let mut params = vec![];
		if let Some(t) = f.get("tone").and_then(Value::as_f64) {
			params.push(("tone".to_string(), Param::Int(t as i32)));
		}
		if let Some(e) = f.get("exposure").and_then(Value::as_f64) {
			params.push(("exposure".to_string(), Param::Float(e as f32)));
		}
		conv.list.look.passes.push(Pass { program: "stage-finish.js".into(), params });
	}
	if conv.extra.background_intensity != 1.0 || conv.extra.background_blurriness != 0.0 {
		conv.extra.note("background intensity or blurriness other than 1, 0");
	}
	if nums(dump.scene.get("backgroundRotation").and_then(|e| e.get("euler"))).iter().any(|x| *x != 0.0) {
		conv.extra.note("background rotation dropped");
	}
	if dump.scene.get("environment").is_some_and(|e| !e.is_null()) {
		conv.extra.note("scene.environment: a cube or cube-UV texture frame::Texture cannot hold (picture-surface reads it from the dump)");
	}
	if cam.get("view").is_some_and(|v| !v.is_null() && v.get("enabled").and_then(Value::as_bool) != Some(false)) {
		conv.extra.note("camera view offset dropped");
	}
	// materials in three's id order, so a material's index sorts as three's material.id does
	let mut used: Vec<(u32, String)> = vec![];
	for n in &dump.nodes {
		if n.is_drawable() && n.shown && n.layers & layers != 0 {
			for u in &n.materials {
				if let Some(m) = capture.material(u) {
					if !used.iter().any(|(_, x)| x == u) {
						used.push((m.id, u.clone()));
					}
				}
			}
		}
	}
	used.sort();
	for (_, u) in &used {
		conv.material_id(u);
	}
	let by_id: HashMap<u32, &Node> = dump.nodes.iter().map(|n| (n.id, n)).collect();
	let mut pick_of: HashMap<String, u32> = HashMap::new();
	for n in &dump.nodes {
		if n.light.is_some() && n.shown && n.layers & layers != 0 {
			if let Some(l) = light_of(n, &mut conv.extra) {
				conv.list.lights.push(l);
			}
		}
		if !(n.is_drawable() && n.shown && n.layers & layers != 0) {
			continue;
		}
		// a Group ancestor's renderOrder is three's groupOrder: frame.rs has no field for it
		let mut p = n.parent;
		while let Some(id) = p {
			let Some(a) = by_id.get(&id) else { break };
			if a.kind == "Group" && a.layers & layers != 0 && a.render_order != 0.0 {
				conv.extra.note("group render order dropped");
				break;
			}
			p = a.parent;
		}
		if n.skin.is_some() {
			conv.extra.note("skinned mesh drawn at its bind pose: frame.rs has no skinning");
		}
		if !n.frustum_culled {
			conv.extra.note("frustumCulled false: frame.rs culls every item");
		}
		let Some(mesh) = conv.mesh_id(n) else {
			conv.extra.note("node without its geometry record");
			continue;
		};
		let materials: Vec<MaterialId> = n.materials.iter().filter_map(|u| conv.material_id(u)).collect();
		if n.kind == "Sprite" && nums(n.rec.get("center")) != [0.5, 0.5] {
			conv.extra.note("sprite centre other than (0.5, 0.5) dropped");
		}
		let pick = match &n.owner {
			crate::trace::Owner::None => 0,
			o => {
				let key = format!("{o:?}");
				let next = pick_of.len() as u32 + 1;
				*pick_of.entry(key).or_insert(next)
			}
		};
		let base = Item {
			mesh,
			transform: m16(&n.matrix_world),
			materials,
			pick: PickId(pick),
			pick_sub: 0,
			visible: true,
			cast_shadow: n.cast_shadow,
			receive_shadow: n.receive_shadow,
			outline: n.rec.get("userData").and_then(|u| u.get("noInk")).and_then(Value::as_bool) != Some(true),
			render_order: n.render_order as i32,
			layer: Layer::Both,
		};
		if let Some(im) = n.rec.get("instanceMatrix").and_then(crate::trace::Blob::from) {
			let v = im.values(&capture.run).unwrap_or_default();
			let count = (n.rec.num("count").unwrap_or((v.len() / 16) as f64) as usize).min(v.len() / 16);
			if n.rec.get("instanceColor").is_some_and(|c| !c.is_null()) {
				conv.extra.note("instance colours dropped");
			}
			for i in 0..count {
				let mut inst = [0f64; 16];
				inst.copy_from_slice(&v[i * 16..i * 16 + 16]);
				let t = crate::order::mul(&n.matrix_world, &inst);
				conv.list.items.push(Item { transform: m16(&t), ..base.clone() });
				conv.extra.item_nodes.push(n.id);
			}
			continue;
		}
		conv.list.items.push(base);
		conv.extra.item_nodes.push(n.id);
	}
	Ok((conv.list, conv.extra))
}

/// The module against the JS original's records: every capture converts, with one item per shown drawable node on
/// the camera's layers (one per instance of an instanced mesh), each with as many vertices as its geometry.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	use crate::measure::CaseResult;
	let mut out = Vec::new();
	for (doc, name) in inputs.captures() {
		let case = format!("{doc}/{name}");
		let cap = match inputs.capture(&doc, &name) {
			Ok(c) => c,
			Err(e) => {
				out.push(CaseResult::differs(case, e));
				continue;
			}
		};
		let (list, extra) = match draw_list(&cap) {
			Ok(x) => x,
			Err(e) => {
				out.push(CaseResult::differs(case, e));
				continue;
			}
		};
		let dump = cap.dump.as_ref().unwrap();
		let layers = dump.camera.num("layers").unwrap_or(1.0) as u32;
		let mut want: Vec<(u32, usize)> = vec![];
		for n in &dump.nodes {
			if !(n.is_drawable() && n.shown && n.layers & layers != 0) {
				continue;
			}
			let g = n.geometry.as_ref().and_then(|u| cap.geometry(u));
			let fat = matches!(n.kind.as_str(), "Line2" | "LineSegments2");
			let verts = match g {
				Some(g) if fat => g.attribute("instanceStart").map(|a| a.count as usize * 2).unwrap_or(0),
				Some(g) => g.attribute("position").map(|a| a.count as usize).unwrap_or(0),
				None => 0,
			};
			let copies = match n.rec.get("instanceMatrix").and_then(crate::trace::Blob::from) {
				Some(b) => (n.rec.num("count").unwrap_or((b.length / 16) as f64) as usize).min(b.length / 16),
				None => 1,
			};
			for _ in 0..copies {
				want.push((n.id, verts));
			}
		}
		let got: Vec<(u32, usize)> = list.items.iter().zip(&extra.item_nodes).map(|(it, id)| (*id, list.meshes[it.mesh.0 as usize].positions.len())).collect();
		out.push(if got == want {
			CaseResult::same(case)
		} else {
			let first = got.iter().zip(&want).position(|(a, b)| a != b).unwrap_or(got.len().min(want.len()));
			CaseResult::differs(case, format!("{} items vs {} drawn nodes; first difference at {first}", got.len(), want.len()))
		});
	}
	out
}
