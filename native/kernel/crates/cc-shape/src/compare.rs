//! `src/sculpt-compare.js` (348 lines). Lane shapes-recipe.
//! The silhouette of a recipe from a view, and its compare with a reference picture's mask.

use crate::Json;

/// A picture as `referenceMask` reads it: width, height, RGBA bytes.
pub struct Picture<'a> {
	pub width: usize,
	pub height: usize,
	pub data: &'a [u8],
}

/// `sculptViewPolygons(recipe, { yaw, elevation })`: one hull polygon per sample group, in view coordinates.
pub fn sculpt_view_polygons(_recipe: &Json, _yaw: f64, _elevation: f64) -> Vec<Vec<[f64; 2]>> {
	todo!("shapes-recipe: sculpt-compare.js sculptViewPolygons")
}

/// `referenceMask(image, { tolerance, size })`.
pub fn reference_mask(_image: &Picture, _tolerance: f64, _size: usize) -> Json {
	todo!("shapes-recipe: sculpt-compare.js referenceMask")
}

/// `compareSculptToReference(recipe, image, { yaw, elevation })`.
pub fn compare_sculpt_to_reference(_recipe: &Json, _image: &Picture, _yaw: f64, _elevation: f64) -> Json {
	todo!("shapes-recipe: sculpt-compare.js compareSculptToReference")
}

/// `bestViewForReference(recipe, image, { yaws, elevation })`.
pub fn best_view_for_reference(_recipe: &Json, _image: &Picture, _yaws: &[f64], _elevation: f64) -> Json {
	todo!("shapes-recipe: sculpt-compare.js bestViewForReference")
}

/// `measureReferenceOutline(image, { rows })`.
pub fn measure_reference_outline(_image: &Picture, _rows: usize) -> Json {
	todo!("shapes-recipe: sculpt-compare.js measureReferenceOutline")
}
