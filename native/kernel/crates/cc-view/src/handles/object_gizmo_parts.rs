//! Port of `src/object-gizmo-parts.js` (115 lines at 251d40bb), lane screen-handles. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `handleKey`.
pub fn handle_key(_args: &[Value]) -> Value {
	todo!("screen-handles: src/object-gizmo-parts.js handleKey")
}

/// JS `gizmoOrigin`.
pub fn gizmo_origin(_args: &[Value]) -> Value {
	todo!("screen-handles: src/object-gizmo-parts.js gizmoOrigin")
}

/// JS `gizmoTurn`.
pub fn gizmo_turn(_args: &[Value]) -> Value {
	todo!("screen-handles: src/object-gizmo-parts.js gizmoTurn")
}

/// JS `AXES` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn axes() -> Value {
	todo!("screen-handles: src/object-gizmo-parts.js AXES")
}

/// JS `AXIS_VECTORS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn axis_vectors() -> Value {
	todo!("screen-handles: src/object-gizmo-parts.js AXIS_VECTORS")
}

/// JS `PLANES` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn planes() -> Value {
	todo!("screen-handles: src/object-gizmo-parts.js PLANES")
}

/// JS `PLANE_OFFSET`.
pub const PLANE_OFFSET: f64 = 0.26;

/// JS `PLANE_SIZE`.
pub const PLANE_SIZE: f64 = 0.2;

/// JS `ARROW_LEN`.
pub const ARROW_LEN: f64 = 0.62;

/// JS `SHAFT_R`.
pub const SHAFT_R: f64 = 0.016;

/// JS `TIP_R`.
pub const TIP_R: f64 = 0.05;

/// JS `TIP_LEN`.
pub const TIP_LEN: f64 = 0.14;

/// JS `RING_R`.
pub const RING_R: f64 = 0.52;

/// JS `FAR_HALF_ALPHA`.
pub const FAR_HALF_ALPHA: f64 = 0.28;

/// JS `SCREEN_RING_R`.
pub const SCREEN_RING_R: f64 = 0.68;

/// JS `ACTIVE_COLOR` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn active_color() -> Value {
	todo!("screen-handles: src/object-gizmo-parts.js ACTIVE_COLOR")
}

/// JS `RING_TUBE`.
pub const RING_TUBE: f64 = 0.022;

/// JS `BOX_SIZE`.
pub const BOX_SIZE: f64 = 0.09;

/// JS `CENTRE_BOX`.
pub const CENTRE_BOX: f64 = 0.11;

/// JS `PICK_SHAFT_R`.
pub const PICK_SHAFT_R: f64 = 0.09;

/// JS `PICK_TUBE_R`.
pub const PICK_TUBE_R: f64 = 0.07;

/// JS `PICK_CENTRE_R`.
pub const PICK_CENTRE_R: f64 = 0.16;

/// JS `SCREEN_SCALE`.
pub const SCREEN_SCALE: f64 = 0.12;

/// JS `CARD_CORNERS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn card_corners() -> Value {
	todo!("screen-handles: src/object-gizmo-parts.js CARD_CORNERS")
}

/// JS `CORNER_BOX`.
pub const CORNER_BOX: f64 = 0.085;

/// JS `PICK_CORNER_R`.
pub const PICK_CORNER_R: f64 = 0.13;

/// JS `GROUND` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn ground() -> Value {
	todo!("screen-handles: src/object-gizmo-parts.js GROUND")
}
