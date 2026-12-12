//! Figure look: box.js.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/lowvis/looks/box.js 34`: one rigid clay box per body segment, a dark knuckle at every limb joint, a dark visor
//!   and a nose on the face, dark toe caps.
//!
//! Measured by: through looks (module cases looks.jsonl).
use crate::look_parts::{accent_color, attach, clay_material, create_joint_rig, knuckles, loose, parts, rest_of, span};
use crate::looks::{box_geometry, Graph, Kind, Look, Poser, Rgb};

const GAP: f64 = 0.012;

/// `box({ tint })`
pub fn build(tint: Rgb) -> Look {
	let mut g = Graph::default();
	let (root, joints) = create_joint_rig(&mut g);
	let clay = g.material(clay_material(tint));
	let dark = g.material(clay_material(accent_color(tint, 0.42)));
	let mesh = |g: &mut Graph, size: [f64; 3], material: usize| {
		let geo = g.geometry(box_geometry(size[0], size[1], size[2]));
		loose(g, Kind::Mesh, geo, material)
	};
	for part in parts() {
		if let (Some(from), Some(to)) = (part.from, part.to) {
			let s = span(from, to);
			let m = mesh(&mut g, [part.w, s.length - GAP * 2.0, part.d], clay);
			g.nodes[m].quaternion = s.quaternion;
			attach(&mut g, &joints, &part.joint, m, s.centre);
			continue;
		}
		let m = mesh(&mut g, part.size, clay);
		attach(&mut g, &joints, &part.joint, m, part.centre);
		let ([cx, cy, cz], [w, h, d]) = (part.centre, part.size);
		if part.head {
			let v = mesh(&mut g, [w * 0.86, h * 0.2, 0.012], dark);
			attach(&mut g, &joints, &part.joint, v, [cx, cy + h * 0.16, cz + d / 2.0 + 0.004]);
			let n = mesh(&mut g, [0.04, 0.06, 0.045], clay);
			attach(&mut g, &joints, &part.joint, n, [cx, cy - h * 0.05, cz + d / 2.0 + 0.02]);
		}
		if part.foot {
			let t = mesh(&mut g, [w + 0.004, h + 0.004, 0.075], dark);
			attach(&mut g, &joints, &part.joint, t, [cx, cy, cz + d / 2.0 - 0.0355]);
		}
	}
	for (joint, size) in knuckles() {
		let k = mesh(&mut g, [size, size, size], dark);
		attach(&mut g, &joints, &joint, k, rest_of(&joint));
	}
	Look { graph: g, root, poser: Poser::Joints { joints, hands: None } }
}

/// The module against the JS original's records: measured through looks (looks.jsonl, the box cases).
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	crate::looks::check(inputs).into_iter().filter(|r| r.case.contains(" box ")).collect()
}
