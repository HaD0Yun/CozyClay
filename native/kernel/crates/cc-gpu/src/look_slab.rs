//! Figure look: slab.js.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/lowvis/looks/slab.js 74`: a whole person as one upright clay box, each frame the bounds of the cube look's
//!   drawn solids in the body's heading frame. `slab-core` (index.js) is the same without the arms, made only for one
//!   comparison video: code for one case, ported as it is (rules 1, 2).
//!
//! Measured by: through looks (module cases looks.jsonl).
use crate::look_parts::clay_material;
use crate::looks::{box_geometry, q_from_euler_xyz, q_rotate, rig17, to_fixed, Graph, Kind, Look, Poser, Rgb, JOINT_COUNT, V3};
use cc_doc::math as m;
use std::sync::OnceLock;

/// CORNERS: per joint, every vertex of the cube look's drawn meshes from the joint at rest, once each (keyed by
/// `toFixed(5)` of each coordinate, the last vertex of a key kept in the first one's place, as a JS Map).
fn corners() -> &'static Vec<Vec<V3>> {
	static CORNERS: OnceLock<Vec<Vec<V3>>> = OnceLock::new();
	CORNERS.get_or_init(|| {
		let rig = rig17();
		let cube = crate::look_cube::build();
		let g = &cube.graph;
		let mut at: Vec<Vec<(String, V3)>> = vec![vec![]; JOINT_COUNT];
		for (j, &group) in g.nodes[cube.root].children.iter().enumerate() {
			for &mesh in &g.nodes[group].children {
				if g.nodes[mesh].kind != Kind::Mesh {
					continue;
				}
				let geo = &g.geometries[g.nodes[mesh].geometry.unwrap()];
				for i in 0..geo.count() {
					let a = geo.point(i);
					let v = [a[0] - rig.rest[j][0], a[1] - rig.rest[j][1], a[2] - rig.rest[j][2]];
					let key = v.iter().map(|x| to_fixed(*x, 5)).collect::<Vec<_>>().join(",");
					match at[j].iter_mut().find(|(k, _)| *k == key) {
						Some(slot) => slot.1 = v,
						None => at[j].push((key, v)),
					}
				}
			}
		}
		at.into_iter().map(|l| l.into_iter().map(|(_, v)| v).collect()).collect()
	})
}

/// `headingOf(quat, q)`: the hips' left-right axis laid on the floor, or their forward axis where it stands upright.
fn heading_of(quat: &[f64], q: usize) -> f64 {
	let h = rig17().index("Hips");
	let hips = [quat[q + h * 4], quat[q + h * 4 + 1], quat[q + h * 4 + 2], quat[q + h * 4 + 3]];
	let left = q_rotate(hips, [1.0, 0.0, 0.0]);
	if crate::looks::js_hypot(&[left[0], left[2]]) > 1e-3 {
		return m::atan2(-left[2], left[0]);
	}
	let front = q_rotate(hips, [0.0, 0.0, 1.0]);
	m::atan2(front[0], front[2])
}

#[derive(Debug, Clone)]
pub struct Slab {
	mesh: usize,
	joints: Vec<usize>,
}

impl Slab {
	/// `setPose(pos, quat, frame)`
	pub fn set_pose(&self, g: &mut Graph, pos: &[f64], quat: &[f64], frame: usize) {
		let at = corners();
		let (p, q) = (frame * JOINT_COUNT * 3, frame * JOINT_COUNT * 4);
		let yaw = heading_of(quat, q);
		let (c, s) = (m::cos(yaw), m::sin(yaw));
		let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
		for &j in &self.joints {
			let r = [quat[q + j * 4], quat[q + j * 4 + 1], quat[q + j * 4 + 2], quat[q + j * 4 + 3]];
			for v in &at[j] {
				let w = q_rotate(r, *v);
				let (x, y, z) = (pos[p + j * 3] + w[0], pos[p + j * 3 + 1] + w[1], pos[p + j * 3 + 2] + w[2]);
				let local = [c * x - s * z, y, s * x + c * z];
				for k in 0..3 {
					if local[k] < lo[k] {
						lo[k] = local[k];
					}
					if local[k] > hi[k] {
						hi[k] = local[k];
					}
				}
			}
		}
		let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
		let n = &mut g.nodes[self.mesh];
		n.scale = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
		n.position = [c * mid[0] + s * mid[2], mid[1], -s * mid[0] + c * mid[2]];
		n.quaternion = q_from_euler_xyz(0.0, yaw, 0.0);
	}
}

/// `slab({ tint, colour, arms })`
pub fn build(tint: Rgb, colour: Option<Rgb>, arms: bool) -> Look {
	let rig = rig17();
	let arm: Vec<usize> = ["Left", "Right"].iter().flat_map(|side| ["Arm", "ForeArm", "Hand"].map(|n| rig.index(&format!("{side}{n}")))).collect();
	let joints = (0..JOINT_COUNT).filter(|j| arms || !arm.contains(j)).collect();
	let mut g = Graph::default();
	let geo = g.geometry(box_geometry(1.0, 1.0, 1.0));
	let mat = g.material(clay_material(colour.unwrap_or(tint)));
	let root = g.node(Kind::Group, None);
	let mesh = g.mesh(Kind::Mesh, Some(root), geo, mat);
	g.nodes[mesh].cast_shadow = true;
	g.nodes[mesh].receive_shadow = true;
	Look { graph: g, root, poser: Poser::Slab(Slab { mesh, joints }) }
}

/// The module against the JS original's records: measured through looks (looks.jsonl, the slab and slab-core cases).
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	crate::looks::check(inputs).into_iter().filter(|r| r.case.contains(" slab")).collect()
}
