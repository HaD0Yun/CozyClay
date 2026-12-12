//! Port of `src/proxy-figure-shape.js` (28 lines at 251d40bb), lane screen-scene: the box person's box per posture.

/// JS `BOX_WIDTH`, `BOX_DEPTH`, `BOX_HEIGHT`, `BOX_SIT_HEIGHT`.
pub const BOX_WIDTH: f64 = 0.5;
pub const BOX_DEPTH: f64 = 0.22;
pub const BOX_HEIGHT: f64 = 1.7;
pub const BOX_SIT_HEIGHT: f64 = 0.9;

/// JS `boxPersonBox(posture)`: (min, max) in the figure's own frame, metres at scale 1.
pub fn box_person_box(posture: &str) -> ([f64; 3], [f64; 3]) {
	let (w, d) = (BOX_WIDTH / 2.0, BOX_DEPTH / 2.0);
	if posture == "lie" {
		return ([-w, 0.0, 0.0], [w, BOX_DEPTH, BOX_HEIGHT]);
	}
	([-w, 0.0, -d], [w, if posture == "sit" { BOX_SIT_HEIGHT } else { BOX_HEIGHT }, d])
}

/// JS `proxyHipLift(posture)`.
pub fn proxy_hip_lift(posture: &str) -> f64 {
	if posture == "sit" {
		0.0
	} else if posture == "lie" {
		BOX_DEPTH / 2.0
	} else {
		BOX_HEIGHT - BOX_SIT_HEIGHT
	}
}
