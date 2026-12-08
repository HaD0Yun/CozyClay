//! Object looks to materials: presets, finishes, patterns, primitives.
//!
//! Lane `picture-surface` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/material-look.js 192 (lookMaterial)`
//! - `src/material-presets.js 82`
//! - `src/material-textures.js 157 (patternPixels)`
//! - `src/primitive-look.js 38 (depthRankProps)`
//!
//! Measured by: module cases material-look.jsonl, material-presets.jsonl, material-textures.jsonl; materials of each object's meshes in the dumps.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::frame::{Material, Texture};
use cc_doc::json::Value;

/// `lookMaterial(look)`: the material of an object's look (`{ color, material, finish, opacity, renderer }`).
pub fn look_material(look: &Value) -> (Material, Vec<Texture>) {
	let _ = look;
	unimplemented!("picture-surface: material_look::look_material")
}

/// `lookTint(color, preset)`.
pub fn look_tint(color: &str, preset: Option<&str>) -> String {
	let _ = (color, preset);
	unimplemented!("picture-surface: material_look::look_tint")
}

/// `patternPixels(name)`: RGBA8 of PATTERN_SIZE x PATTERN_SIZE.
pub fn pattern_pixels(name: &str) -> Vec<u8> {
	let _ = name;
	unimplemented!("picture-surface: material_look::pattern_pixels")
}

/// `depthRankProps(rank)`: the polygon offset of a coplanar depth rank.
pub fn depth_rank(rank: u32) -> Option<(f32, f32)> {
	let _ = rank;
	unimplemented!("picture-surface: material_look::depth_rank")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("material_look ({} captures)", inputs.captures().len()), "not ported")]
}
