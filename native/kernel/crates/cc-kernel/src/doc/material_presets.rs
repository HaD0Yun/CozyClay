//! `src/material-presets.js`, translated: named surface looks for sculpt parts and plain primitives, and the record
//! rules that keep them. A record keeps only the names; `color` stays the base tint.

use cc_doc::json::{parse, Value};

use super::scene_objects::GREY_BOX;

/// GLASS_PANE_OPACITY: how much of what is behind it a clear glass pane covers where it is drawn as a plain pane.
pub const GLASS_PANE_OPACITY: f64 = 0.22;

/// MATERIAL_LOOKS, in the JS's key order.
const MATERIAL_LOOKS_JSON: &str = r##"{"clay":{"roughness":0.82},"wood":{"roughness":0.68,"color":"#9a6b3f","pattern":"wood","tile":0.5,"grain":"long","contrast":0.32,"bump":0.0015,"roughVar":0.1},"straw":{"roughness":0.88,"color":"#c8a85c","pattern":"straw","tile":0.6,"grain":"hang","contrast":0.5,"bump":0.02,"roughVar":0.08},"stone":{"roughness":0.9,"color":"#8d8a83","pattern":"stone","tile":1,"contrast":0.32,"bump":0.008,"roughVar":0.1},"brick":{"roughness":0.88,"color":"#a5503a","pattern":"brick","tile":0.5,"grain":"hang","contrast":0.22,"bump":0.008,"roughVar":0.08,"mask":"#b9b3a8"},"concrete":{"roughness":0.92,"color":"#a7a49d","pattern":"concrete","tile":1.2,"contrast":0.2,"bump":0.0015,"roughVar":0.08},"metal":{"roughness":0.32,"metalness":1,"color":"#c9ccd1","env":1,"pattern":"brushed","tile":0.4,"contrast":0.06,"bump":0.0001,"roughVar":0.12},"glass":{"roughness":0.04,"color":"#f2f7f7","env":1,"physical":{"transmission":1,"ior":1.5}},"ceramic":{"roughness":0.35,"color":"#efece4","env":0.45,"physical":{"clearcoat":1,"clearcoatRoughness":0.06}},"plastic":{"roughness":0.3,"env":0.35},"rubber":{"roughness":0.92,"color":"#2d2d2f","pattern":"stipple","tile":0.15,"contrast":0.08,"bump":0.0003,"roughVar":0.06},"fabric":{"roughness":0.95,"pattern":"weave","tile":0.12,"contrast":0.22,"bump":0.0008,"roughVar":0.05,"physical":{"sheen":1,"sheenRoughness":0.6}},"paper":{"roughness":0.88,"color":"#ebe6da","pattern":"paper","tile":0.25,"contrast":0.08,"bump":0.0002},"foliage":{"roughness":0.62,"color":"#4f7d34","pattern":"leaves","tile":0.6,"contrast":0.45,"bump":0.015,"roughVar":0.15,"physical":{"sheen":0.8,"sheenRoughness":0.45}}}"##;

/// MATERIAL_LOOKS.
pub fn material_looks() -> Value {
	parse(MATERIAL_LOOKS_JSON).expect("the presets are JSON")
}
/// MATERIAL_PRESETS: the preset names, in order.
pub const MATERIAL_PRESETS: [&str; 14] = ["clay", "wood", "straw", "stone", "brick", "concrete", "metal", "glass", "ceramic", "plastic", "rubber", "fabric", "paper", "foliage"];
/// FINISH_ROUGHNESS: what a finish sets the roughness to, whatever the preset's own.
pub const FINISH_ROUGHNESS: [(&str, f64); 3] = [("matte", 0.85), ("satin", 0.45), ("gloss", 0.12)];
/// MATERIAL_FINISHES.
pub const MATERIAL_FINISHES: [&str; 3] = ["matte", "satin", "gloss"];

/// lookTint(color, preset): the colour a surface draws in, the authored one or the preset's own while the authored
/// one is still the blockout grey. `color` None is undefined or null.
pub fn look_tint(color: Option<&Value>, preset: Option<&Value>) -> Value {
	let looks = material_looks();
	let own = preset.and_then(Value::as_str).and_then(|p| looks.get(p)).and_then(|l| l.get("color")).cloned();
	let color = color.filter(|c| !c.is_null());
	// `!color`: undefined, null, "" (and false, 0, NaN)
	let falsy = match color {
		None => true,
		Some(Value::Str(s)) => s.is_empty(),
		Some(Value::Bool(b)) => !b,
		Some(Value::Num(n)) => *n == 0.0 || n.is_nan(),
		Some(_) => false,
	};
	if let Some(own) = own {
		let grey = color.and_then(Value::as_str).is_some_and(|c| c.to_lowercase() == GREY_BOX);
		if falsy || grey {
			return own;
		}
	}
	color.cloned().unwrap_or_else(|| Value::str(GREY_BOX))
}

/// LOOK_RENDERERS: the record renderers that draw a preset (props.jsx Primitive).
const LOOK_RENDERERS: [&str; 6] = ["cube", "sphere", "capsule", "cylinder", "cone", "plane"];
fn draws_look(renderer: Option<&str>) -> bool {
	renderer.is_some_and(|r| LOOK_RENDERERS.contains(&r))
}
fn names_of(key: &str) -> &'static [&'static str] {
	if key == "material" {
		&MATERIAL_PRESETS
	} else {
		&MATERIAL_FINISHES
	}
}
const LOOK_KEYS: [&str; 2] = ["material", "finish"];

/// objectMaterialKeys(renderer): the patch keys object.update reads for the look.
pub fn object_material_keys(renderer: Option<&str>) -> Vec<&'static str> {
	if draws_look(renderer) {
		LOOK_KEYS.to_vec()
	} else {
		vec![]
	}
}

/// objectMaterialFields(record, renderer): known names on a primitive, nothing otherwise.
pub fn object_material_fields(record: &Value, renderer: Option<&str>) -> Vec<(String, Value)> {
	if !draws_look(renderer) {
		return vec![];
	}
	let mut out = vec![];
	for key in LOOK_KEYS {
		if let Some(Value::Str(name)) = record.get(key) {
			if names_of(key).contains(&name.as_str()) {
				out.push((key.to_string(), Value::str(name.clone())));
			}
		}
	}
	out
}

/// objectMaterialPatch(object, patch): a known name sets it, null removes it (the update writes null), anything else
/// is ignored.
pub fn object_material_patch(object: &Value, patch: &Value) -> Vec<(String, Value)> {
	if !draws_look(object.get("renderer").and_then(Value::as_str)) {
		return vec![];
	}
	let mut update = vec![];
	for key in LOOK_KEYS {
		let Some(value) = patch.get(key) else { continue };
		let known = matches!(value, Value::Str(s) if names_of(key).contains(&s.as_str()));
		if !value.is_null() && !known {
			continue;
		}
		// (value ?? undefined) !== object[key]
		let differs = match (value, object.get(key)) {
			(Value::Null, None) => false,
			(Value::Null, Some(_)) => true,
			(v, Some(o)) => v != o,
			(_, None) => true,
		};
		if differs {
			update.push((key.to_string(), value.clone()));
		}
	}
	update
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn tint_takes_the_preset_colour_only_over_grey() {
		assert_eq!(look_tint(Some(&Value::str("#C2C6C8")), Some(&Value::str("brick"))), Value::str("#a5503a"));
		assert_eq!(look_tint(None, Some(&Value::str("wood"))), Value::str("#9a6b3f"));
		assert_eq!(look_tint(Some(&Value::str("#ff0000")), Some(&Value::str("wood"))), Value::str("#ff0000"));
		assert_eq!(look_tint(None, Some(&Value::str("clay"))), Value::str(GREY_BOX));
		assert_eq!(look_tint(Some(&Value::str("")), Some(&Value::str("clay"))), Value::str(""));
	}

	#[test]
	fn fields_and_patch_follow_the_renderer() {
		let rec = parse(r#"{"renderer":"cube","material":"wood","finish":"shiny"}"#).unwrap();
		assert_eq!(object_material_fields(&rec, Some("cube")), vec![("material".to_string(), Value::str("wood"))]);
		assert!(object_material_fields(&rec, Some("sculpt")).is_empty());
		let patch = parse(r#"{"material":null,"finish":"gloss"}"#).unwrap();
		assert_eq!(object_material_patch(&rec, &patch), vec![("material".to_string(), Value::Null), ("finish".to_string(), Value::str("gloss"))]);
		let plain = parse(r#"{"renderer":"cube"}"#).unwrap();
		assert!(object_material_patch(&plain, &parse(r#"{"material":null,"finish":"bad"}"#).unwrap()).is_empty());
		assert_eq!(object_material_keys(Some("plane")), vec!["material", "finish"]);
		assert_eq!(material_looks().as_obj().unwrap().len(), MATERIAL_PRESETS.len());
	}
}
