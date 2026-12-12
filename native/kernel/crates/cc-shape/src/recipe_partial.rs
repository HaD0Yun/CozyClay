//! `src/sculpt-recipe-partial.js` (95 lines). Lane shapes-recipe.
//! The object tool's forgiving readers: keep the good parts (or edits) and list each one left out.

use crate::recipe::{normalize_sculpt_recipe, patch_sculpt_recipe};
use crate::recipe_read::js_to_string;
use crate::Json;

fn is_ok(result: &Json) -> bool {
	result.get("ok") == Some(&Json::Bool(true))
}

fn with(mut base: Json, fields: Vec<(&str, Json)>) -> Json {
	for (k, v) in fields {
		base.set(k, v);
	}
	base
}

/// `refusedPartIndex(result, parts)`: the index of the refused raw part, or -1 (`None`).
fn refused_part_index(result: &Json, parts: &[Json]) -> Option<usize> {
	if let Some(index) = crate::recipe_read::is_integer(result.get("partIndex")) {
		return if index < parts.len() as f64 { Some(index as usize) } else { None };
	}
	let path = result.get("path").and_then(Json::as_str).unwrap_or("");
	let inner = path.strip_prefix("parts[")?;
	let close = inner.find(']')?;
	let name = &inner[..close];
	let ids: Vec<Option<&str>> = parts.iter().map(|p| p.get("id").and_then(Json::as_str)).collect();
	let error = result.get("error").and_then(Json::as_str).unwrap_or("");
	if error.ends_with(" is used twice") {
		ids.iter().rposition(|id| *id == Some(name))
	} else {
		ids.iter().position(|id| *id == Some(name))
	}
}

/// `normalizeSculptRecipeKeeping(input)`: the normalize answer plus `skipped` (and `allRefused`).
pub fn normalize_sculpt_recipe_keeping(input: &Json) -> Json {
	let whole = normalize_sculpt_recipe(input);
	let Some(list) = input.get("parts").and_then(Json::as_arr).filter(|_| !is_ok(&whole)) else {
		return with(whole, vec![("skipped", Json::Arr(Vec::new()))]);
	};
	let mut parts: Vec<Json> = list.to_vec();
	let mut origin: Vec<usize> = (0..parts.len()).collect();
	let mut skipped: Vec<Json> = Vec::new();
	let mut left_out: Vec<String> = Vec::new();
	let mut result = whole.clone();
	while !is_ok(&result) {
		let Some(at) = refused_part_index(&result, &parts) else {
			return with(result, vec![("skipped", Json::Arr(skipped))]);
		};
		let part = &parts[at];
		let id = part.get("id").and_then(Json::as_str).map(str::to_string);
		let parent = part.get("parent").and_then(Json::as_str);
		let orphan = parent.is_some_and(|p| left_out.iter().any(|l| l == p) && !parts.iter().any(|o| o.get("id").and_then(Json::as_str) == Some(p)));
		let own = |text: &str| text.replacen(&format!("parts[{at}]"), &format!("parts[{}]", origin[at]), 1);
		let by_position = result.get("byPosition") == Some(&Json::Bool(true));
		let path_value = js_to_string(result.get("path"));
		let error_value = js_to_string(result.get("error"));
		let path = if by_position { own(&path_value) } else { path_value };
		let error = if by_position { own(&error_value) } else { error_value };
		let mut row = Json::Obj(Vec::new());
		if let Some(id) = &id {
			row.set("id", Json::str(id.clone()));
		}
		row.set("path", Json::Str(path));
		row.set("error", Json::Str(if orphan { format!("parts[{}]: left out with its parent {}", id.clone().unwrap_or_else(|| "undefined".into()), parent.unwrap()) } else { error }));
		let example = result.get("example").filter(|e| crate::recipe_read::truthy(Some(e)));
		if let (Some(example), false) = (example, orphan) {
			row.set("example", example.clone());
		}
		skipped.push(row);
		if let Some(id) = id {
			left_out.push(id);
		}
		parts.remove(at);
		origin.remove(at);
		if parts.is_empty() {
			return with(whole, vec![("skipped", Json::Arr(skipped)), ("allRefused", Json::Bool(true))]);
		}
		let mut next = input.clone();
		next.set("parts", Json::Arr(parts.clone()));
		result = normalize_sculpt_recipe(&next);
	}
	with(result, vec![("skipped", Json::Arr(skipped))])
}

/// `editTarget(edit)`.
fn edit_target(edit: &Json) -> Option<Json> {
	if matches!(edit, Json::Obj(_)) {
		for name in ["set", "remove"] {
			if let Some(v @ Json::Str(_)) = edit.get(name) {
				return Some(v.clone());
			}
		}
	}
	match edit.get("add").and_then(|a| a.get("id")) {
		Some(v @ Json::Str(_)) => Some(v.clone()),
		_ => None,
	}
}

/// `String(text).replace(/^edits\[0\]/, "edits[<index>]")`.
fn renumber(text: &str, index: usize) -> String {
	match text.strip_prefix("edits[0]") {
		Some(rest) => format!("edits[{index}]{rest}"),
		None => text.to_string(),
	}
}

/// `patchSculptRecipeKeeping(recipe, edits)`: the patch answer plus `skipped` (and `allRefused`).
pub fn patch_sculpt_recipe_keeping(recipe: &Json, edits: &Json) -> Json {
	let whole = patch_sculpt_recipe(recipe, edits);
	let list = edits.as_arr();
	if is_ok(&whole) || list.is_none_or(|l| l.len() < 2) || !is_ok(&normalize_sculpt_recipe(recipe)) {
		return with(whole, vec![("skipped", Json::Arr(Vec::new()))]);
	}
	let list = list.unwrap();
	let mut current = recipe.clone();
	let mut waiting: Vec<(usize, &Json)> = list.iter().enumerate().collect();
	let mut changed: Vec<Json> = Vec::new();
	let mut refusals: Vec<Option<Json>> = vec![None; list.len()];
	let mut read: Vec<Json> = Vec::new();
	let mut landed = true;
	while landed && !waiting.is_empty() {
		landed = false;
		let mut still = Vec::new();
		for (index, edit) in waiting {
			let result = patch_sculpt_recipe(&current, &Json::Arr(vec![edit.clone()]));
			if !is_ok(&result) {
				refusals[index] = Some(result);
				still.push((index, edit));
				continue;
			}
			current = result.get("recipe").cloned().unwrap_or(Json::Null);
			for id in result.get("changed").and_then(Json::as_arr).unwrap_or(&[]) {
				if !changed.contains(id) {
					changed.push(id.clone());
				}
			}
			for line in result.get("read").and_then(Json::as_arr).unwrap_or(&[]) {
				if !read.contains(line) {
					read.push(line.clone());
				}
			}
			landed = true;
		}
		waiting = still;
	}
	let skipped: Vec<Json> = waiting
		.iter()
		.map(|&(index, edit)| {
			let result = refusals[index].as_ref().unwrap();
			let path = renumber(&result.get("path").map_or(String::new(), |p| js_to_string(Some(p))), index);
			let error = renumber(&js_to_string(result.get("error")), index);
			let mut row = Json::obj(vec![("index", Json::Num(index as f64))]);
			if let Some(id) = edit_target(edit) {
				row.set("id", id);
			}
			row.set("path", Json::Str(path));
			row.set("error", Json::Str(error));
			if let Some(example) = result.get("example").filter(|e| crate::recipe_read::truthy(Some(e))) {
				row.set("example", example.clone());
			}
			row
		})
		.collect();
	if skipped.len() == list.len() {
		return with(whole, vec![("skipped", Json::Arr(skipped)), ("allRefused", Json::Bool(true))]);
	}
	let mut out = Json::obj(vec![("ok", Json::Bool(true)), ("recipe", current), ("changed", Json::Arr(changed)), ("skipped", Json::Arr(skipped))]);
	if !read.is_empty() {
		out.set("read", Json::Arr(read));
	}
	out
}
