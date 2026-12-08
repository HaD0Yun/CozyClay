//! The figure look a rig character is drawn in (skin.jsx draws `LOOKS[FIGURE]`; the measure's page runs
//! COZYCLAY_FIGURE=cube): `src/lowvis/rig17.js` (the 17 joints), `src/lowvis/looks/parts.js` (createJointRig),
//! `src/lowvis/looks/block.js` (loftBox, taperBox, hull, the mitten and the fist) and `src/lowvis/looks/cube.js` (the
//! cube look's layout and parts). Ported as written, numbers and order included: the figure is drawn from its parts
//! in this order.
//!
//! Not ported: the other looks of looks/index.js (block, box, capsule, stick, man, woman, slab): the Studio draws
//! rig characters in the cube look unless launched with another (figure.js DEFAULT_LOOK); a page launched with
//! another look has no Rust figure yet (listed in the handoff).

use super::three_geometry::{self as g, Geometry, Shape};
use super::three_object::{self as t, V3};
use cc_doc::json::{self, Value};
use cc_doc::math;
use std::sync::OnceLock;

pub const RIG17_JSON: &str = include_str!("../../../../../../src/lowvis/rig17.json");

/// rig17.js: JOINTS, INDEX, REST (m), SOURCE_REST_QUAT.
pub struct Rig17 {
	pub joints: Vec<String>,
	pub rest: Vec<V3>,
	pub source_rest_quat: Vec<[f64; 4]>,
}

pub fn rig17() -> &'static Rig17 {
	static RIG: OnceLock<Rig17> = OnceLock::new();
	RIG.get_or_init(|| {
		let v = json::parse(RIG17_JSON).expect("rig17.json");
		let bones = v.get("bones").and_then(Value::as_arr).expect("rig17 bones");
		let nums = |b: &Value, k: &str| -> Vec<f64> { b.get(k).and_then(Value::as_arr).unwrap().iter().map(|x| x.as_f64().unwrap()).collect() };
		Rig17 {
			joints: bones.iter().map(|b| b.get("name").and_then(Value::as_str).unwrap().to_string()).collect(),
			rest: bones.iter().map(|b| { let p = nums(b, "worldPos"); [p[0] * 0.01, p[1] * 0.01, p[2] * 0.01] }).collect(),
			source_rest_quat: bones.iter().map(|b| { let q = nums(b, "worldQuat"); [q[0], q[1], q[2], q[3]] }).collect(),
		}
	})
}

impl Rig17 {
	pub fn index(&self, name: &str) -> usize {
		self.joints.iter().position(|j| j == name).unwrap_or_else(|| panic!("rig17 has no joint {name}"))
	}
	/// parts.js `restOf`.
	pub fn rest_of(&self, name: &str) -> V3 {
		self.rest[self.index(name)]
	}
}

const ORIGIN: V3 = [0.0, 0.0, 0.0];
const UP: V3 = [0.0, 1.0, 0.0];
const OUT: V3 = [1.0, 0.0, 0.0];

// ---------------------------------------------------------------------------------------------------------------
// block.js

/// block.js `loftBox(rings, side, axis)`: flat walls between rectangles, not indexed, flat normals.
pub fn loft_box(rings: &[(V3, [f64; 2])], side: V3, axis: Option<V3>) -> Geometry {
	let a = t::normalize(axis.unwrap_or_else(|| t::sub(rings[rings.len() - 1].0, rings[0].0)));
	let s = t::normalize(t::add_scaled(side, a, -t::dot(side, a)));
	let f = t::cross(s, a);
	let corners: Vec<[V3; 4]> = rings
		.iter()
		.map(|&(c, [w, d])| [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|[i, j]: [f64; 2]| t::add_scaled(t::add_scaled(c, s, (i * w) / 2.0), f, (j * d) / 2.0)))
		.collect();
	let mut position: Vec<f64> = Vec::new();
	let mut quad = |p: V3, q: V3, r: V3, u: V3, inside: V3| {
		let n = t::cross(t::sub(q, p), t::sub(r, p));
		let outward = t::dot(n, t::sub(t::scale(t::add(p, r), 0.5), inside)) >= 0.0;
		let order = if outward { [p, q, r, p, r, u] } else { [p, r, q, p, u, r] };
		for v in order {
			position.extend_from_slice(&v);
		}
	};
	for i in 0..rings.len() - 1 {
		let inside = t::scale(t::add(rings[i].0, rings[i + 1].0), 0.5);
		for k in 0..4 {
			quad(corners[i][k], corners[i][(k + 1) % 4], corners[i + 1][(k + 1) % 4], corners[i + 1][k], inside);
		}
	}
	let c0 = corners[0];
	quad(c0[0], c0[1], c0[2], c0[3], rings[1].0);
	let cl = corners[corners.len() - 1];
	quad(cl[0], cl[1], cl[2], cl[3], rings[rings.len() - 2].0);
	g::buffer_geometry(&position, None).compute_vertex_normals()
}

/// block.js `taperBox(from, to, a, b = a, side = OUT, axis = null)`.
pub fn taper_box(from: V3, to: V3, a: [f64; 2], b: [f64; 2], side: V3) -> Geometry {
	loft_box(&[(from, a), (to, b)], side, None)
}

/// block.js `hull`: ConvexGeometry of the points.
pub fn hull(points: &[V3]) -> Geometry {
	g::convex_geometry(points)
}

const PALM: f64 = 0.019;
const KNUCKLE: f64 = 0.1;
const BREADTH: f64 = 0.043;

/// block.js `mitten(at, start)`: the half-closed hand.
pub fn mitten(at: &dyn Fn(f64, f64, f64) -> V3, start: f64) -> Vec<Geometry> {
	let curl = (55.0 * math::PI) / 180.0;
	let fingers = 0.06;
	let section = |u: f64, tt: f64, du: f64, dt: f64, h: f64, b: f64| -> Vec<V3> {
		let mut out = Vec::new();
		for i in [-1.0, 1.0] {
			for j in [-1.0, 1.0] {
				out.push(at(u + i * h * du, tt + i * h * dt, j * b));
			}
		}
		out
	};
	let knuckle = section(KNUCKLE, 0.0, math::sin(curl / 2.0), math::cos(curl / 2.0), PALM / math::cos(curl / 2.0), BREADTH - 0.001);
	let mut palm = section(start, 0.0, 0.0, 1.0, PALM, BREADTH);
	palm.extend_from_slice(&knuckle);
	let mut fing = knuckle.clone();
	fing.extend(section(KNUCKLE + fingers * math::cos(curl), -fingers * math::sin(curl), math::sin(curl), math::cos(curl), 0.014, 0.036));
	vec![hull(&palm), hull(&fing), taper_box(at(0.045, -0.006, 0.036), at(0.095, -0.022, 0.042), [0.024, 0.024], [0.019, 0.02], UP)]
}

/// block.js `fist(at, start)`: the closed hand.
pub fn fist(at: &dyn Fn(f64, f64, f64) -> V3, start: f64) -> Vec<Geometry> {
	let side = [
		[start, PALM],
		[KNUCKLE, PALM + 0.003],
		[KNUCKLE + 0.008, 0.004],
		[KNUCKLE + 0.004, -0.034],
		[0.084, -0.052],
		[0.048, -0.05],
		[start + 0.008, -0.026],
		[start, -PALM],
	];
	let pts: Vec<V3> = side.iter().flat_map(|&[u, tt]| [at(u, tt, BREADTH), at(u, tt, -BREADTH)]).collect();
	vec![hull(&pts), taper_box(at(0.062, -0.028, 0.046), at(0.094, -0.05, 0.006), [0.022, 0.024], [0.018, 0.02], UP)]
}

// ---------------------------------------------------------------------------------------------------------------
// cube.js

/// cube.js CUBE_SHAPE.
pub struct CubeShape {
	pub head: V3,
	pub head_bottom: f64,
	pub neck: [f64; 2],
	pub chest: V3,
	pub arm_top_x: f64,
	pub arm_lift: f64,
	pub upper_arm: [[f64; 2]; 2],
	pub fore_arm: [[f64; 2]; 2],
	pub elbow_gap: f64,
	pub wrist_gap: f64,
	pub gap: f64,
}

pub const CUBE_SHAPE: CubeShape = CubeShape {
	head: [0.2095, 0.224, 0.2023],
	head_bottom: 1.535,
	neck: [1.48, 1.535],
	chest: [0.28, 0.21, 0.2],
	arm_top_x: 0.152,
	arm_lift: 0.04,
	upper_arm: [[0.07, 0.07], [0.062, 0.064]],
	fore_arm: [[0.058, 0.06], [0.085, 0.082]],
	elbow_gap: 0.01,
	wrist_gap: 0.01,
	gap: 0.018,
};

/// The part's colour role: None the white body, Some("sole"), Some("eye").
pub struct Part {
	pub joint: String,
	pub geometry: Geometry,
	pub dark: Option<&'static str>,
	/// [side, "open" | "fist"]
	pub hand: Option<(String, &'static str)>,
}

/// cube.js `slab(a, b, sa, sb, side)`.
fn slab(a: V3, b: V3, sa: [f64; 2], sb: [f64; 2], side: V3) -> Geometry {
	let axis = t::normalize(t::sub(b, a));
	let s = t::normalize(t::add_scaled(side, axis, -t::dot(side, axis)));
	let f = t::cross(s, axis);
	let ring = |c: V3, [w, d]: [f64; 2]| -> Vec<V3> { [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].iter().map(|&[i, j]: &[f64; 2]| t::add_scaled(t::add_scaled(c, s, (i * w) / 2.0), f, (j * d) / 2.0)).collect() };
	let mut pts = ring(a, sa);
	pts.extend(ring(b, sb));
	g::convex_geometry(&pts)
}

/// cube.js `block(centre, size)`.
fn block(centre: V3, size: V3) -> Geometry {
	g::box_geometry(size[0], size[1], size[2]).translate(centre[0], centre[1], centre[2])
}

/// cube.js `layout(S)`.
pub fn layout(s: &CubeShape) -> Vec<Part> {
	let rig = rig17();
	let mut parts: Vec<Part> = Vec::new();
	let mut add = |joint: &str, geometry: Geometry, dark: Option<&'static str>, hand: Option<(String, &'static str)>| parts.push(Part { joint: joint.to_string(), geometry, dark, hand });
	let gap = s.gap;
	let head = s.head;
	let head_y = s.head_bottom + head[1] / 2.0;
	add("Head", block([0.0, head_y, 0.0], head), None, None);
	let eye_w = 0.08 * head[0];
	let eye_l = 0.36 * head[1];
	let eye_y = head_y + head[1] / 2.0 - 0.4 * head[1];
	let r = eye_w / 2.0;
	let h = eye_l / 2.0 - r;
	let bar = Shape::new().move_to(-r, -h).line_to(-r, h).absarc(0.0, h, r, math::PI, 0.0, true).line_to(r, -h).absarc(0.0, -h, r, 0.0, math::PI, true);
	for i in [-1.0, 1.0] {
		add("Head", g::shape_geometry(&bar, 24).translate(i * 0.29 * head[0], eye_y, head[2] / 2.0 + 0.002), Some("eye"), None);
	}
	add("Neck", block([0.0, (s.neck[0] + s.neck[1]) / 2.0, -0.03], [0.1, s.neck[1] - s.neck[0], 0.1]), None, None);
	add("Spine2", block([0.0, 1.375, -0.02], s.chest), None, None);
	add("Spine", block([0.0, 1.195, 0.0], [0.26, 0.11, 0.17]), None, None);
	add("Hips", block([0.0, 1.07, 0.01], [0.22, 0.1, 0.16]), None, None);
	for side in ["Left", "Right"] {
		let k = if side == "Left" { 1.0 } else { -1.0 };
		let j = |name: &str| rig.rest_of(&format!("{side}{name}"));
		let along = |p: V3, d: f64| [p[0] + k * d, p[1], p[2]];
		let (elbow, wrist, knee, ankle) = (j("ForeArm"), j("Hand"), j("Leg"), j("Foot"));
		let arm_top = [k * s.arm_top_x, elbow[1] + s.arm_lift, elbow[2]];
		add(&format!("{side}Arm"), slab(arm_top, along(elbow, -s.elbow_gap), s.upper_arm[0], s.upper_arm[1], UP), None, None);
		add(&format!("{side}ForeArm"), slab(along(elbow, s.elbow_gap), along(wrist, -s.wrist_gap), s.fore_arm[0], s.fore_arm[1], UP), None, None);
		let at = |u: f64, tt: f64, z: f64| -> V3 { [wrist[0] + k * u, wrist[1] + tt, wrist[2] + z] };
		for geom in mitten(&at, s.wrist_gap) {
			add(&format!("{side}Hand"), geom, None, Some((side.to_string(), "open")));
		}
		for geom in fist(&at, s.wrist_gap) {
			add(&format!("{side}Hand"), geom, None, Some((side.to_string(), "fist")));
		}
		let hip_x = j("UpLeg")[0];
		add(&format!("{side}UpLeg"), slab([hip_x, 0.985, 0.0], [hip_x, knee[1] + gap, knee[2]], [0.078, 0.088], [0.084, 0.09], OUT), None, None);
		add(&format!("{side}Leg"), slab([hip_x, knee[1] - gap, knee[2]], [hip_x, ankle[1] + gap, ankle[2]], [0.08, 0.09], [0.14, 0.125], OUT), None, None);
		let sole = 0.018;
		let mut foot: Vec<V3> = Vec::new();
		for i in [-1.0, 1.0] {
			foot.push([hip_x + (i * 0.14) / 2.0, sole, -0.085]);
			foot.push([hip_x + (i * 0.14) / 2.0, ankle[1] - gap, -0.085]);
		}
		for i in [-1.0, 1.0] {
			foot.push([hip_x + (i * 0.122) / 2.0, sole, 0.18]);
			foot.push([hip_x + (i * 0.122) / 2.0, sole + 0.026, 0.18]);
		}
		add(&format!("{side}Foot"), g::convex_geometry(&foot), None, None);
		add(&format!("{side}Foot"), block([hip_x, sole / 2.0, 0.047], [0.152, sole, 0.285]), Some("sole"), None);
	}
	parts
}

/// One drawn piece of the look under its joint group: a mesh or its edge lines.
pub struct LookItem {
	pub joint: usize,
	pub kind: &'static str,
	/// The mesh's position in its joint group: centre - REST[joint] (parts.js attach).
	pub position: V3,
	pub geometry: Geometry,
	pub material: &'static str,
	pub cast_shadow: bool,
	pub receive_shadow: bool,
	/// [side, shape] of a hand part.
	pub hand: Option<(String, &'static str)>,
}

/// The cube look's object3D as cube() builds it: per joint (createJointRig order) the pieces attached to it, in
/// attach order. Built once (the geometry does not depend on the character).
pub fn cube_items() -> &'static Vec<LookItem> {
	static ITEMS: OnceLock<Vec<LookItem>> = OnceLock::new();
	ITEMS.get_or_init(|| {
		let rig = rig17();
		let mut items: Vec<LookItem> = Vec::new();
		for part in layout(&CUBE_SHAPE) {
			let j = rig.index(&part.joint);
			let rest = rig.rest[j];
			let position = [ORIGIN[0] - rest[0], ORIGIN[1] - rest[1], ORIGIN[2] - rest[2]];
			let material = match part.dark {
				Some("sole") => "sole",
				Some("eye") => "eye",
				_ => "body",
			};
			let edges = if part.dark.is_none() { Some(g::edges_geometry(&part.geometry, 12.0)) } else { None };
			items.push(LookItem { joint: j, kind: "Mesh", position, geometry: part.geometry, material, cast_shadow: part.dark != Some("eye"), receive_shadow: true, hand: part.hand.clone() });
			if let Some(e) = edges {
				items.push(LookItem { joint: j, kind: "LineSegments", position, geometry: e, material: "ink", cast_shadow: false, receive_shadow: true, hand: part.hand.clone() });
			}
		}
		// traverse order: the joint groups in rig order, each with its pieces in attach order
		items.sort_by_key(|item| item.joint);
		items
	})
}

/// cube.js materials as the JS makes them (the picture group's materials replace these).
pub fn cube_material(role: &str) -> super::three_object::Mat {
	use super::three_object::Mat;
	let matte = |c: &str| Mat::new("MeshStandardMaterial", "src/lowvis/looks/cube.js#cube", vec![("color", Value::str(c)), ("roughness", Value::Num(0.8)), ("metalness", Value::Num(0.0)), ("polygonOffset", Value::Bool(true)), ("polygonOffsetFactor", Value::Num(1.0)), ("polygonOffsetUnits", Value::Num(1.0))]);
	match role {
		"sole" => matte("#0b1c52"),
		"eye" => Mat::new("MeshBasicMaterial", "src/lowvis/looks/cube.js#cube", vec![("color", Value::str("#050508")), ("polygonOffset", Value::Bool(true)), ("polygonOffsetFactor", Value::Num(-1.0)), ("polygonOffsetUnits", Value::Num(-4.0))]),
		"ink" => Mat::new("LineBasicMaterial", "src/lowvis/looks/cube.js#cube", vec![("color", Value::str("#0a1a50"))]),
		_ => matte("#f4f4f2"),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::oracle::diff;

	/// The cube look's geometry against three.js's own (tools/geo-ref.mjs in the lane notes), when the file is given.
	#[test]
	fn cube_look_geometry_as_three() {
		let Ok(path) = std::env::var("CC_VIEW_GEO_REF") else { return };
		let r = crate::oracle::read_json(std::path::Path::new(&path));
		let want = r.get("cube").and_then(Value::as_arr).unwrap();
		let items = cube_items();
		assert_eq!(want.len(), items.len(), "piece count");
		let mut differ = 0;
		for (i, (w, got)) in want.iter().zip(items).enumerate() {
			if let Some(d) = diff(w.get("geometry").unwrap(), &got.geometry.summary(), &format!("cube[{i}]"), 1e-5) {
				println!("{d:?}");
				differ += 1;
			}
			// vertex by vertex and index by index: the same triangles in the same order
			let idx = Value::Arr(got.geometry.index.as_ref().map(|ix| ix.iter().map(|&v| Value::Num(v as f64)).collect()).unwrap_or_default());
			let want_idx = w.get("index").cloned().filter(|v| !v.is_null()).unwrap_or(Value::Arr(vec![]));
			let pos = Value::Arr(got.geometry.position.iter().flat_map(|p| p.iter().map(|v| Value::Num(*v as f64))).collect());
			if let Some(d) = diff(&want_idx, &idx, &format!("cube[{i}].index"), 0.0).or_else(|| diff(w.get("positions").unwrap(), &pos, &format!("cube[{i}].positions"), 0.0)) {
				println!("{d:?}");
				differ += 1;
			}
		}
		for (k, gm) in [
			("box", g::box_geometry(0.2095, 0.224, 0.2023).translate(0.0, 1.6, 0.01)),
			("edges", g::edges_geometry(&g::box_geometry(1.04, 0.5, 2.08), 1.0)),
			("sphere", g::sphere_geometry(0.5, 28, 18)),
			("cylinder", g::cylinder_geometry(0.5, 0.5, 1.0, 26, "CylinderGeometry")),
			("cone", g::cone_geometry(0.5, 1.0, 26)),
			("plane", g::plane_geometry(2.0, 2.0)),
			("circle", g::circle_geometry(0.3, 32)),
			("ring", g::ring_geometry(0.3, 0.4, 40, 1)),
			("capsule", g::capsule_geometry(0.35, 0.7, 6, 18)),
		] {
			if let Some(d) = diff(r.get(k).unwrap(), &gm.summary(), k, 1e-5) {
				println!("{d:?}");
				differ += 1;
			}
		}
		assert_eq!(differ, 0);
	}
}
