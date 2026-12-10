//! Port of `src/motion3/rigs/templates.js`. Rig templates (templates/<id>.json): a skeleton naming convention's bone
//! names for each canonical (Mixamo) bone the motion3 compiler drives. A template lists, per canonical bone, the source
//! names to try in order ("{Side}" in a key and "{s}" / "{S}" in a name are the template's side tokens; a finger lists
//! its joints 1..3 or 1..4, each a name or a list of names). Names compare without a namespace ("mixamorig:",
//! "Armature|") or a bare Mixamo prefix (a loader that drops the colon: "mixamorigHips", "mixamorig_Hips",
//! "mixamorig1Hips") and, failing an exact match, in any case without spaces, underscores, dots or dashes. A source bone
//! answers one canonical bone at most: Spine2 picks before Spine1, so a two-bone spine (VRM's spine + chest) gives the
//! chest to Spine2 and leaves Spine1 to adapt.rs.
use crate::v3::val::fields;
use cc_doc::json::{parse, Value};
use std::collections::HashMap;
use std::sync::OnceLock;

const FILES: [&str; 8] = [
	include_str!("../../../../../../../src/motion3/rigs/templates/mixamo.json"),
	include_str!("../../../../../../../src/motion3/rigs/templates/ue5.json"),
	include_str!("../../../../../../../src/motion3/rigs/templates/vrm.json"),
	include_str!("../../../../../../../src/motion3/rigs/templates/unity-humanoid.json"),
	include_str!("../../../../../../../src/motion3/rigs/templates/rigify.json"),
	include_str!("../../../../../../../src/motion3/rigs/templates/cc4.json"),
	include_str!("../../../../../../../src/motion3/rigs/templates/daz-genesis8.json"),
	include_str!("../../../../../../../src/motion3/rigs/templates/daz-genesis9.json"),
];

const SIDES: [&str; 2] = ["Left", "Right"];

/// One template: its id, its file, and namesOf's expansion (canonical bone -> the source names to try, in order).
pub struct Template {
	pub id: String,
	pub file: Value,
	pub names: Vec<(String, Vec<String>)>,
}

/// `TEMPLATES`, in the JS's order (mixamo, ue5, vrm, unity, rigify, cc4, genesis8, genesis9).
pub fn templates() -> &'static [Template] {
	static T: OnceLock<Vec<Template>> = OnceLock::new();
	T.get_or_init(|| {
		FILES
			.iter()
			.map(|text| {
				let file = parse(text).expect("rig template json");
				let id = file.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
				let names = names_of(&file);
				Template { id, file, names }
			})
			.collect()
	})
}

/// `TEMPLATES[id]`.
pub fn template(id: &str) -> Option<&'static Template> {
	templates().iter().find(|t| t.id == id)
}

/// `Object.keys(TEMPLATES)`.
pub fn template_ids() -> Vec<String> {
	templates().iter().map(|t| t.id.clone()).collect()
}

/// `name.replace(/^.*[:|]/, "").replace(/^mixamorig\d*_?/, "")`.
pub fn strip(name: &str) -> String {
	let s = match name.rfind([':', '|']) {
		Some(i) => &name[i + 1..],
		None => name,
	};
	match s.strip_prefix("mixamorig") {
		Some(rest) => {
			let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
			rest.strip_prefix('_').unwrap_or(rest).to_string()
		}
		None => s.to_string(),
	}
}

/// `strip(name).toLowerCase().replace(/[\s_.-]+/g, "")`.
pub fn squash(name: &str) -> String {
	strip(name).to_lowercase().chars().filter(|c| !(c.is_whitespace() || *c == '\u{feff}' || *c == '_' || *c == '.' || *c == '-')).collect()
}

/// `pattern.replace(/\{(\w+)\}/g, (m, k) => tokens[k] ?? m)`.
fn fill(pattern: &str, tokens: Option<&Value>) -> String {
	let mut out = String::new();
	let mut rest = pattern;
	while let Some(open) = rest.find('{') {
		out.push_str(&rest[..open]);
		let after = &rest[open + 1..];
		let word = after.bytes().take_while(|b| b.is_ascii_alphanumeric() || *b == b'_').count();
		if word > 0 && after.as_bytes().get(word) == Some(&b'}') {
			let k = &after[..word];
			match tokens.and_then(|t| t.get(k)).and_then(Value::as_str) {
				Some(v) => out.push_str(v),
				None => out.push_str(&rest[open..open + word + 2]),
			}
			rest = &after[word + 1..];
		} else {
			out.push('{');
			rest = after;
		}
	}
	out.push_str(rest);
	out
}

fn str_list(v: Option<&Value>) -> Vec<String> {
	v.and_then(Value::as_arr).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// `namesOf(t)`: canonical bone -> the source names to try, in order (prefixes applied; Spine2 before Spine1).
fn names_of(t: &Value) -> Vec<(String, Vec<String>)> {
	let mut out: Vec<(String, Vec<String>)> = Vec::new();
	let prefixes = match t.get("prefixes") {
		Some(p) if !p.is_null() => str_list(Some(p)),
		_ => vec![String::new()],
	};
	let mut put = |canon: String, names: Vec<String>| {
		let list = prefixes.iter().flat_map(|p| names.iter().map(move |n| format!("{p}{n}"))).collect();
		match out.iter_mut().find(|(k, _)| *k == canon) {
			Some(e) => e.1 = list,
			None => out.push((canon, list)),
		}
	};
	let side = |s: &str| t.get("sides").and_then(|x| x.get(s));
	for (key, names) in fields(t.get("bones")) {
		let names = str_list(Some(names));
		if !key.contains("{Side}") {
			put(key.clone(), names);
			continue;
		}
		for s in SIDES {
			put(key.replacen("{Side}", s, 1), names.iter().map(|n| fill(n, side(s))).collect());
		}
	}
	for s in SIDES {
		for (finger, joints) in fields(t.get("fingers")) {
			for (i, alts) in joints.as_arr().unwrap_or(&[]).iter().enumerate() {
				// [alts].flat(): a name or a list of names
				let alts = match alts {
					Value::Arr(_) => str_list(Some(alts)),
					Value::Str(n) => vec![n.clone()],
					_ => Vec::new(),
				};
				put(format!("{s}Hand{finger}{}", i + 1), alts.iter().map(|n| fill(n, side(s))).collect());
			}
		}
	}
	// Spine2 before Spine1 (see the head of this file): the two swap places; otherwise the template's own order
	let i1 = out.iter().position(|(k, _)| k == "Spine1");
	let i2 = out.iter().position(|(k, _)| k == "Spine2");
	if let (Some(i1), Some(i2)) = (i1, i2) {
		if i2 > i1 {
			out.swap(i1, i2);
		}
	}
	out
}

/// `mapBones(t, names)`: template t's bones found among source bone names, { mapped: canonical -> source index (in the
/// template's order), exact } where exact counts the bones whose name matched exactly (case and separators kept,
/// namespace stripped).
pub fn map_bones(t: &Template, names: &[String]) -> (Vec<(String, usize)>, usize) {
	let mut by_exact: HashMap<String, usize> = HashMap::new();
	let mut by_squash: HashMap<String, Vec<usize>> = HashMap::new();
	for (i, n) in names.iter().enumerate() {
		by_exact.entry(strip(n)).or_insert(i);
		by_squash.entry(squash(n)).or_default().push(i);
	}
	let mut used = vec![false; names.len()];
	let mut mapped = Vec::new();
	let mut exact = 0;
	for (canon, tries) in &t.names {
		for name in tries {
			let hit = by_exact.get(name).copied();
			let i = match hit {
				Some(h) if !used[h] => Some(h),
				_ => by_squash.get(&squash(name)).and_then(|l| l.iter().copied().find(|j| !used[*j])),
			};
			let Some(i) = i else { continue };
			if hit == Some(i) {
				exact += 1;
			}
			used[i] = true;
			mapped.push((canon.clone(), i));
			break;
		}
	}
	(mapped, exact)
}

/// `detectTemplate(names)`: the template whose names best match the source bone names, (id, score), score in 0..1 =
/// (bones found + bones found with their exact spelling) / (2 x the template's bones), rounded to 3 places.
pub fn detect_template(names: &[String]) -> (String, f64) {
	let mut best = String::new();
	let mut top = -1.0;
	for t in templates() {
		let (mapped, exact) = map_bones(t, names);
		let score = (mapped.len() + exact) as f64 / (2 * t.names.len()) as f64;
		if score > top {
			top = score;
			best = t.id.clone();
		}
	}
	(best, cc_doc::math::round(top * 1000.0) / 1000.0)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn names_compare_as_the_js_does() {
		assert_eq!(strip("mixamorig:LeftArm"), "LeftArm");
		assert_eq!(strip("Armature|mixamorig1_Hips"), "Hips");
		assert_eq!(strip("mixamorigHips"), "Hips");
		assert_eq!(squash("Left Up.Leg-x_y"), "leftuplegxy");
		assert_eq!(fill("{s}Arm{x}", Some(&parse(r#"{"s":"Left"}"#).unwrap())), "LeftArm{x}");
		assert_eq!(template_ids(), ["mixamo", "ue5", "vrm", "unity-humanoid", "rigify", "cc4", "daz-genesis8", "daz-genesis9"]);
	}

	#[test]
	fn spine2_picks_before_spine1() {
		let ue5 = template("ue5").unwrap();
		let order: Vec<&str> = ue5.names.iter().map(|(k, _)| k.as_str()).collect();
		let (a, b) = (order.iter().position(|k| *k == "Spine2").unwrap(), order.iter().position(|k| *k == "Spine1").unwrap());
		assert!(a < b);
		let names: Vec<String> = ["pelvis", "spine_01", "spine_02", "spine_03"].iter().map(|s| s.to_string()).collect();
		let (mapped, exact) = map_bones(ue5, &names);
		assert_eq!(mapped, vec![("Hips".to_string(), 0), ("Spine".to_string(), 1), ("Spine2".to_string(), 3), ("Spine1".to_string(), 2)]);
		assert_eq!(exact, 4);
	}

	#[test]
	fn detects_mixamo_names() {
		let names: Vec<String> = ["Hips", "Spine", "Spine1", "Spine2", "Neck", "Head", "LeftArm", "RightArm", "LeftUpLeg", "RightUpLeg"].iter().map(|s| format!("mixamorig:{s}")).collect();
		assert_eq!(detect_template(&names).0, "mixamo");
	}
}
