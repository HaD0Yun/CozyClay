//! three.js r187 `src/geometries/ExtrudeGeometry.js` (910 lines) with the parts of `Shape`, `Path`, `CurvePath`,
//! `LineCurve` and `ShapeUtils` the frame shape and the extrude caps use. Lane shapes-solids.

use crate::buffer::Geometry;

/// A shape outline with holes, as straight segments (what `moveTo`/`lineTo`/`closePath` build).
#[derive(Clone, Debug, Default)]
pub struct Shape {
	pub outline: Vec<[f64; 2]>,
	pub holes: Vec<Vec<[f64; 2]>>,
}

/// `new ExtrudeGeometry(shape, { depth, bevelEnabled: false, steps })`.
pub fn extrude_geometry(_shape: &Shape, _depth: f64, _steps: usize) -> Geometry {
	todo!("shapes-solids: three ExtrudeGeometry")
}

/// `ShapeUtils.triangulateShape(contour, holes)`: triangles as index triples over the contour then the holes.
pub fn triangulate_shape(_contour: &[[f64; 2]], _holes: &[Vec<[f64; 2]>]) -> Vec<[usize; 3]> {
	todo!("shapes-solids: three ShapeUtils.triangulateShape")
}
