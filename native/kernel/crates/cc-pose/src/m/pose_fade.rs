//! Port of `src/pose-fade.js` (88 lines at 7ce50923), lane pose-ghosts. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `readPoseFadeOpacity` (pose-fade.js). Traced: 1 samples.
pub fn read_pose_fade_opacity(storage: &TVal) -> f64 {
	todo!("pose-fade.js readPoseFadeOpacity")
}

/// `writePoseFadeOpacity` (pose-fade.js). Not traced: no run reached it.
pub fn write_pose_fade_opacity(value: &TVal, storage: &TVal) -> TVal {
	todo!("pose-fade.js writePoseFadeOpacity")
}

/// `withPoseFadeLifted` (pose-fade.js). Not traced: no run reached it.
pub fn with_pose_fade_lifted(sync: &TVal, draw: &TVal) -> TVal {
	todo!("pose-fade.js withPoseFadeLifted")
}

/// `applyPoseFade` (pose-fade.js). Traced: 16 samples.
pub fn apply_pose_fade(root: &TVal, fade: &TVal, own: f64) -> TVal {
	todo!("pose-fade.js applyPoseFade")
}

/// `authoredOpacity` (pose-fade.js). Not traced: no run reached it.
pub fn authored_opacity(material: &TVal) -> TVal {
	todo!("pose-fade.js authoredOpacity")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("readPoseFadeOpacity", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(read_pose_fade_opacity(c.arg(0)))) }),
	("applyPoseFade", |c: &mut Call| -> Res<TVal> { Ok(apply_pose_fade(c.arg(0), c.arg(1), trace::num(c.arg(2)))) }),
];
