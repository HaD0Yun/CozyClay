//! What lies under a pixel (frame::Renderer::pick).
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `frame.rs Pick (id, sub, world point, depth)`
//!
//! Measured by: the view group's pick maps.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

/// The id buffer's encoding: a pick id and sub number in one RGBA8 texel pair.
pub fn encode(id: u32, sub: u32) -> [u8; 8] {
	let _ = (id, sub);
	unimplemented!("picture-core: pick::encode")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("pick ({} captures)", inputs.captures().len()), "not ported")]
}
