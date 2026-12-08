//! The finished picture in the viewport, and which look a project gets.
//!
//! Lane `picture-finish` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/stage-finish-view.jsx 87 (FinishSetting: plain for a box project; createViewFinish: the composite with depth)`
//!
//! Measured by: the finishLook of every dump.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

/// The finish look a document is drawn in: `plain` for a box project, else the view setting (`toon` on, none off).
pub fn look_for(form: Option<&str>, toon_on: bool) -> Option<&'static str> {
	let _ = (form, toon_on);
	unimplemented!("picture-finish: composite::look_for")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("composite ({} captures)", inputs.captures().len()), "not ported")]
}
