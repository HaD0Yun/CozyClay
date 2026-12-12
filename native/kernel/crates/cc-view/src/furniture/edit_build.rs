//! The editor furniture of lane bind-furniture-edit built the way the JS builds it: a small three.js graph (the
//! scene lane's `three_object::Graph`), its materials with the JS parameters, then turned into what a furniture slot
//! answers (a `Fragment` of cc-gpu meshes and materials) and what the oracle reads of each item (page.js DRAW: kind,
//! layers, owner marks, world matrix, geometry summary, materials).
//!
//! Material parameters are the JS props by their JS names: `color`, `emissive` (`#rrggbb`), `emissiveIntensity`,
//! `opacity`, `transparent`, `visible`, `side` (0 front, 1 back, 2 double), `depthTest`, `depthWrite`, `toneMapped`,
//! `roughness`, `metalness`, `linewidth`, `dashed`; an absent one is three.js's default for the class.
use crate::scene::three_geometry::Geometry;
use crate::scene::three_object::{self as t, Draws, Graph, Mat};
use cc_doc::json::Value;
use cc_doc::math;
use cc_gpu::fragment::Fragment;
use cc_gpu::frame as f;

/// GIZMO_LAYER (dualview.jsx) as a layers mask.
pub const GIZMO_MASK: u32 = 1 << 5;

/// page.js OWNER_KEYS (scene/build.rs's list).
const OWNER_KEYS: [&str; 15] = ["sceneObjectId", "characterPick", "shotCameraPick", "keyLightPick", "pathIndex", "pathRing", "craneIndex", "craneRing", "emptyPick", "emptyMarker", "lightMarker", "lightCone", "sceneLight", "gizmoHandleProxy", "cutoutTexture"];

/// One built piece of furniture: the slot's answer and, item by item, what the oracle reads.
#[derive(Debug, Clone, Default)]
pub struct Built {
	pub fragment: Fragment,
	/// page.js DRAW items (same order as `fragment.items`).
	pub items: Vec<Value>,
	pub overlays: Vec<f::Overlay>,
}

impl Built {
	pub fn furniture(self) -> super::Furniture {
		super::Furniture { fragment: self.fragment, overlays: self.overlays }
	}
	pub fn extend(&mut self, other: Built) {
		let (m0, a0) = (self.fragment.meshes.len() as u32, self.fragment.materials.len() as u32);
		self.fragment.meshes.extend(other.fragment.meshes);
		self.fragment.materials.extend(other.fragment.materials);
		for mut it in other.fragment.items {
			it.mesh = f::MeshId(it.mesh.0 + m0);
			it.materials = it.materials.iter().map(|m| f::MaterialId(m.0 + a0)).collect();
			self.fragment.items.push(it);
		}
		self.items.extend(other.items);
		self.overlays.extend(other.overlays);
	}
}

/// `new THREE.Color(style)` then `getHexString()`: the hex the oracle records.
pub fn hex_of_style(style: &str) -> String {
	t::hex_string(t::color_style(style).unwrap_or([1.0, 1.0, 1.0]))
}

fn rgb(c: t::Rgb) -> f::Rgb {
	[c[0] as f32, c[1] as f32, c[2] as f32]
}

/// A material param as the JS gave it.
fn p<'a>(m: &'a Mat, k: &str) -> Option<&'a Value> {
	m.param(k)
}
fn pb(m: &Mat, k: &str, d: bool) -> bool {
	p(m, k).and_then(Value::as_bool).unwrap_or(d)
}
fn pn(m: &Mat, k: &str, d: f64) -> f64 {
	p(m, k).and_then(Value::as_f64).unwrap_or(d)
}
fn pc(m: &Mat, k: &str, d: &str) -> t::Rgb {
	t::color_style(p(m, k).and_then(Value::as_str).unwrap_or(d)).unwrap_or([1.0, 1.0, 1.0])
}

/// The cc-gpu material of a JS material (the material kinds frame.rs names; Line2 as the program `LineMaterial`,
/// a material that is not visible as `from_trace::HIDDEN`, as the picture group reads a dump).
pub fn gpu_material(m: &Mat, resolution: [f32; 2]) -> f::Material {
	let side = match pn(m, "side", 0.0) as i32 {
		1 => f::Side::Back,
		2 => f::Side::Double,
		_ => f::Side::Front,
	};
	let base = f::MaterialBase {
		opacity: pn(m, "opacity", 1.0) as f32,
		transparent: pb(m, "transparent", false),
		side,
		blend: f::Blend::Normal,
		depth_test: pb(m, "depthTest", true),
		depth_write: pb(m, "depthWrite", true),
		alpha_test: 0.0,
		vertex_colors: false,
		polygon_offset: None,
		tone_mapped: pb(m, "toneMapped", true),
		fog: true,
	};
	if !pb(m, "visible", true) {
		return f::Material::Program { base, program: cc_gpu::from_trace::HIDDEN.into(), uniforms: vec![] };
	}
	match m.kind {
		"MeshStandardMaterial" => f::Material::Standard {
			base,
			color: rgb(pc(m, "color", "#ffffff")),
			roughness: pn(m, "roughness", 1.0) as f32,
			metalness: pn(m, "metalness", 0.0) as f32,
			emissive: rgb(pc(m, "emissive", "#000000")),
			emissive_intensity: pn(m, "emissiveIntensity", 1.0) as f32,
			flat_shading: false,
			map: None,
			normal_map: None,
			roughness_map: None,
			env_map_intensity: 1.0,
		},
		"LineBasicMaterial" => f::Material::Line { base, color: rgb(pc(m, "color", "#ffffff")), width: pn(m, "linewidth", 1.0) as f32 },
		"LineMaterial" => f::Material::Program {
			base,
			program: "LineMaterial".into(),
			uniforms: vec![
				("color".into(), f::Param::Vec3(rgb(pc(m, "color", "#ffffff")))),
				("diffuse".into(), f::Param::Vec3(rgb(pc(m, "color", "#ffffff")))),
				("linewidth".into(), f::Param::Float(pn(m, "linewidth", 1.0) as f32)),
				("resolution".into(), f::Param::Vec2(resolution)),
				("worldUnits".into(), f::Param::Bool(false)),
				("dashed".into(), f::Param::Bool(pb(m, "dashed", false))),
				("alphaToCoverage".into(), f::Param::Bool(false)),
			],
		},
		_ => f::Material::Basic { base, color: rgb(pc(m, "color", "#ffffff")), map: None },
	}
}

/// page.js `mat(m)` of a JS material.
fn material_summary(m: &Mat) -> Value {
	let standard = m.kind == "MeshStandardMaterial";
	let line = matches!(m.kind, "LineBasicMaterial" | "LineMaterial");
	let opt = |b: bool, v: Value| if b { v } else { Value::Null };
	Value::obj(vec![
		("type", Value::str(m.kind)),
		("color", Value::str(t::hex_string(pc(m, "color", "#ffffff")))),
		("emissive", opt(standard, Value::str(t::hex_string(pc(m, "emissive", "#000000"))))),
		("opacity", Value::Num(pn(m, "opacity", 1.0))),
		("transparent", Value::Bool(pb(m, "transparent", false))),
		("visible", Value::Bool(pb(m, "visible", true))),
		("side", Value::Num(pn(m, "side", 0.0))),
		("depthTest", Value::Bool(pb(m, "depthTest", true))),
		("depthWrite", Value::Bool(pb(m, "depthWrite", true))),
		("vertexColors", Value::Bool(false)),
		("map", Value::Bool(false)),
		("wireframe", Value::Bool(pb(m, "wireframe", false))),
		("roughness", opt(standard, Value::Num(pn(m, "roughness", 1.0)))),
		("metalness", opt(standard, Value::Num(pn(m, "metalness", 0.0)))),
		("linewidth", opt(line, Value::Num(pn(m, "linewidth", 1.0)))),
	])
}

/// A JS material: its three.js class and props.
pub fn mat(kind: &'static str, params: Vec<(&str, Value)>) -> Mat {
	Mat::new(kind, kind, params)
}

/// `new TorusGeometry(radius, tube, radialSegments, tubularSegments, arc)` (three.js r187).
pub fn torus_geometry(radius: f64, tube: f64, radial: u32, tubular: u32, arc: f64) -> Geometry {
	let (theta_start, theta_length) = (0.0, math::PI * 2.0);
	let (mut position, mut normal, mut uv, mut index) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
	for j in 0..=radial {
		let v = theta_start + (j as f64 / radial as f64) * theta_length;
		for i in 0..=tubular {
			let u = i as f64 / tubular as f64 * arc;
			let vx = (radius + tube * math::cos(v)) * math::cos(u);
			let vy = (radius + tube * math::cos(v)) * math::sin(u);
			let vz = tube * math::sin(v);
			position.push([vx as f32, vy as f32, vz as f32]);
			let n = t::normalize([vx - radius * math::cos(u), vy - radius * math::sin(u), vz]);
			normal.push([n[0] as f32, n[1] as f32, n[2] as f32]);
			uv.push([(i as f64 / tubular as f64) as f32, (j as f64 / radial as f64) as f32]);
		}
	}
	for j in 1..=radial {
		for i in 1..=tubular {
			let a = (tubular + 1) * j + i - 1;
			let b = (tubular + 1) * (j - 1) + i - 1;
			let c = (tubular + 1) * (j - 1) + i;
			let d = (tubular + 1) * j + i;
			index.extend_from_slice(&[a, b, d, b, c, d]);
		}
	}
	Geometry { kind: "TorusGeometry", position, normal, uv, index: Some(index), ..Default::default() }
}

/// A two-point `BufferGeometry` (a `lineSegments` with one `position` attribute).
pub fn segment_geometry(points: &[t::V3]) -> Geometry {
	let flat: Vec<f64> = points.iter().flat_map(|p| p.iter().copied()).collect();
	crate::scene::three_geometry::buffer_geometry(&flat, None)
}

/// The fat line drei's `<Line>` makes (Line2 over LineGeometry.setPositions): the instanced quad template as the
/// geometry's `position`, the segments kept beside it (what the device draws, and the bounding box page.js reads).
pub struct FatLine {
	pub geometry: Geometry,
	pub segments: Vec<[t::V3; 2]>,
}

/// LineSegmentsGeometry's template quad (`position` and `uv`) and its index.
const QUAD: [[f32; 3]; 8] = [[-1.0, 2.0, 0.0], [1.0, 2.0, 0.0], [-1.0, 1.0, 0.0], [1.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [-1.0, -1.0, 0.0], [1.0, -1.0, 0.0]];
const QUAD_UV: [[f32; 2]; 8] = [[-1.0, 2.0], [1.0, 2.0], [-1.0, 1.0], [1.0, 1.0], [-1.0, -1.0], [1.0, -1.0], [-1.0, -2.0], [1.0, -2.0]];
const QUAD_INDEX: [u32; 18] = [0, 2, 1, 2, 3, 1, 2, 4, 3, 4, 5, 3, 4, 6, 5, 6, 7, 5];

pub fn fat_line(points: &[t::V3]) -> FatLine {
	let geometry = Geometry {
		kind: "LineGeometry",
		position: QUAD.to_vec(),
		uv: QUAD_UV.to_vec(),
		extra: vec!["instanceDistanceEnd", "instanceDistanceStart", "instanceEnd", "instanceStart"],
		index: Some(QUAD_INDEX.to_vec()),
		..Default::default()
	};
	let segments = points.windows(2).map(|w| [w[0], w[1]]).collect();
	FatLine { geometry, segments }
}

/// What one graph node is, beside the graph: a fat line's segments (its mesh and its bounding box are those).
#[derive(Default)]
pub struct Extras {
	pub fat: Vec<(usize, Vec<[t::V3; 2]>)>,
}

fn f32r(x: f64) -> f64 {
	x as f32 as f64
}

/// Every drawable node of `graph` (three.js traverse order, shown nodes only) as a slot's answer.
pub fn build(graph: &Graph, extras: &Extras, resolution: [f32; 2]) -> Built {
	let mut out = Built::default();
	let mut mesh_of: Vec<Option<u32>> = vec![None; graph.geometries.len()];
	for id in graph.traverse() {
		let node = &graph.nodes[id];
		let Draws::Item { kind, geometry, materials } = &node.draws else { continue };
		if !graph.shown(id) {
			continue;
		}
		let world = graph.world(id);
		let g = &graph.geometries[*geometry];
		let fat = extras.fat.iter().find(|(n, _)| *n == id).map(|(_, s)| s);
		let mesh = match (fat, mesh_of[*geometry]) {
			(Some(segments), _) => {
				let positions: Vec<f::Vec3> = segments.iter().flat_map(|s| s.iter().map(|p| [p[0] as f32, p[1] as f32, p[2] as f32])).collect();
				out.fragment.meshes.push(f::Mesh { positions, topology: Some(f::Topology::Lines), ..Default::default() });
				(out.fragment.meshes.len() - 1) as u32
			}
			(None, Some(m)) => m,
			(None, None) => {
				let topology = match *kind {
					"LineSegments" => f::Topology::Lines,
					"Line" => f::Topology::LineStrip,
					"Points" => f::Topology::Points,
					_ => f::Topology::Triangles,
				};
				out.fragment.meshes.push(g.mesh(topology));
				let m = (out.fragment.meshes.len() - 1) as u32;
				mesh_of[*geometry] = Some(m);
				m
			}
		};
		let mats: Vec<f::MaterialId> = materials
			.iter()
			.map(|m| {
				out.fragment.materials.push(gpu_material(m, resolution));
				f::MaterialId((out.fragment.materials.len() - 1) as u32)
			})
			.collect();
		out.fragment.items.push(f::Item {
			mesh: f::MeshId(mesh),
			transform: world.map(|v| v as f32),
			materials: mats,
			pick: f::PickId(0),
			pick_sub: 0,
			visible: true,
			cast_shadow: node.cast_shadow,
			receive_shadow: node.receive_shadow,
			outline: false,
			render_order: node.render_order,
			layer: f::Layer::ViewOnly,
		});
		let mut geometry = g.summary();
		if let Some(segments) = fat {
			// LineSegmentsGeometry.computeBoundingBox: over instanceStart / instanceEnd (Float32)
			let mut lo = [f64::INFINITY; 3];
			let mut hi = [f64::NEG_INFINITY; 3];
			for s in segments {
				for q in s {
					for k in 0..3 {
						lo[k] = lo[k].min(f32r(q[k]));
						hi[k] = hi[k].max(f32r(q[k]));
					}
				}
			}
			geometry.set("box", Value::Arr([lo, hi].concat().into_iter().map(Value::Num).collect()));
		}
		out.items.push(Value::obj(vec![
			("kind", Value::str(*kind)),
			("name", Value::str(node.name.clone())),
			("layers", Value::Num(node.layers as f64)),
			("owner", graph.owner(id, &OWNER_KEYS)),
			("world", Value::Arr(world.iter().map(|v| Value::Num(*v)).collect())),
			("geometry", geometry),
			("materials", Value::Arr(materials.iter().map(material_summary).collect())),
			("castShadow", Value::Bool(node.cast_shadow)),
			("receiveShadow", Value::Bool(node.receive_shadow)),
			("renderOrder", Value::Num(node.render_order as f64)),
			("instances", Value::Null),
		]));
	}
	out
}

/// The canvas drawing buffer as the fat lines' `resolution` (LineMaterial).
pub fn resolution_of(setup: &crate::types::Setup) -> [f32; 2] {
	[setup.buffer[0] as f32, setup.buffer[1] as f32]
}
