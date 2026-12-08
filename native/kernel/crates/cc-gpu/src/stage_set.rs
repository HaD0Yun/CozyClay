//! The stage set: floor, grid, sky, haze.
//!
//! Lane `picture-light` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/room.jsx 191 (Room: the floor and its material)`
//! - `src/grid-floor.jsx 96`
//! - `src/stage-sky.jsx 157 (StageAtmosphere: sky colours, background, haze fog, stageCapture)`
//!
//! Measured by: the floor, grid and sky nodes, scene.background and scene.fog of every dump.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::fragment::Fragment;
use cc_doc::json::Value;

/// The stage set of a scene's `stage` for a picture (`grid`: the grid is shown).
pub fn stage_set(stage: &Value, grid: bool) -> Fragment {
	let _ = (stage, grid);
	unimplemented!("picture-light: stage_set::stage_set")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("stage_set ({} captures)", inputs.captures().len()), "not ported")]
}
