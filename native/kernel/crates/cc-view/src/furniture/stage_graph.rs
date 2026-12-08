//! The stage furniture's scene graph (lane bind-furniture-stage): the three.js nodes a stage furniture component
//! mounts (stage-editor-gizmos.jsx, crane-turn-rings.jsx, planview.jsx, plan-cast-ring.jsx), built with the scene's
//! graph and geometry classes (scene/three_object.rs, scene/three_geometry.rs), and turned into what the viewport
//! draws (a `Furniture`: meshes on the device's material kinds) beside what the oracle reads of each drawn node
//! (page.js DRAW: kind, name, layers, owner marks, world matrix, geometry summary, materials).
//!
//! drei's `<Line>` (Line2: a mesh of a LineGeometry drawn by LineMaterial in screen-space width) is drawn by the
//! device as a line list of the same points with the same width in pixels (`Material::Line`).
use super::Furniture;
use crate::scene::build::OWNER_KEYS;
use crate::scene::three_geometry::{self as tg, Geometry};
use crate::scene::three_object::{self as t, Draws, Graph, Mat, Node, M4, V3};
use cc_doc::json::Value;
use cc_doc::math;
use cc_gpu::frame as f;

/// dualview.jsx layers: the plan board's (`PLAN_LAYER` 2) and the editor furniture's (`GIZMO_LAYER` 5), as masks.
pub const PLAN_MASK: u32 = 1 << 2;
pub const GIZMO_MASK: u32 = 1 << 5;

/// A furniture component's nodes, with the points of each drei `<Line>` geometry (by geometry index).
#[derive(Debug, Clone, Default)]
pub struct Stage {
	pub g: Graph,
	lines: Vec<(usize, Vec<[f32; 3]>)>,
	texts: Vec<(usize, TextSpec)>,
}

impl Stage {
	pub fn new() -> Stage {
		Stage { g: Graph::new(), lines: Vec::new(), texts: Vec::new() }
	}

	pub fn add(&mut self, parent: usize, node: Node) -> usize {
		self.g.add(parent, node)
	}

	pub fn group(&mut self, parent: usize, at: V3) -> usize {
		self.g.add(parent, Node::group().at(at))
	}

	pub fn mesh(&mut self, parent: usize, geometry: Geometry, mat: Mat) -> Node {
		let _ = parent;
		let gid = self.g.geometry(geometry);
		Node::item("Mesh", gid, vec![mat])
	}

	/// drei `<Line points color lineWidth ...>`: a Line2 over the points (LineGeometry `setPositions`, the
	/// polyline's n - 1 segments; `computeLineDistances`).
	pub fn line2(&mut self, points: &[V3], mat: Mat) -> Node {
		let gid = self.g.geometry(Geometry { kind: "LineGeometry", ..Default::default() });
		self.lines.push((gid, points.iter().map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect()));
		Node::item("Mesh", gid, vec![mat])
	}

	/// Every node on `mask` (the components' `traverse((node) => node.layers.set(LAYER))`).
	pub fn set_layers(&mut self, mask: u32) {
		for n in self.g.nodes.iter_mut() {
			n.layers = mask;
		}
	}

	fn line_points(&self, gid: usize) -> Option<&Vec<[f32; 3]>> {
		self.lines.iter().find(|(g, _)| *g == gid).map(|(_, p)| p)
	}

	/// page.js `geo(g)` of a geometry (a Line2's summary: the LineSegmentsGeometry instance quad, its box over the
	/// segment ends).
	fn summary(&self, gid: usize) -> Value {
		if self.text_of(gid).is_some() {
			return text_summary();
		}
		let Some(points) = self.line_points(gid) else { return self.g.geometries[gid].summary() };
		let n = Value::Num;
		let mut min = [f64::INFINITY; 3];
		let mut max = [f64::NEG_INFINITY; 3];
		for p in points {
			for k in 0..3 {
				min[k] = min[k].min(p[k] as f64);
				max[k] = max[k].max(p[k] as f64);
			}
		}
		let bx = if points.len() >= 2 { Value::Arr(vec![n(min[0]), n(min[1]), n(min[2]), n(max[0]), n(max[1]), n(max[2])]) } else { Value::Null };
		Value::obj(vec![
			("type", Value::str("LineGeometry")),
			("vertices", n(8.0)),
			("indices", n(18.0)),
			("groups", n(0.0)),
			("drawRange", Value::Arr(vec![n(0.0), n(-1.0)])),
			("box", bx),
			("sum", Value::Arr(vec![n(0.0), n(4.0), n(0.0)])),
			("attributes", Value::Arr(["instanceDistanceEnd", "instanceDistanceStart", "instanceEnd", "instanceStart", "position", "uv"].iter().map(|s| Value::str(*s)).collect())),
		])
	}

	/// The drawn nodes in three.js traverse order: the viewport's meshes and the oracle's records.
	pub fn finish(&self) -> (Furniture, Vec<Value>) {
		let mut fur = Furniture::default();
		let mut records = Vec::new();
		let mut mesh_of: Vec<Option<u32>> = vec![None; self.g.geometries.len()];
		for id in self.g.traverse() {
			let node = &self.g.nodes[id];
			let Draws::Item { kind, geometry, materials } = &node.draws else { continue };
			if !self.g.shown(id) {
				continue;
			}
			let world = self.g.world(id);
			let record = Value::obj(vec![
				("kind", Value::str(*kind)),
				("name", Value::str(node.name.clone())),
				("layers", Value::Num(node.layers as f64)),
				("owner", self.g.owner(id, &OWNER_KEYS)),
				("world", Value::Arr(world.iter().map(|v| Value::Num(*v)).collect())),
				("geometry", self.summary(*geometry)),
				("materials", Value::Arr(materials.iter().map(material_record).collect())),
				("castShadow", Value::Bool(node.cast_shadow)),
				("receiveShadow", Value::Bool(node.receive_shadow)),
				("renderOrder", Value::Num(node.render_order as f64)),
				("instances", Value::Null),
			]);
			records.push(record);
			if let Some(text) = self.text_of(*geometry) {
				// lettering at the text's place, its em in pixels at the furniture's working distance (the lettering pass's)
				let c = colour_of(text.color);
				fur.overlays.push(f::Overlay::Text { space: f::Space::World, at: [world[12] as f32, world[13] as f32, world[14] as f32], text: text.text.clone(), size_px: (text.font_size * TEXT_PX_PER_M) as f32, color: [c[0] as f32, c[1] as f32, c[2] as f32, 1.0], pick: f::PickId(0) });
				continue;
			}
			let line = self.line_points(*geometry);
			let mesh = match mesh_of[*geometry] {
				Some(m) => m,
				None => {
					let m = match line {
						Some(points) => {
							let mut positions = Vec::new();
							for w in points.windows(2) {
								positions.push(w[0]);
								positions.push(w[1]);
							}
							f::Mesh { positions, normals: Vec::new(), uvs: Vec::new(), colors: Vec::new(), indices: Vec::new(), topology: Some(f::Topology::Lines), groups: Vec::new() }
						}
						None => self.g.geometries[*geometry].mesh(match *kind {
							"LineSegments" => f::Topology::Lines,
							"Line" => f::Topology::LineStrip,
							"Points" => f::Topology::Points,
							_ => f::Topology::Triangles,
						}),
					};
					fur.fragment.meshes.push(m);
					let i = (fur.fragment.meshes.len() - 1) as u32;
					mesh_of[*geometry] = Some(i);
					i
				}
			};
			let mut visible = true;
			let mats: Vec<f::MaterialId> = materials
				.iter()
				.map(|m| {
					if m.param("visible").and_then(Value::as_bool) == Some(false) {
						visible = false;
					}
					fur.fragment.materials.push(device_material(m));
					f::MaterialId((fur.fragment.materials.len() - 1) as u32)
				})
				.collect();
			fur.fragment.items.push(f::Item {
				mesh: f::MeshId(mesh),
				transform: world.map(|v| v as f32),
				materials: mats,
				pick: f::PickId(0),
				pick_sub: 0,
				visible,
				cast_shadow: node.cast_shadow,
				receive_shadow: node.receive_shadow,
				outline: false,
				render_order: node.render_order,
				layer: f::Layer::ViewOnly,
			});
		}
		(fur, records)
	}
}

fn num(m: &Mat, k: &str, d: f64) -> f64 {
	m.param(k).and_then(Value::as_f64).unwrap_or(d)
}
fn flag(m: &Mat, k: &str, d: bool) -> bool {
	m.param(k).and_then(Value::as_bool).unwrap_or(d)
}
fn colour(m: &Mat, k: &str, d: &str) -> t::Rgb {
	let s = m.param(k).and_then(Value::as_str).unwrap_or(d);
	t::color_style(s).unwrap_or([1.0; 3])
}
fn rgb(c: t::Rgb) -> f::Rgb {
	[c[0] as f32, c[1] as f32, c[2] as f32]
}

/// A material's base as three.js holds it (the JS props over the class defaults).
fn base(m: &Mat) -> f::MaterialBase {
	f::MaterialBase {
		opacity: num(m, "opacity", 1.0) as f32,
		transparent: flag(m, "transparent", false),
		side: match num(m, "side", 0.0) as i64 {
			1 => f::Side::Back,
			2 => f::Side::Double,
			_ => f::Side::Front,
		},
		blend: f::Blend::Normal,
		depth_test: flag(m, "depthTest", true),
		depth_write: flag(m, "depthWrite", true),
		alpha_test: 0.0,
		vertex_colors: false,
		polygon_offset: None,
		tone_mapped: flag(m, "toneMapped", true),
		fog: true,
	}
}

/// The device's kind of a furniture material (all are page materials of the same name).
fn device_material(m: &Mat) -> f::Material {
	match m.kind {
		"MeshStandardMaterial" => f::Material::Standard {
			base: base(m),
			color: rgb(colour(m, "color", "#ffffff")),
			roughness: num(m, "roughness", 1.0) as f32,
			metalness: num(m, "metalness", 0.0) as f32,
			emissive: rgb(colour(m, "emissive", "#000000")),
			emissive_intensity: num(m, "emissiveIntensity", 1.0) as f32,
			flat_shading: false,
			map: None,
			normal_map: None,
			roughness_map: None,
			env_map_intensity: 1.0,
		},
		"LineBasicMaterial" | "LineMaterial" => f::Material::Line { base: base(m), color: rgb(colour(m, "color", "#ffffff")), width: num(m, "linewidth", 1.0) as f32 },
		_ => f::Material::Basic { base: base(m), color: rgb(colour(m, "color", "#ffffff")), map: None },
	}
}

/// page.js `mat(m)` of a material.
fn material_record(m: &Mat) -> Value {
	let hex = |k: &str, d: &str| Value::str(t::hex_string(colour(m, k, d)));
	let standard = m.kind == "MeshStandardMaterial";
	let line = m.kind == "LineBasicMaterial" || m.kind == "LineMaterial";
	Value::obj(vec![
		("type", Value::str(m.kind)),
		("color", hex("color", "#ffffff")),
		("emissive", if standard { hex("emissive", "#000000") } else { Value::Null }),
		("opacity", Value::Num(num(m, "opacity", 1.0))),
		("transparent", Value::Bool(flag(m, "transparent", false))),
		("visible", Value::Bool(flag(m, "visible", true))),
		("side", Value::Num(num(m, "side", 0.0))),
		("depthTest", Value::Bool(flag(m, "depthTest", true))),
		("depthWrite", Value::Bool(flag(m, "depthWrite", true))),
		("vertexColors", Value::Bool(false)),
		("map", Value::Bool(false)),
		("wireframe", Value::Bool(flag(m, "wireframe", false))),
		("roughness", if standard { Value::Num(num(m, "roughness", 1.0)) } else { Value::Null }),
		("metalness", if standard { Value::Num(num(m, "metalness", 0.0)) } else { Value::Null }),
		("linewidth", if line { Value::Num(num(m, "linewidth", 1.0)) } else { Value::Null }),
	])
}

/// A material of the page: its three.js type and JS props (`color`, `opacity`, `transparent`, `depthTest`, ...).
pub fn mat(kind: &'static str, props: Vec<(&str, Value)>) -> Mat {
	Mat::new(kind, "", props)
}

pub fn s(v: &str) -> Value {
	Value::str(v)
}
pub fn b(v: bool) -> Value {
	Value::Bool(v)
}
pub fn n(v: f64) -> Value {
	Value::Num(v)
}

/// `<meshBasicMaterial visible={false} />`: a pick surface.
pub fn hidden() -> Mat {
	mat("MeshBasicMaterial", vec![("visible", b(false))])
}

/// `new ConeGeometry(radius, height, radialSegments, 1, true)`: the open-ended cone (torso only).
pub fn open_cone(radius: f64, height: f64, radial: u32) -> Geometry {
	let mut g = tg::cone_geometry(radius, height, radial);
	let torso = ((radial + 1) * 2) as usize;
	g.position.truncate(torso);
	g.normal.truncate(torso);
	g.uv.truncate(torso);
	let count = g.groups.first().map_or(0, |gr| gr.1) as usize;
	if let Some(ix) = g.index.as_mut() {
		ix.truncate(count);
	}
	g.groups.truncate(1);
	g
}

/// `new TorusGeometry(radius, tube, radialSegments, tubularSegments)` (three.js r187, whole arc).
pub fn torus_geometry(radius: f64, tube: f64, radial: u32, tubular: u32) -> Geometry {
	let arc = math::PI * 2.0;
	let (mut vertices, mut normals, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
	for j in 0..=radial {
		for i in 0..=tubular {
			let u = i as f64 / tubular as f64 * arc;
			let v = j as f64 / radial as f64 * math::PI * 2.0;
			let vx = (radius + tube * math::cos(v)) * math::cos(u);
			let vy = (radius + tube * math::cos(v)) * math::sin(u);
			let vz = tube * math::sin(v);
			vertices.extend_from_slice(&[vx, vy, vz]);
			let c = [radius * math::cos(u), radius * math::sin(u), 0.0];
			let nn = t::normalize([vx - c[0], vy - c[1], vz - c[2]]);
			normals.extend_from_slice(&nn);
			uvs.push(i as f64 / tubular as f64);
			uvs.push(j as f64 / radial as f64);
		}
	}
	for j in 1..=radial {
		for i in 1..=tubular {
			let a = (tubular + 1) * j + i - 1;
			let b = (tubular + 1) * (j - 1) + i - 1;
			let c = (tubular + 1) * (j - 1) + i;
			let d = (tubular + 1) * j + i;
			indices.extend_from_slice(&[a, b, d, b, c, d]);
		}
	}
	let mut g = tg::buffer_geometry(&vertices, Some(&normals));
	g.kind = "TorusGeometry";
	g.uv = uvs.chunks(2).map(|c| [c[0] as f32, c[1] as f32]).collect();
	g.index = Some(indices);
	g
}

/// `new THREE.Quaternion().setFromUnitVectors(up, dir)`.
pub fn quat_up_to(dir: V3) -> t::Q {
	t::q_from_unit_vectors([0.0, 1.0, 0.0], dir)
}

/// A node with a quaternion.
pub fn with_quat(node: Node, q: t::Q) -> Node {
	Node { quaternion: q, ..node }
}

/// A node with a uniform scale.
pub fn scaled(node: Node, s: f64) -> Node {
	Node { scale: [s, s, s], ..node }
}

/// A node with a render order.
pub fn order(node: Node, o: i32) -> Node {
	Node { render_order: o, ..node }
}

/// A node with a whole local matrix.
pub fn with_matrix(node: Node, m: M4) -> Node {
	Node { matrix: Some(m), ..node }
}

/// `new CircleGeometry(radius, segments, thetaStart)` (whole turn from `theta_start`).
pub fn circle_from(radius: f64, segments: u32, theta_start: f64) -> Geometry {
	let segments = segments.max(3);
	let (mut vertices, mut normals, mut uvs, mut indices) = (vec![0.0, 0.0, 0.0], vec![0.0, 0.0, 1.0], vec![0.5, 0.5], Vec::new());
	for s in 0..=segments {
		let segment = theta_start + s as f64 / segments as f64 * (math::PI * 2.0);
		let (x, y) = (radius * math::cos(segment), radius * math::sin(segment));
		vertices.extend_from_slice(&[x, y, 0.0]);
		normals.extend_from_slice(&[0.0, 0.0, 1.0]);
		uvs.push((x / radius + 1.0) / 2.0);
		uvs.push((y / radius + 1.0) / 2.0);
	}
	for i in 1..=segments {
		indices.extend_from_slice(&[i, i + 1, 0]);
	}
	built("CircleGeometry", &vertices, &normals, &uvs, indices)
}

/// `new RingGeometry(inner, outer, thetaSegments, phiSegments, thetaStart)`.
pub fn ring_from(inner: f64, outer: f64, theta_segments: u32, phi_segments: u32, theta_start: f64) -> Geometry {
	let ts = theta_segments.max(3);
	let ps = phi_segments.max(1);
	let (mut vertices, mut normals, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
	let mut radius = inner;
	let step = (outer - inner) / ps as f64;
	for _ in 0..=ps {
		for i in 0..=ts {
			let segment = theta_start + i as f64 / ts as f64 * (math::PI * 2.0);
			let (x, y) = (radius * math::cos(segment), radius * math::sin(segment));
			vertices.extend_from_slice(&[x, y, 0.0]);
			normals.extend_from_slice(&[0.0, 0.0, 1.0]);
			uvs.push((x / outer + 1.0) / 2.0);
			uvs.push((y / outer + 1.0) / 2.0);
		}
		radius += step;
	}
	for j in 0..ps {
		let level = j * (ts + 1);
		for i in 0..ts {
			let s = i + level;
			let (a, b2, c, d) = (s, s + ts + 1, s + ts + 2, s + 1);
			indices.extend_from_slice(&[a, b2, d, b2, c, d]);
		}
	}
	built("RingGeometry", &vertices, &normals, &uvs, indices)
}

fn built(kind: &'static str, vertices: &[f64], normals: &[f64], uvs: &[f64], indices: Vec<u32>) -> Geometry {
	let mut g = tg::buffer_geometry(vertices, Some(normals));
	g.kind = kind;
	g.uv = uvs.chunks(2).map(|c| [c[0] as f32, c[1] as f32]).collect();
	g.index = Some(indices);
	g
}

/// A drei `<Text>` (troika): its glyph layout is the font's (the browser's font file and troika's typesetter), so its
/// summary keeps everything but the laid-out box (`box: null`, listed: fonts); drawn as lettering at its place.
#[derive(Debug, Clone)]
pub struct TextSpec {
	pub text: String,
	pub font_size: f64,
	pub color: &'static str,
	/// `outlineWidth > 0`: troika draws an outline pass first (a second material).
	pub outline: bool,
}

impl Stage {
	pub fn text(&mut self, spec: TextSpec) -> Node {
		let gid = self.g.geometry(Geometry { kind: "InstancedBufferGeometry", ..Default::default() });
		self.texts.push((gid, spec.clone()));
		let main = mat("MeshBasicMaterial", vec![("transparent", b(true)), ("side", n(2.0)), ("color", s("#ffffff")), ("textColor", s(spec.color))]);
		let mats = if spec.outline { vec![mat("MeshBasicMaterial", vec![("transparent", b(true)), ("side", n(2.0)), ("depthWrite", b(false)), ("textColor", s("#0e0d10"))]), main] } else { vec![main] };
		Node::item("Mesh", gid, mats)
	}

	pub fn text_of(&self, gid: usize) -> Option<&TextSpec> {
		self.texts.iter().find(|(g, _)| *g == gid).map(|(_, t)| t)
	}
}

/// page.js `geo(g)` of a troika text geometry, box left out (the font's).
pub fn text_summary() -> Value {
	let n = Value::Num;
	Value::obj(vec![
		("type", Value::str("InstancedBufferGeometry")),
		("vertices", n(4.0)),
		("indices", n(6.0)),
		("groups", n(2.0)),
		("drawRange", Value::Arr(vec![n(0.0), n(-1.0)])),
		("box", Value::Null),
		("sum", Value::Arr(vec![n(2.0), n(2.0), n(0.0)])),
		("attributes", Value::Arr(["aTroikaGlyphBounds", "aTroikaGlyphIndex", "normal", "position", "uv"].iter().map(|s| Value::str(*s)).collect())),
	])
}

/// The yaw of a camera quaternion (Euler YXZ's y): the `look.yaw` the rigs keep beside the camera.
pub fn yaw_of(q: [f64; 4]) -> f64 {
	let [x, y, z, w] = q;
	let m13 = 2.0 * (x * z + w * y);
	let m33 = 1.0 - 2.0 * (x * x + y * y);
	let m23 = 2.0 * (y * z - w * x);
	let m31 = 2.0 * (x * z - w * y);
	let m11 = 1.0 - 2.0 * (y * y + z * z);
	if m23.clamp(-1.0, 1.0).abs() < 0.9999999 {
		math::atan2(m13, m33)
	} else {
		math::atan2(-m31, m11)
	}
}

/// Pixels per metre of a furniture text's em when drawn as lettering (the troika mesh scales with the view; the
/// lettering overlay has one size): the plan board's at its default extent (12.4 m half height over a 664 px pane).
pub const TEXT_PX_PER_M: f64 = 664.0 / 24.8;

fn colour_of(style: &str) -> t::Rgb {
	t::color_style(style).unwrap_or([1.0; 3])
}
