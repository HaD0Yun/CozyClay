//! `src/sculpt-recipe.js` (325 lines). Lane shapes-recipe.
//! The recipe schema: normalize (or refuse with the path), patch by edits, expand mirrors and parent chains into
//! object-frame matrices, and the standing box the scene record stores.

use crate::buffer::Mat4;
use crate::Json;

/// `normalizeSculptRecipe(input)`: `{ ok: true, recipe, read? }` or `{ ok: false, error, path, example?, partIndex?,
/// byPosition? }`, keys in the JS's order.
pub fn normalize_sculpt_recipe(_input: &Json) -> Json {
	todo!("shapes-recipe: sculpt-recipe.js normalizeSculptRecipe")
}

/// `patchSculptRecipe(recipe, edits)`: `{ ok: true, recipe, changed, read? }` or a refusal.
pub fn patch_sculpt_recipe(_recipe: &Json, _edits: &Json) -> Json {
	todo!("shapes-recipe: sculpt-recipe.js patchSculptRecipe")
}

/// `expandSculptParts(recipe)`: every drawn part, parents first, each the part object (mirror copies renamed and
/// reflected) with its object-frame `matrix` field (16 numbers, column-major), in the JS's key order.
/// Shared boundary: lanes shapes-surface (group) and shapes-cut (csg) read this list.
pub fn expand_sculpt_parts(_recipe: &Json) -> Vec<Json> {
	todo!("shapes-recipe: sculpt-recipe.js expandSculptParts")
}

/// The `matrix` field of an expanded part.
pub fn part_matrix(part: &Json) -> Mat4 {
	let mut m = [0.0; 16];
	if let Some(values) = part.get("matrix").and_then(Json::as_arr) {
		for (k, v) in values.iter().take(16).enumerate() {
			m[k] = v.as_f64().unwrap_or(f64::NAN);
		}
	}
	m
}

/// `drawnPartBox(part)`: the object-frame box of a drawn part, every repeat copy included (`{ min, max }`).
pub fn drawn_part_box(_part: &Json) -> ([f64; 3], [f64; 3]) {
	todo!("shapes-recipe: sculpt-recipe.js drawnPartBox")
}

/// `sculptBounds(recipe)`: `{ min, max }` over the parts that are not cutters.
pub fn sculpt_bounds(_recipe: &Json) -> Json {
	todo!("shapes-recipe: sculpt-recipe.js sculptBounds")
}

/// `sculptStandingBox(recipe)`: `{ footprint: { width, depth }, height }`.
pub fn sculpt_standing_box(_recipe: &Json) -> Json {
	todo!("shapes-recipe: sculpt-recipe.js sculptStandingBox")
}
