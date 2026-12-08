//! `src/sculpt-cutters.js` (48 lines). Lane shapes-recipe.
//! The `op` field (union, subtract, intersect) and its checks.

use crate::Json;

/// `cutsAway(part)`: a subtract or intersect part.
pub fn cuts_away(part: &Json) -> bool {
	matches!(part.get("op").and_then(Json::as_str), Some("subtract") | Some("intersect"))
}
