//! `src/kits/index.js`, translated, with the kit data of `src/kits/smoking.js` and `src/kits/held.js` (kits.json,
//! those modules' exports written out as JSON): ready-made, correctly scaled props built as a group, an Empty root
//! plus parts parented to it. Parity port: the seven kits are per-object data of the JS (rules 1 and 2), kept as
//! they were.
//!   buildKit(kit, existing, { name?, position? }) -> { records, rootId, parts, bind, props?, skill?, skipped? } | { error }
//! The JS placed each part with three.js (Matrix4.compose, multiplyMatrices, decompose, Euler.setFromQuaternion);
//! the same operations are cc-view's three_object and handles::three.

use cc_doc::json::{parse, Value};
use cc_doc::math;
use cc_view::scene::three_object as t;

use super::scene_objects::{create_scene_object, create_sculpt_object, js_trim, normalize_scene_object, num, EMPTY_KIND};

const KITS_JSON: &str = include_str!("kits.json");
const DEG: f64 = math::PI / 180.0;

fn kits() -> Value {
	parse(KITS_JSON).expect("the kit data is JSON")
}
/// KIT_NAMES.
pub fn kit_names() -> Vec<String> {
	kits().as_obj().unwrap_or(&[]).iter().map(|(k, _)| k.clone()).collect()
}
/// KIT_CATALOGUE: name, roles, the prop the root rides (or the point it follows) and one line.
pub fn kit_catalogue() -> Value {
	let all = kits();
	Value::Arr(
		all.as_obj()
			.unwrap_or(&[])
			.iter()
			.map(|(kit, def)| {
				let roles = def.get("parts").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|p| p.get("role").cloned().unwrap_or(Value::Null)).collect();
				let mut row = Value::obj(vec![("kit", Value::str(kit.clone())), ("parts", Value::Arr(roles))]);
				match def.get("prop").filter(|p| super::scene_objects::truthy(Some(p))) {
					Some(prop) => row.set("prop", prop.clone()),
					None => row.set("follow", def.path(&["carry", "follow"]).cloned().unwrap_or(Value::Null)),
				}
				row.set("description", def.get("description").cloned().unwrap_or(Value::Null));
				row
			})
			.collect(),
	)
}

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
fn v3(v: Option<&Value>, fallback: [f64; 3]) -> [f64; 3] {
	match v.and_then(Value::as_arr) {
		Some(a) => [num(a.first()), num(a.get(1)), num(a.get(2))],
		None => fallback,
	}
}

/// placed(rootMatrix, part): the world pose of a root-frame part as record fields.
fn placed(root: &t::M4, part: &Value) -> Vec<(String, Value)> {
	let rot = v3(part.get("rot"), [0.0; 3]).map(|v| v * DEG);
	let local = t::compose(v3(part.get("at"), [0.0; 3]), t::q_from_euler(rot, t::Order::Xyz), [1.0; 3]);
	let (pos, quat, _) = t::decompose(&t::mul(root, &local));
	let e = cc_view::handles::three::euler_xyz_from_quat(quat);
	let round = |v: f64| math::round(v * 1e5) / 1e5;
	let [sx, sy, sz] = v3(part.get("scale"), [1.0; 3]);
	[("x", round(pos[0])), ("y", round(pos[1])), ("z", round(pos[2])), ("rotX", round(e[0] / DEG)), ("rot", round(e[1] / DEG)), ("rotZ", round(e[2] / DEG)), ("scaleX", sx), ("scaleY", sy), ("scaleZ", sz)]
		.into_iter()
		.map(|(k, v)| (k.to_string(), Value::Num(v)))
		.collect()
}

/// freshPart(part, existing, name): a fresh record of the part's kind (null when there is no such kind).
fn fresh_part(part: &Value, existing: &[Value], name: &str, held: &[String]) -> Value {
	if part.get("kind").and_then(Value::as_str) == Some("sculpt") {
		let options = Value::obj(vec![("recipe", part.get("recipe").cloned().unwrap_or(Value::Null)), ("name", Value::str(name))]);
		return create_sculpt_object(Some(&options), existing, None, held).get("object").cloned().unwrap_or(Value::Null);
	}
	create_scene_object(part.get("kind"), existing, None, None, held)
}

/// buildKit(kit, existing, { name, position }): the records of a kit (the root first), placed at `position`.
pub fn build_kit(kit: Option<&Value>, existing: &[Value], options: Option<&Value>, held: &[String]) -> Value {
	let all_kits = kits();
	let Some(def) = kit.and_then(Value::as_str).and_then(|k| all_kits.get(k)) else {
		let shown = match kit {
			None => "undefined".to_string(),
			Some(Value::Str(s)) => s.clone(),
			Some(other) => other.to_json(),
		};
		return Value::obj(vec![("error", Value::Str(format!("kit \"{shown}\" is not a kit (kits: {})", kit_names().join(", "))))]);
	};
	let o = |k: &str| options.and_then(|o| o.get(k));
	let position = o("position").cloned().unwrap_or(Value::Obj(vec![]));
	let pos = |k: &str| position.get(k);
	let or0 = |v: Option<&Value>| {
		let n = num(v);
		if n.is_nan() || n == 0.0 {
			0.0
		} else {
			n
		}
	};
	let yaw = or0(pos("rot"));
	let parts = def.get("parts").and_then(Value::as_arr).unwrap_or(&[]);
	let lift = parts.iter().map(|p| -v3(p.get("at"), [0.0; 3])[1]).fold(0.0, super::scene_objects::js_max);
	let label = def.get("label").and_then(Value::as_str).unwrap_or("");
	let base = match o("name").and_then(Value::as_str).map(js_trim) {
		Some(n) if !n.is_empty() => n.to_string(),
		_ => label.to_string(),
	};
	let root_name = unique_name(&base, existing);
	let mut placement = Value::obj(vec![("rot", Value::Num(yaw))]);
	for k in ["x", "z"] {
		if let Some(v) = pos(k) {
			placement.set(k, v.clone());
		}
	}
	let mut root_source = create_scene_object(Some(&Value::str(EMPTY_KIND)), existing, Some(&placement), None, held);
	root_source.set("name", Value::str(root_name.clone()));
	root_source.set("y", Value::Num(super::scene_objects::js_max(lift, or0(pos("y")))));
	let root = normalize_scene_object(Some(&root_source)).unwrap_or(Value::Null);
	let root_id = root.get("id").cloned().unwrap_or(Value::Null);
	let root_matrix = t::compose([num(root.get("x")), num(root.get("y")), num(root.get("z"))], t::q_from_euler([0.0, yaw * DEG, 0.0], t::Order::Xyz), [1.0; 3]);
	let mut records = vec![root.clone()];
	let mut part_ids = Value::Obj(vec![]);
	let mut bind = Value::Obj(vec![]);
	bind.set(root_id.as_str().unwrap_or(""), def.get("carry").cloned().unwrap_or(Value::Null));
	let mut skipped: Vec<Value> = vec![];
	for part in parts {
		let mut all: Vec<Value> = existing.to_vec();
		all.extend(records.iter().cloned());
		let role = part.get("role").and_then(Value::as_str).unwrap_or("undefined");
		let part_name = unique_name(&format!("{root_name} {role}"), &all);
		let fresh = fresh_part(part, &all, &part_name, held);
		let record = if fresh.is_null() {
			None
		} else {
			let mut source = fresh;
			for (k, v) in placed(&root_matrix, part) {
				source.set(&k, v);
			}
			source.set("name", Value::str(part_name.clone()));
			source.set("parent", root_id.clone());
			for key in ["color", "glow", "effect", "light"] {
				if let Some(v) = part.get(key).filter(|v| super::scene_objects::truthy(Some(v))) {
					source.set(key, v.clone());
				}
			}
			if super::scene_objects::truthy(part.get("showOnlyInTake")) {
				source.set("showOnlyInTake", Value::Bool(true));
			}
			normalize_scene_object(Some(&source))
		};
		let Some(record) = record else {
			skipped.push(Value::str(role));
			continue;
		};
		let id = record.get("id").cloned().unwrap_or(Value::Null);
		records.push(record);
		part_ids.set(role, id.clone());
		if let Some(switch) = part.get("switch").filter(|s| super::scene_objects::truthy(Some(s))) {
			bind.set(id.as_str().unwrap_or(""), switch.clone());
		}
	}
	let mut out = Value::obj(vec![("records", Value::Arr(records)), ("rootId", root_id), ("parts", part_ids), ("bind", bind)]);
	for key in ["props", "skill"] {
		if let Some(v) = def.get(key).filter(|v| super::scene_objects::truthy(Some(v))) {
			out.set(key, v.clone());
		}
	}
	if !skipped.is_empty() {
		out.set("skipped", Value::Arr(skipped));
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_catalogue_names_every_kit() {
		assert_eq!(kit_names(), ["cigarette", "lighter", "exhale", "bat", "ball", "sword", "pistol"]);
		let catalogue = kit_catalogue();
		assert_eq!(catalogue.as_arr().unwrap()[2].get("follow"), Some(&Value::str("landmark:mouth")));
		assert_eq!(catalogue.as_arr().unwrap()[0].get("prop"), Some(&Value::str("cig")));
	}

	#[test]
	fn a_lighter_is_built_under_its_root() {
		let options = parse(r#"{"position":{"x":1,"z":2,"rot":90}}"#).unwrap();
		let built = build_kit(Some(&Value::str("lighter")), &[], Some(&options), &[]);
		let records = built.get("records").and_then(Value::as_arr).unwrap();
		assert_eq!(records.len(), 4);
		let root = &records[0];
		assert_eq!(root.get("renderer"), Some(&Value::str("empty")));
		// the lowest part sits 6.2 cm under the root, so the root is lifted that much
		assert_eq!(root.get("y"), Some(&Value::Num(0.062)));
		assert_eq!(root.get("rot"), Some(&Value::Num(90.0)));
		let body = &records[1];
		assert_eq!(body.get("parent"), root.get("id"));
		assert_eq!(body.get("name"), Some(&Value::str("Lighter body")));
		// at [0.01, -0.062, 0] turned 90 degrees about y: x stays 1 + 0, z = 2 - 0.01
		assert_eq!(body.get("x"), Some(&Value::Num(1.0)));
		assert_eq!(body.get("y"), Some(&Value::Num(0.0)));
		assert_eq!(body.get("z"), Some(&Value::Num(1.99)));
		assert_eq!(body.get("rot"), Some(&Value::Num(90.0)));
		assert_eq!(built.get("bind").unwrap().as_obj().unwrap().len(), 3);
		assert!(build_kit(Some(&Value::str("nope")), &[], None, &[]).get("error").is_some());
	}
}
