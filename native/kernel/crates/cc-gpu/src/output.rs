//! Tone mapping, exposure and the output encoding.
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/tonemapping_pars_fragment.glsl.js 200`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/colorspace_pars_fragment.glsl.js 15`
//! - `node_modules/three/src/renderers/shaders/ShaderChunk/fog_fragment.glsl.js, fog_pars_fragment.glsl.js`
//! - `src/stage-capture.jsx (the canvas-like target: tone mapped and encoded in the material)`
//!
//! Measured by: pictures.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::frame::ToneMapping;

/// three's tone curves on one linear colour at `exposure` (the CPU reference of the WGSL below).
pub fn tone_map(kind: ToneMapping, exposure: f32, rgb: [f32; 3]) -> [f32; 3] {
	let _ = (kind, exposure, rgb);
	unimplemented!("picture-core: output::tone_map")
}

/// Linear to sRGB as three encodes on output (`sRGBTransferOETF`).
pub fn srgb_encode(c: f32) -> f32 {
	let _ = c;
	unimplemented!("picture-core: output::srgb_encode")
}

/// The WGSL of the tone curves, the encoding and the fog, as three's chunks (included by every lit and unlit shader).
pub const WGSL: &str = "";

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("output ({} captures)", inputs.captures().len()), "not ported")]
}
