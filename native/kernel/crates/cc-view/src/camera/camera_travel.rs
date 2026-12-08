//! Port of `src/camera-travel.js` (203 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `travelSpan`.
pub fn travel_span(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-travel.js travelSpan")
}

/// JS `planTravel`.
pub fn plan_travel(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-travel.js planTravel")
}

/// JS `travelTrack`.
pub fn travel_track(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-travel.js travelTrack")
}

/// JS `travelChecks`.
pub fn travel_checks(_args: &[Value]) -> Value {
	todo!("screen-camera: src/camera-travel.js travelChecks")
}
