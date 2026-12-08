//! Environment pictures: decoding, built-ins, analysis.
//!
//! Lane `picture-light` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/stage-hdr.js 130`
//! - `src/stage-hdr-image.js 116`
//! - `src/stage-hdr-builtins.js 107`
//! - `src/stage-hdr-map.js 94`
//! - `src/stage-hdr-library.js 70`
//!
//! Measured by: module cases stage-hdr.jsonl, stage-hdr-builtins.jsonl, stage-hdr-image.jsonl.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

/// `builtinEnvironmentPixels(id, width, height)`: RGBA float texels.
pub fn builtin_pixels(id: &str, width: u32, height: u32) -> Result<Vec<f32>, String> {
	let _ = (id, width, height);
	unimplemented!("picture-light: hdr::builtin_pixels")
}

/// `decodeRadiance(bytes)`.
pub fn decode_radiance(bytes: &[u8]) -> Result<(u32, u32, Vec<f32>), String> {
	let _ = bytes;
	unimplemented!("picture-light: hdr::decode_radiance")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("hdr ({} captures)", inputs.captures().len()), "not ported")]
}
