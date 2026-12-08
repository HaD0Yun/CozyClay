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
