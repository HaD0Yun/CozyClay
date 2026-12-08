//! Port of `src/motion3/bricks/authored-keys.js` (38 lines at 7ce50923), lane pose-take. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `placeState` (motion3/bricks/authored-keys.js). Not traced: no run reached it.
pub fn place_state(s: &TVal, arg1: &TVal) -> TVal {
	todo!("motion3/bricks/authored-keys.js placeState")
}

/// `authoredChannels` (motion3/bricks/authored-keys.js). Traced: 16 samples.
pub fn authored_channels(sk: &TVal, s: &TVal) -> TVal {
	todo!("motion3/bricks/authored-keys.js authoredChannels")
}

/// `authoredFrames` (motion3/bricks/authored-keys.js). Traced: 4 samples.
pub fn authored_frames(keyed: &TVal) -> TVal {
	todo!("motion3/bricks/authored-keys.js authoredFrames")
}

/// `authoredSpec` (motion3/bricks/authored-keys.js). Traced: 16 samples.
pub fn authored_spec(frames: f64, keys: &TVal, label: &TVal) -> TVal {
	todo!("motion3/bricks/authored-keys.js authoredSpec")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("authoredChannels", |c: &mut Call| -> Res<TVal> { Ok(authored_channels(c.arg(0), c.arg(1))) }),
	("authoredFrames", |c: &mut Call| -> Res<TVal> { Ok(authored_frames(c.arg(0))) }),
	("authoredSpec", |c: &mut Call| -> Res<TVal> { Ok(authored_spec(trace::num(c.arg(0)), c.arg(1), c.arg(2))) }),
];
