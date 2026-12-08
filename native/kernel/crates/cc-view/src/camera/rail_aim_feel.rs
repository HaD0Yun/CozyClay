//! Port of `src/rail-aim-feel.js` (46 lines at 251d40bb), lane screen-camera. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `readRailAimFeel`.
pub fn read_rail_aim_feel(_args: &[Value]) -> Value {
	todo!("screen-camera: src/rail-aim-feel.js readRailAimFeel")
}

/// JS `writeRailAimFeel`.
pub fn write_rail_aim_feel(_args: &[Value]) -> Value {
	todo!("screen-camera: src/rail-aim-feel.js writeRailAimFeel")
}

/// JS `aimRadiansPerPixel`.
pub fn aim_radians_per_pixel(_args: &[Value]) -> Value {
	todo!("screen-camera: src/rail-aim-feel.js aimRadiansPerPixel")
}

/// JS `smoothAim`.
pub fn smooth_aim(_args: &[Value]) -> Value {
	todo!("screen-camera: src/rail-aim-feel.js smoothAim")
}

/// JS `RAIL_AIM_FEEL` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn rail_aim_feel() -> Value {
	todo!("screen-camera: src/rail-aim-feel.js RAIL_AIM_FEEL")
}
