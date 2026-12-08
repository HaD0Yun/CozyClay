//! Port of `src/ghost-set.js` (258 lines at 251d40bb), lane screen-page. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `rideIds`.
pub fn ride_ids(_args: &[Value]) -> Value {
	todo!("screen-page: src/ghost-set.js rideIds")
}

/// JS `propSources`.
pub fn prop_sources(_args: &[Value]) -> Value {
	todo!("screen-page: src/ghost-set.js propSources")
}

/// JS `renderWithGhosts`.
pub fn render_with_ghosts(_args: &[Value]) -> Value {
	todo!("screen-page: src/ghost-set.js renderWithGhosts")
}

/// JS `takeTracks`.
pub fn take_tracks(_args: &[Value]) -> Value {
	todo!("screen-page: src/ghost-set.js takeTracks")
}
