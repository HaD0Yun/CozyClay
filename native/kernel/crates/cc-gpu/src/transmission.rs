//! See-through materials (MeshPhysicalMaterial transmission: the page's glass).
//!
//! Lane `picture-surface` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/transmission_pars_fragment.glsl.js 235`
//! - `node_modules/three/src/renderers/WebGLRenderer.js (renderTransmissionPass: the opaque draw into a mip-mapped target first)`
//! - `src/material-presets.js (GLASS_PANE_OPACITY)`
//!
//! Measured by: pictures of documents with glass.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

/// WGSL of `getIBLVolumeRefraction` and the transmission mix.
pub const WGSL: &str = "";

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("transmission ({} captures)", inputs.captures().len()), "not ported")]
}
