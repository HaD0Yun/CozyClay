//! Effect meshes: the instanced particles and ribbons.
//!
//! Lane `picture-finish` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/effects/effect-meshes.js 251 (createEffectMeshes, puffAtlas, the particle and ribbon shaders)`
//! - `src/effects/EffectsLayer.jsx 123`
//!
//! Measured by: the effect nodes of the dumps (instanced attributes iPos, iParams, iColor, iStreak, rA0..rColor).
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::fragment::Fragment;

/// The two instanced meshes for what `effects::evaluate` drew, with their materials (Program "effects/particles",
/// "effects/ribbons") and the puff atlas texture.
pub fn effect_meshes(drawn: &[crate::effects::Drawn], opacity: f64) -> Fragment {
	let _ = (drawn, opacity);
	unimplemented!("picture-finish: effect_meshes::effect_meshes")
}

pub const WGSL: &str = "";

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("effect_meshes ({} captures)", inputs.captures().len()), "not ported")]
}
