//! Image-based light: the environment map on lit surfaces.
//!
//! Lane `picture-surface` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/envmap_physical_pars_fragment.glsl.js 117`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/cube_uv_reflection_fragment.glsl.js (textureCubeUV)`
//! - `src/stage-sky.jsx (scene.environment, environmentIntensity) as data`
//!
//! Measured by: pictures.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

/// WGSL of `getIBLIrradiance` / `getIBLRadiance` over a cube-UV map (PMREM layout).
pub const WGSL: &str = "";

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("env_light ({} captures)", inputs.captures().len()), "not ported")]
}
