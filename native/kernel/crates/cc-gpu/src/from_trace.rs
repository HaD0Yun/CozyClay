//! The JS original's draw (a capture's dump) as a draw list.
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `tools/oracle/picture/page-hook.js (the record's shape)`
//! - `node_modules/three/src/renderers/WebGLRenderer.js (which nodes three draws: visible, layers)`
//!
//! Measured by: every capture converts; one item per shown drawable node on the camera's layers, with its mesh's vertex count.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::frame::DrawList;
use crate::trace::Capture;

/// What a dump holds that `frame.rs` has no field for, carried beside the list (three's material kinds the page uses
/// beyond `frame::Material`, `LineMaterial` fat lines, per-material defines of the surface look, the renderer's clear
/// colour and alpha, `scene.backgroundIntensity`, instanced attributes). Named in PORT-PICTURE.md "Interface needs"
/// once the lane knows the full set.
#[derive(Debug, Clone, Default)]
pub struct Extra {
	pub notes: Vec<String>,
}

/// The capture's first scene draw as the list the renderer draws: every node three would draw (shown and on a layer
/// the camera sees), its mesh, world matrix and material, the lights, the camera, the look (tone mapping, exposure,
/// output encoding, shadows, background, fog, environment), and the finish as `Look::passes` (stage-finish.js) when
/// the capture used one.
pub fn draw_list(capture: &Capture) -> Result<(DrawList, Extra), String> {
	let _ = capture;
	unimplemented!("picture-core: from_trace::draw_list")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("from_trace ({} captures)", inputs.captures().len()), "not ported")]
}
