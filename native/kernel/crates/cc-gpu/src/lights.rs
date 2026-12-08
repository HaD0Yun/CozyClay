//! Lights of the stage and of light objects.
//!
//! Lane `picture-light` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/stage-lighting.js 157`
//! - `src/room.jsx 191 (StageLights: key, fill, rim, ambient, hemisphere; keyLightColor)`
//! - `src/scene-lights.jsx 156 (SceneLight)`
//! - `src/object-look.js 240 (light fields, flicker, caps)`
//! - `src/light-blockers.js 94`
//!
//! Measured by: module cases stage-lighting.jsonl, object-look.jsonl, light-blockers.jsonl; the lights of every dump (nodes with light).
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::frame::Light;
use cc_doc::json::Value;

/// The stage's lights for a scene's `stage` (lighting, keyLight) as StageLights makes them.
pub fn stage_lights(stage: &Value) -> Vec<Light> {
	let _ = stage;
	unimplemented!("picture-light: lights::stage_lights")
}

/// A light object's light at `frame` (its world matrix from the producer; flicker, caps and shadows as the page).
pub fn object_light(object: &Value, world: &crate::frame::Mat4, frame: u32, shadow_allowed: bool) -> Option<Light> {
	let _ = (object, world, frame, shadow_allowed);
	unimplemented!("picture-light: lights::object_light")
}

/// `normalizeLighting`, `createKeyLight`, `applyLightingRecipe`, `stageLook`, `hazeRange`, `flickerAt`, `practicalShadows`,
/// `capPracticalLights`, `blockedLights`: one function each, by the JS names in snake case.
pub fn normalize_lighting(value: &Value) -> Value {
	let _ = value;
	unimplemented!("picture-light: lights::normalize_lighting")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("lights ({} captures)", inputs.captures().len()), "not ported")]
}
