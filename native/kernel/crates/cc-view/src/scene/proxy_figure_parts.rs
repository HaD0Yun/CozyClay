//! Port of `src/proxy-figure-parts.js` (44 lines at 251d40bb), lane screen-scene: the box person's mesh and turn.

use super::proxy_figure_shape::box_person_box;
use cc_doc::math;

/// JS `proxyYaw(rot)`: radians.
pub fn proxy_yaw(rot: f64) -> f64 {
	((if rot.is_finite() { rot } else { 0.0 }) * math::PI) / 180.0
}

/// buildProxyFigure's `pose(posture)`: the unit box's scale and position for that posture.
pub fn pose(posture: &str) -> ([f64; 3], [f64; 3]) {
	let (min, max) = box_person_box(posture);
	([max[0] - min[0], max[1] - min[1], max[2] - min[2]], [(max[0] + min[0]) / 2.0, (max[1] + min[1]) / 2.0, (max[2] + min[2]) / 2.0])
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The figure's +z (its front) turned by proxy_yaw(rot) about +y faces (sin rot, cos rot): rot 0 faces +Z, positive
	/// turns toward +X (the JS test verify-proxy-figure-facing.mjs, which read the three.js mesh, gone with the JS).
	#[test]
	fn front_faces_the_saved_turn() {
		for rot in [0.0, 90.0, -90.0, 180.0, -180.0, 30.0] {
			let a = proxy_yaw(rot);
			let front = [math::sin(a), math::cos(a)];
			let want = [math::sin(rot * math::PI / 180.0), math::cos(rot * math::PI / 180.0)];
			assert!((front[0] - want[0]).abs() < 1e-12 && (front[1] - want[1]).abs() < 1e-12, "rot {rot}");
		}
		assert_eq!(proxy_yaw(f64::NAN), 0.0);
	}

	/// pose: the unit box stretched to the posture's box and centred on it.
	#[test]
	fn pose_fills_the_posture_box() {
		for posture in ["stand", "sit", "lie"] {
			let (min, max) = box_person_box(posture);
			let (scale, at) = pose(posture);
			for k in 0..3 {
				assert!((at[k] - scale[k] / 2.0 - min[k]).abs() < 1e-12 && (at[k] + scale[k] / 2.0 - max[k]).abs() < 1e-12);
			}
		}
	}
}
