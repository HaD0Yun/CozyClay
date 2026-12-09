//! src/motion3/bones.js: bone names as the agent writes them -> the rig's bone. Tried in order: the exact name, the name
//! in any case, the name without a "mixamorig:" prefix, then aliases ("pelvis" -> Hips, "hand_l" / "l_hand" / "left hand"
//! -> LeftHand, "thigh_r" -> RightUpLeg). Nothing found: a "did you mean" suggestion.
use crate::v3::compiler::vocab::did_you_mean;
use crate::v3::jsv::js_space;
use cc_doc::Value;

/// Unsided aliases (lower case, no separators) -> the rig's name.
fn alias_of(flat: &str) -> Option<&'static str> {
	Some(match flat {
		"pelvis" | "hip" | "hips" | "root" => "Hips",
		"chest" | "upperchest" => "Spine2",
		"torso" => "Spine1",
		"belly" | "abdomen" => "Spine",
		"neck" => "Neck",
		"head" => "Head",
		_ => return None,
	})
}
/// Sided part aliases -> the part after Left/Right.
fn part_of(flat: &str) -> Option<&'static str> {
	Some(match flat {
		"hand" | "wrist" => "Hand",
		"foot" | "ankle" => "Foot",
		"toe" | "toes" | "ball" => "ToeBase",
		"arm" | "upperarm" => "Arm",
		"forearm" | "lowerarm" | "elbow" => "ForeArm",
		"shoulder" | "clavicle" => "Shoulder",
		"thigh" | "upleg" | "upperleg" => "UpLeg",
		"leg" | "lowerleg" | "shin" | "calf" | "knee" => "Leg",
		_ => return None,
	})
}
fn side_of(s: &str) -> &'static str {
	if s.starts_with('l') { "Left" } else { "Right" }
}

fn sep(c: char) -> bool {
	js_space(c) || matches!(c, '_' | '.' | '-')
}

/// `s.toLowerCase().replace(/[\s_.-]+/g, "")`.
fn squash(s: &str) -> String {
	s.to_lowercase().chars().filter(|c| !sep(*c)).collect()
}

fn names(sk: &Value) -> Vec<String> {
	sk.get("names").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|n| n.as_str().unwrap_or("").to_string()).collect()
}

fn caseless(sk: &Value, name: &str) -> Option<String> {
	let want = name.to_lowercase();
	names(sk).into_iter().find(|n| n.to_lowercase() == want)
}

const SIDES: [&str; 4] = ["l", "r", "left", "right"];

/// /^(l|r|left|right)[\s_.-]+(.+)$/ then /^(left|right)(.+)$/: (side, part).
fn prefixed(low: &str) -> Option<(String, String)> {
	for side in SIDES {
		if let Some(rest) = low.strip_prefix(side) {
			let n = rest.chars().take_while(|c| sep(*c)).count();
			if n == 0 {
				continue;
			}
			let after: String = rest.chars().skip(n).collect();
			if !after.is_empty() {
				return Some((side.into(), after));
			}
			if n >= 2 {
				// the separators give back one character to (.+)
				return Some((side.into(), rest.chars().skip(n - 1).collect()));
			}
		}
	}
	for side in ["left", "right"] {
		if let Some(rest) = low.strip_prefix(side) {
			if !rest.is_empty() {
				return Some((side.into(), rest.into()));
			}
		}
	}
	None
}

/// /^(.+?)[\s_.-]+(l|r|left|right)$/ then /^(.+?)(left|right)$/: (side, part).
fn suffixed(low: &str) -> Option<(String, String)> {
	let idx: Vec<usize> = low.char_indices().map(|(i, _)| i).skip(1).collect();
	for &i in &idx {
		let rest = &low[i..];
		let n = rest.chars().take_while(|c| sep(*c)).count();
		if n == 0 {
			continue;
		}
		let tail: String = rest.chars().skip(n).collect();
		if SIDES.contains(&tail.as_str()) {
			return Some((tail, low[..i].to_string()));
		}
	}
	for &i in &idx {
		let rest = &low[i..];
		if rest == "left" || rest == "right" {
			return Some((rest.into(), low[..i].to_string()));
		}
	}
	None
}

fn alias(sk: &Value, name: &str) -> Option<String> {
	let flat = squash(name);
	if let Some(a) = alias_of(&flat) {
		return caseless(sk, a);
	}
	let low = name.to_lowercase();
	let low = low.trim_matches(js_space);
	let (side, part) = prefixed(low).or_else(|| suffixed(low))?;
	let p = squash(&part);
	caseless(sk, &format!("{}{}", side_of(&side), part_of(&p).map(str::to_string).unwrap_or(p)))
}

/// `name.replace(/^mixamorig\d*:/i, "")`.
fn bare(name: &str) -> &str {
	if name.len() >= 9 && name[..9].eq_ignore_ascii_case("mixamorig") {
		let rest = name[9..].trim_start_matches(|c: char| c.is_ascii_digit());
		if let Some(r) = rest.strip_prefix(':') {
			return r;
		}
	}
	name
}

/// sk: the rig ({ index, names }); -> (bone, hint): bone the rig's own name or None; hint the suffix for an error
/// message when bone is None ('; did you mean "LeftHand"?' or "").
pub fn resolve_bone(sk: &Value, name: Option<&Value>) -> (Option<String>, String) {
	let Some(name) = name.and_then(Value::as_str).filter(|n| !n.is_empty()) else { return (None, String::new()) };
	if sk.get("index").and_then(|i| i.get(name)).is_some() {
		return (Some(name.to_string()), String::new());
	}
	let b = bare(name);
	match caseless(sk, name).or_else(|| caseless(sk, b)).or_else(|| alias(sk, b)) {
		Some(bone) => (Some(bone), String::new()),
		None => (None, did_you_mean(b, &names(sk), None)),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn names_as_the_js() {
		let sk = parse(r#"{"index":{"Hips":0,"Spine2":1,"LeftHand":2,"RightUpLeg":3,"LeftForeArm":4},"names":["Hips","Spine2","LeftHand","RightUpLeg","LeftForeArm"]}"#).unwrap();
		let r = |n: &str| resolve_bone(&sk, Some(&Value::str(n)));
		assert_eq!(r("Hips").0.as_deref(), Some("Hips"));
		assert_eq!(r("mixamorig:lefthand").0.as_deref(), Some("LeftHand"));
		assert_eq!(r("pelvis").0.as_deref(), Some("Hips"));
		assert_eq!(r("hand_l").0.as_deref(), Some("LeftHand"));
		assert_eq!(r("l_hand").0.as_deref(), Some("LeftHand"));
		assert_eq!(r("left hand").0.as_deref(), Some("LeftHand"));
		assert_eq!(r("thigh_r").0.as_deref(), Some("RightUpLeg"));
		assert_eq!(r("elbowLeft").0.as_deref(), Some("LeftForeArm"));
		assert_eq!(r("LeftHnd"), (None, "; did you mean \"LeftHand\"?".to_string()));
	}
}
