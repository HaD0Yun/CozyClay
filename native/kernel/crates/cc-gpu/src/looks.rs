//! Figure look: index.js.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/lowvis/looks/index.js 27`
//!
//! Measured by: module cases looks.jsonl (built at rest); the character meshes of the dumps (followBones over the rig's bones).
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::fragment::Fragment;

/// The look names (`LOOKS`): box, capsule, stick, man, woman, block, cube, slab, slab-core.
pub const NAMES: [&str; 9] = ["box", "capsule", "stick", "man", "woman", "block", "cube", "slab", "slab-core"];

/// `LOOKS[name]({ tint, colour })` posed by 17 joints (`setPose`), and `sizedLook` at `scale`.
pub fn look(name: &str, tint: Option<&str>, colour: Option<&str>, scale: f64, pos: &[f64], quat: &[f64]) -> Option<Fragment> {
	let _ = (name, tint, colour, scale, pos, quat);
	unimplemented!("picture-figure: looks::look")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("looks ({} captures)", inputs.captures().len()), "not ported")]
}
