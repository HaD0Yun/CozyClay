//! Port of `src/sculpt-pick.js` (53 lines at 251d40bb), lane screen-handles. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! `pickSculptPart` takes the raycaster's hits as their meshes' `userData.sculptPart` in hit order (the sculpt's
//! meshes are the shapes group's; the ray over them is `raycast.rs`'s once those meshes are drawn). `overlayOwnsEscape`
//! asks the page's DOM whether a menu or modal dialog is open: the panels stay React, so the page answers it.

use cc_doc::json::Value;

/// sculpt-recipe.js `SCULPT_MIRROR_SUFFIX`.
pub const SCULPT_MIRROR_SUFFIX: &str = ".mirror";

/// `{ partId, mirrored }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SculptPart {
	pub part_id: String,
	pub mirrored: bool,
}

/// `resolveSculptPart(name)`: None for a name that is not a non-empty string.
fn resolve_sculpt_part(name: &Value) -> Option<SculptPart> {
	let Value::Str(name) = name else { return None };
	if name.is_empty() {
		return None;
	}
	let mirrored = name.ends_with(SCULPT_MIRROR_SUFFIX);
	let part_id = if mirrored { name[..name.len() - SCULPT_MIRROR_SUFFIX.len()].to_string() } else { name.clone() };
	Some(SculptPart { part_id, mirrored })
}

/// JS truthiness of a value (`Boolean(v)`); None is `undefined`.
fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(Value::Arr(_)) | Some(Value::Obj(_)) => true,
	}
}

/// `pickSculptPart(raycaster, roots)` over the hits in ray order, each hit as its mesh's `userData.sculptPart`
/// (None where the mesh has no userData or no such key): the first truthy tag resolves, else None.
pub fn pick_sculpt_part(hit_tags: &[Option<Value>]) -> Option<SculptPart> {
	let hit = hit_tags.iter().find(|tag| truthy(tag.as_ref()))?;
	resolve_sculpt_part(hit.as_ref().unwrap())
}

/// `sculptPartTree(recipe)`: the recipe's parts as rows `{ id, shape, depth, parent, mirror, cutter }`, parents before
/// children in recipe order. A key the part does not have is left out of its row, as JSON drops `undefined`. Parent
/// ids compare as `!==` does on strings and numbers (an object id, never equal by reference in the JS, compares by
/// value here: no recipe stores one).
pub fn sculpt_part_tree(recipe: &Value) -> Vec<Value> {
	let parts: &[Value] = recipe.get("parts").and_then(Value::as_arr).unwrap_or(&[]);
	let mut rows = Vec::new();
	// `parent`: None is `undefined` (a part with no id), which no `part.parent ?? null` equals
	fn visit(parts: &[Value], rows: &mut Vec<Value>, parent: Option<&Value>, depth: f64, mirrored: bool) {
		for part in parts {
			let own = match part.get("parent") {
				None | Some(Value::Null) => Value::Null,
				Some(v) => v.clone(),
			};
			let Some(parent) = parent else { continue };
			if own != *parent {
				continue;
			}
			let mirror = mirrored || part.get("mirror") == Some(&Value::Bool(true));
			let id = part.get("id");
			let mut row: Vec<(&str, Value)> = Vec::new();
			if let Some(id) = id {
				row.push(("id", id.clone()));
			}
			if let Some(shape) = part.get("shape") {
				row.push(("shape", shape.clone()));
			}
			row.push(("depth", Value::Num(depth)));
			row.push(("parent", parent.clone()));
			row.push(("mirror", Value::Bool(mirror)));
			row.push(("cutter", Value::Bool(truthy(part.get("op")))));
			rows.push(Value::obj(row));
			visit(parts, rows, id, depth + 1.0, mirror);
		}
	}
	visit(parts, &mut rows, Some(&Value::Null), 0.0, false);
	rows
}

/// `sculptPartMeshIds(selected)`: the part and its mirrored copy.
pub fn sculpt_part_mesh_ids(selected: Option<&SculptPart>) -> Vec<String> {
	match selected {
		Some(s) => vec![s.part_id.clone(), format!("{}{}", s.part_id, SCULPT_MIRROR_SUFFIX)],
		None => Vec::new(),
	}
}

/// `overlayOwnsEscape(root)`: whether the page shows `[role="menu"], [role="dialog"][aria-modal="true"],
/// dialog[open]`. The DOM is the page's; it hands its answer in.
pub fn overlay_owns_escape(page_has_open_overlay: bool) -> bool {
	page_has_open_overlay
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::oracle::read_json;

	/// Against the JS module run in Node (handles/parity/sculpt-pick.mjs), when its output is given:
	/// CC_VIEW_SCULPT_PICK_REF=<file>.
	#[test]
	fn sculpt_pick_as_the_js() {
		let Ok(path) = std::env::var("CC_VIEW_SCULPT_PICK_REF") else { return };
		let reference = read_json(std::path::Path::new(&path));
		let mut checked = 0;
		for case in reference.get("cases").and_then(Value::as_arr).unwrap() {
			let kind = case.get("kind").and_then(Value::as_str).unwrap();
			let out = case.get("out").unwrap();
			match kind {
				"tree" => {
					let got = Value::Arr(sculpt_part_tree(case.get("recipe").unwrap()));
					assert_eq!(&got, out, "{case:?}");
				}
				"pick" => {
					// a tag the JS hit had no userData key for is `{}` in the reference
					let tags: Vec<Option<Value>> = case.get("tags").and_then(Value::as_arr).unwrap().iter().map(|t| t.get("tag").cloned()).collect();
					let got = pick_sculpt_part(&tags);
					let want = if out.is_null() { None } else { Some(SculptPart { part_id: out.get("partId").and_then(Value::as_str).unwrap().to_string(), mirrored: out.get("mirrored") == Some(&Value::Bool(true)) }) };
					assert_eq!(got, want, "{case:?}");
					let ids = sculpt_part_mesh_ids(got.as_ref());
					let want_ids: Vec<String> = case.get("meshIds").and_then(Value::as_arr).unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
					assert_eq!(ids, want_ids);
				}
				_ => panic!("unknown kind {kind}"),
			}
			checked += 1;
		}
		eprintln!("sculpt pick: {checked} cases the same as the JS");
	}
}
