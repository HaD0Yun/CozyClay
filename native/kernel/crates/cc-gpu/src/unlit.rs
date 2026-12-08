//! Shaders of the unlit kinds: Basic, Normal, Line, fat lines, Points, Sprite, Depth.
//!
//! Lane `picture-core` (PORT-PICTURE.md). The JS original is the specification:
//! - `node_modules/three/src/renderers/shaders/ShaderLib/meshbasic.glsl.js, meshnormal.glsl.js, linedashed.glsl.js, points.glsl.js, sprite.glsl.js, depth.glsl.js`
//! - `node_modules/three/examples/jsm/lines/LineMaterial.js 742 (Line2: the page's fat lines)`
//!
//! Measured by: pictures: depth and normal passes (pass-*.png), and frames of the plain look.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

/// WGSL of each unlit kind, by three's material type (`MeshBasicMaterial`, `MeshNormalMaterial`, `LineBasicMaterial`,
/// `LineMaterial`, `PointsMaterial`, `SpriteMaterial`, `MeshDepthMaterial`).
pub fn wgsl(kind: &str) -> Option<&'static str> {
	let _ = kind;
	unimplemented!("picture-core: unlit::wgsl")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("unlit ({} captures)", inputs.captures().len()), "not ported")]
}
