//! qa/floor.js: GROUND for the body above the soles (#1113): every part of the skin under the floor (y 0) deeper than
//! the ground's allowance, as "<part> below floor": the palms, the fingers, the arms, the legs, the hips, the torso,
//! the shoulders, the neck and the head. The feet are the soles' (checks.js). The skin is the fitted body's (body.js
//! grids: the cells within half a step of the skin, moved onto it along the grid's gradient, one per SPACING cube,
//! carried by their bone); the fingers have no grid and are their phalanx capsules. A rig without a fitted body is
//! measured on the capsules. visitSkin walks the same skin a third as dense, for what carries the body (support.js)
//! and what a declared support touches (relaxed.js).
use super::body_checks::region_of;
use super::foot_checks::cell_key;
use super::geometry::{capsules_for, finger_capsules, seg_points};
use super::host::*;

const SPACING: f64 = 0.01;
const COARSE: f64 = 0.03;

fn feet(name: &str) -> bool {
	name.contains("Foot") || name.contains("Toe")
}

/// Skin points of every fitted bone but the feet, one per `spacing` cube, in the bones' bind frames: [(bone, local
/// point, part)]; None without a fitted body.
fn body_skin(sk: &Skeleton, coarse: bool) -> Option<&Vec<(usize, V3, String)>> {
	let body = sk.body.as_ref()?;
	let (cell, spacing) = if coarse { (&body.skin_coarse, COARSE) } else { (&body.skin_fine, SPACING) };
	Some(cell.get_or_init(|| {
		let mut out = Vec::new();
		for g in &body.grids {
			if feet(sk.names.get(g.b).map(String::as_str).unwrap_or("")) {
				continue;
			}
			let [nx, ny, nz] = g.dims;
			let step = body.step;
			let at = |i: usize, j: usize, k: usize| g.data[(i * ny + j) * nz + k] / 1000.0;
			let part = region_of(sk, g.b);
			let mut seen = std::collections::HashSet::new();
			for i in 1..nx.saturating_sub(1) {
				for j in 1..ny.saturating_sub(1) {
					for k in 1..nz.saturating_sub(1) {
						let d = at(i, j, k);
						if d.abs() > step / 2.0 {
							continue;
						}
						let grad = [at(i + 1, j, k) - at(i - 1, j, k), at(i, j + 1, k) - at(i, j - 1, k), at(i, j, k + 1) - at(i, j, k - 1)];
						let l = len(grad);
						if l < 1e-9 {
							continue;
						}
						let q = sub([g.min[0] + i as f64 * step, g.min[1] + j as f64 * step, g.min[2] + k as f64 * step], scale(grad, d / l));
						if seen.insert(cell_key(q, spacing)) {
							out.push((g.b, q, part.clone()));
						}
					}
				}
			}
		}
		out
	}))
}

/// The part that drives part p's height: each arm below the elbow its hand (fingers_<k>, hand_<k>, farm_<k>), the rest the body.
fn driver_of(p: &str) -> String {
	for pre in ["fingers_", "hand_", "farm_"] {
		if let Some(k) = p.strip_prefix(pre) {
			if k == "l" || k == "r" {
				return k.to_string();
			}
		}
	}
	"body".into()
}

/// The parts deepest under the floor at state s, one for each arm below the elbow and one for the rest of the body:
/// [(part, depth)] with depth past `allow`.
pub fn floor_parts(sk: &Skeleton, s: &Pose, allow: f64) -> Vec<(String, f64)> {
	let mut worst: Vec<(String, (String, f64))> = Vec::new();
	for (part, d) in floor_depths(sk, s) {
		let k = driver_of(&part);
		if d > allow {
			match worst.iter_mut().find(|(w, _)| *w == k) {
				Some(w) => {
					if !(w.1 .1 >= d) {
						w.1 = (part, d);
					}
				}
				None => worst.push((k, (part, d))),
			}
		}
	}
	worst.into_iter().map(|(_, v)| v).collect()
}

/// Visits the skin of the body but the feet at state s, in world space: visit(part, x, y, z, r) for each point of the
/// fitted skin one per COARSE cube (r 0) and for points on the axis of the fingers' phalanx capsules (a rig without a
/// fitted body: of the joint capsules) with their radius r. keep(part), when given, picks the parts visited. A visit
/// that returns true stops it, and visitSkin returns true.
pub fn visit_skin(sk: &Skeleton, s: &Pose, visit: &mut dyn FnMut(&str, f64, f64, f64, f64) -> bool, keep: Option<&dyn Fn(&str) -> bool>) -> bool {
	let kept = |part: &str| keep.is_none_or(|k| k(part));
	let axis = |part: &str, a: V3, b: V3, r: f64, visit: &mut dyn FnMut(&str, f64, f64, f64, f64) -> bool| kept(part) && seg_points(a, b, 3).iter().any(|p| visit(part, p[0], p[1], p[2], r));
	if let Some(skin) = body_skin(sk, true) {
		for (b, q, part) in skin {
			if !kept(part) {
				continue;
			}
			let (r, p) = (&s.r[*b], s.p[*b]);
			if visit(
				part,
				p[0] + r[0][0] * q[0] + r[0][1] * q[1] + r[0][2] * q[2],
				p[1] + r[1][0] * q[0] + r[1][1] * q[1] + r[1][2] * q[2],
				p[2] + r[2][0] * q[0] + r[2][1] * q[1] + r[2][2] * q[2],
				0.0,
			) {
				return true;
			}
		}
	} else if capsules_for(sk).iter().any(|(part, a, b, r)| axis(part, s.p[sk.ix(a)], s.p[sk.ix(b)], *r, visit)) {
		return true;
	}
	["Left", "Right"].iter().any(|side| finger_capsules(sk, s, side).iter().any(|(part, a, b, r)| axis(part, *a, *b, *r, visit)))
}

/// How deep (m) each part's skin goes under the floor at state s: part -> depth (negative: its lowest point is above
/// it), in the order the parts are first met.
pub fn floor_depths(sk: &Skeleton, s: &Pose) -> Vec<(String, f64)> {
	let mut deep: Vec<(String, f64)> = Vec::new();
	let mut put = |part: &str, d: f64| match deep.iter_mut().find(|(p, _)| p == part) {
		Some(e) => {
			if !(e.1 >= d) {
				e.1 = d;
			}
		}
		None => deep.push((part.to_string(), d)),
	};
	if let Some(skin) = body_skin(sk, false) {
		for (b, q, part) in skin {
			let r = &s.r[*b];
			put(part, -(s.p[*b][1] + r[1][0] * q[0] + r[1][1] * q[1] + r[1][2] * q[2]));
		}
	} else {
		for (part, a, b, r) in capsules_for(sk) {
			put(&part, r - crate::math::min(s.p[sk.ix(&a)][1], s.p[sk.ix(&b)][1]));
		}
	}
	for side in ["Left", "Right"] {
		for (part, a, b, r) in finger_capsules(sk, s, side) {
			put(&part, r - crate::math::min(a[1], b[1]));
		}
	}
	deep
}

/// floorDepths' get(part).
pub fn depth_of(deep: &[(String, f64)], part: &str) -> Option<f64> {
	deep.iter().find(|(p, _)| p == part).map(|(_, d)| *d)
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn drivers() {
		assert_eq!(driver_of("fingers_l"), "l");
		assert_eq!(driver_of("farm_r"), "r");
		assert_eq!(driver_of("uarm_r"), "body");
		assert_eq!(driver_of("hand_x"), "body");
	}
}
