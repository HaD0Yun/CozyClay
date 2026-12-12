//! `src/sculpt-part-fields.js` (29 lines). Lane shapes-recipe.
//! The fields every part may carry (op, detail, gradient, repeat, material, finish), in the order they are read.
//! The material names and finishes come from `src/material-presets.js` (picture group); see PORT-shapes.md,
//! "Interface needs".

use crate::recipe_read::{stringify, RecipeError};
use crate::Json;

/// `MATERIAL_PRESETS` (`Object.keys(MATERIAL_LOOKS)` of `src/material-presets.js`): a copy of the names only.
pub const MATERIAL_PRESETS: [&str; 14] = ["clay", "wood", "straw", "stone", "brick", "concrete", "metal", "glass", "ceramic", "plastic", "rubber", "fabric", "paper", "foliage"];
/// `MATERIAL_FINISHES` (`Object.keys(FINISH_ROUGHNESS)`): a copy of the names only.
pub const MATERIAL_FINISHES: [&str; 3] = ["matte", "satin", "gloss"];
/// The presets whose look has `physical.transmission > 0` (`MATERIAL_LOOKS`): the report's see-through parts.
pub const SEE_THROUGH_PRESETS: [&str; 1] = ["glass"];

/// One entry of `SCULPT_PART_FIELDS`: `read` runs only when `raw[key]` is present.
pub struct PartField {
	pub key: &'static str,
	pub read: fn(raw: &Json, part: &mut Json, at: &str) -> Result<(), RecipeError>,
}

/// `readName(key, names)`: null clears the field.
fn read_name(key: &str, names: &[&str], raw: &Json, part: &mut Json, at: &str) -> Result<(), RecipeError> {
	let value = raw.get(key);
	if value.is_some_and(Json::is_null) {
		return Ok(());
	}
	match value.and_then(Json::as_str) {
		Some(name) if names.contains(&name) => {
			part.set(key, Json::str(name));
			Ok(())
		}
		_ => Err(RecipeError::new(format!("{at}.{key}"), format!("must be one of {}; got {}", names.join(", "), stringify(value)))),
	}
}

fn read_material(raw: &Json, part: &mut Json, at: &str) -> Result<(), RecipeError> {
	read_name("material", &MATERIAL_PRESETS, raw, part, at)
}

fn read_finish(raw: &Json, part: &mut Json, at: &str) -> Result<(), RecipeError> {
	read_name("finish", &MATERIAL_FINISHES, raw, part, at)
}

/// `SCULPT_PART_FIELDS`, in the order they are read.
pub const SCULPT_PART_FIELDS: [PartField; 6] = [
	PartField { key: "material", read: read_material },
	PartField { key: "finish", read: read_finish },
	PartField { key: "detail", read: crate::surface_fields::read_detail },
	PartField { key: "gradient", read: crate::surface_fields::read_gradient },
	PartField { key: "repeat", read: crate::repeat::read_repeat },
	PartField { key: "op", read: crate::cutters::read_op },
];
