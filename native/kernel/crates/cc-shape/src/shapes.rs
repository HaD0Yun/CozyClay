//! `src/sculpt-shapes.js` (138 lines). Lane shapes-recipe.
//! The shape table: each shape kind's own keys, reader, mirror and silhouette samples (blob, box, cylinder,
//! torus, frame here; lathe, tube, extrude in shapes_curved; loft, convex in shapes_loft_convex; scatter in
//! scatter_shape).

use crate::recipe_read::RecipeError;
use crate::Json;

/// `BLOB_TAPER`: how much a blob's taper narrows an end.
pub const BLOB_TAPER: f64 = 0.6;

/// One entry of `SCULPT_SHAPE_SPECS`: the keys only this shape takes, its reader (`read(raw, part, where, read)`
/// fills `part` or refuses; `read` lines go to `notes`), its mirror, and its samples (local points, in groups that
/// are each hulled by the silhouette compare).
pub struct ShapeSpec {
	pub keys: &'static [&'static str],
	pub read: fn(raw: &Json, part: &mut Json, at: &str, notes: &mut Vec<String>) -> Result<(), RecipeError>,
	pub mirror: Option<fn(copy: &mut Json)>,
	pub samples: fn(part: &Json) -> Vec<Vec<[f64; 3]>>,
}

/// `SCULPT_SHAPE_SPECS` in the JS's key order (the order `SCULPT_SHAPES` lists and refusals name).
pub fn sculpt_shape_specs() -> &'static [(&'static str, ShapeSpec)] {
	todo!("shapes-recipe: sculpt-shapes.js SCULPT_SHAPE_SPECS")
}

/// `SCULPT_SHAPE_SPECS[name]`.
pub fn shape_spec(name: &str) -> Option<&'static ShapeSpec> {
	sculpt_shape_specs().iter().find(|(n, _)| *n == name).map(|(_, s)| s)
}
