//! Overlays and letterbox (frame::Overlay).
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/stage-capture.jsx (letterbox of another aspect)`
//! - `frame.rs Overlay (drawn after the look, never tone mapped)`
//!
//! Measured by: the view group's pictures.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::frame::Overlay;

/// The overlay primitives as triangles and lines in target pixels.
pub fn tessellate(overlays: &[Overlay], width: u32, height: u32) -> Vec<[f32; 2]> {
	let _ = (overlays, width, height);
	unimplemented!("picture-core: overlay::tessellate")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("overlay ({} captures)", inputs.captures().len()), "not ported")]
}
