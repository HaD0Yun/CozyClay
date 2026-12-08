//! `src/sculpt-scatter-items.js` (183 lines). Lane shapes-surface.
//! The six scatter items (blade, tuft, flower, leaf, pebble, twig) as geometries, their outline points and fit.

use crate::buffer::{Box3, Geometry};

/// `scatterItem(name)`: `{ geometry, points, stand, tilt, cover }` (cached in the JS; built anew here is the same).
#[derive(Clone, Debug)]
pub struct ScatterItem {
	pub geometry: Geometry,
	pub bounding_box: Box3,
	pub points: Vec<f64>,
	pub stand: bool,
	pub tilt: f64,
	pub cover: f64,
}

pub fn scatter_item(_name: &str) -> ScatterItem {
	todo!("shapes-surface: sculpt-scatter-items.js scatterItem")
}
