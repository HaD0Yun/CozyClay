//! `src/sculpt-thumb.js` (72 lines). Lane shapes-surface.
//! The sculpt card's camera fit; the picture itself is drawn by the picture group's renderer from a draw list
//! (PORT-shapes.md, "Interface needs").

use crate::detail::js_hypot;
use crate::scatter::js_max;

/// `THUMB_YAW`, `THUMB_ELEVATION`, `THUMB_FOV`: the card's view (front three-quarter).
pub const THUMB_YAW: f64 = 35.0;
pub const THUMB_ELEVATION: f64 = 15.0;
pub const THUMB_FOV: f64 = 30.0;

/// `sculptThumbCamera(box, { yaw, elevation, fov })`: `{ position, target, fov, near, far }`.
#[derive(Clone, Debug, PartialEq)]
pub struct ThumbCamera {
	pub position: [f64; 3],
	pub target: [f64; 3],
	pub fov: f64,
	pub near: f64,
	pub far: f64,
}

/// `MathUtils.degToRad`: `degrees * DEG2RAD` with `DEG2RAD = Math.PI / 180`.
fn deg_to_rad(degrees: f64) -> f64 {
	degrees * (std::f64::consts::PI / 180.0)
}

pub fn sculpt_thumb_camera(bounds: Option<([f64; 3], [f64; 3])>, yaw: f64, elevation: f64, fov: f64) -> ThumbCamera {
	let (min, max) = bounds.unwrap_or(([0.0; 3], [0.0; 3]));
	let target = [0, 1, 2].map(|axis| (min[axis] + max[axis]) / 2.0);
	let radius = js_max(&[0.05, js_hypot(&[max[0] - min[0], max[1] - min[1], max[2] - min[2]]) / 2.0]);
	let distance = (radius / cc_doc::math::sin(deg_to_rad(fov) / 2.0)) * 1.08;
	let (y, e) = (deg_to_rad(yaw), deg_to_rad(elevation));
	let position = [
		target[0] + distance * cc_doc::math::sin(y) * cc_doc::math::cos(e),
		target[1] + distance * cc_doc::math::sin(e),
		target[2] + distance * cc_doc::math::cos(y) * cc_doc::math::cos(e),
	];
	ThumbCamera { position, target, fov, near: js_max(&[0.01, distance - radius * 2.0]), far: distance + radius * 2.0 }
}
