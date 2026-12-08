//! three.js r187 `examples/jsm/geometries/LoftGeometry.js` (355 lines). Lane shapes-cut.

use crate::buffer::Geometry;

/// `new LoftGeometry(sections, { capStart: true, capEnd: true })`; `None` where the JS refuses (fewer than two
/// sections: it prints an error and builds nothing).
pub fn loft_geometry(_sections: &[Vec<[f64; 3]>]) -> Option<Geometry> {
	todo!("shapes-cut: three LoftGeometry")
}
