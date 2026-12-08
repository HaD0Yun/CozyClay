//! Contact occlusion of the stock draw.
//!
//! Lane `picture-finish` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/stage-occlusion.js 210 (installOcclusion: the soft contact darkening, off under toon and plain)`
//!
//! Measured by: pictures of the off finish.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

/// The occlusion pass's settings from stage.lighting (ao) and its WGSL.
pub const WGSL: &str = "";

pub fn occlusion_amount(ao: f64) -> f64 {
	let _ = ao;
	unimplemented!("picture-finish: occlusion::occlusion_amount")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("occlusion ({} captures)", inputs.captures().len()), "not ported")]
}
