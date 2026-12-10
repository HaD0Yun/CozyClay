//! qa/foot-checks.js: COLLIDE for the feet: the foot's skin against the scene bodies, as "foot_<k> x <id>". The probes
//! are points on the fitted skin of the foot and toe bones (body.js grids: the cells within half a step of the skin,
//! one per SPACING m cube, carried by their bone); a rig without a fitted body uses the sole points. A probe the top
//! face is nearest to may sit up to the ground's allowance in it; through a side face the usual allowance holds. A
//! part-wise allow entry ({ part: "foot", object }) sets both.
use super::checks::Sphere;
use super::geometry::{box_normal, sd_box, sole_points};
use super::host::*;
use crate::math as jm;

const UP: V3 = [0.0, 1.0, 0.0];
const TOP: f64 = 0.7;
const SPACING: f64 = 0.025;

/// The JS key of a cell: `q.map(v => Math.floor(v / spacing)).join()`.
pub fn cell_key(q: V3, spacing: f64) -> [i64; 3] {
	[jm::floor(q[0] / spacing) as i64, jm::floor(q[1] / spacing) as i64, jm::floor(q[2] / spacing) as i64]
}

/// Skin points of a foot in its bones' bind frames: [(bone index, local point)] (None for a rig without a fitted body).
fn foot_skin<'a>(sk: &'a Skeleton, side: &str) -> Option<&'a Vec<(usize, V3)>> {
	let body = sk.body.as_ref()?;
	let cell = if side == "Left" { &body.foot_left } else { &body.foot_right };
	Some(cell.get_or_init(|| {
		let mut out = Vec::new();
		let (foot, toe) = (sk.i(&format!("{side}Foot")), sk.i(&format!("{side}ToeBase")));
		for g in &body.grids {
			if Some(g.b) != foot && Some(g.b) != toe {
				continue;
			}
			let [nx, ny, nz] = g.dims;
			let mut seen = std::collections::HashSet::new();
			for i in 0..nx {
				for j in 0..ny {
					for k in 0..nz {
						if (g.data[(i * ny + j) * nz + k] / 1000.0).abs() > body.step / 2.0 {
							continue;
						}
						let q = [g.min[0] + i as f64 * body.step, g.min[1] + j as f64 * body.step, g.min[2] + k as f64 * body.step];
						if seen.insert(cell_key(q, SPACING)) {
							out.push((g.b, q));
						}
					}
				}
			}
		}
		out
	}))
}

/// The foot's collision probes at state s: world points on its skin (the sole points without a fitted body).
pub fn foot_probes(sk: &Skeleton, s: &Pose, side: &str) -> Vec<V3> {
	match foot_skin(sk, side) {
		Some(skin) if !skin.is_empty() => skin.iter().map(|(b, q)| add(s.p[*b], apply(&s.r[*b], *q))).collect(),
		_ => {
			let sp = sole_points(sk, s, side);
			let mid = |a: V3, b: V3| scale(add(a, b), 0.5);
			vec![sp.heel, mid(sp.heel, sp.ball), sp.ball, mid(sp.ball, sp.tip), sp.tip]
		}
	}
}

/// How deep a foot's probes go into a box, through its top and through its sides (-Infinity: not in), each with the
/// probe that goes deepest that way.
#[derive(Clone, Debug)]
pub struct FootDepths {
	pub top: f64,
	pub side: f64,
	pub top_at: Option<V3>,
	pub side_at: Option<V3>,
}

pub fn foot_depths(probes: &[V3], b: &ObjBox) -> FootDepths {
	let mut out = FootDepths { top: f64::NEG_INFINITY, side: f64::NEG_INFINITY, top_at: None, side_at: None };
	for p in probes {
		let d = -sd_box(*p, b);
		if d <= 0.0 {
			continue;
		}
		if dot(box_normal(*p, b), UP) > TOP {
			if d > out.top {
				out.top = d;
				out.top_at = Some(*p);
			}
		} else if d > out.side {
			out.side = d;
			out.side_at = Some(*p);
		}
	}
	out
}

/// Push COLLIDE "foot_<k> x <id>" for each foot in each body at frame f; allowed(part, id) the spec's allow depth or None.
pub fn foot_checks(sk: &Skeleton, s: &Pose, f: i64, spheres: &[Sphere], allow: f64, ground_allow: f64, allowed: &dyn Fn(&str, &str) -> Option<f64>, push: &mut Push) {
	for (side, k) in [("Left", "l"), ("Right", "r")] {
		let probes = foot_probes(sk, s, side);
		let part = format!("foot_{k}");
		for (id, bx, c, rb) in spheres {
			if probes.iter().all(|p| dist(*p, *c) > *rb) {
				continue;
			}
			let d = foot_depths(&probes, bx);
			let own = allowed(&part, id);
			let (side_lim, top_lim) = (own.unwrap_or(allow), own.unwrap_or(ground_allow));
			if d.side > side_lim {
				push("COLLIDE", format!("{part} x {id}"), f, d.side, side_lim);
			} else if d.top > top_lim {
				push("COLLIDE", format!("{part} x {id}"), f, d.top, top_lim);
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::super::geometry::tests::cube;
	use super::*;
	#[test]
	fn depths_by_face() {
		let b = cube([0.0, 0.0, 0.0], [0.5, 0.5, 0.5]);
		let d = foot_depths(&[[0.0, 0.99, 0.0], [0.49, 0.5, 0.0], [3.0, 0.0, 0.0]], &b);
		assert!((d.top - 0.01).abs() < 1e-12);
		assert!((d.side - 0.01).abs() < 1e-12);
		assert_eq!(d.top_at, Some([0.0, 0.99, 0.0]));
		assert_eq!(cell_key([0.026, -0.001, 0.0], 0.025), [1, -1, 0]);
	}
}
