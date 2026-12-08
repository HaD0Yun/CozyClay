//! Shadow maps and their lookup.
//!
//! Lane `picture-light` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/webgl/WebGLShadowMap.js 613`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/shadowmap_pars_fragment.glsl.js 474`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/shadowmap_pars_vertex.glsl.js 80, shadowmap_vertex, shadowmask_pars_fragment`
//! - `src/soft-shadows.js 37 (installSoftShadows)`
//!
//! Measured by: the shadow matrices of every dump (after.shadows) and pictures.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

/// WGSL of the shadow pass (depth into the map, VSM) and of the lookup the lit shader calls (`getShadow`,
/// `getPointShadow`, PCF / PCF soft / VSM, the soft-shadows patch).
pub const WGSL: &str = "";

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("shadow ({} captures)", inputs.captures().len()), "not ported")]
}
