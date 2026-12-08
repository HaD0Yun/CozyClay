//! Port of `src/gizmo-claim.js` (51 lines at 251d40bb), lane screen-handles. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `isPressClaimer`.
pub fn is_press_claimer(_args: &[Value]) -> Value {
	todo!("screen-handles: src/gizmo-claim.js isPressClaimer")
}

/// JS `claimsPress`.
pub fn claims_press(_args: &[Value]) -> Value {
	todo!("screen-handles: src/gizmo-claim.js claimsPress")
}

/// JS `HANDLE_PROXY_FLAG` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn handle_proxy_flag() -> Value {
	todo!("screen-handles: src/gizmo-claim.js HANDLE_PROXY_FLAG")
}
