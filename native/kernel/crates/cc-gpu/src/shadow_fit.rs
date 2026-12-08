//! The key light's shadow fitted to the set.
//!
//! Lane `picture-light` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/stage-shadow-fit.js 137 (followSet, fitKeyShadow)`
//!
//! Measured by: the key light's shadow (camera bounds, bias, radius, matrix) in every dump.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::frame::Shadow;

/// `fitKeyShadow`: the key light's shadow camera, bias and radius for the casters' bounds seen from the light.
pub fn fit_key_shadow(light_world: &crate::frame::Mat4, casters_min: [f64; 3], casters_max: [f64; 3], radius: f64, normal_bias: f64) -> Shadow {
	let _ = (light_world, casters_min, casters_max, radius, normal_bias);
	unimplemented!("picture-light: shadow_fit::fit_key_shadow")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("shadow_fit ({} captures)", inputs.captures().len()), "not ported")]
}
