//! Effects: emitters and their particles at a frame.
//!
//! Lane `picture-finish` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/effects/simulate.js 260 (evaluateEffects)`
//! - `src/effects/emitter.js 60`
//! - `src/effects/state.js 59`
//! - `src/effects/effect-record.js 103`
//! - `src/effects/attach-history.js 66`
//!
//! Measured by: module cases effects-simulate.jsonl, effects-state.jsonl.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use cc_doc::json::Value;

/// One drawn particle (the `particle` callback's argument) or ribbon segment.
#[derive(Debug, Clone, PartialEq)]
pub enum Drawn {
	Particle { x: f64, y: f64, z: f64, size: f64, angle: f64, variant: f64, additive: bool, r: f64, g: f64, b: f64, alpha: f64, sx: f64, sy: f64, sz: f64 },
	Segment { a0: [f64; 3], b0: [f64; 3], a1: [f64; 3], b1: [f64; 3], alpha0: f64, alpha1: f64 },
}

/// `evaluateEffects(records, scene, frame)`: what is drawn, in the JS order.
pub fn evaluate(records: &[Value], frame: f64, fps: f64) -> Vec<Drawn> {
	let _ = (records, frame, fps);
	unimplemented!("picture-finish: effects::evaluate")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("effects ({} captures)", inputs.captures().len()), "not ported")]
}
