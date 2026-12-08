//! `src/sculpt-detail.js` (207 lines). Lane shapes-surface.
//! Surface detail: welded, subdivided, pushed out along the normals by seeded billowed fBm (noise.rs).

use crate::buffer::Geometry;
use crate::Json;

/// `applySculptDetail(geometry, part)`: the geometry untouched without detail, else the detailed non-indexed
/// geometry with creased normals. Shared boundary: `part_geometry::sculpt_part_geometry` (lane shapes-solids).
pub fn apply_sculpt_detail(geometry: Geometry, part: &Json) -> Geometry {
	let amount = part.path(&["detail", "amount"]).and_then(Json::as_f64).unwrap_or(0.0);
	if !(amount > 0.0) {
		return geometry;
	}
	todo!("shapes-surface: sculpt-detail.js applySculptDetail")
}
