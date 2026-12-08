//! Port of `src/motion3/bricks/forward.js` (86 lines at 7ce50923), lane pose-take. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `frameChannels` (motion3/bricks/forward.js). Traced: 16 samples.
pub fn frame_channels(p: &TVal) -> TVal {
	todo!("motion3/bricks/forward.js frameChannels")
}

/// `unwrapSeries` (motion3/bricks/forward.js). Not traced: no run reached it.
pub fn unwrap_series(frames: &TVal, from: &TVal) -> TVal {
	todo!("motion3/bricks/forward.js unwrapSeries")
}

/// `roundChannels` (motion3/bricks/forward.js). Traced: 16 samples.
pub fn round_channels(ch: &TVal) -> TVal {
	todo!("motion3/bricks/forward.js roundChannels")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("frameChannels", |c: &mut Call| -> Res<TVal> { Ok(frame_channels(c.arg(0))) }),
	("roundChannels", |c: &mut Call| -> Res<TVal> { Ok(round_channels(c.arg(0))) }),
];
