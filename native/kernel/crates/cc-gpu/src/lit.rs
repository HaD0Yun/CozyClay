//! The lit materials: MeshStandardMaterial and MeshPhysicalMaterial.
//!
//! Lane `picture-surface` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/shaders/ShaderLib/meshphysical.glsl.js`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/lights_physical_pars_fragment.glsl.js 757`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/bsdfs.glsl.js 33`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/lights_pars_begin.glsl.js 236`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/lights_fragment_begin.glsl.js 281 (and _maps, _end)`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/normal_fragment_begin.glsl.js (flat shading), emissive, alphatest, map, color`
//! - `node_modules/three/src/renderers/webgl/WebGLLights.js 654 (light uniforms: the light lane owns the light values, this module their shading)`
//!
//! Measured by: pictures: the beauty read-back of traced captures (calls[0].read) and the frames.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

/// WGSL of the physical lighting model (Standard, and Physical's clearcoat, sheen, ior), the direct light loops
/// (ambient, hemisphere, directional, point, spot) with the shadow lookup the shadow module gives, and the material
/// inputs (colour, map, roughness, metalness, emissive, vertex colours, flat normals, alpha test).
pub const WGSL: &str = "";

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("lit ({} captures)", inputs.captures().len()), "not ported")]
}
