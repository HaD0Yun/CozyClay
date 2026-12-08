//! Part colours of a rig character.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/part-colours.js 115 (PART_COLOURS, partForBone, applyPartColours)`
//!
//! Measured by: module cases part-colours.jsonl.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

/// `partForBone(name)`: the part index of a bone, or none.
pub fn part_for_bone(name: &str) -> Option<usize> {
	let _ = name;
	unimplemented!("picture-figure: part_colours::part_for_bone")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("part_colours ({} captures)", inputs.captures().len()), "not ported")]
}
