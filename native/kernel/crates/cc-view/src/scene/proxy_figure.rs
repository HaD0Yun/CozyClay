//! Port of `src/proxy-figure.jsx` (45 lines at 251d40bb), lane screen-scene. The JS is the specification
//! (PORT-screen.md): same inputs, same outputs; a behaviour that looks wrong is ported as it is and listed.
//!
//! Stubs: every export of the JS module, over JS values until the lane types it. A lane may retype a function only
//! its own lane calls; the lane entry points in `mod.rs` keep their signatures.
#![allow(dead_code, unused_imports)]

use cc_doc::json::Value;

/// JS `ProxyFigure` (a value; typed when ported).
#[allow(non_snake_case)]
pub fn proxyfigure() -> Value {
	todo!("screen-scene: src/proxy-figure.jsx ProxyFigure")
}
