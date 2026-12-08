//! The finish's surface layer: the toon light steps and the plain look.
//!
//! Lane `picture-surface` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/stage-finish-surface.js 165 (the chunk patch: COZY_BANDS, lamp stock, shadow cut, noise off, glass, fill; applySurfaceLook)`
//!
//! Measured by: the defines of every material in the dumps (materials[*].defines), and pictures.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::trace::MaterialRec;

/// What `applySurfaceLook(scene, surface)` sets on one material: its defines and uniforms by their JS names.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SurfaceSet {
	pub defines: Vec<(String, f64)>,
	pub uniforms: Vec<(String, Vec<f64>)>,
}

/// `surface`: the finish look's `surface` (FINISH_LOOKS.toon.surface, .plain.surface) as JSON; None: the look off.
pub fn surface_of(material: &MaterialRec, surface: Option<&cc_doc::json::Value>) -> SurfaceSet {
	let _ = (material, surface);
	unimplemented!("picture-surface: surface_look::surface_of")
}

/// The WGSL of the patched chunks (the light step, the shadow cut).
pub const WGSL: &str = "";

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("surface_look ({} captures)", inputs.captures().len()), "not ported")]
}
