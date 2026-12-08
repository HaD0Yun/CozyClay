//! Part colours of a rig character.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/part-colours.js 115` (PART_COLOURS, paletteViolations, partForBone, applyPartColours). The bone names are one
//!   rig's (`mixamorig*`): code for one rig, ported as it is (rule 1).
//!
//! Measured by: module cases part-colours.jsonl.
use crate::looks::{color_style, same_value};
use crate::measure::CaseResult;
use cc_doc::json::Value;

/// One entry of PART_COLOURS: part, bones, hex, hue.
pub struct PartColour {
	pub part: &'static str,
	pub bones: &'static [&'static str],
	pub hex: &'static str,
	pub hue: Option<f64>,
}

pub const PART_COLOURS: [PartColour; 14] = [
	PartColour { part: "torso", bones: &["Hips", "Spine", "Spine1", "Spine2", "Neck", "LeftShoulder", "RightShoulder"], hex: "#FFFFFF", hue: None },
	PartColour { part: "head", bones: &["Head", "HeadTop_End"], hex: "#8C8C8C", hue: None },
	PartColour { part: "leftUpperArm", bones: &["LeftArm"], hex: "#FFBB00", hue: Some(44.0) },
	PartColour { part: "rightUpperArm", bones: &["RightArm"], hex: "#0077FF", hue: Some(212.0) },
	PartColour { part: "leftForeArm", bones: &["LeftForeArm"], hex: "#CCFF00", hue: Some(72.0) },
	PartColour { part: "rightForeArm", bones: &["RightForeArm"], hex: "#0000FF", hue: Some(240.0) },
	PartColour { part: "leftHand", bones: &["LeftHand"], hex: "#55FF00", hue: Some(100.0) },
	PartColour { part: "rightHand", bones: &["RightHand"], hex: "#7700FF", hue: Some(268.0) },
	PartColour { part: "leftThigh", bones: &["LeftUpLeg"], hex: "#00FF22", hue: Some(128.0) },
	PartColour { part: "rightThigh", bones: &["RightUpLeg"], hex: "#EE00FF", hue: Some(296.0) },
	PartColour { part: "leftShin", bones: &["LeftLeg"], hex: "#00FF99", hue: Some(156.0) },
	PartColour { part: "rightShin", bones: &["RightLeg"], hex: "#FF0099", hue: Some(324.0) },
	PartColour { part: "leftFoot", bones: &["LeftFoot", "LeftToeBase", "LeftToe_End"], hex: "#00EEFF", hue: Some(184.0) },
	PartColour { part: "rightFoot", bones: &["RightFoot", "RightToeBase", "RightToe_End"], hex: "#FF0022", hue: Some(352.0) },
];

fn hue_distance(a: f64, b: f64) -> f64 {
	let d = (a - b).abs() % 360.0;
	d.min(360.0 - d)
}

/// An entry as the JS holds it (for a palette given as data).
#[derive(Debug, Clone)]
pub struct Entry {
	pub part: String,
	pub hue: Option<f64>,
}

/// `paletteViolations(palette)`
pub fn palette_violations(palette: &[Entry]) -> Vec<String> {
	let limbs: Vec<&Entry> = palette.iter().filter(|e| e.hue.is_some()).collect();
	let mut out = vec![];
	for (index, limb) in limbs.iter().enumerate() {
		let h = limb.hue.unwrap();
		if (10.0..=35.0).contains(&h) {
			out.push(format!("{}: hue is inside 10-35 degrees", limb.part));
		}
		for other in &limbs[index + 1..] {
			if hue_distance(h, other.hue.unwrap()) < 28.0 {
				out.push(format!("{}/{}: hues are less than 28 degrees apart", limb.part, other.part));
			}
		}
		if !limb.part.starts_with("left") {
			continue;
		}
		let right_name = format!("right{}", &limb.part[4..]);
		if let Some(right) = limbs.iter().find(|e| e.part == right_name) {
			if hue_distance(h, right.hue.unwrap()) < 60.0 {
				out.push(format!("{}/{}: pair is less than 60 degrees apart", limb.part, right.part));
			}
		}
	}
	out
}

/// `normalizeBone(name)`: without a leading `mixamorig` or `mixamorig:` (any case), lower case.
fn normalize_bone(name: &str) -> String {
	let lower = name.to_lowercase();
	let rest = if lower.starts_with("mixamorig") {
		let r = &name["mixamorig".len()..];
		r.strip_prefix(':').unwrap_or(r)
	} else {
		name
	};
	rest.to_lowercase()
}

/// `partForBone(name)`: the part name of a bone, or none.
pub fn part_name_for_bone(name: &str) -> Option<&'static str> {
	let bone = normalize_bone(name);
	PART_COLOURS.iter().find(|e| e.bones.iter().any(|c| { let c = normalize_bone(c); bone == c || bone.starts_with(&c) })).map(|e| e.part)
}

/// `partForBone(name)`: the part index (into PART_COLOURS) of a bone, or none.
pub fn part_for_bone(name: &str) -> Option<usize> {
	let p = part_name_for_bone(name)?;
	PART_COLOURS.iter().position(|e| e.part == p)
}

/// applyPartColours' colour of a part (linear), the torso's for a bone of no part.
pub fn part_colour(name: &str) -> [f64; 3] {
	let i = part_for_bone(name).unwrap_or(0);
	color_style(PART_COLOURS[i].hex).unwrap()
}

fn table_json() -> Value {
	Value::Arr(
		PART_COLOURS
			.iter()
			.map(|e| {
				Value::obj(vec![
					("part", Value::str(e.part)),
					("bones", Value::Arr(e.bones.iter().map(|b| Value::str(*b)).collect())),
					("hex", Value::str(e.hex)),
					("hue", e.hue.map(Value::num).unwrap_or(Value::Null)),
				])
			})
			.collect(),
	)
}

/// The module against the JS original's records: module cases part-colours.jsonl.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<CaseResult> {
	let cases = match inputs.module_cases("part-colours") {
		Ok(c) => c,
		Err(e) => return vec![CaseResult::differs("part-colours module cases", e)],
	};
	cases
		.iter()
		.enumerate()
		.map(|(i, c)| {
			let label = format!("part-colours[{i}] {}", c.fn_name);
			let Some(out) = &c.out else { return CaseResult::differs(label, "the JS threw") };
			let ours = match c.fn_name.as_str() {
				"PART_COLOURS" => table_json(),
				"partForBone" => {
					let name = c.args.as_arr().and_then(|a| a.first()).and_then(Value::as_str).unwrap_or("");
					part_name_for_bone(name).map(Value::str).unwrap_or(Value::Null)
				}
				"paletteViolations" => {
					let palette: Vec<Entry> = c.args.as_arr().and_then(|a| a.first()).and_then(Value::as_arr).unwrap_or(&[]).iter().map(|e| Entry { part: e.get("part").and_then(Value::as_str).unwrap_or("").into(), hue: e.get("hue").and_then(Value::as_f64) }).collect();
					Value::Arr(palette_violations(&palette).into_iter().map(Value::str).collect())
				}
				other => return CaseResult::differs(label, format!("no port of {other}")),
			};
			match same_value(out, &ours, "out") {
				None => CaseResult::same(label),
				Some(d) => CaseResult::differs(label, d),
			}
		})
		.collect()
}
