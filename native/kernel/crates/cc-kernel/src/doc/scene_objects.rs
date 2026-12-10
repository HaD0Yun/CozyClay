//! `src/scene-objects.js`, translated: the catalogue an object is created from, the record every object carries,
//! the transform rules the gizmo and the inspector both go through, and the storage reader. Function by function in
//! the JS's order, with the JS names in the doc lines.
//!
//! What the JS imported is read from the modules that already hold it in Rust: the route (cc-view object_path), the
//! light, glow and words of a record (cc-gpu lights, text), an effect's emitter (cc-lang effect_record), a sculpt's
//! recipe (cc-shape recipe), the turns (cc-view three_object and handles::three), the parent walk of a hidden record
//! (cc-view props). The small record rules no crate had are translated here beside their user: `retireObjectKind`
//! (retired-kinds.js), `objectGraspFields` / `objectGraspPatch` (object-grasp.js), `madeFields` (object-made.js) and
//! `objectLookFields` / `objectLookPatch` (object-look.js, over cc-gpu's light and glow).
//!
//! A JS function that answers "the same array" or a record of its input answers it here by index (mod.rs): `None`
//! is "the same array", and a `Slot::Same(i)` is input record `i`, so the page keeps its references.

use std::cell::Cell;

use cc_doc::json::{parse, Value};
use cc_doc::math;
use cc_gpu::lights::{js_number, light_library_entry, normalize_object_glow, normalize_object_light, to_fixed};
use cc_view::scene::three_object as t;

use super::material_presets::{object_material_fields, object_material_keys, object_material_patch};

pub const GREY_BOX: &str = "#c2c6c8";
pub const SCENE_STORAGE_KEY: &str = "cozyclay.scene.v1";
pub const SCENE_QUARANTINE_KEY: &str = "cozyclay.scene.v1.quarantine";
pub const SCENE_VERSION: f64 = 1.0;
pub const CUTOUT_KIND: &str = "cutout";
pub const CUTOUT_THICKNESS: f64 = 0.02;
pub const CUTOUT_DEFAULT_HEIGHT: f64 = 1.8;
const CUTOUT_HEIGHT_MIN: f64 = 0.05;
const CUTOUT_ASPECT_MIN: f64 = 0.02;
const CUTOUT_ASPECT_MAX: f64 = 50.0;
const CUTOUT_TINT: &str = "#ffffff";
pub const MESH_KIND: &str = "mesh";
/// scene-mesh.js MESH_DEFAULT_HEIGHT, MESH_HEIGHT_MIN.
const MESH_DEFAULT_HEIGHT: f64 = 1.0;
const MESH_HEIGHT_MIN: f64 = 0.05;
pub const SCULPT_KIND: &str = "sculpt";
pub const EMPTY_KIND: &str = "empty";
pub const EMPTY_MARKER_SIZE: f64 = 0.3;
pub const LIGHT_KIND: &str = "light";
pub const TEXT_KIND: &str = "text";
pub const EFFECT_KIND: &str = "effect";
const CUTOUT_STRETCH_MIN: f64 = 0.1;
const CUTOUT_STRETCH_MAX: f64 = 10.0;
const OBJECT_OPACITY_MIN: f64 = 0.05;
const DEG: f64 = math::PI / 180.0;
const TRANSLATE_SNAP: f64 = 0.05;
const ROTATE_SNAP: f64 = 5.0;
const SCALE_SNAP: f64 = 0.05;
const OVERLAP_EPS: f64 = 1e-4;

/// SCENE_ATTACH_BONES: the frames a prop can be pinned to on a character (the app's IK track ids).
pub const SCENE_ATTACH_BONES: [&str; 15] = ["hips", "spine", "chest", "neck", "head", "leftShoulder", "leftElbow", "leftHand", "rightShoulder", "rightElbow", "rightHand", "leftKnee", "leftFoot", "rightKnee", "rightFoot"];

thread_local! {
	/// studio-elements.js object.position / object.scale envelopes: WORLD.position and WORLD.scale of the page's
	/// world scale (world-scale.js; "room" unless the page was opened with another). The request sets it (mod.rs).
	static WORLD: Cell<(f64, f64)> = const { Cell::new((240.0, 100.0)) };
}
pub fn set_world(position: f64, scale: f64) {
	WORLD.with(|w| w.set((position, scale)));
}
fn world() -> (f64, f64) {
	WORLD.with(Cell::get)
}

// ---- JS arithmetic ------------------------------------------------------------------------------------------------

/// Math.max / Math.min: NaN in, NaN out.
pub fn js_max(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else {
		a.max(b)
	}
}
pub fn js_min(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else {
		a.min(b)
	}
}
/// `clamp(value, min, max)` = Math.min(max, Math.max(min, value)).
pub fn clamp(value: f64, min: f64, max: f64) -> f64 {
	js_min(max, js_max(min, value))
}
/// `Number(v)`; None is undefined.
pub fn num(v: Option<&Value>) -> f64 {
	js_number(v)
}
/// `Number(v) || 0`.
fn or0(v: Option<&Value>) -> f64 {
	let n = num(v);
	if n.is_nan() || n == 0.0 {
		0.0
	} else {
		n
	}
}
/// `v ?? fallback` read as a number (the JS does arithmetic on it).
fn num_or(v: Option<&Value>, fallback: f64) -> f64 {
	match v {
		None | Some(Value::Null) => fallback,
		some => num(some),
	}
}
/// JS truthiness of a field.
pub fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(x)) => *x != 0.0 && !x.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}
/// `x !== 0 && !isNaN(x)`: a number read as a condition.
fn yes(x: f64) -> bool {
	x != 0.0 && !x.is_nan()
}
fn same(a: Option<&Value>, b: Option<&Value>) -> bool {
	// `a === b` on the values a record holds (numbers, strings, booleans, null; NaN is never equal)
	match (a, b) {
		(None, None) => true,
		(Some(x), Some(y)) => x == y,
		_ => false,
	}
}
/// `JSON.stringify(v ?? null)`.
fn json_or_null(v: Option<&Value>) -> String {
	v.cloned().unwrap_or(Value::Null).to_json()
}
/// `Object.keys(value)` spread into an object (`{ ...value }`): an object's fields, a string's characters, an
/// array's items by index; nothing for anything else.
fn spread_into(target: &mut Value, value: Option<&Value>) {
	match value {
		Some(Value::Obj(fields)) => {
			for (k, v) in fields {
				target.set(k, v.clone());
			}
		}
		Some(Value::Arr(items)) => {
			for (i, v) in items.iter().enumerate() {
				target.set(&i.to_string(), v.clone());
			}
		}
		Some(Value::Str(s)) => {
			for (i, c) in s.chars().enumerate() {
				target.set(&i.to_string(), Value::str(c.to_string()));
			}
		}
		_ => {}
	}
}
/// JS `String.prototype.trim`.
pub fn js_trim(s: &str) -> &str {
	s.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}')
}
/// JS `s.slice(0, max)` (UTF-16 code units; a pair cut in half is left out).
fn slice_units(s: &str, max: usize) -> String {
	let mut used = 0;
	let mut out = String::new();
	for c in s.chars() {
		used += c.len_utf16();
		if used > max {
			break;
		}
		out.push(c);
	}
	out
}
/// A value as a template literal writes it (`${v}`).
fn template(v: Option<&Value>) -> String {
	match v {
		None => "undefined".into(),
		Some(Value::Null) => "null".into(),
		Some(Value::Str(s)) => s.clone(),
		Some(Value::Bool(b)) => b.to_string(),
		Some(Value::Num(n)) => cc_doc::json::fmt_number(*n),
		Some(Value::Arr(_)) => v.unwrap().to_json().trim_start_matches('[').trim_end_matches(']').replace('"', ""),
		Some(Value::Obj(_)) => "[object Object]".into(),
	}
}
fn id_of(o: &Value) -> Option<&Value> {
	o.get("id")
}
fn renderer_of(o: &Value) -> Option<&str> {
	o.get("renderer").and_then(Value::as_str)
}

/// wrapAngle(deg): degrees folded into the rotation envelope (-180..180).
pub fn wrap_angle(deg: f64) -> f64 {
	let (min, span) = (-180.0, 360.0);
	((((deg - min) % span) + span) % span) + min
}
/// snapTo(value, step): to a detent and that detent's own precision; 0 is no detent but still four decimals.
pub fn snap_to(value: f64, step: f64) -> f64 {
	to_fixed(if step > 0.0 { math::round(value / step) * step } else { value }, 4)
}
/// TRANSFORM_LIMITS[key](value); None for a key that is no transform channel.
pub fn transform_limit(key: &str, value: f64) -> Option<f64> {
	let (position, scale) = world();
	Some(match key {
		"x" | "z" => clamp(value, -position, position),
		"y" => clamp(value, 0.0, position),
		"rot" | "rotX" | "rotZ" => wrap_angle(value),
		"scaleX" | "scaleY" | "scaleZ" => clamp(value, 0.01, scale),
		_ => return None,
	})
}
fn lim(key: &str, value: f64) -> f64 {
	transform_limit(key, value).expect("a transform channel")
}
const TRANSFORM_KEYS: [&str; 9] = ["x", "y", "z", "rot", "rotX", "rotZ", "scaleX", "scaleY", "scaleZ"];

// ---- the catalogue ------------------------------------------------------------------------------------------------

fn entry(kind: &str, label: &str, group: &str, width: f64, depth: f64, height: f64, color: &str) -> Value {
	Value::obj(vec![
		("kind", Value::str(kind)),
		("label", Value::str(label)),
		("group", Value::str(group)),
		("footprint", Value::obj(vec![("width", Value::Num(width)), ("depth", Value::Num(depth))])),
		("height", Value::Num(height)),
		("color", Value::str(color)),
	])
}
/// OBJECT_LIBRARY: what you can create.
pub fn object_library() -> Vec<Value> {
	vec![
		entry("cube", "Cube", "Primitives", 1.0, 1.0, 1.0, GREY_BOX),
		entry("sphere", "Sphere", "Primitives", 1.0, 1.0, 1.0, GREY_BOX),
		entry("capsule", "Capsule", "Primitives", 0.7, 0.7, 1.4, GREY_BOX),
		entry("cylinder", "Cylinder", "Primitives", 1.0, 1.0, 1.0, GREY_BOX),
		entry("cone", "Cone", "Primitives", 1.0, 1.0, 1.0, GREY_BOX),
		entry("plane", "Plane", "Primitives", 2.0, 2.0, 0.0, GREY_BOX),
	]
}
fn cutout_entry() -> Value {
	entry(CUTOUT_KIND, "Cutout", "Images", 1.0, CUTOUT_THICKNESS, CUTOUT_DEFAULT_HEIGHT, CUTOUT_TINT)
}
fn mesh_entry() -> Value {
	entry(MESH_KIND, "Model", "Models", 1.0, 1.0, MESH_DEFAULT_HEIGHT, "#c49a6c")
}
fn sculpt_entry() -> Value {
	entry(SCULPT_KIND, "Sculpt", "Sculpts", 1.0, 1.0, 1.0, "#c2c6c8")
}
fn empty_entry() -> Value {
	entry(EMPTY_KIND, "Empty", "Primitives", 0.0, 0.0, 0.0, "#ffffff")
}
/// effects/effect-record.js EFFECT_ENTRY.
fn effect_entry() -> Value {
	entry(EFFECT_KIND, "Effect", "Effects", 0.0, 0.0, 0.0, "#7fd4f0")
}
/// text/text-record.js TEXT_ENTRY.
fn text_entry() -> Value {
	entry(TEXT_KIND, "Text", "Text", 1.0, 0.005, 0.3, GREY_BOX)
}
const LIGHT_MENU_KINDS: [&str; 3] = ["point-light", "spot-light", "directional-light"];

/// isEmptyObject(object): a record that is only a node (an empty, or a practical light).
pub fn is_empty_object(object: &Value) -> bool {
	matches!(renderer_of(object), Some(EMPTY_KIND) | Some(LIGHT_KIND))
}

/// OBJECT_MENU_ENTRIES: the empty, the library, a text, the three lights and the effect emitter.
pub fn object_menu_entries() -> Vec<Value> {
	let mut out = vec![empty_entry()];
	out.extend(object_library());
	out.push(text_entry());
	out.extend(LIGHT_MENU_KINDS.iter().map(|k| light_library_entry(k)));
	out.push(effect_entry());
	out
}

/// objectLibraryEntry(kind): the entry of every kind that can exist in a scene.
fn object_library_entry(kind: Option<&Value>) -> Option<Value> {
	let kind = kind?.as_str()?;
	match kind {
		CUTOUT_KIND => return Some(cutout_entry()),
		MESH_KIND => return Some(mesh_entry()),
		SCULPT_KIND => return Some(sculpt_entry()),
		EMPTY_KIND => return Some(empty_entry()),
		EFFECT_KIND => return Some(effect_entry()),
		TEXT_KIND => return Some(text_entry()),
		_ => {}
	}
	if let Some(found) = object_library().into_iter().find(|e| e.get("kind").and_then(Value::as_str) == Some(kind)) {
		return Some(found);
	}
	Some(light_library_entry(kind)).filter(|e| !e.is_null())
}
fn entry_str<'a>(entry: &'a Value, key: &str) -> &'a str {
	entry.get(key).and_then(Value::as_str).unwrap_or("")
}
/// `entry.renderer ?? entry.kind`.
fn entry_renderer(entry: &Value) -> &str {
	entry.get("renderer").and_then(Value::as_str).unwrap_or_else(|| entry_str(entry, "kind"))
}
fn entry_height(entry: &Value) -> f64 {
	entry.get("height").and_then(Value::as_f64).unwrap_or(0.0)
}

/// supportHeightForObject(object): the authored walkable surface (`supportY ?? height`, the entry's when absent).
pub fn support_height_for_object(object: &Value) -> f64 {
	if !matches!(object, Value::Obj(_)) {
		return 0.0;
	}
	let entry = object_library_entry(object.get("renderer"));
	let pick = [object.get("supportY"), object.get("height")].into_iter().find(|v| !matches!(v, None | Some(Value::Null))).flatten();
	let local = match pick {
		Some(v) => num(Some(v)),
		None => entry.as_ref().and_then(|e| e.get("height")).map_or(f64::NAN, |h| num(Some(h))),
	};
	if local.is_finite() {
		local
	} else {
		0.0
	}
}

fn cutout_height(v: f64) -> f64 {
	js_max(CUTOUT_HEIGHT_MIN, v)
}
fn cutout_aspect(v: f64) -> f64 {
	clamp(v, CUTOUT_ASPECT_MIN, CUTOUT_ASPECT_MAX)
}
fn cutout_stretch(v: Option<&Value>) -> f64 {
	let n = num(v);
	if n.is_finite() {
		clamp(n, CUTOUT_STRETCH_MIN, CUTOUT_STRETCH_MAX)
	} else {
		1.0
	}
}
/// cutoutFootprint(height, aspect, stretch = 1).
pub fn cutout_footprint(height: f64, aspect: f64, stretch: f64) -> Value {
	let s = cutout_stretch(Some(&Value::Num(stretch)));
	Value::obj(vec![("width", Value::Num(cutout_height(height) * cutout_aspect(aspect) * s)), ("depth", Value::Num(CUTOUT_THICKNESS))])
}

/// normalizeSceneAttach(value): Ok(null) detached, Ok({ characterId, bone }) attached, Err(()) malformed.
fn normalize_scene_attach(value: Option<&Value>) -> Result<Value, ()> {
	let value = match value {
		Some(Value::Null) => return Ok(Value::Null),
		Some(v @ Value::Obj(_)) => v,
		_ => return Err(()),
	};
	let character = match value.get("characterId") {
		Some(Value::Str(c)) if !c.is_empty() => c.clone(),
		_ => return Err(()),
	};
	match value.get("bone") {
		None | Some(Value::Null) => Ok(Value::obj(vec![("characterId", Value::Str(character)), ("bone", Value::Null)])),
		Some(Value::Str(b)) if SCENE_ATTACH_BONES.contains(&b.as_str()) => Ok(Value::obj(vec![("characterId", Value::Str(character)), ("bone", Value::str(b.clone()))])),
		_ => Err(()),
	}
}

/// sceneObjectHierarchyId(id) / sceneObjectIdFromHierarchy(hierarchyId).
pub fn scene_object_hierarchy_id(id: Option<&Value>) -> String {
	format!("object:{}", template(id))
}
pub fn scene_object_id_from_hierarchy(hierarchy_id: Option<&Value>) -> Value {
	match hierarchy_id {
		Some(Value::Str(h)) if h.starts_with("object:") => Value::str(&h["object:".len()..]),
		_ => Value::Null,
	}
}

/// object-made.js freshObjectId(base, existing): `base`, `base-2`, ... the first one no row has and the page's
/// objects document never held (`held`, the ledger the page keeps).
pub fn fresh_object_id(base: &str, existing: &[Value], held: &[String]) -> String {
	let taken = |id: &str| existing.iter().any(|r| r.get("id").and_then(Value::as_str) == Some(id)) || held.iter().any(|h| h == id);
	let mut id = base.to_string();
	let mut n = 2;
	while taken(&id) {
		id = format!("{base}-{n}");
		n += 1;
	}
	id
}
/// `let name = base; for (n = 2; names.has(name); n++) name = `${base} ${n}``.
fn unique_name(base: &str, existing: &[Value]) -> String {
	let taken = |name: &str| existing.iter().any(|r| r.get("name").and_then(Value::as_str) == Some(name));
	let mut name = base.to_string();
	let mut n = 2;
	while taken(&name) {
		name = format!("{base} {n}");
		n += 1;
	}
	name
}
/// `typeof name === "string" && name.trim() ? name.trim() : fallback`.
fn given_name(name: Option<&Value>, fallback: &str) -> String {
	match name.and_then(Value::as_str).map(js_trim) {
		Some(t) if !t.is_empty() => t.to_string(),
		_ => fallback.to_string(),
	}
}

// ---- the record parts of other modules ------------------------------------------------------------------------

/// object-look.js objectLookFields(record, entry).
fn object_look_fields(record: &Value, entry: &Value) -> Vec<(String, Value)> {
	let mut out = vec![];
	let renderer = entry_renderer(entry);
	if renderer == LIGHT_KIND {
		let hint = record.get("light").and_then(|l| l.get("type")).filter(|v| !v.is_null()).or_else(|| entry.get("light").and_then(|l| l.get("type")));
		out.push(("light".to_string(), normalize_object_light(record.get("light"), hint.and_then(Value::as_str))));
	}
	let glow = normalize_object_glow(record.get("glow"));
	if !glow.is_null() {
		out.push(("glow".to_string(), glow));
	}
	if record.get("showOnlyInTake") == Some(&Value::Bool(true)) {
		out.push(("showOnlyInTake".to_string(), Value::Bool(true)));
	}
	out.extend(object_material_fields(record, Some(renderer)));
	out
}
/// object-look.js objectLookPatch(object, patch).
fn object_look_patch(object: &Value, patch: &Value) -> Vec<(String, Value)> {
	let mut update = vec![];
	let light = patch.get("light");
	if truthy(light) && matches!(light, Some(Value::Obj(_)) | Some(Value::Arr(_))) && renderer_of(object) == Some(LIGHT_KIND) {
		let mut merged = Value::Obj(vec![]);
		spread_into(&mut merged, object.get("light"));
		spread_into(&mut merged, light);
		let next = normalize_object_light(Some(&merged), object.get("light").and_then(|l| l.get("type")).and_then(Value::as_str));
		if Some(next.to_json()) != object.get("light").map(Value::to_json) {
			update.push(("light".to_string(), next));
		}
	}
	if let Some(glow) = patch.get("glow") {
		let next = if glow.is_null() {
			Value::Null
		} else {
			let mut merged = Value::Obj(vec![]);
			spread_into(&mut merged, object.get("glow").filter(|g| !g.is_null()));
			spread_into(&mut merged, Some(glow));
			normalize_object_glow(Some(&merged))
		};
		if next.to_json() != json_or_null(object.get("glow")) {
			update.push(("glow".to_string(), next));
		}
	}
	update.extend(object_material_patch(object, patch));
	update
}

/// object-grasp.js `vec(v, limit)`.
fn grasp_vec(v: Option<&Value>, limit: f64) -> Option<[f64; 3]> {
	let items = v?.as_arr()?;
	if items.len() != 3 {
		return None;
	}
	let mut out = [0.0; 3];
	for (i, item) in items.iter().enumerate() {
		let x = item.as_finite()?;
		if x.abs() > limit {
			return None;
		}
		out[i] = math::round(x * 1e4) / 1e4;
	}
	Some(out)
}
fn grasp_dir(v: Option<&Value>) -> Option<[f64; 3]> {
	let u = grasp_vec(v, 1e3)?;
	let n = math::hypot_of(&u);
	(n > 1e-6).then(|| u.map(|x| math::round((x / n) * 1e4) / 1e4))
}
fn nums(v: [f64; 3]) -> Value {
	Value::Arr(v.iter().map(|x| Value::Num(*x)).collect())
}
fn grasp_name_ok(name: &str) -> bool {
	!name.is_empty() && name.chars().count() <= 32 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}
/// object-grasp.js normalizeObjectGrasp(value): the repaired sockets, or null.
fn normalize_object_grasp(value: Option<&Value>) -> Value {
	let Some(Value::Obj(fields)) = value else { return Value::Null };
	let mut out: Vec<(String, Value)> = vec![];
	for (name, s) in fields {
		if out.len() >= 8 || !grasp_name_ok(name) || !matches!(s, Value::Obj(_) | Value::Arr(_)) {
			continue;
		}
		let Some(at) = grasp_vec(s.get("at"), 10.0) else { continue };
		let mut socket = Value::obj(vec![("at", nums(at))]);
		for k in ["axis", "from", "thumb"] {
			if let Some(d) = grasp_dir(s.get(k)) {
				socket.set(k, nums(d));
			}
		}
		out.push((name.clone(), socket));
	}
	if out.is_empty() {
		Value::Null
	} else {
		Value::Obj(out)
	}
}
/// object-grasp.js objectGraspFields(record).
fn object_grasp_fields(record: &Value) -> Vec<(String, Value)> {
	let grasp = normalize_object_grasp(record.get("grasp"));
	if grasp.is_null() {
		vec![]
	} else {
		vec![("grasp".to_string(), grasp)]
	}
}
/// object-grasp.js objectGraspPatch(object, patch).
fn object_grasp_patch(object: &Value, patch: &Value) -> Vec<(String, Value)> {
	let Some(given) = patch.get("grasp") else { return vec![] };
	let next = if given.is_null() { Value::Null } else { normalize_object_grasp(Some(given)) };
	if next.to_json() == json_or_null(object.get("grasp")) {
		vec![]
	} else {
		vec![("grasp".to_string(), next)]
	}
}

/// object-made.js `text(value, max)`.
fn made_text(value: Option<&Value>, max: usize) -> Option<String> {
	let t = js_trim(value?.as_str()?);
	(!t.is_empty()).then(|| slice_units(t, max))
}
/// object-made.js madeFields(record): the made and note fields, repaired; absent when none.
fn made_fields(record: &Value) -> Vec<(String, Value)> {
	let mut out = vec![];
	if let Some(made @ Value::Obj(_)) = record.get("made") {
		let mut kept: Vec<(String, Value)> = vec![];
		if let Some(by) = made_text(made.get("by"), 16) {
			kept.push(("by".into(), Value::Str(by)));
		}
		if let Some(turn) = made.get("turn").and_then(Value::as_f64) {
			if turn.fract() == 0.0 && turn.abs() <= 9007199254740991.0 && turn > 0.0 {
				kept.push(("turn".into(), Value::Num(turn)));
			}
		}
		for key in ["motion", "prop", "card"] {
			if let Some(v) = made_text(made.get(key), 80) {
				kept.push((key.into(), Value::Str(v)));
			}
		}
		if !kept.is_empty() {
			out.push(("made".to_string(), Value::Obj(kept)));
		}
	}
	if let Some(note) = made_text(record.get("note"), 120) {
		out.push(("note".to_string(), Value::Str(note)));
	}
	out
}

/// effects/effect-record.js effectFields(record).
fn effect_fields(record: &Value) -> Vec<(String, Value)> {
	if renderer_of(record) == Some(EFFECT_KIND) {
		vec![("effect".to_string(), cc_lang::effect_record::normalize_effect(record.get("effect")))]
	} else {
		vec![]
	}
}

/// text/text-record.js textFields(record): the repaired words and the box measured from them.
fn text_fields(record: &Value) -> Vec<(String, Value)> {
	if renderer_of(record) != Some(TEXT_KIND) {
		return vec![];
	}
	let text = cc_gpu::text::normalize_text(record.get("text").unwrap_or(&Value::Null));
	let (width, height, _) = cc_gpu::text::layout(&text);
	let round = |n: f64| to_fixed(n, 4);
	let words = Value::obj(vec![("value", Value::str(text.value.clone())), ("size", Value::Num(text.size)), ("depth", Value::Num(text.depth)), ("align", Value::str(text.align.clone()))]);
	vec![
		("text".to_string(), words),
		("footprint".to_string(), Value::obj(vec![("width", Value::Num(round(width))), ("depth", Value::Num(round(js_max(text.depth, 0.005))))])),
		("height".to_string(), Value::Num(round(height))),
		("supportY".to_string(), Value::Num(round(height))),
	]
}
/// text/text-record.js textPatch(object, patch).
fn text_patch(object: &Value, patch: &Value) -> Vec<(String, Value)> {
	let given = patch.get("text");
	if renderer_of(object) != Some(TEXT_KIND) || !truthy(given) || !matches!(given, Some(Value::Obj(_)) | Some(Value::Arr(_))) {
		return vec![];
	}
	let mut merged = Value::Obj(vec![]);
	spread_into(&mut merged, object.get("text"));
	spread_into(&mut merged, given);
	let fields = text_fields(&Value::obj(vec![("renderer", Value::str(TEXT_KIND)), ("text", merged)]));
	if Some(fields[0].1.to_json()) == object.get("text").map(Value::to_json) {
		vec![]
	} else {
		fields
	}
}

/// retired-kinds.js RETIRED_KINDS: (renderer, width, depth, height).
const RETIRED_KINDS: [(&str, f64, f64, f64); 3] = [("chair", 0.6, 0.6, 1.15), ("car", 1.8, 4.5, 1.4), ("small-plane", 3.4, 3.6, 1.4)];
/// retired-kinds.js retireObjectKind(record): a record of a retired kind as the cube that stands in for it.
pub fn retire_object_kind(record: &Value) -> Value {
	let Some(&(_, width, depth, height)) = RETIRED_KINDS.iter().find(|(k, ..)| Some(*k) == renderer_of(record)) else { return record.clone() };
	let single = if record.get("scaleX").is_none() && record.get("scaleY").is_none() && record.get("scaleZ").is_none() { num(record.get("scale")) } else { f64::NAN };
	let axis = |value: Option<&Value>| {
		let n = match value {
			None => {
				if single.is_finite() {
					single
				} else {
					1.0
				}
			}
			some => num(some),
		};
		if n.is_finite() {
			n
		} else {
			1.0
		}
	};
	let mut out = record.clone();
	out.remove("scale");
	out.set("renderer", Value::str("cube"));
	out.set("scaleX", Value::Num(axis(record.get("scaleX")) * width));
	out.set("scaleY", Value::Num(axis(record.get("scaleY")) * height));
	out.set("scaleZ", Value::Num(axis(record.get("scaleZ")) * depth));
	out.set("footprint", Value::obj(vec![("width", Value::Num(1.0)), ("depth", Value::Num(1.0))]));
	out.set("height", Value::Num(1.0));
	out.set("supportY", Value::Num(1.0));
	out
}

/// object-path.js createObjectPath(value) as the record stores it (null when it cannot describe travel).
fn create_object_path(value: Option<&Value>) -> Value {
	value.and_then(cc_view::scene::object_path::create_object_path).map_or(Value::Null, |p| path_value(&p))
}
/// object-path.js translateObjectPath(path, delta).
fn translate_object_path(path: &Value, delta: [f64; 3]) -> Value {
	let d = delta.map(|x| if x.is_finite() { x } else { 0.0 });
	cc_view::scene::object_path::translate_object_path(path, d[0], d[1], d[2]).map_or(Value::Null, |p| path_value(&p))
}
fn path_value(p: &cc_view::scene::object_path::ObjectPath) -> Value {
	let timing = p.timing.as_ref().map_or(Value::Null, |tm| {
		Value::obj(vec![
			("cuts", Value::Arr(tm.cuts.iter().map(|(t, d)| Value::obj(vec![("t", Value::Num(*t)), ("d", Value::Num(*d))])).collect())),
			("envelopes", Value::Arr(tm.envelopes.iter().map(|e| Value::Arr(e.iter().map(|v| Value::Num(*v)).collect())).collect())),
		])
	});
	Value::obj(vec![
		("points", Value::Arr(p.points.iter().map(|q| Value::obj(vec![("x", Value::Num(q.x)), ("y", Value::Num(q.y)), ("z", Value::Num(q.z))])).collect())),
		("marks", Value::Arr(p.marks.iter().map(|m| Value::obj(vec![("t", Value::Num(m.t)), ("bank", Value::Num(m.bank)), ("pitch", Value::Num(m.pitch))])).collect())),
		("timing", timing),
		("speed", Value::Num(p.speed)),
		("faceTravel", Value::Bool(p.face_travel)),
		("loop", Value::Bool(p.r#loop)),
		("extend", Value::Bool(p.extend)),
	])
}

/// sculpt-recipe.js normalizeSculptRecipe(recipe): Ok(recipe) or Err(the refusal's words).
fn normalize_sculpt_recipe(recipe: Option<&Value>) -> Result<Value, String> {
	let out = cc_shape::recipe::normalize_sculpt_recipe(recipe.unwrap_or(&Value::Null));
	if out.get("ok") == Some(&Value::Bool(true)) {
		Ok(out.get("recipe").cloned().unwrap_or(Value::Null))
	} else {
		Err(out.get("error").and_then(Value::as_str).unwrap_or("").to_string())
	}
}
/// sculpt-recipe.js sculptStandingBox(recipe): [footprint, height].
fn sculpt_standing_box(recipe: &Value) -> Vec<(String, Value)> {
	match cc_shape::recipe::sculpt_standing_box(recipe) {
		Value::Obj(fields) => fields,
		_ => vec![],
	}
}

fn set_all(target: &mut Value, fields: Vec<(String, Value)>) {
	for (k, v) in fields {
		target.set(&k, v);
	}
}

// ---- creating -----------------------------------------------------------------------------------------------------

fn placed(record: &mut Vec<(&'static str, Value)>, placement: Option<&Value>, y: f64, rot_wrap_only: bool) {
	let p = |k: &str| placement.and_then(|p| p.get(k));
	record.push(("x", Value::Num(lim("x", or0(p("x"))))));
	record.push(("y", Value::Num(y)));
	record.push(("z", Value::Num(lim("z", or0(p("z"))))));
	let _ = rot_wrap_only; // TRANSFORM_LIMITS.rot is wrapAngle: the two spellings of the JS are one rule
	record.push(("rot", Value::Num(wrap_angle(or0(p("rot"))))));
	for (k, v) in [("rotX", 0.0), ("rotZ", 0.0), ("scaleX", 1.0), ("scaleY", 1.0), ("scaleZ", 1.0)] {
		record.push((k, Value::Num(v)));
	}
	record.push(("path", Value::Null));
}

/// createSceneObject(kind, existing, placement, text): a fresh object of a catalogue kind, or null.
pub fn create_scene_object(kind: Option<&Value>, existing: &[Value], placement: Option<&Value>, text: Option<&Value>, held: &[String]) -> Value {
	let k = kind.and_then(Value::as_str).unwrap_or("");
	if matches!(k, CUTOUT_KIND | MESH_KIND | SCULPT_KIND) {
		return Value::Null;
	}
	let Some(entry) = object_library_entry(kind) else { return Value::Null };
	let label = entry_str(&entry, "label").to_string();
	let name = unique_name(&label, existing);
	let id = fresh_object_id(&template(kind), existing, held);
	let mut fields: Vec<(&'static str, Value)> = vec![("id", Value::Str(id)), ("name", Value::Str(name)), ("renderer", Value::str(entry.get("renderer").and_then(Value::as_str).unwrap_or(k)))];
	let place_y = entry.get("placeY").and_then(Value::as_f64).unwrap_or(0.0);
	placed(&mut fields, placement, place_y, false);
	fields.push(("color", entry.get("color").cloned().unwrap_or(Value::Null)));
	fields.push(("parent", Value::Null));
	fields.push(("attach", Value::Null));
	fields.push(("hidden", Value::Bool(false)));
	fields.push(("footprint", entry.get("footprint").cloned().unwrap_or(Value::Null)));
	fields.push(("height", Value::Num(entry_height(&entry))));
	fields.push(("supportY", Value::Num(entry_height(&entry))));
	let mut record = Value::obj(fields);
	set_all(&mut record, object_look_fields(&Value::Obj(vec![]), &entry));
	set_all(&mut record, effect_fields(&Value::obj(vec![("renderer", Value::str(k))])));
	let mut text_source = Value::obj(vec![("renderer", Value::str(k))]);
	if let Some(t) = text {
		text_source.set("text", t.clone());
	}
	set_all(&mut record, text_fields(&text_source));
	record
}

/// createCutoutObject(options, existing, placement): a fresh cutout card for an imported picture, or null.
pub fn create_cutout_object(options: Option<&Value>, existing: &[Value], placement: Option<&Value>, held: &[String]) -> Value {
	let o = |k: &str| options.and_then(|o| o.get(k));
	let Some(Value::Str(asset_id)) = o("assetId") else { return Value::Null };
	if asset_id.is_empty() {
		return Value::Null;
	}
	let picture_aspect = cutout_aspect(o("aspect").map_or(1.0, |a| num(Some(a))));
	let card_height = cutout_height(o("height").map_or(CUTOUT_DEFAULT_HEIGHT, |h| num(Some(h))));
	if !picture_aspect.is_finite() || !card_height.is_finite() {
		return Value::Null;
	}
	let card_stretch = cutout_stretch(o("stretch"));
	let base = given_name(o("name"), "Cutout");
	let name = unique_name(&base, existing);
	let id = fresh_object_id(CUTOUT_KIND, existing, held);
	let mut fields: Vec<(&'static str, Value)> = vec![("id", Value::Str(id)), ("name", Value::Str(name)), ("renderer", Value::str(CUTOUT_KIND))];
	placed(&mut fields, placement, 0.0, false);
	fields.push(("color", Value::str(CUTOUT_TINT)));
	fields.push(("parent", Value::Null));
	fields.push(("attach", Value::Null));
	fields.push(("hidden", Value::Bool(false)));
	fields.push(("assetId", Value::str(asset_id.clone())));
	let source = match o("sourceAssetId") {
		Some(Value::Str(s)) if !s.is_empty() => s.clone(),
		_ => asset_id.clone(),
	};
	fields.push(("sourceAssetId", Value::Str(source)));
	fields.push(("matteAssetId", Value::str(o("matteAssetId").and_then(Value::as_str).unwrap_or(""))));
	let matte = num(o("matteScale"));
	fields.push(("matteScale", Value::Num(if matte.is_finite() { matte } else { 1.0 })));
	fields.push(("aspect", Value::Num(picture_aspect)));
	fields.push(("stretch", Value::Num(card_stretch)));
	fields.push(("footprint", cutout_footprint(card_height, picture_aspect, card_stretch)));
	fields.push(("height", Value::Num(card_height)));
	Value::obj(fields)
}

fn pick_fields(object: Option<&Value>, keys: &[&str]) -> Value {
	Value::Obj(keys.iter().filter_map(|k| object.and_then(|o| o.get(k)).map(|v| (k.to_string(), v.clone()))).collect())
}
/// duplicateCutoutOptions(object).
pub fn duplicate_cutout_options(object: Option<&Value>) -> Value {
	pick_fields(object, &["assetId", "aspect", "height", "name", "sourceAssetId", "matteAssetId", "matteScale", "stretch"])
}

/// createMeshObject(options, existing, placement): a fresh imported model, or null.
pub fn create_mesh_object(options: Option<&Value>, existing: &[Value], placement: Option<&Value>, held: &[String]) -> Value {
	let o = |k: &str| options.and_then(|o| o.get(k));
	let Some(Value::Str(asset_id)) = o("assetId") else { return Value::Null };
	if asset_id.is_empty() {
		return Value::Null;
	}
	let height = match o("height") {
		None => MESH_DEFAULT_HEIGHT,
		some => js_max(MESH_HEIGHT_MIN, num(some)),
	};
	if !height.is_finite() {
		return Value::Null;
	}
	let fp = o("footprint");
	let w = fp.and_then(|f| f.get("width")).and_then(Value::as_finite);
	let d = fp.and_then(|f| f.get("depth")).and_then(Value::as_finite);
	let footprint = match (w, d) {
		(Some(w), Some(d)) if w > 0.0 && d > 0.0 => Value::obj(vec![("width", Value::Num(w)), ("depth", Value::Num(d))]),
		_ => Value::obj(vec![("width", Value::Num(height)), ("depth", Value::Num(height))]),
	};
	let base = given_name(o("name"), "Model");
	let name = unique_name(&base, existing);
	let id = fresh_object_id(MESH_KIND, existing, held);
	let mut fields: Vec<(&'static str, Value)> = vec![("id", Value::Str(id)), ("name", Value::Str(name)), ("renderer", Value::str(MESH_KIND))];
	placed(&mut fields, placement, 0.0, true);
	fields.push(("color", Value::str("#c49a6c")));
	fields.push(("parent", Value::Null));
	fields.push(("attach", Value::Null));
	fields.push(("hidden", Value::Bool(false)));
	fields.push(("assetId", Value::str(asset_id.clone())));
	fields.push(("clay", Value::Bool(o("clay") == Some(&Value::Bool(true)))));
	fields.push(("footprint", footprint));
	fields.push(("height", Value::Num(height)));
	Value::obj(fields)
}
/// duplicateMeshOptions(object).
pub fn duplicate_mesh_options(object: Option<&Value>) -> Value {
	let mut out = pick_fields(object, &["assetId", "height", "footprint", "name"]);
	out.set("clay", Value::Bool(object.and_then(|o| o.get("clay")) == Some(&Value::Bool(true))));
	out
}

/// createSculptObject(options, existing, placement): `{ object }` or `{ error }` with the recipe's refusal.
pub fn create_sculpt_object(options: Option<&Value>, existing: &[Value], placement: Option<&Value>, held: &[String]) -> Value {
	let o = |k: &str| options.and_then(|o| o.get(k));
	let recipe = match normalize_sculpt_recipe(o("recipe")) {
		Ok(r) => r,
		Err(e) => return Value::obj(vec![("error", Value::Str(e))]),
	};
	let base = given_name(o("name"), "Sculpt");
	let name = unique_name(&base, existing);
	let id = fresh_object_id(SCULPT_KIND, existing, held);
	let mut fields: Vec<(&'static str, Value)> = vec![("id", Value::Str(id)), ("name", Value::Str(name)), ("renderer", Value::str(SCULPT_KIND))];
	let y = lim("y", or0(placement.and_then(|p| p.get("y"))));
	placed(&mut fields, placement, y, true);
	fields.push(("color", Value::str("#c2c6c8")));
	fields.push(("parent", Value::Null));
	fields.push(("attach", Value::Null));
	fields.push(("hidden", Value::Bool(false)));
	let mut record = Value::obj(fields);
	let box_fields = sculpt_standing_box(&recipe);
	record.set("recipe", recipe);
	set_all(&mut record, box_fields);
	Value::obj(vec![("object", record)])
}
/// duplicateSculptOptions(object).
pub fn duplicate_sculpt_options(object: Option<&Value>) -> Value {
	pick_fields(object, &["recipe", "name"])
}

/// objectPatchFields(object): the patch keys updateSceneObject reads for this object.
pub fn object_patch_fields(object: Option<&Value>) -> Vec<&'static str> {
	let renderer = object.and_then(renderer_of);
	let mut fields: Vec<&'static str> = TRANSFORM_KEYS.to_vec();
	fields.extend(["name", "color", "hidden", "opacity", "path", "glow", "grasp"]);
	fields.extend(object_material_keys(renderer));
	match renderer {
		Some(LIGHT_KIND) => fields.push("light"),
		Some(CUTOUT_KIND) => fields.extend(["assetId", "sourceAssetId", "matteAssetId", "matteScale", "height", "aspect", "width", "stretch"]),
		Some(MESH_KIND) => fields.extend(["clay", "assetId", "height"]),
		Some(SCULPT_KIND) => fields.push("recipe"),
		Some(TEXT_KIND) => fields.push("text"),
		_ => {}
	}
	fields
}

/// descendantsOf(objects, id): indices of every object that hangs off `id`, at any depth, breadth first.
pub fn descendants_of(objects: &[Value], id: Option<&Value>) -> Vec<usize> {
	let mut out = vec![];
	let mut seen: Vec<Option<&Value>> = vec![id];
	let mut frontier: Vec<Option<&Value>> = vec![id];
	while !frontier.is_empty() {
		let mut next = vec![];
		for (i, object) in objects.iter().enumerate() {
			let parent = object.get("parent");
			if truthy(parent) && frontier.contains(&parent) && !seen.contains(&id_of(object)) {
				seen.push(id_of(object));
				out.push(i);
				next.push(id_of(object));
			}
		}
		frontier = next;
	}
	out
}

/// tidy(value): float dust snapped away, the rest kept to 1e-9.
fn tidy(value: f64) -> f64 {
	let r = math::round(value * 1e9) / 1e9;
	if r == 0.0 {
		0.0
	} else {
		r
	}
}
/// tidyAngle(deg).
pub fn tidy_angle(deg: f64) -> f64 {
	tidy(wrap_angle(tidy(deg)))
}
fn rot3(record: &Value) -> [f64; 3] {
	[num_or(record.get("rotX"), 0.0), num_or(record.get("rot"), 0.0), num_or(record.get("rotZ"), 0.0)]
}
/// orientationOf(record): euler-xyz.js quatFromEulerXYZ of the record's degrees.
fn orientation_of(record: &Value) -> t::Q {
	let r = rot3(record);
	t::q_from_euler([r[0] * DEG, r[1] * DEG, r[2] * DEG], t::Order::Xyz)
}
/// eulerNear(quaternion, near): the XYZ triple (degrees) of an orientation nearest `near`.
fn euler_near(q: t::Q, near: &Value) -> [f64; 3] {
	let e = cc_view::handles::three::euler_xyz_from_quat(q);
	let here = rot3(near);
	let c0 = [e[0] / DEG, e[1] / DEG, e[2] / DEG].map(tidy_angle);
	let c1 = [e[0] / DEG + 180.0, 180.0 - e[1] / DEG, e[2] / DEG + 180.0].map(tidy_angle);
	let distance = |tr: &[f64; 3]| tr.iter().enumerate().fold(0.0, |s, (i, v)| s + wrap_angle(v - here[i]).abs());
	if distance(&c1) < distance(&c0) {
		c1
	} else {
		c0
	}
}

/// What rigidMotionBetween answers.
#[derive(Debug, Clone)]
pub struct RigidMotion {
	pub quaternion: t::Q,
	pub matrix: [f64; 9],
	pub yaw: f64,
	pub from: [f64; 3],
	pub to: [f64; 3],
}
impl RigidMotion {
	pub fn to_value(&self) -> Value {
		let [x, y, z, w] = self.quaternion;
		let p = |v: [f64; 3]| Value::obj(vec![("x", Value::Num(v[0])), ("y", Value::Num(v[1])), ("z", Value::Num(v[2]))]);
		Value::obj(vec![
			("quaternion", Value::obj(vec![("x", Value::Num(x)), ("y", Value::Num(y)), ("z", Value::Num(z)), ("w", Value::Num(w))])),
			("matrix", Value::Arr(self.matrix.iter().map(|v| Value::Num(*v)).collect())),
			("yaw", Value::Num(self.yaw)),
			("from", p(self.from)),
			("to", p(self.to)),
		])
	}
	/// A motion a caller hands back (its matrix, from and to are what carryPointByMotion reads).
	pub fn from_value(v: &Value) -> RigidMotion {
		let p = |k: &str| {
			let o = v.get(k);
			[num(o.and_then(|o| o.get("x"))), num(o.and_then(|o| o.get("y"))), num(o.and_then(|o| o.get("z")))]
		};
		let q = v.get("quaternion");
		let qn = |k: &str| num(q.and_then(|q| q.get(k)));
		let mut matrix = [f64::NAN; 9];
		if let Some(m) = v.get("matrix").and_then(Value::as_arr) {
			for (i, x) in m.iter().take(9).enumerate() {
				matrix[i] = num(Some(x));
			}
		}
		RigidMotion { quaternion: [qn("x"), qn("y"), qn("z"), qn("w")], matrix, yaw: num(v.get("yaw")), from: p("from"), to: p("to") }
	}
}

/// rigidMotionBetween(before, after): the rigid motion from one pose to another, or None when the orientation is
/// the same.
pub fn rigid_motion_between(before: &Value, after: &Value) -> Option<RigidMotion> {
	if rot3(before) == rot3(after) {
		return None;
	}
	let mut q = t::q_mul(orientation_of(after), t::q_invert(orientation_of(before)));
	if q[3] < 0.0 {
		q = [-q[0], -q[1], -q[2], -q[3]];
	}
	if q[3] > 1.0 - 1e-15 {
		return None;
	}
	let [x, y, z, w] = q;
	let p = |o: &Value| [num_or(o.get("x"), 0.0), num_or(o.get("y"), 0.0), num_or(o.get("z"), 0.0)];
	Some(RigidMotion {
		quaternion: q,
		matrix: [
			1.0 - 2.0 * (y * y + z * z),
			2.0 * (x * y - z * w),
			2.0 * (x * z + y * w),
			2.0 * (x * y + z * w),
			1.0 - 2.0 * (x * x + z * z),
			2.0 * (y * z - x * w),
			2.0 * (x * z - y * w),
			2.0 * (y * z + x * w),
			1.0 - 2.0 * (x * x + y * y),
		],
		yaw: tidy_angle((2.0 * math::atan2(y, w)) / DEG),
		from: p(before),
		to: p(after),
	})
}

/// carryPointByMotion(point, motion): `x` and `z` as given, `y ?? 0`.
pub fn carry_point_by_motion(point: &Value, m: &RigidMotion) -> [f64; 3] {
	let dx = num(point.get("x")) - m.from[0];
	let dy = num_or(point.get("y"), 0.0) - m.from[1];
	let dz = num(point.get("z")) - m.from[2];
	let r = &m.matrix;
	[tidy(m.to[0] + r[0] * dx + r[1] * dy + r[2] * dz), tidy(m.to[1] + r[3] * dx + r[4] * dy + r[5] * dz), tidy(m.to[2] + r[6] * dx + r[7] * dy + r[8] * dz)]
}
pub fn point_value(p: [f64; 3]) -> Value {
	Value::obj(vec![("x", Value::Num(p[0])), ("y", Value::Num(p[1])), ("z", Value::Num(p[2]))])
}

/// descendantsThatTurn(objects, id): ids under `id` that turn with it (not those riding a character, nor below).
fn descendants_that_turn<'a>(objects: &'a [Value], id: Option<&'a Value>) -> Vec<Option<&'a Value>> {
	let mut out: Vec<Option<&Value>> = vec![];
	let mut frontier: Vec<Option<&Value>> = vec![id];
	while !frontier.is_empty() {
		let mut next = vec![];
		for object in objects {
			let parent = object.get("parent");
			if !truthy(parent) || !frontier.contains(&parent) || same(id_of(object), id) || out.contains(&id_of(object)) || truthy(object.get("attach")) {
				continue;
			}
			out.push(id_of(object));
			next.push(id_of(object));
		}
		frontier = next;
	}
	out
}

/// One record of a list a function answers: input record `i` as it was, or a new record.
#[derive(Debug, Clone, PartialEq)]
pub enum Slot {
	Same(usize),
	New(Value),
	/// `{ ...objects[i], ...update }`: the record's untouched fields are the caller's own.
	Edit(usize, Value),
}
pub type Slots = Vec<Slot>;

/// objectOpacity(value): 1 is solid, clamped above zero.
fn object_opacity(value: Option<&Value>) -> f64 {
	let n = num(value);
	if n.is_finite() {
		js_min(1.0, js_max(OBJECT_OPACITY_MIN, n))
	} else {
		1.0
	}
}

/// An `update` object: Object.assign semantics (a key set again keeps its first place).
struct Update(Value);
impl Update {
	fn new() -> Update {
		Update(Value::Obj(vec![]))
	}
	fn set(&mut self, key: &str, value: Value) {
		self.0.set(key, value);
	}
	fn assign(&mut self, fields: Vec<(String, Value)>) {
		set_all(&mut self.0, fields);
	}
	fn is_empty(&self) -> bool {
		self.0.as_obj().is_none_or(|f| f.is_empty())
	}
	/// `{ ...objects[index], ...update }`.
	fn onto(self, index: usize) -> Slot {
		Slot::Edit(index, self.0)
	}
}

/// updateSceneObject(objects, id, patch): None when nothing changed (the same array), else the records with
/// unchanged ones by index. A parent carries its children: a move shifts them, a turn turns them rigidly about it.
pub fn update_scene_object(objects: &[Value], id: Option<&Value>, patch: &Value) -> Option<Slots> {
	let mut changed = false;
	let target = objects.iter().find(|o| same(id_of(o), id));
	let carried: Vec<usize> = if target.is_some() { descendants_of(objects, id) } else { vec![] };
	let mut delta = [0.0f64; 3];
	if let Some(target) = target {
		for (k, axis) in ["x", "y", "z"].iter().enumerate() {
			let Some(v) = patch.get(axis) else { continue };
			let value = num(Some(v));
			if !value.is_finite() {
				continue;
			}
			delta[k] = lim(axis, value) - num(target.get(axis));
		}
	}
	let moving: Vec<Option<&Value>> = carried.iter().map(|i| id_of(&objects[*i])).collect();
	let shifts = yes(delta[0]) || yes(delta[1]) || yes(delta[2]);
	let mut turn: Option<RigidMotion> = None;
	let mut turning: Vec<Option<&Value>> = vec![];
	if let Some(target) = target {
		if !truthy(target.get("attach")) && !carried.is_empty() {
			let mut after = Value::obj(vec![
				("x", Value::Num(num_or(target.get("x"), 0.0) + delta[0])),
				("y", Value::Num(num_or(target.get("y"), 0.0) + delta[1])),
				("z", Value::Num(num_or(target.get("z"), 0.0) + delta[2])),
			]);
			for key in ["rotX", "rot", "rotZ"] {
				let value = patch.get(key).map_or(f64::NAN, |v| num(Some(v)));
				after.set(key, Value::Num(if value.is_finite() { lim(key, value) } else { num_or(target.get(key), 0.0) }));
			}
			turn = rigid_motion_between(target, &after);
			if turn.is_some() {
				turning = descendants_that_turn(objects, id);
			}
		}
	}

	let mut next: Slots = Vec::with_capacity(objects.len());
	for (index, object) in objects.iter().enumerate() {
		if !same(id_of(object), id) {
			if (!shifts && turn.is_none()) || !moving.contains(&id_of(object)) {
				next.push(Slot::Same(index));
				continue;
			}
			if let Some(turn) = turn.as_ref().filter(|_| turning.contains(&id_of(object))) {
				let mut update = Update::new();
				let orbit = carry_point_by_motion(&Value::obj(vec![("x", object.get("x").cloned().unwrap_or(Value::Null)), ("y", object.get("y").cloned().unwrap_or(Value::Null)), ("z", object.get("z").cloned().unwrap_or(Value::Null))]).without_missing(object), turn);
				for (k, axis) in ["x", "y", "z"].iter().enumerate() {
					let bounded = lim(axis, orbit[k]);
					if Value::Num(bounded) != current_or_zero(object, axis) {
						update.set(axis, Value::Num(bounded));
					}
				}
				let euler = euler_near(t::q_mul(turn.quaternion, orientation_of(object)), object);
				for (k, key) in ["rotX", "rot", "rotZ"].iter().enumerate() {
					if Value::Num(euler[k]) != current_or_zero(object, key) {
						update.set(key, Value::Num(euler[k]));
					}
				}
				if truthy(object.get("path")) && shifts {
					let moved = translate_object_path(object.get("path").unwrap(), delta);
					if moved.to_json() != json_or_null(object.get("path")) {
						update.set("path", moved);
					}
				}
				if update.is_empty() {
					next.push(Slot::Same(index));
					continue;
				}
				changed = true;
				next.push(update.onto(index));
				continue;
			}
			if !shifts {
				next.push(Slot::Same(index));
				continue;
			}
			let mut update = Update::new();
			let mut carried_delta = [0.0; 3];
			for (k, axis) in ["x", "y", "z"].iter().enumerate() {
				if !yes(delta[k]) {
					continue;
				}
				let current = num(object.get(axis));
				let bounded = lim(axis, current + delta[k]);
				if Some(&Value::Num(bounded)) == object.get(axis) {
					continue;
				}
				update.set(axis, Value::Num(bounded));
				carried_delta[k] = bounded - current;
			}
			if truthy(object.get("path")) && carried_delta.iter().any(|d| yes(*d)) {
				update.set("path", translate_object_path(object.get("path").unwrap(), carried_delta));
			}
			if update.is_empty() {
				next.push(Slot::Same(index));
				continue;
			}
			changed = true;
			next.push(update.onto(index));
			continue;
		}

		let mut update = Update::new();
		for key in TRANSFORM_KEYS {
			let Some(v) = patch.get(key) else { continue };
			let value = num(Some(v));
			if !value.is_finite() {
				continue;
			}
			let bounded = lim(key, value);
			if Some(&Value::Num(bounded)) == object.get(key) {
				continue;
			}
			update.set(key, Value::Num(bounded));
		}
		for key in ["name", "color"] {
			let Some(Value::Str(v)) = patch.get(key) else { continue };
			if v.is_empty() || object.get(key).and_then(Value::as_str) == Some(v) {
				continue;
			}
			update.set(key, Value::str(v.clone()));
		}
		if let Some(Value::Bool(h)) = patch.get("hidden") {
			if *h != (object.get("hidden") == Some(&Value::Bool(true))) {
				update.set("hidden", Value::Bool(*h));
			}
		}
		if let Some(v) = patch.get("opacity") {
			if num(Some(v)).is_finite() {
				let opacity = object_opacity(Some(v));
				if opacity != object_opacity(object.get("opacity")) {
					update.set("opacity", Value::Num(opacity));
				}
			}
		}
		if let Some(p) = patch.get("path") {
			let next_path = if p.is_null() { Value::Null } else { create_object_path(Some(p)) };
			if next_path.to_json() != json_or_null(object.get("path")) {
				update.set("path", next_path);
			}
		} else if truthy(object.get("path")) && shifts {
			let moved = translate_object_path(object.get("path").unwrap(), delta);
			if moved.to_json() != json_or_null(object.get("path")) {
				update.set("path", moved);
			}
		}
		let renderer = renderer_of(object);
		if renderer == Some(CUTOUT_KIND) {
			for key in ["assetId", "sourceAssetId", "matteAssetId"] {
				let Some(Value::Str(v)) = patch.get(key) else { continue };
				if v.is_empty() || object.get(key).and_then(Value::as_str) == Some(v) {
					continue;
				}
				update.set(key, Value::str(v.clone()));
			}
			let matte = num(patch.get("matteScale"));
			if matte.is_finite() {
				let matte = clamp(matte, 0.01, 1.0);
				if Some(&Value::Num(matte)) != object.get("matteScale") {
					update.set("matteScale", Value::Num(matte));
				}
			}
			// height and aspect: the patched number, else the record's own value as it is (None: undefined)
			let patched_height = patch.get("height").map_or(f64::NAN, |h| cutout_height(num(Some(h))));
			let height: Option<Value> = if patched_height.is_finite() { Some(Value::Num(patched_height)) } else { object.get("height").cloned() };
			let patched_aspect = patch.get("aspect").map_or(f64::NAN, |a| cutout_aspect(num(Some(a))));
			let aspect: Option<Value> = if patched_aspect.is_finite() { Some(Value::Num(patched_aspect)) } else { object.get("aspect").cloned() };
			let previous_stretch = cutout_stretch(object.get("stretch"));
			let (h, a) = (num(height.as_ref()), num(aspect.as_ref()));
			let width = patch.get("width").map(|w| num(Some(w)));
			let patched_stretch = match width {
				Some(w) if w.is_finite() => cutout_stretch(Some(&Value::Num(w / (h * a)))),
				_ => match patch.get("stretch") {
					None => previous_stretch,
					some => cutout_stretch(some),
				},
			};
			let differs = |mine: &Option<Value>, key: &str| match (mine, object.get(key)) {
				(None, None) => false,
				(Some(x), Some(y)) => x != y,
				_ => true,
			};
			if differs(&height, "height") || differs(&aspect, "aspect") || patched_stretch != previous_stretch {
				if let Some(v) = height.clone() {
					update.set("height", v);
				}
				if let Some(v) = aspect.clone() {
					update.set("aspect", v);
				}
				update.set("stretch", Value::Num(patched_stretch));
				update.set("footprint", cutout_footprint(h, a, patched_stretch));
			}
		}
		if renderer == Some(MESH_KIND) {
			if let Some(Value::Bool(clay)) = patch.get("clay") {
				if *clay != (object.get("clay") == Some(&Value::Bool(true))) {
					update.set("clay", Value::Bool(*clay));
				}
			}
			if let Some(Value::Str(asset)) = patch.get("assetId") {
				if !asset.is_empty() && object.get("assetId").and_then(Value::as_str) != Some(asset) {
					update.set("assetId", Value::str(asset.clone()));
				}
			}
			if let Some(h) = patch.get("height") {
				let height = js_max(MESH_HEIGHT_MIN, num(Some(h)));
				if height.is_finite() && Some(&Value::Num(height)) != object.get("height") {
					update.set("height", Value::Num(height));
					let before = num(object.get("height"));
					if before > 0.0 {
						let factor = height / before;
						let fp = object.get("footprint");
						let side = |k: &str| num(fp.and_then(|f| f.get(k))) * factor;
						update.set("footprint", Value::obj(vec![("width", Value::Num(side("width"))), ("depth", Value::Num(side("depth")))]));
					}
				}
			}
		}
		if renderer == Some(SCULPT_KIND) {
			if let Some(recipe) = patch.get("recipe") {
				if let Ok(recipe) = normalize_sculpt_recipe(Some(recipe)) {
					if Some(recipe.to_json()) != object.get("recipe").map(Value::to_json) {
						let box_fields = sculpt_standing_box(&recipe);
						update.set("recipe", recipe);
						update.assign(box_fields);
					}
				}
			}
		}
		update.assign(object_look_patch(object, patch));
		update.assign(text_patch(object, patch));
		update.assign(object_grasp_patch(object, patch));
		if update.is_empty() {
			next.push(Slot::Same(index));
			continue;
		}
		changed = true;
		next.push(update.onto(index));
	}
	changed.then_some(next)
}

/// `object[key] ?? 0` as the value it is (compared with `!==`).
fn current_or_zero(object: &Value, key: &str) -> Value {
	object.get(key).filter(|v| !v.is_null()).cloned().unwrap_or(Value::Num(0.0))
}

trait WithoutMissing {
	fn without_missing(self, source: &Value) -> Value;
}
impl WithoutMissing for Value {
	/// The point `{ x: object.x, y: object.y, z: object.z }` with a field the object lacks left undefined.
	fn without_missing(mut self, source: &Value) -> Value {
		for k in ["x", "y", "z"] {
			if source.get(k).is_none() {
				self.remove(k);
			}
		}
		self
	}
}

/// setSceneObjectParent(objects, id, parentId): None when refused or nothing changes. Taking a parent drops a
/// character attachment. `parent_id` None is undefined.
pub fn set_scene_object_parent(objects: &[Value], id: Option<&Value>, parent_id: Option<&Value>) -> Option<Slots> {
	if same(id, parent_id) {
		return None;
	}
	let is_null = matches!(parent_id, Some(Value::Null));
	if !is_null && !objects.iter().any(|o| same(id_of(o), parent_id)) {
		return None;
	}
	if !is_null && descendants_of(objects, id).iter().any(|i| same(id_of(&objects[*i]), parent_id)) {
		return None;
	}
	let parent = parent_id.filter(|p| !p.is_null()).cloned().unwrap_or(Value::Null);
	let mut changed = false;
	let next: Slots = objects
		.iter()
		.enumerate()
		.map(|(i, object)| {
			if !same(id_of(object), id) {
				return Slot::Same(i);
			}
			let current_attach = object.get("attach").filter(|a| !a.is_null());
			let clears_attach = !parent.is_null() && current_attach.is_some();
			let current_parent = object.get("parent").filter(|p| !p.is_null()).cloned().unwrap_or(Value::Null);
			if current_parent == parent && !clears_attach {
				return Slot::Same(i);
			}
			changed = true;
			let mut n = Value::obj(vec![("parent", parent.clone())]);
			if clears_attach {
				n.set("attach", Value::Null);
			}
			Slot::Edit(i, n)
		})
		.collect();
	changed.then_some(next)
}

/// setSceneObjectAttach(objects, id, attach): pin to a character (or a bone of it), or detach with null.
pub fn set_scene_object_attach(objects: &[Value], id: Option<&Value>, attach: Option<&Value>) -> Option<Slots> {
	let next_attach = normalize_scene_attach(attach).ok()?;
	if !objects.iter().any(|o| same(id_of(o), id)) {
		return None;
	}
	let mut changed = false;
	let mapped: Slots = objects
		.iter()
		.enumerate()
		.map(|(i, object)| {
			if !same(id_of(object), id) {
				return Slot::Same(i);
			}
			let current = object.get("attach").filter(|a| !a.is_null());
			if next_attach.is_null() {
				if current.is_none() {
					return Slot::Same(i);
				}
				changed = true;
				return Slot::Edit(i, Value::obj(vec![("attach", Value::Null)]));
			}
			let same_pin = current.is_some_and(|c| c.get("characterId") == next_attach.get("characterId") && c.get("bone").filter(|b| !b.is_null()).cloned().unwrap_or(Value::Null) == *next_attach.get("bone").unwrap());
			let clears_parent = object.get("parent").is_some_and(|p| !p.is_null());
			if same_pin && !clears_parent {
				return Slot::Same(i);
			}
			changed = true;
			let mut n = Value::obj(vec![("attach", next_attach.clone())]);
			if clears_parent {
				n.set("parent", Value::Null);
			}
			Slot::Edit(i, n)
		})
		.collect();
	changed.then_some(mapped)
}

/// removeSceneObject(objects, id): its children are promoted to top level.
pub fn remove_scene_object(objects: &[Value], id: Option<&Value>) -> Option<Slots> {
	let kept: Vec<usize> = (0..objects.len()).filter(|i| !same(id_of(&objects[*i]), id)).collect();
	if kept.len() == objects.len() {
		return None;
	}
	Some(
		kept.into_iter()
			.map(|i| {
				let object = &objects[i];
				if same(object.get("parent"), id) {
					Slot::Edit(i, Value::obj(vec![("parent", Value::Null)]))
				} else {
					Slot::Same(i)
				}
			})
			.collect(),
	)
}

/// groupUnderNewEmpty(objects, id): `(slots, emptyId)`, the object wrapped in a new Empty that takes its place.
pub fn group_under_new_empty(objects: &[Value], id: Option<&Value>, held: &[String]) -> Option<(Slots, String)> {
	let target = objects.iter().find(|o| same(id_of(o), id))?;
	if truthy(target.get("attach")) {
		return None;
	}
	let placement = Value::obj(vec![("x", target.get("x").cloned().unwrap_or(Value::Null)), ("z", target.get("z").cloned().unwrap_or(Value::Null))]).without_missing(target);
	let created = create_scene_object(Some(&Value::str(EMPTY_KIND)), objects, Some(&placement), None, held);
	if created.is_null() {
		return None;
	}
	let base = format!("{} Group", template(target.get("name")));
	let name = unique_name(&base, objects);
	let mut empty = created;
	empty.set("name", Value::Str(name));
	empty.set("y", Value::Num(lim("y", num_or(target.get("y"), 0.0))));
	empty.set("parent", target.get("parent").filter(|p| !p.is_null()).cloned().unwrap_or(Value::Null));
	let empty_id = empty.get("id").and_then(Value::as_str).unwrap_or("").to_string();
	let mut next: Slots = vec![];
	for (i, object) in objects.iter().enumerate() {
		if same(id_of(object), id) {
			next.push(Slot::New(empty.clone()));
			next.push(Slot::Edit(i, Value::obj(vec![("parent", Value::str(empty_id.clone()))])));
		} else {
			next.push(Slot::Same(i));
		}
	}
	Some((next, empty_id))
}

/// normalizeSceneObject(record): one stored record repaired into a live record, or None to drop it.
pub fn normalize_scene_object(record: Option<&Value>) -> Option<Value> {
	let record = match record {
		Some(r @ Value::Obj(_)) => retire_object_kind(r),
		_ => return None,
	};
	let entry = object_library_entry(record.get("renderer"))?;
	let id = match record.get("id") {
		Some(Value::Str(id)) if !id.is_empty() => id.clone(),
		_ => return None,
	};
	let kind = entry_str(&entry, "kind").to_string();
	let is_cutout = kind == CUTOUT_KIND;
	let is_mesh = kind == MESH_KIND;
	let sculpt = if kind == SCULPT_KIND { Some(normalize_sculpt_recipe(record.get("recipe"))) } else { None };
	if matches!(sculpt, Some(Err(_))) {
		return None;
	}
	let asset_id = match record.get("assetId") {
		Some(Value::Str(a)) if !a.is_empty() => Some(a.clone()),
		_ => None,
	};
	if (is_cutout || is_mesh) && asset_id.is_none() {
		return None;
	}
	let has_single_scale = record.get("scaleX").is_none() && record.get("scaleY").is_none() && record.get("scaleZ").is_none();
	let single_scale = if has_single_scale { num(record.get("scale")) } else { f64::NAN };
	let scale_fallback = if single_scale.is_finite() { single_scale } else { 1.0 };
	let pick = |value: Option<&Value>, fallback: f64| {
		let n = match value {
			None => fallback,
			some => num(some),
		};
		if n.is_finite() {
			n
		} else {
			fallback
		}
	};
	let fp = record.get("footprint");
	let stored_width = num(fp.and_then(|f| f.get("width")));
	let stored_depth = num(fp.and_then(|f| f.get("depth")));
	let mesh_footprint = if stored_width.is_finite() && stored_width > 0.0 && stored_depth.is_finite() && stored_depth > 0.0 {
		Value::obj(vec![("width", Value::Num(stored_width)), ("depth", Value::Num(stored_depth))])
	} else {
		entry.get("footprint").cloned().unwrap_or(Value::Null)
	};
	let r = |k: &str| record.get(k);
	let mut out = Value::obj(vec![
		("id", Value::Str(id)),
		("name", match r("name") {
			Some(Value::Str(n)) if !n.is_empty() => Value::str(n.clone()),
			_ => entry.get("label").cloned().unwrap_or(Value::Null),
		}),
		("renderer", Value::str(entry_renderer(&entry))),
		("x", Value::Num(lim("x", pick(r("x"), 0.0)))),
		("y", Value::Num(lim("y", pick(r("y"), 0.0)))),
		("z", Value::Num(lim("z", pick(r("z"), 0.0)))),
		("rot", Value::Num(lim("rot", pick(r("rot"), 0.0)))),
		("rotX", Value::Num(lim("rotX", pick(r("rotX"), 0.0)))),
		("rotZ", Value::Num(lim("rotZ", pick(r("rotZ"), 0.0)))),
		("scaleX", Value::Num(lim("scaleX", pick(r("scaleX"), scale_fallback)))),
		("scaleY", Value::Num(lim("scaleY", pick(r("scaleY"), scale_fallback)))),
		("scaleZ", Value::Num(lim("scaleZ", pick(r("scaleZ"), scale_fallback)))),
		("path", create_object_path(r("path"))),
		("color", match r("color") {
			Some(Value::Str(c)) if !c.is_empty() => Value::str(c.clone()),
			_ => entry.get("color").cloned().unwrap_or(Value::Null),
		}),
		("parent", match r("parent") {
			Some(Value::Str(p)) if !p.is_empty() => Value::str(p.clone()),
			_ => Value::Null,
		}),
		("attach", normalize_scene_attach(r("attach")).unwrap_or(Value::Null)),
		("hidden", Value::Bool(r("hidden") == Some(&Value::Bool(true)))),
	]);
	let opacity = object_opacity(r("opacity"));
	if opacity < 1.0 {
		out.set("opacity", Value::Num(opacity));
	}
	if is_cutout {
		let asset_id = asset_id.unwrap();
		out.set("assetId", Value::str(asset_id.clone()));
		out.set("sourceAssetId", match r("sourceAssetId") {
			Some(Value::Str(s)) if !s.is_empty() => Value::str(s.clone()),
			_ => Value::Str(asset_id),
		});
		out.set("matteAssetId", Value::str(r("matteAssetId").and_then(Value::as_str).unwrap_or("")));
		out.set("matteScale", Value::Num(clamp(pick(r("matteScale"), 1.0), 0.01, 1.0)));
		out.set("aspect", Value::Num(cutout_aspect(pick(r("aspect"), 1.0))));
		out.set("stretch", Value::Num(cutout_stretch(Some(&Value::Num(pick(r("stretch"), 1.0))))));
		out.set("footprint", cutout_footprint(pick(r("height"), CUTOUT_DEFAULT_HEIGHT), pick(r("aspect"), 1.0), pick(r("stretch"), 1.0)));
		out.set("height", Value::Num(cutout_height(pick(r("height"), CUTOUT_DEFAULT_HEIGHT))));
	} else if let Some(Ok(recipe)) = sculpt {
		let box_fields = sculpt_standing_box(&recipe);
		out.set("recipe", recipe);
		set_all(&mut out, box_fields);
	} else if is_mesh {
		out.set("assetId", Value::Str(asset_id.unwrap()));
		out.set("clay", Value::Bool(r("clay") == Some(&Value::Bool(true))));
		out.set("footprint", mesh_footprint);
		out.set("height", Value::Num(js_max(MESH_HEIGHT_MIN, pick(r("height"), entry_height(&entry)))));
	} else {
		out.set("footprint", entry.get("footprint").cloned().unwrap_or(Value::Null));
		out.set("height", Value::Num(entry_height(&entry)));
		out.set("supportY", Value::Num(entry_height(&entry)));
	}
	set_all(&mut out, object_look_fields(&record, &entry));
	set_all(&mut out, object_grasp_fields(&record));
	set_all(&mut out, effect_fields(&record));
	set_all(&mut out, text_fields(&record));
	set_all(&mut out, made_fields(&record));
	Some(out)
}

/// serializeScene(objects): the only writer; the body carries its version.
pub fn serialize_scene(objects: &Value) -> String {
	Value::obj(vec![("version", Value::Num(SCENE_VERSION)), ("objects", objects.clone())]).to_json()
}

/// loadScene(raw): `{ status, objects, dropped }`; absent and corrupt fall back to no objects, future is left alone.
pub fn load_scene(raw: Option<&Value>) -> Value {
	let answer = |status: &str, objects: Vec<Value>, dropped: f64| Value::obj(vec![("status", Value::str(status)), ("objects", Value::Arr(objects)), ("dropped", Value::Num(dropped))]);
	let text = match raw {
		None | Some(Value::Null) => return answer("absent", vec![], 0.0),
		Some(Value::Str(s)) if s.is_empty() => return answer("absent", vec![], 0.0),
		Some(Value::Str(s)) => s.clone(),
		// JSON.parse reads its argument as text
		Some(other) => other.to_json(),
	};
	let Ok(payload) = parse(&text) else { return answer("corrupt", vec![], 0.0) };
	let Some(records) = payload.get("objects").and_then(Value::as_arr).filter(|_| matches!(payload, Value::Obj(_))) else { return answer("corrupt", vec![], 0.0) };
	let version = payload.get("version").and_then(Value::as_f64);
	let Some(version) = version.filter(|v| v.is_finite() && v.fract() == 0.0 && *v >= 1.0) else { return answer("corrupt", vec![], 0.0) };
	if version > SCENE_VERSION {
		return answer("future", vec![], 0.0);
	}
	let mut seen: Vec<String> = vec![];
	let mut objects = vec![];
	let mut dropped = 0.0;
	for record in records {
		match normalize_scene_object(Some(record)) {
			Some(n) => {
				let id = n.get("id").and_then(Value::as_str).unwrap_or("").to_string();
				if seen.contains(&id) {
					dropped += 1.0;
					continue;
				}
				seen.push(id);
				objects.push(n);
			}
			None => dropped += 1.0,
		}
	}
	answer("valid", objects, dropped)
}

fn rotation_key(axis: &str) -> Option<&'static str> {
	match axis {
		"x" => Some("rotX"),
		"y" => Some("rot"),
		"z" => Some("rotZ"),
		_ => None,
	}
}
fn scale_key(axis: &str) -> &'static str {
	match axis {
		"x" => "scaleX",
		"y" => "scaleY",
		_ => "scaleZ",
	}
}
/// A snap argument: the default when undefined, else `Number(...)` read by `step > 0`.
fn snap_arg(v: Option<&Value>, fallback: f64) -> f64 {
	match v {
		None => fallback,
		some => num(some),
	}
}

/// translatePatch(start, axis, distance, snap): an axis drag from the drag-start record.
pub fn translate_patch(start: &Value, axis: Option<&Value>, distance: Option<&Value>, snap: Option<&Value>) -> Value {
	let Some(axis) = axis.and_then(Value::as_str).filter(|a| ["x", "y", "z"].contains(a)) else { return Value::Null };
	let Some(distance) = distance.and_then(Value::as_finite) else { return Value::Null };
	let value = snap_to(num_or(start.get(axis), 0.0) + distance, snap_arg(snap, TRANSLATE_SNAP));
	Value::obj(vec![(axis, Value::Num(value))])
}
/// rotatePatch(start, axis, deltaDeg, snap): a ring drag.
pub fn rotate_patch(start: &Value, axis: Option<&Value>, delta: Option<&Value>, snap: Option<&Value>) -> Value {
	let Some(key) = axis.and_then(Value::as_str).and_then(rotation_key) else { return Value::Null };
	let Some(delta) = delta.and_then(Value::as_finite) else { return Value::Null };
	Value::obj(vec![(key, Value::Num(wrap_angle(snap_to(num_or(start.get(key), 0.0) + delta, snap_arg(snap, ROTATE_SNAP)))))])
}
/// scalePatch(start, axis, factor, snap): `axis` null scales all three.
pub fn scale_patch(start: &Value, axis: Option<&Value>, factor: Option<&Value>, snap: Option<&Value>) -> Value {
	let Some(factor) = factor.and_then(Value::as_finite).filter(|f| *f > 0.0) else { return Value::Null };
	let axes: Vec<&str> = match axis {
		Some(Value::Null) => vec!["x", "y", "z"],
		Some(Value::Str(a)) if ["x", "y", "z"].contains(&a.as_str()) => vec![a.as_str()],
		_ => vec![],
	};
	if axes.is_empty() {
		return Value::Null;
	}
	let step = snap_arg(snap, SCALE_SNAP);
	Value::Obj(
		axes.iter()
			.map(|a| {
				let key = scale_key(a);
				(key.to_string(), Value::Num(lim(key, snap_to(num_or(start.get(key), 1.0) * factor, step))))
			})
			.collect(),
	)
}
/// screenRotatePatch(start, viewAxis, deltaDeg, snap): a spin about a world axis, all three channels written.
pub fn screen_rotate_patch(start: &Value, view_axis: Option<&Value>, delta: Option<&Value>, snap: Option<&Value>) -> Value {
	let Some(delta) = delta.and_then(Value::as_finite) else { return Value::Null };
	if !truthy(view_axis) {
		return Value::Null;
	}
	let axis = view_axis.unwrap();
	let turned = snap_to(delta, snap_arg(snap, ROTATE_SNAP));
	let before = orientation_of(start);
	let half = turned * DEG / 2.0;
	let s = math::sin(half);
	let spin = [num(axis.get("x")) * s, num(axis.get("y")) * s, num(axis.get("z")) * s, math::cos(half)];
	let back = cc_view::handles::three::euler_xyz_from_quat(t::q_mul(spin, before));
	Value::obj(vec![
		("rotX", Value::Num(wrap_angle(snap_to(back[0] / DEG, 0.0)))),
		("rot", Value::Num(wrap_angle(snap_to(back[1] / DEG, 0.0)))),
		("rotZ", Value::Num(wrap_angle(snap_to(back[2] / DEG, 0.0)))),
	])
}

/// object-size.js objectSize(object): width, height, depth.
pub fn object_size(object: &Value) -> Value {
	let [w, h, d] = cc_view::scene::js::object_size(object);
	Value::obj(vec![("width", Value::Num(w)), ("height", Value::Num(h)), ("depth", Value::Num(d))])
}

/// objectFootprintBounds(object): the world axis-aligned bounds of the yawed footprint.
pub fn object_footprint_bounds(object: &Value) -> [f64; 6] {
	let [w, h, d] = cc_view::scene::js::object_size(object);
	let rot = num_or(object.get("rot"), 0.0) * DEG;
	let (c, s) = (math::cos(rot).abs(), math::sin(rot).abs());
	let half_w = (w * c + d * s) / 2.0;
	let half_d = (w * s + d * c) / 2.0;
	let (x, z, base) = (num_or(object.get("x"), 0.0), num_or(object.get("z"), 0.0), num_or(object.get("y"), 0.0));
	[x - half_w, x + half_w, z - half_d, z + half_d, base, base + h]
}
pub fn bounds_value(b: [f64; 6]) -> Value {
	Value::obj(vec![("minX", Value::Num(b[0])), ("maxX", Value::Num(b[1])), ("minZ", Value::Num(b[2])), ("maxZ", Value::Num(b[3])), ("baseY", Value::Num(b[4])), ("topY", Value::Num(b[5]))])
}

/// isEffectivelyHidden(entity, objects, characters) (object-hidden.js, re-exported).
pub fn is_effectively_hidden(entity: &Value, objects: &[Value], characters: &[Value]) -> bool {
	cc_view::scene::scene_objects::is_effectively_hidden(entity, objects, characters)
}

/// dropToSurfacePatch(object, others, characters): `{ y }` where the object lands falling straight down, or null.
pub fn drop_to_surface_patch(object: &Value, others: &[Value], characters: &[Value]) -> Value {
	if is_empty_object(object) {
		return Value::Null;
	}
	let me = object_footprint_bounds(object);
	let mut highest = 0.0;
	for other in others {
		if is_empty_object(other) || is_effectively_hidden(other, others, characters) {
			continue;
		}
		let b = object_footprint_bounds(other);
		if me[0] >= b[1] - OVERLAP_EPS || b[0] >= me[1] - OVERLAP_EPS {
			continue;
		}
		if me[2] >= b[3] - OVERLAP_EPS || b[2] >= me[3] - OVERLAP_EPS {
			continue;
		}
		if b[5] > me[4] + OVERLAP_EPS {
			continue;
		}
		if b[5] > highest {
			highest = b[5];
		}
	}
	if highest == me[4] {
		Value::Null
	} else {
		Value::obj(vec![("y", Value::Num(highest))])
	}
}

/// placementInFront(cameraPos, yaw, distance = 2.6): on the floor a few metres down the lens, unrotated.
pub fn placement_in_front(camera: &Value, yaw: f64, distance: f64) -> Value {
	let x = num(camera.get("x")) - math::sin(yaw) * distance;
	let z = num(camera.get("z")) - math::cos(yaw) * distance;
	Value::obj(vec![("x", Value::Num(snap_to(lim("x", x), TRANSLATE_SNAP))), ("z", Value::Num(snap_to(lim("z", z), TRANSLATE_SNAP)))])
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	fn p(s: &str) -> Value {
		parse(s).unwrap()
	}
	fn apply(objects: &[Value], slots: &Slots) -> Vec<Value> {
		slots
			.iter()
			.map(|s| match s {
				Slot::Same(i) => objects[*i].clone(),
				Slot::New(v) => v.clone(),
				Slot::Edit(i, update) => {
					let mut out = objects[*i].clone();
					set_all(&mut out, update.as_obj().unwrap().to_vec());
					out
				}
			})
			.collect()
	}

	#[test]
	fn creates_a_cube_as_the_js() {
		let existing = vec![p(r#"{"id":"cube","name":"Cube"}"#)];
		let cube = create_scene_object(Some(&Value::str("cube")), &existing, Some(&p(r#"{"x":1.25,"z":"x"}"#)), None, &["cube-2".to_string()]);
		assert_eq!(
			cube.to_json(),
			r##"{"id":"cube-3","name":"Cube 2","renderer":"cube","x":1.25,"y":0,"z":0,"rot":0,"rotX":0,"rotZ":0,"scaleX":1,"scaleY":1,"scaleZ":1,"path":null,"color":"#c2c6c8","parent":null,"attach":null,"hidden":false,"footprint":{"width":1,"depth":1},"height":1,"supportY":1}"##
		);
		assert!(create_scene_object(Some(&Value::str("sculpt")), &[], None, None, &[]).is_null());
		assert!(create_scene_object(Some(&Value::str("nope")), &[], None, None, &[]).is_null());
	}

	#[test]
	fn a_spot_light_takes_its_kind_type_and_hangs_at_place_y() {
		let light = create_scene_object(Some(&Value::str("spot-light")), &[], None, None, &[]);
		assert_eq!(light.get("renderer"), Some(&Value::str("light")));
		assert_eq!(light.get("y"), Some(&Value::Num(3.0)));
		assert_eq!(light.path(&["light", "type"]), Some(&Value::str("spot")));
		assert_eq!(light.get("id"), Some(&Value::str("spot-light")));
	}

	#[test]
	fn a_text_measures_its_words() {
		let text = create_scene_object(Some(&Value::str("text")), &[], None, Some(&p(r#"{"value":"Hi","size":1}"#)), &[]);
		// H 953 + i 326 = 1.279 wide; height (1090 + 333) / 1000
		assert_eq!(text.path(&["footprint", "width"]), Some(&Value::Num(1.279)));
		assert_eq!(text.get("height"), Some(&Value::Num(1.423)));
		assert_eq!(text.get("supportY"), Some(&Value::Num(1.423)));
	}

	#[test]
	fn normalizes_a_stored_record() {
		let r = p(r##"{"id":"a","renderer":"chair","scale":2,"x":999,"rot":270,"opacity":0.3,"attach":{"characterId":"c","bone":"nose"},"made":{"by":" agent ","turn":2,"x":1},"note":"  "}"##);
		let n = normalize_scene_object(Some(&r)).unwrap();
		assert_eq!(n.get("renderer"), Some(&Value::str("cube")));
		assert_eq!(n.get("scaleX"), Some(&Value::Num(1.2)));
		assert_eq!(n.get("scaleY"), Some(&Value::Num(2.3)));
		assert_eq!(n.get("x"), Some(&Value::Num(240.0)));
		assert_eq!(n.get("rot"), Some(&Value::Num(-90.0)));
		assert_eq!(n.get("attach"), Some(&Value::Null));
		assert_eq!(n.get("opacity"), Some(&Value::Num(0.3)));
		assert_eq!(n.get("made").unwrap().to_json(), r#"{"by":"agent","turn":2}"#);
		assert!(n.get("note").is_none());
		assert!(normalize_scene_object(Some(&p(r#"{"id":"m","renderer":"mesh"}"#))).is_none());
		let cutout = normalize_scene_object(Some(&p(r#"{"id":"c","renderer":"cutout","assetId":"pic","aspect":0.5,"height":2,"stretch":30}"#))).unwrap();
		assert_eq!(cutout.get("stretch"), Some(&Value::Num(10.0)));
		assert_eq!(cutout.path(&["footprint", "width"]), Some(&Value::Num(10.0)));
		assert_eq!(cutout.get("sourceAssetId"), Some(&Value::str("pic")));
	}

	#[test]
	fn grasp_sockets_are_repaired() {
		let r = p(r#"{"id":"g","renderer":"cube","grasp":{"bad name":{"at":[0,0,0]},"h":{"at":[0.123456,0,11]},"k":{"at":[0,0.5,0],"axis":[0,0,2],"from":[0,0,0]}}}"#);
		let n = normalize_scene_object(Some(&r)).unwrap();
		assert_eq!(n.get("grasp").unwrap().to_json(), r#"{"k":{"at":[0,0.5,0],"axis":[0,0,1]}}"#);
	}

	#[test]
	fn a_parent_carries_its_child_and_turns_it() {
		let objects = vec![p(r#"{"id":"p","x":0,"y":0,"z":0,"rot":0,"rotX":0,"rotZ":0,"parent":null}"#), p(r#"{"id":"c","x":1,"y":0,"z":0,"rot":0,"rotX":0,"rotZ":0,"parent":"p"}"#), p(r#"{"id":"o","x":5,"y":0,"z":0}"#)];
		let slots = update_scene_object(&objects, Some(&Value::str("p")), &p(r#"{"x":2}"#)).unwrap();
		assert_eq!(slots[2], Slot::Same(2));
		let next = apply(&objects, &slots);
		assert_eq!(next[1].get("x"), Some(&Value::Num(3.0)));
		let slots = update_scene_object(&objects, Some(&Value::str("p")), &p(r#"{"rot":90}"#)).unwrap();
		let next = apply(&objects, &slots);
		assert_eq!(next[1].get("x"), Some(&Value::Num(0.0)));
		assert_eq!(next[1].get("z"), Some(&Value::Num(-1.0)));
		assert_eq!(next[1].get("rot"), Some(&Value::Num(90.0)));
		assert!(update_scene_object(&objects, Some(&Value::str("p")), &p(r#"{"x":0}"#)).is_none());
	}

	#[test]
	fn a_mesh_height_scales_its_box_and_a_cutout_width_is_a_stretch() {
		let objects = vec![p(r#"{"id":"m","renderer":"mesh","height":2,"footprint":{"width":1,"depth":3}}"#), p(r#"{"id":"c","renderer":"cutout","height":2,"aspect":0.5,"stretch":1}"#)];
		let next = apply(&objects, &update_scene_object(&objects, Some(&Value::str("m")), &p(r#"{"height":4}"#)).unwrap());
		assert_eq!(next[0].get("footprint").unwrap().to_json(), r#"{"width":2,"depth":6}"#);
		let next = apply(&objects, &update_scene_object(&objects, Some(&Value::str("c")), &p(r#"{"width":3}"#)).unwrap());
		assert_eq!(next[1].get("stretch"), Some(&Value::Num(3.0)));
		assert_eq!(next[1].path(&["footprint", "width"]), Some(&Value::Num(3.0)));
	}

	#[test]
	fn parent_attach_remove_and_group() {
		let objects = vec![p(r#"{"id":"a","name":"A","x":1,"y":0.5,"z":2,"parent":null,"attach":null}"#), p(r#"{"id":"b","parent":"a"}"#)];
		assert!(set_scene_object_parent(&objects, Some(&Value::str("a")), Some(&Value::str("b"))).is_none());
		assert!(set_scene_object_parent(&objects, Some(&Value::str("a")), None).is_none());
		let next = apply(&objects, &set_scene_object_attach(&objects, Some(&Value::str("b")), Some(&p(r#"{"characterId":"c","extra":1}"#))).unwrap());
		assert_eq!(next[1].to_json(), r#"{"id":"b","parent":null,"attach":{"characterId":"c","bone":null}}"#);
		let removed = remove_scene_object(&objects, Some(&Value::str("a"))).unwrap();
		assert_eq!(apply(&objects, &removed)[0].get("parent"), Some(&Value::Null));
		let (slots, empty_id) = group_under_new_empty(&objects, Some(&Value::str("a")), &[]).unwrap();
		let next = apply(&objects, &slots);
		assert_eq!(empty_id, "empty");
		assert_eq!(next[0].get("name"), Some(&Value::str("A Group")));
		assert_eq!(next[0].get("y"), Some(&Value::Num(0.5)));
		assert_eq!(next[1].get("parent"), Some(&Value::str("empty")));
		assert_eq!(descendants_of(&objects, Some(&Value::str("a"))), vec![1]);
	}

	#[test]
	fn gizmo_patches_snap() {
		let start = p(r#"{"x":1.02,"rot":178,"scaleX":1}"#);
		assert_eq!(translate_patch(&start, Some(&Value::str("x")), Some(&Value::Num(0.5)), None).to_json(), r#"{"x":1.5}"#);
		assert_eq!(rotate_patch(&start, Some(&Value::str("y")), Some(&Value::Num(4.0)), None).to_json(), r#"{"rot":-180}"#);
		assert_eq!(scale_patch(&start, Some(&Value::Null), Some(&Value::Num(1.5)), None).to_json(), r#"{"scaleX":1.5,"scaleY":1.5,"scaleZ":1.5}"#);
		let spun = screen_rotate_patch(&p("{}"), Some(&p(r#"{"x":0,"y":1,"z":0}"#)), Some(&Value::Num(31.0)), None);
		assert_eq!(spun.to_json(), r#"{"rotX":0,"rot":30,"rotZ":0}"#);
		assert_eq!(placement_in_front(&p(r#"{"x":0,"z":0}"#), 0.0, 2.6).to_json(), r#"{"x":0,"z":-2.6}"#);
	}

	#[test]
	fn loads_a_stored_scene() {
		let raw = Value::str(r#"{"version":1,"objects":[{"id":"a","renderer":"cube"},{"id":"a","renderer":"cube"},{"id":"b","renderer":"ufo"}]}"#);
		let loaded = load_scene(Some(&raw));
		assert_eq!(loaded.get("status"), Some(&Value::str("valid")));
		assert_eq!(loaded.get("dropped"), Some(&Value::Num(2.0)));
		assert_eq!(load_scene(Some(&Value::str(r#"{"version":2,"objects":[]}"#))).get("status"), Some(&Value::str("future")));
		assert_eq!(load_scene(Some(&Value::str(r#"{"version":"1","objects":[]}"#))).get("status"), Some(&Value::str("corrupt")));
		assert_eq!(load_scene(None).get("status"), Some(&Value::str("absent")));
	}

	#[test]
	fn drop_lands_on_the_highest_top_below() {
		let me = p(r#"{"renderer":"cube","x":0,"y":3,"z":0,"footprint":{"width":1,"depth":1},"height":1}"#);
		let table = p(r#"{"id":"t","renderer":"cube","x":0.2,"y":0,"z":0,"footprint":{"width":1,"depth":1},"height":1.5}"#);
		assert_eq!(drop_to_surface_patch(&me, &[table], &[]).to_json(), r#"{"y":1.5}"#);
	}
}
