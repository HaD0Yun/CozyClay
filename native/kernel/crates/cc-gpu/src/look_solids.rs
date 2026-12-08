//! Figure look: solids.js.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/lowvis/looks/solids.js 41, drawn-solids.js 54, block-shapes.js 50`
//!
//! Measured by: through looks.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::fragment::Fragment;

/// The look's figure for a tint (and colour), posed by 17 joint positions and quaternions (`setPose(pos, quat)`).
pub fn build(tint: Option<&str>, colour: Option<&str>, pos: &[f64], quat: &[f64]) -> Fragment {
	let _ = (tint, colour, pos, quat);
	unimplemented!("picture-figure: look_solids::build")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("look_solids ({} captures)", inputs.captures().len()), "not ported")]
}
