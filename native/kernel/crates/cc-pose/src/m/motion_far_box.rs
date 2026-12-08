//! Port of `src/motion/far-box.js` (17 lines at 7ce50923), lane pose-collide: the quick test detectPenetrations
//! (fix-collisions.js) runs before its search of a capsule against a box blocker. Not reached by the recorded runs:
//! checked through detectPenetrations and by the unit tests below, written from the JS.
#![allow(clippy::all)]
use crate::trace::{self};
use crate::types::*;
use cc_doc::math;

/// Metres: a pair is skipped only when it is clearly past the gap, never when rounding could bring it to it.
const MARGIN: f64 = 1e-6;

/// The distance from `point` to the segment p-q (`Math.hypot` through the workspace's one math path).
fn segment_point_distance(p: V3, q: V3, point: V3) -> f64 {
	let (dx, dy, dz) = (q[0] - p[0], q[1] - p[1], q[2] - p[2]);
	let length = dx * dx + dy * dy + dz * dz;
	let t = if length > 0.0 {
		let x = ((point[0] - p[0]) * dx + (point[1] - p[1]) * dy + (point[2] - p[2]) * dz) / length;
		crate::m::motion_fix_collisions::jmax(0.0, crate::m::motion_fix_collisions::jmin(1.0, x))
	} else {
		0.0
	};
	math::hypot3(p[0] + t * dx - point[0], p[1] + t * dy - point[1], p[2] + t * dz - point[2])
}

/// `farFromBox(capsule, center, reach, gap)`: true when the capsule's axis `a`-`b` stays further than `gap` (>= 0)
/// from the surface of every box whose points all lie within `reach` of `center`.
pub fn far_from_box(a: V3, b: V3, center: V3, reach: f64, gap: f64) -> bool {
	segment_point_distance(a, b, center) - reach > gap + MARGIN
}

/// The trace adapters: farFromBox was not reached by the runs (no samples).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[];

#[cfg(test)]
mod tests {
	use super::*;

	/// Cases computed by the JS original (far-box.js run in Node on these inputs; the lane's notes keep the script).
	#[test]
	fn far_from_box_as_the_js() {
		// (a, b, center, reach, gap, JS answer)
		let cases: &[(V3, V3, V3, f64, f64, bool)] = &[
			([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.5, 2.0, 0.0], 1.0, 0.5, true),
			([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.5, 2.0, 0.0], 1.0, 1.0, false),
			([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.5, 2.0, 0.0], 1.0, 1.0 - 2e-6, true),
			([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [3.0, 4.0, 0.0], 1.0, 3.0, true),
			([0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [3.0, 4.0, 0.0], 1.0, 4.0, false),
			([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [-2.0, 0.0, 0.0], 0.5, 1.0, true),
			([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [3.0, 0.0, 0.0], 0.5, 1.6, false),
			([0.2, 1.0, -0.3], [0.5, 0.4, 0.1], [0.4, 0.6, 0.0], 0.3, 0.0, false),
		];
		for (i, (a, b, c, reach, gap, want)) in cases.iter().enumerate() {
			assert_eq!(far_from_box(*a, *b, *c, *reach, *gap), *want, "case {i}");
		}
	}
}
