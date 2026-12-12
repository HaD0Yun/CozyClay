//! `src/sculpt-repeat.js` (119 lines). Lane shapes-recipe.
//! The `repeat` field: its reader and checks, and the copies' matrices in the part's own frame.

use crate::buffer::Mat4;
use crate::matrix::{compose_matrix, identity, invert_rigid, multiply, reflect_x};
use crate::noise::{is_mirror_copy, part_seed, Seed, SeededRandom};
use crate::recipe_read::{js_keys, js_to_string, num, read_integer, read_seed, read_unit, read_vector, stringify, vec3, RecipeError};
use crate::Json;

const KEYS: [&str; 5] = ["count", "step", "turn", "pivot", "jitter"];
const JITTER_KEYS: [&str; 4] = ["position", "rotation", "scale", "seed"];
const MAX_STEP: f64 = 240.0;
const MAX_PIVOT: f64 = 240.0;
const JITTER_RANGES: [(&str, f64, f64); 3] = [("position", 0.0, 0.5), ("rotation", 0.0, 180.0), ("scale", 0.0, 0.5)];

/// A refusal under `repeat`; it brings the repeat example with it.
fn refuse(path: impl Into<String>, message: impl AsRef<str>) -> RecipeError {
	RecipeError::new(path, message).with_example("repeat")
}

fn read_object(value: &Json, path: &str, keys: &[&str]) -> Result<(), RecipeError> {
	if !matches!(value, Json::Obj(_)) {
		return Err(refuse(path, format!("must be an object {{ {} }}, got {}", keys.join(", "), stringify(Some(value)))));
	}
	for key in js_keys(value) {
		if !keys.contains(&key) {
			return Err(refuse(format!("{path}.{key}"), format!("unknown key (allowed: {})", keys.join(", "))));
		}
	}
	Ok(())
}

/// Retags a plain reader's refusal so it carries the repeat example too.
fn tagged<T>(read: Result<T, RecipeError>) -> Result<T, RecipeError> {
	read.map_err(|e| e.with_example("repeat"))
}

/// `SCULPT_REPEAT_FIELD.read`.
pub fn read_repeat(raw: &Json, part: &mut Json, at: &str) -> Result<(), RecipeError> {
	let at = format!("{at}.repeat");
	let Some(value) = raw.get("repeat") else { return Ok(()) };
	if value.is_null() {
		return Ok(());
	}
	read_object(value, &at, &KEYS)?;
	if part.get("shape").and_then(Json::as_str) == Some("scatter") {
		return Err(refuse(at, "does not apply to a scatter: raise its count instead"));
	}
	let count = tagged(read_integer(value.get("count"), &format!("{at}.count"), None, 2.0, 64.0))?;
	let mut repeat = Json::obj(vec![("count", Json::Num(count))]);
	let mut moves = false;
	for (key, max, unit) in [("step", MAX_STEP, " m"), ("turn", 360.0, " degrees"), ("pivot", MAX_PIVOT, " m")] {
		if let Some(v) = value.get(key) {
			let check = |component: f64, path: &str| -> Result<(), RecipeError> {
				if component.abs() > max {
					return Err(refuse(path, format!("must be within ±{}{unit}, got {}", num(max), num(component))));
				}
				Ok(())
			};
			let vector = tagged(read_vector(Some(v), &format!("{at}.{key}"), None, &check))?;
			if key != "pivot" && vector.iter().any(|&c| c != 0.0) {
				moves = true;
			}
			repeat.set(key, crate::recipe_read::nums(&vector));
		}
	}
	if let Some(jitter_value) = value.get("jitter") {
		read_object(jitter_value, &format!("{at}.jitter"), &JITTER_KEYS)?;
		let mut jitter = Json::Obj(Vec::new());
		for (key, lo, hi) in JITTER_RANGES {
			if let Some(v) = jitter_value.get(key) {
				jitter.set(key, Json::Num(tagged(read_unit(Some(v), &format!("{at}.jitter.{key}"), 0.0, lo, hi))?));
			}
		}
		if let Some(v) = jitter_value.get("seed") {
			jitter.set("seed", tagged(read_seed(Some(v), &format!("{at}.jitter.seed")))?);
		}
		if jitter.get("position").and_then(Json::as_f64).is_some_and(|p| p > 0.0) {
			moves = true;
		}
		repeat.set("jitter", jitter);
	}
	if !moves {
		return Err(refuse(at, "needs a non-zero step [x,y,z] m or turn [x,y,z] degrees (or jitter.position), or every copy sits on the first"));
	}
	part.set("repeat", repeat);
	Ok(())
}

/// `checkSculptRepeats(parts)`: refuses repeat on a cutter and on a part that carries parts.
pub fn check_sculpt_repeats(parts: &[Json]) -> Result<(), RecipeError> {
	let truthy = |v: Option<&Json>| crate::recipe_read::truthy(v);
	let repeated: Vec<&str> = parts.iter().filter(|p| truthy(p.get("repeat"))).filter_map(|p| p.get("id").and_then(Json::as_str)).collect();
	for part in parts {
		if truthy(part.get("repeat")) && truthy(part.get("op")) {
			return Err(refuse(format!("parts[{}].repeat", js_to_string(part.get("id"))), "a cutter (op) cannot repeat; give each opening its own cutter"));
		}
		if let Some(parent) = part.get("parent").and_then(Json::as_str) {
			if repeated.contains(&parent) {
				return Err(refuse(
					format!("parts[{parent}].repeat"),
					format!("a repeated part cannot carry parts (\"{}\" names it as parent); make the child a sibling with its own repeat", js_to_string(part.get("id"))),
				));
			}
		}
	}
	Ok(())
}

/// `repeatCopies(part)`: one matrix per copy (`[IDENTITY]` without repeat). Shared boundary: lane shapes-surface
/// (repeatSculptGeometry).
pub fn repeat_copies(part: &Json) -> Vec<Mat4> {
	let Some(repeat) = part.get("repeat").filter(|r| crate::recipe_read::truthy(Some(r))) else { return vec![identity()] };
	let local = compose_matrix(vec3(part.get("position")), crate::matrix::rotation_arg(part.get("rotation")), 1.0);
	let to_local = invert_rigid(&local);
	let step = repeat.get("step").map_or([0.0; 3], |v| vec3(Some(v)));
	let turn = compose_matrix([0.0; 3], crate::matrix::rotation_arg(repeat.get("turn")), 1.0);
	let pivot = repeat.get("pivot").map_or([0.0; 3], |v| vec3(Some(v)));
	let empty = Json::Obj(Vec::new());
	let jitter = repeat.get("jitter").unwrap_or(&empty);
	let seed = match jitter.get("seed") {
		Some(Json::Str(word)) => Seed::Word(word.clone()),
		Some(v) => Seed::Num(v.as_f64().unwrap_or(f64::NAN)),
		None => Seed::Num(0.0),
	};
	let id = part.get("id").and_then(Json::as_str).unwrap_or("");
	let mut random = SeededRandom::new(part_seed(id, &seed, 7.0) as f64);
	let amount = |key: &str| jitter.get(key).and_then(Json::as_f64).unwrap_or(0.0);
	let mut spread = |a: f64| (random.next() * 2.0 - 1.0) * a;
	let around = |m: &Mat4| multiply(&compose_matrix(pivot, Some([0.0; 3]), 1.0), &multiply(m, &compose_matrix(pivot.map(|v| -v), Some([0.0; 3]), 1.0)));
	let mirror = is_mirror_copy(id);
	let count = repeat.get("count").and_then(Json::as_f64).unwrap_or(0.0);
	let mut copies = Vec::new();
	let mut spin = identity();
	let mut k = 0.0;
	while k < count {
		let shift = [k * step[0] + spread(amount("position")), k * step[1] + spread(amount("position")), k * step[2] + spread(amount("position"))];
		let mut placed = multiply(&around(&spin), &compose_matrix(shift, Some([0.0; 3]), 1.0));
		let rot = [spread(amount("rotation")), spread(amount("rotation")), spread(amount("rotation"))];
		let scale = 1.0 + spread(amount("scale"));
		let mut own = compose_matrix([0.0; 3], Some(rot), scale);
		if mirror {
			placed = reflect_x(&placed);
			own = reflect_x(&own);
		}
		copies.push(multiply(&to_local, &multiply(&placed, &multiply(&local, &own))));
		spin = multiply(&spin, &turn);
		k += 1.0;
	}
	copies
}

/// `repeatCount(part)`.
pub fn repeat_count(part: &Json) -> f64 {
	part.path(&["repeat", "count"]).and_then(Json::as_f64).unwrap_or(1.0)
}
