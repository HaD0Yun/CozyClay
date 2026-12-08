//! `src/sculpt-cutters.js` (48 lines). Lane shapes-recipe.
//! The `op` field (union, subtract, intersect) and its checks.

use crate::recipe_read::{js_to_string, stringify, RecipeError};
use crate::Json;

const SCULPT_OPS: [&str; 3] = ["subtract", "intersect", "union"];

/// `cutsAway(part)`: a subtract or intersect part.
pub fn cuts_away(part: &Json) -> bool {
	matches!(part.get("op").and_then(Json::as_str), Some("subtract") | Some("intersect"))
}

/// `SCULPT_OP_FIELD.read`.
pub fn read_op(raw: &Json, part: &mut Json, at: &str) -> Result<(), RecipeError> {
	let op = raw.get("op").and_then(Json::as_str).filter(|op| SCULPT_OPS.contains(op));
	let Some(op) = op else {
		return Err(RecipeError::new(format!("{at}.op"), format!("must be \"subtract\", \"intersect\" or \"union\", got {}", stringify(raw.get("op")))));
	};
	if part.get("parent").is_none() {
		return Err(RecipeError::new(format!("{at}.op"), "a cutter needs a parent: the part it cuts"));
	}
	part.set("op", Json::str(op));
	Ok(())
}

fn id(part: &Json) -> String {
	js_to_string(part.get("id"))
}

/// `checkSculptCutters(parts)`: refuses any part that names a cutter as its parent.
pub fn check_sculpt_cutters(parts: &[Json]) -> Result<(), RecipeError> {
	// byId: a Map, so a later part with the same id wins (ids are already unique here).
	let by_id = |key: Option<&Json>| -> Option<&Json> {
		let key = key?.as_str()?;
		parts.iter().rev().find(|p| p.get("id").and_then(Json::as_str) == Some(key))
	};
	for part in parts {
		let parent = by_id(part.get("parent"));
		let truthy_op = crate::recipe_read::truthy(part.get("op"));
		if truthy_op && parent.and_then(|p| p.get("shape")).and_then(Json::as_str) == Some("scatter") {
			let parent = parent.unwrap();
			return Err(RecipeError::new(format!("parts[{}].op", id(part)), format!("\"{}\" is a scatter, which is drawn as instances and cannot be cut", id(parent))));
		}
		let Some(parent) = parent.filter(|p| crate::recipe_read::truthy(p.get("op"))) else { continue };
		let message = if truthy_op {
			format!("\"{}\" is a cutter, and a cutter only cuts drawn parts; give this one parent \"{}\" so both cut it", id(parent), js_to_string(parent.get("parent")))
		} else {
			format!("\"{}\" is a cutter (op), which is not drawn and cannot carry parts; use parent \"{}\" instead", id(parent), js_to_string(parent.get("parent")))
		};
		return Err(RecipeError::new(format!("parts[{}].parent", id(part)), message));
	}
	Ok(())
}
