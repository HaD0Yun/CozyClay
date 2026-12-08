//! `src/sculpt-thumb.js` (72 lines). Lane shapes-surface.
//! The sculpt card's camera fit; the picture itself is drawn by the picture group's renderer from a draw list
//! (PORT-shapes.md, "Interface needs").

/// `sculptThumbCamera(box, { yaw, elevation, fov })`: `{ position, target, fov, near, far }`.
#[derive(Clone, Debug, PartialEq)]
pub struct ThumbCamera {
	pub position: [f64; 3],
	pub target: [f64; 3],
	pub fov: f64,
	pub near: f64,
	pub far: f64,
}

pub fn sculpt_thumb_camera(_bounds: Option<([f64; 3], [f64; 3])>, _yaw: f64, _elevation: f64, _fov: f64) -> ThumbCamera {
	todo!("shapes-surface: sculpt-thumb.js sculptThumbCamera")
}
