//! Port of `src/floor-raycast.js` (21 lines at 251d40bb), lane screen-handles: where a pointer, seen through a camera,
//! meets the y = 0 floor. The JS is the specification (PORT-screen.md).

use super::three::{Eye, Plane, V3};
use crate::types::{CamState, Rect};

/// `floorPointAt(event, element, camera)`: the floor point under the pointer, or None off the floor (or a rect
/// under 2 px).
pub fn floor_point_at(x: f64, y: f64, rect: &Rect, cam: &CamState) -> Option<V3> {
	if rect[2] < 2.0 || rect[3] < 2.0 {
		return None;
	}
	let ndc = [((x - rect[0]) / rect[2]) * 2.0 - 1.0, -((y - rect[1]) / rect[3]) * 2.0 + 1.0];
	Eye::of(cam).ray(ndc).intersect_plane(&Plane { normal: [0.0, 1.0, 0.0], constant: 0.0 })
}
