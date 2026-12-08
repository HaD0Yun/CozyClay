//! Port of `src/plan-navigation.js` (275 lines at 251d40bb), lane screen-handles. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `applyPlanView`.
pub fn apply_plan_view(_args: &[Value]) -> Value {
	todo!("screen-handles: src/plan-navigation.js applyPlanView")
}

/// JS `planContentBounds`.
pub fn plan_content_bounds(_args: &[Value]) -> Value {
	todo!("screen-handles: src/plan-navigation.js planContentBounds")
}

/// JS `travelPoints`.
pub fn travel_points(_args: &[Value]) -> Value {
	todo!("screen-handles: src/plan-navigation.js travelPoints")
}

/// JS `openingPlanView`.
pub fn opening_plan_view(_args: &[Value]) -> Value {
	todo!("screen-handles: src/plan-navigation.js openingPlanView")
}

/// JS `pannedPlanView`.
pub fn panned_plan_view(_args: &[Value]) -> Value {
	todo!("screen-handles: src/plan-navigation.js pannedPlanView")
}

/// JS `zoomedPlanView`.
pub fn zoomed_plan_view(_args: &[Value]) -> Value {
	todo!("screen-handles: src/plan-navigation.js zoomedPlanView")
}

/// JS `usePlanNavigation`.
pub fn use_plan_navigation(_args: &[Value]) -> Value {
	todo!("screen-handles: src/plan-navigation.js usePlanNavigation")
}

/// JS `PLAN_EXTENT`.
pub const PLAN_EXTENT: f64 = 12.4;

/// JS `planZoomLabel`.
pub fn plan_zoom_label(_args: &[Value]) -> Value {
	todo!("screen-handles: src/plan-navigation.js planZoomLabel")
}
