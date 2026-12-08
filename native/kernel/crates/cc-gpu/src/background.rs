//! Clearing to the background: colour, texture, sky, environment.
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/webgl/WebGLBackground.js 303 (planeMesh / boxMesh of a texture or cube background, backgroundIntensity, blurriness, clear colour and alpha)`
//!
//! Measured by: pictures.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::frame::Background;

/// How the frame is cleared before the items: a colour (and alpha) or a drawn background.
#[derive(Debug, Clone)]
pub enum Clear {
	Color([f32; 4]),
	Drawn,
}

pub fn clear_of(background: &Background, clear_color: [f32; 3], clear_alpha: f32) -> Clear {
	let _ = (background, clear_color, clear_alpha);
	unimplemented!("picture-core: background::clear_of")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("background ({} captures)", inputs.captures().len()), "not ported")]
}
