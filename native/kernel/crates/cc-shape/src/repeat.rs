//! `src/sculpt-repeat.js` (119 lines). Lane shapes-recipe.
//! The `repeat` field: its reader and checks, and the copies' matrices in the part's own frame.

use crate::buffer::Mat4;
use crate::Json;

/// `repeatCopies(part)`: one matrix per copy (`[IDENTITY]` without repeat). Shared boundary: lane shapes-surface
/// (repeatSculptGeometry).
pub fn repeat_copies(_part: &Json) -> Vec<Mat4> {
	todo!("shapes-recipe: sculpt-repeat.js repeatCopies")
}

/// `repeatCount(part)`.
pub fn repeat_count(part: &Json) -> f64 {
	part.path(&["repeat", "count"]).and_then(Json::as_f64).unwrap_or(1.0)
}
