//! `src/sculpt-geometry-loft-convex.js` (100 lines). Lane shapes-cut.
//! loft and convex geometry: three.js LoftGeometry and ConvexGeometry skins over the points of lane
//! shapes-recipe, with crease normals and box uvs.

use crate::buffer::Geometry;
use crate::loft_rings::LoftRings;
use crate::Json;

/// `loftGeometry(part)` with `loftRings(part)` given.
pub fn loft_geometry_with(_part: &Json, _rings: &LoftRings) -> Geometry {
	todo!("shapes-cut: sculpt-geometry-loft-convex.js loftGeometry")
}

/// `convexGeometry(part)` with `convexPoints(part)` given.
pub fn convex_geometry_with(_part: &Json, _points: &[[f64; 3]]) -> Geometry {
	todo!("shapes-cut: sculpt-geometry-loft-convex.js convexGeometry")
}
