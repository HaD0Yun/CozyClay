//! src/scene-objects.js (1281 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact records_scene_objects
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Covers only createSculptObject, createSceneObject, updateSceneObject, setSceneObjectAttach, setSceneObjectParent, removeSceneObject, the paths an install of a motion reaches.
//! Exported values of the JS (constants and tables the port defines here): DEFAULT_SCENE_OBJECTS, SCENE_STORAGE_KEY, SCENE_QUARANTINE_KEY, SCENE_VERSION, OBJECT_LIBRARY, CUTOUT_KIND, CUTOUT_THICKNESS, CUTOUT_DEFAULT_HEIGHT, MESH_KIND, SCULPT_KIND, EMPTY_KIND, EMPTY_MARKER_SIZE, OBJECT_MENU_ENTRIES, SCENE_ATTACH_BONES.
//! Re-exports of the JS (the port uses the module that declares them): OBJECT_COLORS, normalizeObjectColor, rememberObjectColor, readStoredObjectColors, writeStoredObjectColors (from ./object-colors.js).
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
#![allow(unused_variables, clippy::all)]
use super::object_made::fresh_object_id;
use crate::studio::scene::js_trim;
use crate::studio::scene::jsx::*;
use cc_motion::math::{cos, sin};
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::{Res, Thrown};

const GREY_BOX: &str = "#c2c6c8";
const POSITION: f64 = 240.0;
const SCALE: f64 = 100.0;
fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
	min2(hi, max2(v, lo))
}
/// wrapAngle(deg): degrees folded into [-180, 180).
pub fn wrap_angle(deg: f64) -> f64 {
	rem(rem(deg + 180.0, 360.0) + 360.0, 360.0) - 180.0
}
/// TRANSFORM_LIMITS, in their order.
const LIMITS: [&str; 9] = ["x", "y", "z", "rot", "rotX", "rotZ", "scaleX", "scaleY", "scaleZ"];
fn limit(key: &str, v: f64) -> f64 {
	match key {
		"x" | "z" => clamp(v, -POSITION, POSITION),
		"y" => clamp(v, 0.0, POSITION),
		"rot" | "rotX" | "rotZ" => wrap_angle(v),
		_ => clamp(v, 0.01, SCALE),
	}
}
fn not_ported(what: &str) -> Thrown {
	thrown(format!("scene-objects: {what} is not ported (a motion's install does not reach it)"))
}

// ---- sculpt-recipe.js, the paths a stand-in's recipe reaches: box parts ----
fn tidy4(v: f64) -> f64 {
	let r = round(v * 1e4) / 1e4;
	if r == 0.0 { 0.0 } else { r }
}
fn wrap_degrees(deg: f64) -> f64 {
	let w = rem(rem(deg + 180.0, 360.0) + 360.0, 360.0) - 180.0;
	if w == -180.0 { 180.0 } else { w }
}
fn read_vector(v: &JsVal, path: &str, fallback: Option<[f64; 3]>, check: &dyn Fn(f64, &str) -> Option<String>) -> Result<[f64; 3], String> {
	if matches!(v, JsVal::Undef) {
		if let Some(f) = fallback {
			return Ok(f);
		}
	}
	if !is_arr(v) || arr(v).len() != 3 || !arr(v).iter().all(|x| matches!(x, JsVal::Num(n) if n.is_finite())) {
		return Err(format!("{path}: must be three numbers [x, y, z], got {}", if matches!(v, JsVal::Undef) { "undefined".into() } else { stringify(v) }));
	}
	let x = fl(v);
	for (axis, c) in x.iter().enumerate() {
		let p = format!("{path}[{axis}]");
		if let Some(m) = check(*c, &p) {
			return Err(format!("{p}: {m}"));
		}
	}
	Ok([tidy4(x[0]), tidy4(x[1]), tidy4(x[2])])
}
/// normalizeSculptRecipe(input) -> Ok(Ok(recipe)) | Ok(Err(the refusal's words)); a shape other than a box is not ported.
pub fn normalize_sculpt_recipe(input: &JsVal) -> Result<Result<JsVal, String>, Thrown> {
	let fail = |m: String| Ok(Err(m));
	if !plain(input) {
		return fail("recipe: must be an object with a parts array".into());
	}
	for k in keys(input) {
		if k != "version" && k != "parts" {
			return fail(format!("recipe.{k}: unknown key (allowed: version, parts)"));
		}
	}
	let ver = input.get("version");
	if !matches!(ver, JsVal::Undef) && ver.num() != Some(1.0) {
		return fail(format!("recipe.version: only version 1 is understood, got {}", stringify(ver)));
	}
	if !is_arr(input.get("parts")) || arr(input.get("parts")).is_empty() {
		return fail("recipe.parts: must be a non-empty array".into());
	}
	let mut parts: Vec<JsVal> = Vec::new();
	for (index, raw) in arr(input.get("parts")).iter().enumerate() {
		if !plain(raw) {
			return fail(format!("parts[{index}]: must be an object"));
		}
		for k in keys(raw) {
			if !["id", "shape", "size", "position", "rotation", "roundness"].contains(&k.as_str()) {
				return Err(not_ported(&format!("a sculpt part field {k}")));
			}
		}
		let id = raw.get("id");
		let id_ok = id.str().is_some_and(|t| { let c: Vec<char> = t.chars().collect(); !c.is_empty() && c.len() <= 40 && c[0].is_ascii_alphanumeric() && c.iter().all(|x| x.is_ascii_alphanumeric() || *x == '_' || *x == '-') });
		if !id_ok {
			return fail(format!("parts[{index}].id: must be 1-40 letters, digits, - and _, starting with a letter or digit; got {}", if matches!(id, JsVal::Undef) { "undefined".into() } else { stringify(id) }));
		}
		let where_ = format!("parts[{}]", js_string(id));
		if raw.get("shape").str() != Some("box") {
			return Err(not_ported(&format!("a sculpt part of shape {}", js_string(raw.get("shape")))));
		}
		let size = match read_vector(raw.get("size"), &format!("{where_}.size"), None, &|v, _| if v < 0.001 || v > 240.0 { Some(format!("extent must be 0.001-240 m, got {}", ns(v))) } else { None }) { Ok(x) => x, Err(m) => return fail(m) };
		let position = match read_vector(raw.get("position"), &format!("{where_}.position"), Some([0.0, 0.0, 0.0]), &|v, _| if v.abs() > 240.0 { Some(format!("must be within ±240 m, got {}", ns(v))) } else { None }) { Ok(x) => x, Err(m) => return fail(m) };
		let rotation = match read_vector(raw.get("rotation"), &format!("{where_}.rotation"), Some([0.0, 0.0, 0.0]), &|_, _| None) { Ok(x) => x.map(|d| tidy4(wrap_degrees(d))), Err(m) => return fail(m) };
		let rd = raw.get("roundness");
		let roundness = if matches!(rd, JsVal::Undef) { 0.1 } else if !is_fin(rd) || rd.num().unwrap() < 0.0 || rd.num().unwrap() > 1.0 { return fail(format!("{where_}.roundness: must be a number from 0 to 1, got {}", stringify(rd))) } else { tidy4(rd.num().unwrap()) };
		parts.push(o(vec![("id", id.clone()), ("shape", s("box")), ("size", nums(&size)), ("position", nums(&position)), ("rotation", nums(&rotation)), ("color", s(GREY_BOX)), ("roundness", n(roundness))]));
	}
	let mut seen: Vec<String> = Vec::new();
	for p in &parts {
		let id = js_string(p.get("id"));
		if seen.contains(&id) {
			return fail(format!("parts[{id}].id: is used twice"));
		}
		seen.push(id);
	}
	if parts.len() > 48 {
		return fail(format!("recipe.parts: expands to {} parts with mirrors; the limit is 48", parts.len()));
	}
	Ok(Ok(o(vec![("version", n(1.0)), ("parts", a(parts))])))
}
const DEG: f64 = std::f64::consts::PI / 180.0;
fn compose(position: [f64; 3], rotation: [f64; 3]) -> [f64; 16] {
	let [x, y, z] = rotation.map(|d| d * DEG);
	let (ca, sb) = (cos(x), sin(x));
	let (c, d) = (cos(y), sin(y));
	let (e, f) = (cos(z), sin(z));
	let (ae, af, be, bf) = (ca * e, ca * f, sb * e, sb * f);
	let sc = 1.0;
	[sc * c * e, sc * (af + be * d), sc * (bf - ae * d), 0.0, sc * -c * f, sc * (ae - bf * d), sc * (be + af * d), 0.0, sc * d, sc * -sb * c, sc * ca * c, 0.0, position[0], position[1], position[2], 1.0]
}
fn multiply(m: &[f64; 16], nn: &[f64; 16]) -> [f64; 16] {
	let mut out = [0.0; 16];
	for col in 0..4 {
		for row in 0..4 {
			let mut sum = 0.0;
			for k in 0..4 {
				sum += m[k * 4 + row] * nn[col * 4 + k];
			}
			out[col * 4 + row] = sum;
		}
	}
	out
}
fn apply_m(m: &[f64; 16], p: [f64; 3]) -> [f64; 3] {
	let [x, y, z] = p;
	[m[0] * x + m[4] * y + m[8] * z + m[12], m[1] * x + m[5] * y + m[9] * z + m[13], m[2] * x + m[6] * y + m[10] * z + m[14]]
}
/// sculptStandingBox(recipe) of a recipe of root box parts: (footprint, height).
pub fn sculpt_standing_box(recipe: &JsVal) -> JsVal {
	let identity = compose([0.0; 3], [0.0; 3]);
	let mut mins = [f64::INFINITY; 3];
	let mut maxs = [f64::NEG_INFINITY; 3];
	let (mut lo_all, mut hi_all): (Vec<[f64; 3]>, Vec<[f64; 3]>) = (vec![], vec![]);
	for p in arr(recipe.get("parts")) {
		let v3 = |k: &str| { let x = fl(p.get(k)); [x[0], x[1], x[2]] };
		let matrix = multiply(&identity, &compose(v3("position"), v3("rotation")));
		let m = multiply(&matrix, &identity);
		let half = v3("size").map(|v| v / 2.0);
		let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
		for x in [-half[0], half[0]] {
			for y in [-half[1], half[1]] {
				for z in [-half[2], half[2]] {
					let w = apply_m(&m, [x, y, z]);
					for k in 0..3 {
						lo[k] = min2(lo[k], w[k]);
						hi[k] = max2(hi[k], w[k]);
					}
				}
			}
		}
		lo_all.push(lo);
		hi_all.push(hi);
	}
	for k in 0..3 {
		mins[k] = tidy4(min_of(&lo_all.iter().map(|b| b[k]).collect::<Vec<_>>()));
		maxs[k] = tidy4(max_of(&hi_all.iter().map(|b| b[k]).collect::<Vec<_>>()));
	}
	o(vec![
		("footprint", o(vec![("width", n(tidy4(max2(0.001, 2.0 * max2(mins[0].abs(), maxs[0].abs()))))), ("depth", n(tidy4(max2(0.001, 2.0 * max2(mins[2].abs(), maxs[2].abs())))))])),
		("height", n(tidy4(max2(0.05, maxs[1])))),
	])
}

fn unique_name(base: &str, existing: &JsVal) -> String {
	let names: Vec<JsVal> = arr(existing).iter().map(|r| r.get("name").clone()).collect();
	let mut name = base.to_string();
	let mut k = 2;
	while names.iter().any(|x| x.str() == Some(name.as_str())) {
		name = format!("{base} {k}");
		k += 1;
	}
	name
}
fn place_num(v: &JsVal) -> f64 {
	let x = to_number(v);
	if x == 0.0 || x.is_nan() { 0.0 } else { x }
}

/// createSceneObject(kind, existing, placement, text): a primitive of the catalogue; null for an unknown kind.
pub fn create_scene_object_v(kind: &JsVal, existing: &JsVal, placement: &JsVal) -> Result<JsVal, Thrown> {
	let k = kind.str().unwrap_or("");
	if ["cutout", "mesh", "sculpt"].contains(&k) {
		return Ok(NULL);
	}
	let lib: [(&str, &str, f64, f64, f64); 6] = [("cube", "Cube", 1.0, 1.0, 1.0), ("sphere", "Sphere", 1.0, 1.0, 1.0), ("capsule", "Capsule", 0.7, 0.7, 1.4), ("cylinder", "Cylinder", 1.0, 1.0, 1.0), ("cone", "Cone", 1.0, 1.0, 1.0), ("plane", "Plane", 2.0, 2.0, 0.0)];
	let Some((_, label, w, d, h)) = lib.iter().find(|e| e.0 == k) else {
		if ["empty", "effect", "text", "light", "point-light", "spot-light"].contains(&k) {
			return Err(not_ported(&format!("createSceneObject of kind {k}")));
		}
		return Ok(NULL);
	};
	let pl = if placement.is_nullish() { o(vec![]) } else { placement.clone() };
	Ok(Ob::new()
		.with("id", s(fresh_object_id(k, existing)))
		.with("name", s(unique_name(label, existing)))
		.with("renderer", s(k))
		.with("x", n(limit("x", place_num(pl.get("x")))))
		.with("y", n(0.0))
		.with("z", n(limit("z", place_num(pl.get("z")))))
		.with("rot", n(limit("rot", place_num(pl.get("rot")))))
		.with("rotX", n(0.0))
		.with("rotZ", n(0.0))
		.with("scaleX", n(1.0))
		.with("scaleY", n(1.0))
		.with("scaleZ", n(1.0))
		.with("path", NULL)
		.with("color", s(GREY_BOX))
		.with("parent", NULL)
		.with("attach", NULL)
		.with("hidden", b(false))
		.with("footprint", o(vec![("width", n(*w)), ("depth", n(*d))]))
		.with("height", n(*h))
		.with("supportY", n(*h))
		.done())
}
/// `createSceneObject(kind, existing = [], placement = {}, text = undefined)`.
pub fn create_scene_object(kind: &JsVal, existing: &JsVal, placement: &JsVal, text: &JsVal) -> Res<JsVal> {
	create_scene_object_v(kind, existing, placement)
}

/// createSculptObject({ recipe, name }, existing, placement) -> { object } | { error }.
pub fn create_sculpt_object_v(arg0: &JsVal, existing: &JsVal, placement: &JsVal) -> Result<JsVal, Thrown> {
	let recipe = match normalize_sculpt_recipe(arg0.get("recipe"))? {
		Ok(r) => r,
		Err(e) => return Ok(o(vec![("error", s(e))])),
	};
	let standing = sculpt_standing_box(&recipe);
	let nm = arg0.get("name");
	let base = match nm.str() { Some(t) if !js_trim(t).is_empty() => js_trim(t).to_string(), _ => "Sculpt".into() };
	let pl = if placement.is_nullish() { o(vec![]) } else { placement.clone() };
	Ok(o(vec![("object", Ob::new()
		.with("id", s(fresh_object_id("sculpt", existing)))
		.with("name", s(unique_name(&base, existing)))
		.with("renderer", s("sculpt"))
		.with("x", n(limit("x", place_num(pl.get("x")))))
		.with("y", n(limit("y", place_num(pl.get("y")))))
		.with("z", n(limit("z", place_num(pl.get("z")))))
		.with("rot", n(wrap_angle(place_num(pl.get("rot")))))
		.with("rotX", n(0.0))
		.with("rotZ", n(0.0))
		.with("scaleX", n(1.0))
		.with("scaleY", n(1.0))
		.with("scaleZ", n(1.0))
		.with("path", NULL)
		.with("color", s(GREY_BOX))
		.with("parent", NULL)
		.with("attach", NULL)
		.with("hidden", b(false))
		.with("recipe", recipe)
		.with("footprint", standing.get("footprint").clone())
		.with("height", standing.get("height").clone())
		.done())]))
}
/// `createSculptObject({ recipe, name = "" } = {}, existing = [], placement = {})`.
pub fn create_sculpt_object(arg0: &JsVal, existing: &JsVal, placement: &JsVal) -> Res<JsVal> {
	create_sculpt_object_v(arg0, existing, placement)
}

fn descendants_of(objects: &[JsVal], id: &JsVal) -> Vec<JsVal> {
	let mut out: Vec<JsVal> = Vec::new();
	let mut seen: Vec<JsVal> = vec![id.clone()];
	let mut frontier: Vec<JsVal> = vec![id.clone()];
	while !frontier.is_empty() {
		let mut next = Vec::new();
		for o_ in objects {
			let p = o_.get("parent");
			if truthy(p) && frontier.iter().any(|f| crate::studio::attach::same_key(f, p)) && !seen.iter().any(|x| crate::studio::attach::same_key(x, o_.get("id"))) {
				seen.push(o_.get("id").clone());
				out.push(o_.clone());
				next.push(o_.get("id").clone());
			}
		}
		frontier = next;
	}
	out
}
fn find<'a>(objects: &'a [JsVal], id: &JsVal) -> Option<&'a JsVal> {
	objects.iter().find(|o_| crate::studio::attach::same_key(o_.get("id"), id))
}
/// updateSceneObject(objects, id, patch): the paths of a motion's install (a moved, turned, scaled or renamed object
/// with no children; a sculpt's recipe); a group's carried children, paths, opacity, a cutout or mesh, and look, text
/// and grasp patches are refused as not ported.
pub fn update_scene_object_v(objects: &[JsVal], id: &JsVal, patch: &JsVal) -> Result<Vec<JsVal>, Thrown> {
	let Some(target) = find(objects, id) else { return Ok(objects.to_vec()) };
	if !descendants_of(objects, id).is_empty() {
		return Err(not_ported("updateSceneObject of an object others are grouped under"));
	}
	for k in ["opacity", "light", "glow", "material", "finish", "text", "grasp"] {
		if !matches!(patch.get(k), JsVal::Undef) {
			return Err(not_ported(&format!("updateSceneObject with {k}")));
		}
	}
	if matches!(target.get("renderer").str(), Some("cutout") | Some("mesh")) {
		return Err(not_ported("updateSceneObject of a cutout or a mesh"));
	}
	let mut update = Ob::new();
	let mut shifts = false;
	for key in LIMITS {
		let pv = patch.get(key);
		if matches!(pv, JsVal::Undef) {
			continue;
		}
		let value = to_number(pv);
		if !value.is_finite() {
			continue;
		}
		let bounded = limit(key, value);
		if ["x", "y", "z"].contains(&key) && bounded - to_number(target.get(key)) != 0.0 {
			shifts = true;
		}
		if matches!(target.get(key), JsVal::Num(x) if *x == bounded) {
			continue;
		}
		update.set(key, n(bounded));
	}
	for key in ["name", "color"] {
		if let Some(t) = patch.get(key).str() {
			if !t.is_empty() && target.get(key).str() != Some(t) {
				update.set(key, s(t));
			}
		}
	}
	if let Some(hd) = patch.get("hidden").bool() {
		if hd != (target.get("hidden").bool() == Some(true)) {
			update.set("hidden", b(hd));
		}
	}
	if !matches!(patch.get("path"), JsVal::Undef) {
		if !patch.get("path").is_nullish() {
			return Err(not_ported("updateSceneObject with a path"));
		}
		if !target.get("path").is_nullish() {
			update.set("path", NULL);
		}
	} else if truthy(target.get("path")) && shifts {
		return Err(not_ported("updateSceneObject moving an object with a path"));
	}
	if target.get("renderer").str() == Some("sculpt") && !matches!(patch.get("recipe"), JsVal::Undef) {
		if let Ok(recipe) = normalize_sculpt_recipe(patch.get("recipe"))? {
			if !same_json(&recipe, target.get("recipe")) {
				let standing = sculpt_standing_box(&recipe);
				update.set("recipe", recipe);
				update.set("footprint", standing.get("footprint").clone());
				update.set("height", standing.get("height").clone());
			}
		}
	}
	if update.0.is_empty() {
		return Ok(objects.to_vec());
	}
	let up = update.done();
	Ok(objects.iter().map(|o_| if crate::studio::attach::same_key(o_.get("id"), id) { Ob::new().spread(o_).spread(&up).done() } else { o_.clone() }).collect())
}
/// `updateSceneObject(objects, id, patch)`.
pub fn update_scene_object(objects: &JsVal, id: &JsVal, patch: &JsVal) -> Res<JsVal> {
	update_scene_object_v(arr(objects), id, patch).map(a)
}
/// setSceneObjectParent(objects, id, parentId).
pub fn set_scene_object_parent_v(objects: &[JsVal], id: &JsVal, parent_id: &JsVal) -> Vec<JsVal> {
	if crate::studio::attach::same_key(id, parent_id) {
		return objects.to_vec();
	}
	if !parent_id.is_nullish() && find(objects, parent_id).is_none() {
		return objects.to_vec();
	}
	if !parent_id.is_nullish() && descendants_of(objects, id).iter().any(|o_| crate::studio::attach::same_key(o_.get("id"), parent_id)) {
		return objects.to_vec();
	}
	objects
		.iter()
		.map(|o_| {
			if !crate::studio::attach::same_key(o_.get("id"), id) {
				return o_.clone();
			}
			let parent = if parent_id.is_nullish() { NULL } else { parent_id.clone() };
			let clears = !parent.is_nullish() && !o_.get("attach").is_nullish();
			if crate::studio::attach::same_key(or(o_.get("parent"), &NULL), &parent) && !clears {
				return o_.clone();
			}
			let mut ob = Ob::new().spread(o_).with("parent", parent);
			if clears {
				ob.set("attach", NULL);
			}
			ob.done()
		})
		.collect()
}
/// `setSceneObjectParent(objects, id, parentId)`.
pub fn set_scene_object_parent(objects: &JsVal, id: &JsVal, parent_id: &JsVal) -> Res<JsVal> {
	Ok(a(set_scene_object_parent_v(arr(objects), id, parent_id)))
}
const ATTACH_BONES: [&str; 15] = ["hips", "spine", "chest", "neck", "head", "leftShoulder", "leftElbow", "leftHand", "rightShoulder", "rightElbow", "rightHand", "leftKnee", "leftFoot", "rightKnee", "rightFoot"];
/// normalizeSceneAttach: Some(null), Some({ characterId, bone }) or None (malformed).
fn normalize_attach(v: &JsVal) -> Option<JsVal> {
	if matches!(v, JsVal::Null) {
		return Some(NULL);
	}
	if !plain(v) {
		return None;
	}
	let cid = v.get("characterId").str().filter(|x| !x.is_empty())?;
	let bone = v.get("bone");
	if bone.is_nullish() {
		return Some(o(vec![("characterId", s(cid)), ("bone", NULL)]));
	}
	let bn = bone.str().filter(|x| ATTACH_BONES.contains(x))?;
	Some(o(vec![("characterId", s(cid)), ("bone", s(bn))]))
}
/// setSceneObjectAttach(objects, id, attach).
pub fn set_scene_object_attach_v(objects: &[JsVal], id: &JsVal, attach: &JsVal) -> Vec<JsVal> {
	let Some(next) = normalize_attach(attach) else { return objects.to_vec() };
	if find(objects, id).is_none() {
		return objects.to_vec();
	}
	objects
		.iter()
		.map(|o_| {
			if !crate::studio::attach::same_key(o_.get("id"), id) {
				return o_.clone();
			}
			let current = or(o_.get("attach"), &NULL).clone();
			if next.is_nullish() {
				return if current.is_nullish() { o_.clone() } else { Ob::new().spread(o_).with("attach", NULL).done() };
			}
			let same = !current.is_nullish() && crate::studio::attach::same_key(current.get("characterId"), next.get("characterId")) && crate::studio::attach::same_key(or(current.get("bone"), &NULL), next.get("bone"));
			let clears = !o_.get("parent").is_nullish();
			if same && !clears {
				return o_.clone();
			}
			let mut ob = Ob::new().spread(o_).with("attach", next.clone());
			if clears {
				ob.set("parent", NULL);
			}
			ob.done()
		})
		.collect()
}
/// `setSceneObjectAttach(objects, id, attach)`.
pub fn set_scene_object_attach(objects: &JsVal, id: &JsVal, attach: &JsVal) -> Res<JsVal> {
	Ok(a(set_scene_object_attach_v(arr(objects), id, attach)))
}
/// removeSceneObject(objects, id): its children promoted to the top level.
pub fn remove_scene_object_v(objects: &[JsVal], id: &JsVal) -> Vec<JsVal> {
	let next: Vec<JsVal> = objects.iter().filter(|o_| !crate::studio::attach::same_key(o_.get("id"), id)).cloned().collect();
	if next.len() == objects.len() {
		return objects.to_vec();
	}
	next.into_iter().map(|o_| if crate::studio::attach::same_key(o_.get("parent"), id) { Ob::new().spread(&o_).with("parent", NULL).done() } else { o_ }).collect()
}
/// `removeSceneObject(objects, id)`.
pub fn remove_scene_object(objects: &JsVal, id: &JsVal) -> Res<JsVal> {
	Ok(a(remove_scene_object_v(arr(objects), id)))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("createSceneObject", |call: &mut Call| {
			let kind: JsVal = call.arg(0);
			let existing: JsVal = call.arg(1);
			let placement: JsVal = call.arg(2);
			let text: JsVal = call.arg(3);
			let result_ = create_scene_object(&kind, &existing, &placement, &text);
			call.done(result_)
		}),
		("createSculptObject", |call: &mut Call| {
			let arg0: JsVal = call.arg(0);
			let existing: JsVal = call.arg(1);
			let placement: JsVal = call.arg(2);
			let result_ = create_sculpt_object(&arg0, &existing, &placement);
			call.done(result_)
		}),
		("updateSceneObject", |call: &mut Call| {
			let objects: JsVal = call.arg(0);
			let id: JsVal = call.arg(1);
			let patch: JsVal = call.arg(2);
			let result_ = update_scene_object(&objects, &id, &patch);
			call.done(result_)
		}),
		("setSceneObjectParent", |call: &mut Call| {
			let objects: JsVal = call.arg(0);
			let id: JsVal = call.arg(1);
			let parent_id: JsVal = call.arg(2);
			let result_ = set_scene_object_parent(&objects, &id, &parent_id);
			call.done(result_)
		}),
		("setSceneObjectAttach", |call: &mut Call| {
			let objects: JsVal = call.arg(0);
			let id: JsVal = call.arg(1);
			let attach: JsVal = call.arg(2);
			let result_ = set_scene_object_attach(&objects, &id, &attach);
			call.done(result_)
		}),
		("removeSceneObject", |call: &mut Call| {
			let objects: JsVal = call.arg(0);
			let id: JsVal = call.arg(1);
			let result_ = remove_scene_object(&objects, &id);
			call.done(result_)
		}),
	]
}
