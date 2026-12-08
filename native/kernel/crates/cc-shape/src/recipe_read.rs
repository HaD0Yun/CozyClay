//! `src/sculpt-recipe-read.js` (89 lines). Lane shapes-recipe.
//! The readers every recipe field goes through, and the refusal they throw.

use crate::Json;

/// `RecipeError`: a refusal with the recipe path it names. `by_position`, `example` and `part_index` are the
/// fields the JS attaches with `Object.assign` (byPosition, the shape example, partIndex).
#[derive(Clone, Debug, PartialEq)]
pub struct RecipeError {
	pub path: String,
	pub message: String,
	pub by_position: bool,
	pub example: Option<String>,
	pub part_index: Option<usize>,
}

/// `tidy(value)`: a number rounded the way the recipe stores it.
pub fn tidy(_value: f64) -> f64 {
	todo!("shapes-recipe: sculpt-recipe-read.js tidy")
}

/// `isFiniteNumber(value)`.
pub fn is_finite_number(value: &Json) -> bool {
	value.as_finite().is_some()
}

/// `forgiveSculptPart(raw)`: the part with the spellings the reader forgives put right.
pub fn forgive_sculpt_part(_raw: &Json) -> Json {
	todo!("shapes-recipe: sculpt-recipe-read.js forgiveSculptPart")
}
