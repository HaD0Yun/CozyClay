//! Figure look: capsule.js.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/lowvis/looks/capsule.js 47`: the box look's segments as capsules, a sphere head with a nose cone, dark toe caps.
//!
//! Measured by: through looks (module cases looks.jsonl).
use crate::look_parts::{accent_color, attach, clay_material, create_joint_rig, loose, parts, span};
use crate::looks::{capsule_geometry, cylinder_geometry, q_from_euler_xyz, sphere_geometry, Graph, Kind, Look, Poser, Rgb};
use cc_doc::math as m;

/// `capsule(w, length, d, material)`: a capsule along +Y of total length `length`, squashed to w across X, d across Z.
fn capsule(g: &mut Graph, w: f64, length: f64, d: f64, material: usize) -> usize {
	let r = (d / 2.0).min(length / 2.0 - 0.001);
	let geo = g.geometry(capsule_geometry(r, 0.002f64.max(length - r * 2.0), 6, 16));
	let n = loose(g, Kind::Mesh, geo, material);
	g.nodes[n].scale = [w / (r * 2.0), 1.0, d / (r * 2.0)];
	n
}

/// `capsuleLook({ tint })`
pub fn build(tint: Rgb) -> Look {
	let mut g = Graph::default();
	let (root, joints) = create_joint_rig(&mut g);
	let clay = g.material(clay_material(tint));
	let dark = g.material(clay_material(accent_color(tint, 0.42)));
	for part in parts() {
		if let (Some(from), Some(to)) = (part.from, part.to) {
			let s = span(from, to);
			let c = capsule(&mut g, part.w, s.length + part.w.min(part.d) * 0.55, part.d, clay);
			g.nodes[c].quaternion = s.quaternion;
			attach(&mut g, &joints, &part.joint, c, s.centre);
			continue;
		}
		let ([cx, cy, cz], [w, h, d]) = (part.centre, part.size);
		if part.head {
			let geo = g.geometry(sphere_geometry(0.5, 24, 16));
			let head = loose(&mut g, Kind::Mesh, geo, clay);
			g.nodes[head].scale = [w * 1.08, h, d * 1.08];
			attach(&mut g, &joints, &part.joint, head, part.centre);
			let geo = g.geometry(cylinder_geometry(0.0, 0.028, 0.07, 12, "ConeGeometry"));
			let nose = loose(&mut g, Kind::Mesh, geo, dark);
			g.nodes[nose].quaternion = q_from_euler_xyz(m::PI / 2.0, 0.0, 0.0);
			attach(&mut g, &joints, &part.joint, nose, [cx, cy - h * 0.03, cz + d * 0.54 + 0.02]);
		} else if part.foot {
			let foot = capsule(&mut g, w, d, h, clay);
			g.nodes[foot].quaternion = q_from_euler_xyz(m::PI / 2.0, 0.0, 0.0);
			attach(&mut g, &joints, &part.joint, foot, part.centre);
			let geo = g.geometry(sphere_geometry(0.5, 16, 12));
			let cap = loose(&mut g, Kind::Mesh, geo, dark);
			g.nodes[cap].scale = [w + 0.02, h + 0.02, 0.1];
			attach(&mut g, &joints, &part.joint, cap, [cx, cy, cz + d / 2.0 - 0.045]);
		} else {
			let c = capsule(&mut g, w, h + 0.05, d, clay);
			attach(&mut g, &joints, &part.joint, c, part.centre);
		}
	}
	Look { graph: g, root, poser: Poser::Joints { joints, hands: None } }
}

/// The module against the JS original's records: measured through looks (looks.jsonl, the capsule cases).
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	crate::looks::check(inputs).into_iter().filter(|r| r.case.contains(" capsule ")).collect()
}
