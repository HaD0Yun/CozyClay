//! Cast members on the stage: placement, tint, proxy figures.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/stage-characters.jsx 144 (Character, PlaybackCharacter)`
//! - `src/proxy-figure.jsx 45`
//! - `src/proxy-figure-parts.js 44 (proxyYaw, buildProxyFigure, placeProxyFigure)`
//!
//! Measured by: module cases proxy-figure-parts.jsonl; the proxy figure nodes of the dumps.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::fragment::Fragment;
use cc_doc::json::Value;

/// A box person (`model: proxy-figure`) at its placement.
pub fn proxy_figure(character: &Value, placement: &crate::frame::Mat4) -> Fragment {
	let _ = (character, placement);
	unimplemented!("picture-figure: characters::proxy_figure")
}

/// `proxyYaw(rot)`.
pub fn proxy_yaw(rot: f64) -> f64 {
	let _ = rot;
	unimplemented!("picture-figure: characters::proxy_yaw")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("characters ({} captures)", inputs.captures().len()), "not ported")]
}
