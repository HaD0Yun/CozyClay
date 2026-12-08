//! Port of `src/kernel/kernel-link.js` (148 lines at 251d40bb), lane screen-page. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `setKernelFollower`.
pub fn set_kernel_follower(_args: &[Value]) -> Value {
	todo!("screen-page: src/kernel/kernel-link.js setKernelFollower")
}

/// JS `createHubLink`.
pub fn create_hub_link(_args: &[Value]) -> Value {
	todo!("screen-page: src/kernel/kernel-link.js createHubLink")
}

/// JS `createEventLink`.
pub fn create_event_link(_args: &[Value]) -> Value {
	todo!("screen-page: src/kernel/kernel-link.js createEventLink")
}

/// JS `kernelLinkEvent`.
pub fn kernel_link_event(_args: &[Value]) -> Value {
	todo!("screen-page: src/kernel/kernel-link.js kernelLinkEvent")
}

/// JS `LINK_TIMEOUTS` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn link_timeouts() -> Value {
	todo!("screen-page: src/kernel/kernel-link.js LINK_TIMEOUTS")
}

/// JS `loadBoxKernel`.
pub fn load_box_kernel(_args: &[Value]) -> Value {
	todo!("screen-page: src/kernel/kernel-link.js loadBoxKernel")
}

/// JS `kernelLinkHandlers` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn kernellinkhandlers() -> Value {
	todo!("screen-page: src/kernel/kernel-link.js kernelLinkHandlers")
}
