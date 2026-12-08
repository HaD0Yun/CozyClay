//! `src/sculpt-surface-fields.js` (65 lines). Lane shapes-recipe.
//! The `detail` and `gradient` fields any part may carry.

use crate::recipe_read::{js_keys, read_choice, read_hex_color, read_seed, read_unit, stringify, RecipeError};
use crate::Json;

/// `DETAIL_RELIEF`: the bump height per unit of detail amount, as a fraction of the part's smallest half size.
pub const DETAIL_RELIEF: f64 = 0.35;
const DETAIL_SCALE: (f64, f64, f64) = (4.0, 1.0, 12.0);
const GRADIENT_AXES: [&str; 3] = ["y", "x", "z"];

fn read_fields<'a>(value: Option<&'a Json>, path: &str, keys: &[&str]) -> Result<&'a Json, RecipeError> {
	let Some(value @ Json::Obj(_)) = value else {
		return Err(RecipeError::new(path, format!("must be an object {{ {} }}, got {}", keys.join(", "), stringify(value))));
	};
	for key in js_keys(value) {
		if !keys.contains(&key) {
			return Err(RecipeError::new(format!("{path}.{key}"), format!("unknown key (allowed: {})", keys.join(", "))));
		}
	}
	Ok(value)
}

/// `DETAIL_FIELD.read`.
pub fn read_detail(raw: &Json, part: &mut Json, at: &str) -> Result<(), RecipeError> {
	let at = format!("{at}.detail");
	if part.get("shape").and_then(Json::as_str) == Some("scatter") {
		return Err(RecipeError::new(at, "does not apply to a scatter: its items are already small; lump the part under it instead"));
	}
	let detail = read_fields(raw.get("detail"), &at, &["amount", "scale", "seed"])?;
	if detail.get("amount").is_none() {
		return Err(RecipeError::new(format!("{at}.amount"), "is required: the bump height from 0 (smooth) to 1 (very lumpy)"));
	}
	let amount = read_unit(detail.get("amount"), &format!("{at}.amount"), 0.0, 0.0, 1.0)?;
	let scale = read_unit(detail.get("scale"), &format!("{at}.scale"), DETAIL_SCALE.0, DETAIL_SCALE.1, DETAIL_SCALE.2)?;
	let seed = read_seed(detail.get("seed"), &format!("{at}.seed"))?;
	part.set("detail", Json::obj(vec![("amount", Json::Num(amount)), ("scale", Json::Num(scale)), ("seed", seed)]));
	Ok(())
}

/// `GRADIENT_FIELD.read`.
pub fn read_gradient(raw: &Json, part: &mut Json, at: &str) -> Result<(), RecipeError> {
	let at = format!("{at}.gradient");
	let gradient = read_fields(raw.get("gradient"), &at, &["color", "axis", "from", "to"])?;
	if gradient.get("color").is_none() {
		return Err(RecipeError::new(format!("{at}.color"), "is required: the #rrggbb colour the part blends into"));
	}
	let color = read_hex_color(gradient.get("color"), &format!("{at}.color"))?;
	let axis = read_choice(gradient.get("axis"), &format!("{at}.axis"), Some("y"), &GRADIENT_AXES)?;
	let from = read_unit(gradient.get("from"), &format!("{at}.from"), 0.0, 0.0, 1.0)?;
	let to = read_unit(gradient.get("to"), &format!("{at}.to"), 1.0, 0.0, 1.0)?;
	part.set("gradient", Json::obj(vec![("color", Json::str(color)), ("axis", Json::str(axis)), ("from", Json::Num(from)), ("to", Json::Num(to))]));
	Ok(())
}
