//! Figure look: stick.js.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/lowvis/looks/stick.js 57`: bones as thin lines between the clip's joint positions, a dot on every joint, short
//!   lines for the head top, nose, hands and feet.
//!
//! Measured by: through looks (module cases looks.jsonl).
use crate::look_parts::accent_color;
use crate::looks::{add, apply_quat, cylinder_geometry, distance, q_from_unit_vectors, rig17, scale, sphere_geometry, sub, Graph, Kind, Look, Mat, MatKind, Poser, Rgb, JOINT_COUNT, V3};

const LINE_RADIUS: f64 = 0.011;
const DOT_RADIUS: f64 = 0.026;
const NOSE: usize = 1;
const NOSE_ROOT: V3 = [0.0, 0.09, 0.02];

/// The stick look's moving parts: the dots, the bone lines (none for Hips), the rider lines.
#[derive(Debug, Clone)]
pub struct Stick {
	dots: Vec<usize>,
	bones: Vec<Option<usize>>,
	riders: Vec<usize>,
}

/// RIDERS: [joint, offset from the joint at rest].
fn riders() -> Vec<(usize, V3)> {
	let rig = rig17();
	let head = rig.rest_of("Head");
	[("Head", rig.tip("Head")), ("Head", [head[0], head[1] + 0.09, head[2] + 0.15]), ("LeftHand", rig.tip("LeftHand")), ("RightHand", rig.tip("RightHand")), ("LeftFoot", rig.tip("LeftFoot")), ("RightFoot", rig.tip("RightFoot"))]
		.iter()
		.map(|(name, p)| {
			let j = rig.index(name);
			(j, sub(*p, rig.rest[j]))
		})
		.collect()
}

fn stretch(g: &mut Graph, mesh: usize, from: V3, to: V3) {
	let length = distance(from, to);
	g.nodes[mesh].position = scale(add(from, to), 0.5);
	g.nodes[mesh].scale = [1.0, length.max(1e-4), 1.0];
	if length > 1e-6 {
		g.nodes[mesh].quaternion = q_from_unit_vectors([0.0, 1.0, 0.0], scale(sub(to, from), 1.0 / length));
	}
}

impl Stick {
	/// `setPose(pos, quat, frame)`
	pub fn set_pose(&self, g: &mut Graph, pos: &[f64], quat: &[f64], frame: usize) {
		let rig = rig17();
		let (p, qo) = (frame * JOINT_COUNT * 3, frame * JOINT_COUNT * 4);
		let at = |j: usize| [pos[p + j * 3], pos[p + j * 3 + 1], pos[p + j * 3 + 2]];
		for j in 0..JOINT_COUNT {
			g.nodes[self.dots[j]].position = at(j);
			if let Some(b) = self.bones[j] {
				stretch(g, b, at(rig.parent[j] as usize), at(j));
			}
		}
		for (i, (joint, offset)) in riders().into_iter().enumerate() {
			let q = [quat[qo + joint * 4], quat[qo + joint * 4 + 1], quat[qo + joint * 4 + 2], quat[qo + joint * 4 + 3]];
			let mut from = at(joint);
			let to = add(apply_quat(offset, q), from);
			if i == NOSE {
				from = add(from, apply_quat(NOSE_ROOT, q));
			}
			stretch(g, self.riders[i], from, to);
		}
	}
}

/// `stick({ tint })`
pub fn build(tint: Rgb) -> Look {
	let rig = rig17();
	let mut g = Graph::default();
	let root = g.node(Kind::Group, None);
	let line_mat = g.material(Mat::new(MatKind::Basic, accent_color(tint, 0.7)));
	let dot_mat = g.material(Mat::new(MatKind::Basic, accent_color(tint, 0.3)));
	let line_geo = g.geometry(cylinder_geometry(LINE_RADIUS, LINE_RADIUS, 1.0, 8, "CylinderGeometry"));
	let dot_geo = g.geometry(sphere_geometry(DOT_RADIUS, 12, 8));
	let add_mesh = |g: &mut Graph, geo: usize, mat: usize| {
		let m = g.mesh(Kind::Mesh, Some(root), geo, mat);
		g.nodes[m].cast_shadow = true;
		m
	};
	let dots = (0..JOINT_COUNT).map(|_| add_mesh(&mut g, dot_geo, dot_mat)).collect();
	let bones = (0..JOINT_COUNT).map(|j| (rig.parent[j] >= 0).then(|| add_mesh(&mut g, line_geo, line_mat))).collect();
	let riders = riders().iter().map(|_| add_mesh(&mut g, line_geo, line_mat)).collect();
	let stick = Stick { dots, bones, riders };
	let rest: Vec<f64> = rig.rest.iter().flat_map(|p| *p).collect();
	let ident: Vec<f64> = (0..JOINT_COUNT).flat_map(|_| [0.0, 0.0, 0.0, 1.0]).collect();
	stick.set_pose(&mut g, &rest, &ident, 0);
	Look { graph: g, root, poser: Poser::Stick(stick) }
}

/// The module against the JS original's records: measured through looks (looks.jsonl, the stick cases).
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	crate::looks::check(inputs).into_iter().filter(|r| r.case.contains(" stick ")).collect()
}
