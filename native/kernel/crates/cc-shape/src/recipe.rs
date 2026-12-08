//! `src/sculpt-recipe.js` (325 lines). Lane shapes-recipe.
//! The recipe schema: normalize (or refuse with the path), patch by edits, expand mirrors and parent chains into
//! object-frame matrices, and the standing box the scene record stores.

use crate::buffer::Mat4;
use crate::cutters::{check_sculpt_cutters, cuts_away};
use crate::matrix::{apply_matrix, compose_matrix, identity, multiply};
use crate::noise::SCULPT_MIRROR_SUFFIX;
use crate::part_fields::SCULPT_PART_FIELDS;
use crate::recipe_read::{
	forgive_sculpt_part, is_integer, js_keys, js_rem, js_to_string, max_of, min_of, nums, num, read_hex_color, read_vector, stringify, tidy, truthy, vec3,
	RecipeError,
};
use crate::repeat::{check_sculpt_repeats, repeat_copies, repeat_count};
use crate::shapes::{sculpt_shape_keys, sculpt_shapes, shape_spec};
use crate::Json;

const SCULPT_RECIPE_VERSION: f64 = 1.0;
/// `SCULPT_LIMITS`.
pub const MAX_PARTS: usize = 48;
pub const MIN_EXTENT: f64 = 0.001;
pub const MAX_EXTENT: f64 = 240.0;
pub const MAX_OFFSET: f64 = 240.0;
pub const MAX_DEPTH: usize = 8;
pub const MAX_SCATTER_ITEMS: f64 = 12000.0;
pub const MAX_REPEAT_COPIES: f64 = 256.0;
const SCULPT_DEFAULT_COLOR: &str = "#c2c6c8";
const MIN_HEIGHT: f64 = 0.05;

/// `PART_KEYS` in the JS's Set order.
pub fn part_keys() -> Vec<&'static str> {
	let mut keys = vec!["id", "shape", "size", "position", "rotation", "color", "parent", "mirror"];
	for key in sculpt_shape_keys().into_iter().chain(SCULPT_PART_FIELDS.iter().map(|f| f.key)) {
		if !keys.contains(&key) {
			keys.push(key);
		}
	}
	keys
}

fn id_ok(id: &str) -> bool {
	let b = id.as_bytes();
	!b.is_empty() && b.len() <= 40 && b[0].is_ascii_alphanumeric() && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-')
}

fn wrap_degrees(deg: f64) -> f64 {
	let wrapped = js_rem(js_rem(deg + 180.0, 360.0) + 360.0, 360.0) - 180.0;
	if wrapped == -180.0 {
		180.0
	} else {
		wrapped
	}
}

fn normalize_part(input: &Json, index: usize, notes: &mut Vec<String>) -> Result<Json, RecipeError> {
	let raw = forgive_sculpt_part(input);
	let at = format!("parts[{index}]");
	if !matches!(raw, Json::Obj(_)) {
		return Err(RecipeError::by_position(at, "must be an object"));
	}
	let keys = part_keys();
	for key in js_keys(&raw) {
		if !keys.contains(&key) {
			return Err(RecipeError::by_position(format!("{at}.{key}"), format!("unknown key (allowed: {})", keys.join(", "))));
		}
	}
	let id = match raw.get("id") {
		Some(Json::Str(id)) if id_ok(id) => id.clone(),
		other => {
			return Err(RecipeError::by_position(
				format!("{at}.id"),
				format!("must be 1-40 letters, digits, - and _, starting with a letter or digit; got {}", stringify(other)),
			))
		}
	};
	let at = format!("parts[{id}]");
	let shapes = sculpt_shapes();
	let shape = match raw.get("shape").and_then(Json::as_str) {
		Some(s) if shapes.contains(&s) => s.to_string(),
		_ => return Err(RecipeError::new(format!("{at}.shape"), format!("must be one of {}; got {}", shapes.join(", "), stringify(raw.get("shape"))))),
	};
	let spec = shape_spec(&shape).unwrap();
	for key in sculpt_shape_keys() {
		if raw.get(key).is_some() && !spec.keys.contains(&key) {
			return Err(RecipeError::new(format!("{at}.{key}"), format!("does not apply to a {shape}")));
		}
	}
	let size = read_vector(raw.get("size"), &format!("{at}.size"), None, &|value, path| {
		if value < MIN_EXTENT || value > MAX_EXTENT {
			return Err(RecipeError::new(path, format!("extent must be {}-{} m, got {}", num(MIN_EXTENT), num(MAX_EXTENT), num(value))));
		}
		Ok(())
	})?;
	let position = read_vector(raw.get("position"), &format!("{at}.position"), Some([0.0; 3]), &|value, path| {
		if value.abs() > MAX_OFFSET {
			return Err(RecipeError::new(path, format!("must be within ±{} m, got {}", num(MAX_OFFSET), num(value))));
		}
		Ok(())
	})?;
	let rotation = read_vector(raw.get("rotation"), &format!("{at}.rotation"), Some([0.0; 3]), &|_, _| Ok(()))?.map(|deg| tidy(wrap_degrees(deg)));
	let parent = raw.get("parent");
	if let Some(p) = parent {
		if !matches!(p, Json::Str(s) if !s.is_empty()) {
			return Err(RecipeError::new(format!("{at}.parent"), "must be another part's id"));
		}
	}
	let mirror = raw.get("mirror");
	if mirror.is_some_and(|m| !matches!(m, Json::Bool(_))) {
		return Err(RecipeError::new(format!("{at}.mirror"), "must be true or false"));
	}
	let color = match raw.get("color") {
		None => SCULPT_DEFAULT_COLOR.to_string(),
		Some(v) => read_hex_color(Some(v), &format!("{at}.color"))?,
	};
	let mut part = Json::obj(vec![
		("id", Json::str(id)),
		("shape", Json::str(shape.clone())),
		("size", nums(&size)),
		("position", nums(&position)),
		("rotation", nums(&rotation)),
		("color", Json::str(color)),
	]);
	if let Some(p) = parent {
		part.set("parent", p.clone());
	}
	if mirror == Some(&Json::Bool(true)) {
		part.set("mirror", Json::Bool(true));
	}
	// A shape's own refusal brings a valid example of that shape.
	(spec.read)(&raw, &mut part, &at, notes).map_err(|mut e| {
		if e.example.is_none() {
			e.example = Some(shape.clone());
		}
		e
	})?;
	for field in SCULPT_PART_FIELDS.iter() {
		if raw.get(field.key).is_some() {
			(field.read)(&raw, &mut part, &at)?;
		}
	}
	Ok(part)
}

fn pid(part: &Json) -> &str {
	part.get("id").and_then(Json::as_str).unwrap_or("")
}

fn parent_of(part: &Json) -> Option<&str> {
	part.get("parent").and_then(Json::as_str)
}

/// `partDepths(parts)`: refusing unknown parents, cycles, deep chains and a mirror inside a mirrored subtree.
fn part_depths(parts: &[Json]) -> Result<(), RecipeError> {
	let by_id = |id: &str| parts.iter().rev().find(|p| pid(p) == id);
	let mut depths: Vec<(String, usize)> = Vec::new();
	fn depth_of<'a>(part: &'a Json, trail: &[&'a str], by_id: &dyn Fn(&str) -> Option<&'a Json>, depths: &mut Vec<(String, usize)>) -> Result<usize, RecipeError> {
		if let Some((_, d)) = depths.iter().find(|(id, _)| id == pid(part)) {
			return Ok(*d);
		}
		let Some(parent_id) = parent_of(part).filter(|p| !p.is_empty()) else {
			depths.push((pid(part).to_string(), 0));
			return Ok(0);
		};
		let Some(parent) = by_id(parent_id) else {
			return Err(RecipeError::new(format!("parts[{}].parent", pid(part)), format!("no part named \"{parent_id}\"")));
		};
		if trail.contains(&pid(parent)) {
			return Err(RecipeError::new(format!("parts[{}].parent", pid(part)), "parents form a cycle"));
		}
		let mut next = trail.to_vec();
		next.push(pid(part));
		let depth = depth_of(parent, &next, by_id, depths)? + 1;
		if depth > MAX_DEPTH {
			return Err(RecipeError::new(format!("parts[{}].parent", pid(part)), format!("parent chain is deeper than {MAX_DEPTH}")));
		}
		depths.push((pid(part).to_string(), depth));
		Ok(depth)
	}
	for part in parts {
		depth_of(part, &[pid(part)], &by_id, &mut depths)?;
	}
	for part in parts {
		if !truthy(part.get("mirror")) {
			continue;
		}
		let mut up = parent_of(part).and_then(by_id);
		while let Some(u) = up {
			if truthy(u.get("mirror")) {
				return Err(RecipeError::new(format!("parts[{}].mirror", pid(part)), format!("\"{}\" above it is already mirrored, which copies this part too", pid(u))));
			}
			up = parent_of(u).and_then(by_id);
		}
	}
	Ok(())
}

fn refusal(error: RecipeError) -> Json {
	let mut out = Json::obj(vec![("ok", Json::Bool(false)), ("error", Json::str(error.message)), ("path", Json::str(error.path))]);
	if let Some(example) = error.example.filter(|e| !e.is_empty()) {
		out.set("example", Json::str(example));
	}
	if let Some(index) = error.part_index {
		out.set("partIndex", Json::Num(index as f64));
		out.set("byPosition", Json::Bool(error.by_position));
	}
	out
}

fn normalize_inner(input: &Json) -> Result<(Json, Vec<String>), RecipeError> {
	if !matches!(input, Json::Obj(_)) {
		return Err(RecipeError::new("recipe", "must be an object with a parts array"));
	}
	for key in js_keys(input) {
		if key != "version" && key != "parts" {
			return Err(RecipeError::new(format!("recipe.{key}"), "unknown key (allowed: version, parts)"));
		}
	}
	if let Some(version) = input.get("version") {
		if version.as_f64() != Some(SCULPT_RECIPE_VERSION) {
			return Err(RecipeError::new("recipe.version", format!("only version {} is understood, got {}", num(SCULPT_RECIPE_VERSION), stringify(Some(version)))));
		}
	}
	let list = input.get("parts").and_then(Json::as_arr).filter(|p| !p.is_empty());
	let Some(list) = list else { return Err(RecipeError::new("recipe.parts", "must be a non-empty array")) };
	let mut read = Vec::new();
	let mut parts = Vec::with_capacity(list.len());
	for (index, part) in list.iter().enumerate() {
		let part = normalize_part(part, index, &mut read).map_err(|mut e| {
			e.part_index = Some(index);
			e
		})?;
		parts.push(part);
	}
	for (i, part) in parts.iter().enumerate() {
		if parts[..i].iter().any(|p| pid(p) == pid(part)) {
			return Err(RecipeError::new(format!("parts[{}].id", pid(part)), "is used twice"));
		}
	}
	part_depths(&parts)?;
	check_sculpt_cutters(&parts)?;
	check_sculpt_repeats(&parts)?;
	let recipe = Json::obj(vec![("version", Json::Num(SCULPT_RECIPE_VERSION)), ("parts", Json::Arr(parts))]);
	let drawn = expand_sculpt_parts(&recipe);
	if drawn.len() > MAX_PARTS {
		return Err(RecipeError::new("recipe.parts", format!("expands to {} parts with mirrors; the limit is {MAX_PARTS}", drawn.len())));
	}
	let items = drawn.iter().fold(0.0, |sum, p| sum + if p.get("shape").and_then(Json::as_str) == Some("scatter") { crate::recipe_read::f(p, "count") } else { 0.0 });
	if items > MAX_SCATTER_ITEMS {
		return Err(RecipeError::new("recipe.parts", format!("scatter parts draw {} items with mirrors; the limit is {}", num(items), num(MAX_SCATTER_ITEMS))));
	}
	let copies = drawn.iter().fold(0.0, |sum, p| sum + if truthy(p.get("repeat")) { repeat_count(p) } else { 0.0 });
	if copies > MAX_REPEAT_COPIES {
		return Err(RecipeError::new("recipe.parts", format!("repeat parts draw {} copies with mirrors; the limit is {}", num(copies), num(MAX_REPEAT_COPIES))).with_example("repeat"));
	}
	Ok((recipe, read))
}

/// `normalizeSculptRecipe(input)`: `{ ok: true, recipe, read? }` or `{ ok: false, error, path, example?, partIndex?,
/// byPosition? }`, keys in the JS's order.
pub fn normalize_sculpt_recipe(input: &Json) -> Json {
	match normalize_inner(input) {
		Ok((recipe, read)) => {
			let mut out = Json::obj(vec![("ok", Json::Bool(true)), ("recipe", recipe)]);
			if !read.is_empty() {
				out.set("read", Json::Arr(read.into_iter().map(Json::Str).collect()));
			}
			out
		}
		Err(e) => refusal(e),
	}
}

fn fail(error: String, path: String) -> Json {
	Json::obj(vec![("ok", Json::Bool(false)), ("error", Json::Str(error)), ("path", Json::Str(path))])
}

/// `patchSculptRecipe(recipe, edits)`: `{ ok: true, recipe, read?, changed }` or a refusal.
pub fn patch_sculpt_recipe(recipe: &Json, edits: &Json) -> Json {
	let base = normalize_sculpt_recipe(recipe);
	if base.get("ok") != Some(&Json::Bool(true)) {
		return base;
	}
	let Some(edits) = edits.as_arr().filter(|e| !e.is_empty()) else {
		return fail("edits: must be a non-empty array".into(), "edits".into());
	};
	let mut parts: Vec<Json> = base.path(&["recipe", "parts"]).and_then(Json::as_arr).unwrap_or(&[]).to_vec();
	let mut changed: Vec<Json> = Vec::new();
	let add_changed = |changed: &mut Vec<Json>, v: Json| {
		if !changed.contains(&v) {
			changed.push(v);
		}
	};
	let field_keys: Vec<&str> = SCULPT_PART_FIELDS.iter().map(|f| f.key).collect();
	for (index, edit) in edits.iter().enumerate() {
		let at = format!("edits[{index}]");
		let ops: Vec<&str> = if matches!(edit, Json::Obj(_)) { ["set", "add", "remove"].into_iter().filter(|k| edit.get(k).is_some()).collect() } else { Vec::new() };
		if ops.len() != 1 {
			return fail(format!("{at}: must have exactly one of set, add, remove"), at);
		}
		let op = ops[0];
		if op == "add" {
			let add = edit.get("add").unwrap().clone();
			// changed.add(edit.add?.id): undefined when the added value has no id (the recipe then refuses it).
			add_changed(&mut changed, add.get("id").cloned().unwrap_or(Json::Null));
			parts.push(add);
			continue;
		}
		let id = edit.get(op).unwrap();
		let found = parts.iter().position(|p| matches!((p.get("id"), id), (Some(Json::Str(a)), Json::Str(b)) if a == b));
		let Some(found) = found else {
			return fail(format!("{at}.{op}: no part named {}", stringify(Some(id))), format!("{at}.{op}"));
		};
		if op == "remove" {
			// gone: a Set of ids (undefined is None); parts added raw keep whatever id they carry.
			let mut gone: Vec<Option<Json>> = vec![Some(id.clone())];
			let mut grew = true;
			while grew {
				grew = false;
				for part in &parts {
					let parent = part.get("parent").filter(|p| truthy(Some(p))).cloned();
					let own = part.get("id").cloned();
					if parent.is_some() && gone.contains(&parent) && !gone.contains(&own) {
						gone.push(own);
						grew = true;
					}
				}
			}
			parts.retain(|p| !gone.contains(&p.get("id").cloned()));
			for g in gone {
				add_changed(&mut changed, g.unwrap_or(Json::Null));
			}
			continue;
		}
		let fields: Vec<(String, Json)> = edit.as_obj().unwrap().iter().filter(|(k, _)| k != "set").cloned().collect();
		let has = |key: &str| fields.iter().any(|(k, _)| k == key);
		let value = |key: &str| fields.iter().find(|(k, _)| k == key).map(|(_, v)| v);
		if has("id") {
			return fail(format!("{at}.id: rename by remove + add"), format!("{at}.id"));
		}
		let mut next = parts[found].clone();
		for (k, v) in &fields {
			next.set(k, v.clone());
		}
		if value("parent").is_some_and(Json::is_null) {
			next.remove("parent");
		}
		if value("mirror") == Some(&Json::Bool(false)) {
			next.remove("mirror");
		}
		for key in &field_keys {
			if value(key).is_some_and(Json::is_null) {
				next.remove(key);
			}
		}
		if has("shape") {
			for key in sculpt_shape_keys() {
				if !has(key) {
					next.remove(key);
				}
			}
		}
		parts[found] = next;
		add_changed(&mut changed, id.clone());
	}
	let normalized = normalize_sculpt_recipe(&Json::obj(vec![("version", Json::Num(SCULPT_RECIPE_VERSION)), ("parts", Json::Arr(parts))]));
	if normalized.get("ok") == Some(&Json::Bool(true)) {
		let mut out = normalized;
		out.set("changed", Json::Arr(changed));
		out
	} else {
		normalized
	}
}

/// `mirroredPart(part, parentId)`: the reflection across x = 0 of the parent frame.
fn mirrored_part(part: &Json, parent_id: Option<&str>) -> Json {
	let mut copy = part.clone();
	let position = vec3(part.get("position"));
	let rotation = vec3(part.get("rotation"));
	copy.set("id", Json::str(format!("{}{SCULPT_MIRROR_SUFFIX}", pid(part))));
	copy.set("position", nums(&[tidy(-position[0]), position[1], position[2]]));
	copy.set("rotation", nums(&[rotation[0], tidy(-rotation[1]), tidy(-rotation[2])]));
	copy.remove("mirror");
	if let Some(mirror) = copy.get("shape").and_then(Json::as_str).and_then(shape_spec).and_then(|s| s.mirror) {
		mirror(&mut copy);
	}
	if let Some(p) = parent_id {
		copy.set("parent", Json::str(p));
	}
	copy
}

/// `expandSculptParts(recipe)`: every drawn part, parents first, each the part object (mirror copies renamed and
/// reflected) with its object-frame `matrix` field (16 numbers, column-major), in the JS's key order.
/// Shared boundary: lanes shapes-surface (group) and shapes-cut (csg) read this list.
pub fn expand_sculpt_parts(recipe: &Json) -> Vec<Json> {
	let parts = recipe.get("parts").and_then(Json::as_arr).unwrap_or(&[]);
	let key = |p: &Json| match p.get("parent") {
		None | Some(Json::Null) => String::new(),
		Some(v) => js_to_string(Some(v)),
	};
	let children = |id: &str| -> Vec<&Json> { parts.iter().filter(|p| key(p) == id).collect() };
	let mut out = Vec::new();
	fn place(part: &Json, matrix: &Mat4) -> Json {
		let mut row = part.clone();
		row.set("matrix", nums(matrix));
		row
	}
	fn matrix_of(parent: &Mat4, placed: &Json) -> Mat4 {
		multiply(parent, &compose_matrix(vec3(placed.get("position")), Some(vec3(placed.get("rotation"))), 1.0))
	}
	fn visit<'a>(part: &'a Json, parent_matrix: &Mat4, prefix: Option<&str>, reflect: bool, children: &dyn Fn(&str) -> Vec<&'a Json>, out: &mut Vec<Json>) {
		let placed = if reflect {
			mirrored_part(part, prefix)
		} else if let Some(p) = prefix {
			let mut c = part.clone();
			c.set("parent", Json::str(p));
			c
		} else {
			part.clone()
		};
		let matrix = matrix_of(parent_matrix, &placed);
		out.push(place(&placed, &matrix));
		let placed_id = pid(&placed).to_string();
		for child in children(pid(part)) {
			visit(child, &matrix, Some(&placed_id), reflect, children, out);
		}
		if truthy(part.get("mirror")) && !reflect {
			let mirror = mirrored_part(part, prefix);
			let mirror_matrix = matrix_of(parent_matrix, &mirror);
			out.push(place(&mirror, &mirror_matrix));
			let mirror_id = pid(&mirror).to_string();
			for child in children(pid(part)) {
				visit(child, &mirror_matrix, Some(&mirror_id), true, children, out);
			}
		}
	}
	for root in children("") {
		visit(root, &identity(), None, false, &children, &mut out);
	}
	out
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

/// The part's own box, in its local frame, as eight corners.
fn local_corners(part: &Json) -> Vec<[f64; 3]> {
	let [sx, sy, sz] = vec3(part.get("size")).map(|v| v / 2.0);
	let mut corners = Vec::with_capacity(8);
	for x in [-sx, sx] {
		for y in [-sy, sy] {
			for z in [-sz, sz] {
				corners.push([x, y, z]);
			}
		}
	}
	corners
}

/// `drawnPartBox(part)`: the object-frame box of a drawn part, every repeat copy included (`{ min, max }`).
pub fn drawn_part_box(part: &Json) -> ([f64; 3], [f64; 3]) {
	let mut min = [f64::INFINITY; 3];
	let mut max = [f64::NEG_INFINITY; 3];
	let pm = part_matrix(part);
	let corners = local_corners(part);
	for copy in repeat_copies(part) {
		let matrix = multiply(&pm, &copy);
		for corner in &corners {
			let p = apply_matrix(&matrix, *corner);
			for axis in 0..3 {
				min[axis] = crate::recipe_read::js_min(min[axis], p[axis]);
				max[axis] = crate::recipe_read::js_max(max[axis], p[axis]);
			}
		}
	}
	(min, max)
}

fn bounds(recipe: &Json) -> ([f64; 3], [f64; 3]) {
	let boxes: Vec<([f64; 3], [f64; 3])> = expand_sculpt_parts(recipe).iter().filter(|p| !cuts_away(p)).map(drawn_part_box).collect();
	let min = [0, 1, 2].map(|axis| tidy(min_of(boxes.iter().map(|b| b.0[axis]))));
	let max = [0, 1, 2].map(|axis| tidy(max_of(boxes.iter().map(|b| b.1[axis]))));
	(min, max)
}

/// `sculptBounds(recipe)`: `{ min, max }` over the parts that are not cutters.
pub fn sculpt_bounds(recipe: &Json) -> Json {
	let (min, max) = bounds(recipe);
	Json::obj(vec![("min", nums(&min)), ("max", nums(&max))])
}

/// `sculptStandingBox(recipe)`: `{ footprint: { width, depth }, height }`.
pub fn sculpt_standing_box(recipe: &Json) -> Json {
	use crate::recipe_read::js_max;
	let (min, max) = bounds(recipe);
	Json::obj(vec![
		(
			"footprint",
			Json::obj(vec![
				("width", Json::Num(tidy(js_max(MIN_EXTENT, 2.0 * js_max(min[0].abs(), max[0].abs()))))),
				("depth", Json::Num(tidy(js_max(MIN_EXTENT, 2.0 * js_max(min[2].abs(), max[2].abs()))))),
			]),
		),
		("height", Json::Num(tidy(js_max(MIN_HEIGHT, max[1])))),
	])
}

#[allow(dead_code)]
fn is_int(v: Option<&Json>) -> bool {
	is_integer(v).is_some()
}
