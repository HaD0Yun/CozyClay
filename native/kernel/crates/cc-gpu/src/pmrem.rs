//! The prefiltered environment map (PMREM).
//!
//! Lane `picture-surface` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/extras/PMREMGenerator.js 770 (fromScene, fromEquirectangular, fromCubemap; the cube-UV layout and its blur)`
//!
//! Measured by: the environment texture of the dumps (scene.environment, read back as floats where three drew it).
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

/// The cube-UV map three makes from an environment (RGBA half-float texels, three's layout and size for `cube_size`).
pub struct CubeUv {
	pub width: u32,
	pub height: u32,
	pub rgba: Vec<f32>,
}

/// From an equirectangular RGBA float picture (`fromEquirectangular`).
pub fn from_equirect(width: u32, height: u32, rgba: &[f32]) -> CubeUv {
	let _ = (width, height, rgba);
	unimplemented!("picture-surface: pmrem::from_equirect")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("pmrem ({} captures)", inputs.captures().len()), "not ported")]
}
