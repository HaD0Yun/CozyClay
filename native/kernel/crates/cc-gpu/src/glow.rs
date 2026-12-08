//! Object glow (emissive and halo).
//!
//! Lane `picture-surface` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/object-glow.js 139 (hasGlow, placeObjectGlow)`
//!
//! Measured by: the glow nodes of objects with glow in the dumps.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::fragment::Fragment;
use cc_doc::json::Value;

/// `placeObjectGlow(group, object, gain)`: the glow's parts for one object record at `gain`.
pub fn object_glow(object: &Value, gain: f64) -> Fragment {
	let _ = (object, gain);
	unimplemented!("picture-surface: glow::object_glow")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("glow ({} captures)", inputs.captures().len()), "not ported")]
}
