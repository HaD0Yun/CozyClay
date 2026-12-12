//! `src/sculpt-scatter-shape.js` (58 lines). Lane shapes-recipe.
//! The scatter shape's reader: item, count, spread, seed.

use crate::recipe_read::{read_choice, read_integer, read_seed, size_of, RecipeError};
use crate::shapes::ShapeSpec;
use crate::Json;
use std::f64::consts::PI;

/// `SCATTER_ITEMS`.
pub const SCATTER_ITEMS: [&str; 6] = ["blade", "tuft", "flower", "leaf", "pebble", "twig"];
const SCATTER_SPREADS: [&str; 2] = ["ground", "shell"];
const SCATTER_MAX_COUNT: f64 = 4000.0;

/// Ground: the box the items fill. Shell: the ellipsoid they cover, as rings.
fn scatter_samples(part: &Json) -> Vec<Vec<[f64; 3]>> {
	let [sx, sy, sz] = size_of(part).map(|v| v / 2.0);
	let mut points = Vec::new();
	if part.get("spread").and_then(Json::as_str) == Some("ground") {
		for x in [-sx, sx] {
			for y in [-sy, sy] {
				for z in [-sz, sz] {
					points.push([x, y, z]);
				}
			}
		}
		return vec![points];
	}
	for i in 0..=16 {
		let polar = (i as f64 / 16.0) * PI;
		for j in 0..24 {
			let t = (j as f64 / 24.0) * 2.0 * PI;
			points.push([cc_doc::math::sin(polar) * cc_doc::math::cos(t) * sx, cc_doc::math::cos(polar) * sy, cc_doc::math::sin(polar) * cc_doc::math::sin(t) * sz]);
		}
	}
	vec![points]
}

fn scatter_read(raw: &Json, part: &mut Json, at: &str, _notes: &mut Vec<String>) -> Result<(), RecipeError> {
	let item = read_choice(raw.get("item"), &format!("{at}.item"), None, &SCATTER_ITEMS)?;
	part.set("item", Json::str(item));
	let count = read_integer(raw.get("count"), &format!("{at}.count"), None, 1.0, SCATTER_MAX_COUNT)?;
	part.set("count", Json::Num(count));
	let seed = read_seed(raw.get("seed"), &format!("{at}.seed"))?;
	part.set("seed", seed);
	let spread = read_choice(raw.get("spread"), &format!("{at}.spread"), Some("ground"), &SCATTER_SPREADS)?;
	part.set("spread", Json::str(spread));
	Ok(())
}

/// `SCATTER_SHAPE`.
pub const SCATTER_SHAPE: ShapeSpec = ShapeSpec { keys: &["item", "count", "seed", "spread"], read: scatter_read, mirror: None, samples: scatter_samples, hole: None };
