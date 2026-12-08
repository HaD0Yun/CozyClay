//! Port of `src/proxy-figure-parts.js` (44 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `proxyYaw`.
pub fn proxy_yaw(_args: &[Value]) -> Value {
	todo!("screen-scene: src/proxy-figure-parts.js proxyYaw")
}

/// JS `buildProxyFigure`.
pub fn build_proxy_figure(_args: &[Value]) -> Value {
	todo!("screen-scene: src/proxy-figure-parts.js buildProxyFigure")
}

/// JS `placeProxyFigure`.
pub fn place_proxy_figure(_args: &[Value]) -> Value {
	todo!("screen-scene: src/proxy-figure-parts.js placeProxyFigure")
}
