//! `src/sculpt-geometry-shapes.js` (250 lines). Lane shapes-solids.
//! lathe, tube and extrude geometry (the `Pieces` builder: welded normals per piece, uv in metres).

use crate::buffer::Geometry;
use crate::Json;

/// `latheGeometry(part)` with the rows `latheRows(part, steps)` gives (`rows` takes the steps).
pub fn lathe_geometry_with(_part: &Json, _rows: &dyn Fn(usize) -> Vec<[f64; 2]>) -> Geometry {
	todo!("shapes-solids: sculpt-geometry-shapes.js latheGeometry")
}

/// `tubeGeometry(part)` with `tubeCentre(part, steps)` and `tubeRadii(part, centre)` given.
pub fn tube_geometry_with(_part: &Json, _centre: &dyn Fn(usize) -> Vec<[f64; 3]>, _radii: &dyn Fn(&[[f64; 3]]) -> Vec<f64>) -> Geometry {
	todo!("shapes-solids: sculpt-geometry-shapes.js tubeGeometry")
}

/// `extrudeGeometry(part)`.
pub fn extrude_geometry(_part: &Json) -> Geometry {
	todo!("shapes-solids: sculpt-geometry-shapes.js extrudeGeometry")
}
