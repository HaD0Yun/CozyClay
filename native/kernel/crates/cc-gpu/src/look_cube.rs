//! Figure look: cube.js (the launch look).
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/lowvis/looks/cube.js 149`: a cube head on a neck block, three stacked torso boxes, thin straight limbs, the
//!   block look's two hands, wedge feet on dark soles, two bar eyes. CUBE_SHAPE is the figure shaped to the owner's body
//!   and picks (code for one case, ported as it is: rules 1, 2).
//!
//! Measured by: through looks (module cases looks.jsonl); the launch's characters (skin_pose).
use crate::look_block::{fist, mitten, OUT, UP};
use crate::look_parts::{attach, create_joint_rig, loose, rest_of};
use crate::look_solids::convex_geometry;
use crate::looks::{add_scaled, box_geometry, color_style, cross, dot, edges_geometry, normalize, sub, Geometry, Graph, Kind, Look, Mat, MatKind, Poser, V3};
use cc_doc::math as m;

const WHITE: &str = "#f4f4f2";
const NAVY: &str = "#0b1c52";
const INK: &str = "#0a1a50";
const EYE: &str = "#050508";
const ORIGIN: V3 = [0.0; 3];

/// CUBE_SHAPE: the proportions the look draws with (metres at character scale 1).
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

/// cube.js `slab(a, b, sa, sb, side)`: a box from a to b that may taper.
fn slab(a: V3, b: V3, sa: [f64; 2], sb: [f64; 2], side: V3) -> Geometry {
	let axis = normalize(sub(b, a));
	let s = normalize(add_scaled(side, axis, -dot(side, axis)));
	let f = cross(s, axis);
	let ring = |c: V3, [w, d]: [f64; 2]| -> Vec<V3> { [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].iter().map(|[i, j]| add_scaled(add_scaled(c, s, (i * w) / 2.0), f, (j * d) / 2.0)).collect() };
	let mut pts = ring(a, sa);
	pts.extend(ring(b, sb));
	convex_geometry(&pts)
}

/// cube.js `block(centre, size)`
fn block(c: V3, size: V3) -> Geometry {
	let mut g = box_geometry(size[0], size[1], size[2]);
	g.translate(c[0], c[1], c[2]);
	g
}

/// "sole" or "eye" for a dark part.
#[derive(Clone, Copy, PartialEq)]
pub enum Dark {
	No,
	Sole,
	Eye,
}

pub struct CubePart {
	pub joint: String,
	pub geometry: Geometry,
	pub dark: Dark,
	pub hand: Option<(usize, usize)>,
}

/// cube.js `layout(S)`
pub fn layout(s: &CubeShape) -> Vec<CubePart> {
	let mut parts = vec![];
	let mut add = |joint: &str, geometry: Geometry, dark: Dark, hand: Option<(usize, usize)>| parts.push(CubePart { joint: joint.into(), geometry, dark, hand });
	let gap = s.gap;
	let head = s.head;
	let head_y = s.head_bottom + head[1] / 2.0;
	add("Head", block([0.0, head_y, 0.0], head), Dark::No, None);
	let eye_w = 0.08 * head[0];
	let eye_l = 0.36 * head[1];
	let eye_y = head_y + head[1] / 2.0 - 0.4 * head[1];
	let r = eye_w / 2.0;
	let h = eye_l / 2.0 - r;
	let mut bar = crate::text::Shape::new();
	bar.move_to(-r, -h);
	bar.line_to(-r, h);
	bar.absarc(0.0, h, r, m::PI, 0.0, true);
	bar.line_to(r, -h);
	bar.absarc(0.0, -h, r, 0.0, m::PI, true);
	for i in [-1.0, 1.0] {
		let mut g = crate::text::shape_geometry(&bar, 24);
		g.translate(i * 0.29 * head[0], eye_y, head[2] / 2.0 + 0.002);
		add("Head", g, Dark::Eye, None);
	}
	add("Neck", block([0.0, (s.neck[0] + s.neck[1]) / 2.0, -0.03], [0.1, s.neck[1] - s.neck[0], 0.1]), Dark::No, None);
	add("Spine2", block([0.0, 1.375, -0.02], s.chest), Dark::No, None);
	add("Spine", block([0.0, 1.195, 0.0], [0.26, 0.11, 0.17]), Dark::No, None);
	add("Hips", block([0.0, 1.07, 0.01], [0.22, 0.1, 0.16]), Dark::No, None);
	for (si, side) in ["Left", "Right"].iter().enumerate() {
		let k = if si == 0 { 1.0 } else { -1.0 };
		let j = |name: &str| rest_of(&format!("{side}{name}"));
		let joint = |n: &str| format!("{side}{n}");
		let along = |p: V3, d: f64| [p[0] + k * d, p[1], p[2]];
		let (elbow, wrist, knee, ankle) = (j("ForeArm"), j("Hand"), j("Leg"), j("Foot"));
		let arm_top = [k * s.arm_top_x, elbow[1] + s.arm_lift, elbow[2]];
		add(&joint("Arm"), slab(arm_top, along(elbow, -s.elbow_gap), s.upper_arm[0], s.upper_arm[1], UP), Dark::No, None);
		add(&joint("ForeArm"), slab(along(elbow, s.elbow_gap), along(wrist, -s.wrist_gap), s.fore_arm[0], s.fore_arm[1], UP), Dark::No, None);
		let at = move |u: f64, t: f64, z: f64| -> V3 { [wrist[0] + k * u, wrist[1] + t, wrist[2] + z] };
		for g in mitten(&at, s.wrist_gap) {
			add(&joint("Hand"), g, Dark::No, Some((si, 0)));
		}
		for g in fist(&at, s.wrist_gap) {
			add(&joint("Hand"), g, Dark::No, Some((si, 1)));
		}
		let hip_x = j("UpLeg")[0];
		add(&joint("UpLeg"), slab([hip_x, 0.985, 0.0], [hip_x, knee[1] + gap, knee[2]], [0.078, 0.088], [0.084, 0.09], OUT), Dark::No, None);
		add(&joint("Leg"), slab([hip_x, knee[1] - gap, knee[2]], [hip_x, ankle[1] + gap, ankle[2]], [0.08, 0.09], [0.14, 0.125], OUT), Dark::No, None);
		let sole = 0.018;
		let mut pts: Vec<V3> = [-1.0, 1.0].iter().flat_map(|i| [[hip_x + (i * 0.14) / 2.0, sole, -0.085], [hip_x + (i * 0.14) / 2.0, ankle[1] - gap, -0.085]]).collect();
		pts.extend([-1.0, 1.0].iter().flat_map(|i| [[hip_x + (i * 0.122) / 2.0, sole, 0.18], [hip_x + (i * 0.122) / 2.0, sole + 0.026, 0.18]]));
		add(&joint("Foot"), convex_geometry(&pts), Dark::No, None);
		add(&joint("Foot"), block([hip_x, sole / 2.0, 0.047], [0.152, sole, 0.285]), Dark::Sole, None);
	}
	parts
}

/// `cubeSolids()`: the cube look's solids as drawn (parts.js solidsOf).
pub fn cube_solids() -> Vec<crate::look_solids::Solid> {
	let parts: Vec<(String, Geometry)> = layout(&CUBE_SHAPE).into_iter().map(|p| (p.joint, p.geometry)).collect();
	crate::look_solids::solids_of(&parts)
}

/// `cube()`: white whatever the character's tint and colour (the owner's pick).
pub fn build() -> Look {
	let mut g = Graph::default();
	let (root, joints) = create_joint_rig(&mut g);
	let matte = |c: &str| Mat::standard(color_style(c).unwrap(), 0.8, 0.0).offset(1.0, 1.0);
	let body = g.material(matte(WHITE));
	let sole = g.material(matte(NAVY));
	let ink = g.material(Mat::new(MatKind::Line, color_style(INK).unwrap()));
	let eye = g.material(Mat::new(MatKind::Basic, color_style(EYE).unwrap()).offset(-1.0, -4.0));
	let mut hands: [[Vec<usize>; 2]; 2] = Default::default();
	for p in layout(&CUBE_SHAPE) {
		let edges = (p.dark == Dark::No).then(|| edges_geometry(&p.geometry, 12.0));
		let geo = g.geometry(p.geometry);
		let mat = match p.dark {
			Dark::Sole => sole,
			Dark::Eye => eye,
			Dark::No => body,
		};
		let mesh = loose(&mut g, Kind::Mesh, geo, mat);
		attach(&mut g, &joints, &p.joint, mesh, ORIGIN);
		g.nodes[mesh].cast_shadow = p.dark != Dark::Eye;
		let mut objects = vec![mesh];
		if let Some(e) = edges {
			let geo = g.geometry(e);
			let lines = loose(&mut g, Kind::LineSegments, geo, ink);
			attach(&mut g, &joints, &p.joint, lines, ORIGIN);
			g.nodes[lines].cast_shadow = false;
			objects.push(lines);
		}
		if let Some((side, shape)) = p.hand {
			let tag = format!("{}:{}", ["Left", "Right"][side], ["open", "fist"][shape]);
			for &o in &objects {
				g.nodes[o].hand = Some(tag.clone());
			}
			hands[side][shape].extend(objects);
		}
	}
	Look { graph: g, root, poser: Poser::Joints { joints, hands: Some(hands) } }
}

/// The module against the JS original's records: measured through looks (looks.jsonl, the cube cases).
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	crate::looks::check(inputs).into_iter().filter(|r| r.case.contains(" cube ")).collect()
}
