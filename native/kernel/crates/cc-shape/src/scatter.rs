//! `src/sculpt-scatter.js` (124 lines). Lane shapes-surface.
//! A scatter part as instances of one item: matrices fitted inside the part's size, and their fitted bounds.

use crate::buffer::{Box3, Geometry};
use crate::Json;

/// What `scatterMesh(part, material)` builds: the item's geometry, the instance matrices (16 floats each, as
/// `instanceMatrix.array`) and the bounding box it sets.
#[derive(Clone, Debug)]
pub struct Scatter {
	pub geometry: Geometry,
	pub count: usize,
	pub matrices: Vec<f32>,
	pub bounding_box: Box3,
}

pub fn scatter_mesh(_part: &Json) -> Scatter {
	todo!("shapes-surface: sculpt-scatter.js scatterMesh")
}
