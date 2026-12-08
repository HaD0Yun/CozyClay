//! The data passes: depth and normal (render-passes.js, depth-plate.js).
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/render-passes.js 204`
//! - `src/depth-plate.js 205`
//!
//! Measured by: module cases render-passes.jsonl; pictures pass-depth-*.png, pass-normal-*.png.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

/// `DEPTH_RANGE_M`, `depthGrey`, `greyDistance`, `passFileName` and the pass draws (override materials).
pub const DEPTH_RANGE_M: f64 = 40.0;

pub fn depth_grey(d: f64, near: f64, far: f64, curve: &str) -> f64 {
	let _ = (d, near, far, curve);
	unimplemented!("picture-core: passes::depth_grey")
}

pub fn grey_distance(grey: f64, near: f64, far: f64, curve: &str) -> f64 {
	let _ = (grey, near, far, curve);
	unimplemented!("picture-core: passes::grey_distance")
}

pub fn pass_file_name(kind: &str) -> Result<String, String> {
	let _ = kind;
	unimplemented!("picture-core: passes::pass_file_name")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("passes ({} captures)", inputs.captures().len()), "not ported")]
}
