//! Port of `src/dualview.jsx` (499 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS component `DualRender`: what it adds to the draw, the handlers it installs and the state it keeps, as props in, effects out.
pub fn dual_render(_props: &Value) -> Value {
	todo!("screen-camera: src/dualview.jsx DualRender")
}

/// JS `PLAN_LAYER`.
pub const PLAN_LAYER: f64 = 2.0;

/// JS `SHOT_LAYER`.
pub const SHOT_LAYER: f64 = 3.0;

/// JS `POSER_LAYER`.
pub const POSER_LAYER: f64 = 4.0;

/// JS `GIZMO_LAYER`.
pub const GIZMO_LAYER: f64 = 5.0;

/// JS `SHOT_ASPECT` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn shot_aspect() -> Value {
	todo!("screen-camera: src/dualview.jsx SHOT_ASPECT")
}

/// JS `LETTERBOX` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn letterbox() -> Value {
	todo!("screen-camera: src/dualview.jsx LETTERBOX")
}

/// JS `LETTERBOX_LIGHT` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn letterbox_light() -> Value {
	todo!("screen-camera: src/dualview.jsx LETTERBOX_LIGHT")
}
