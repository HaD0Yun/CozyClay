//! Port of `src/motion/placement-keys.js` (26 lines at 7ce50923), lane pose-rig. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `placementRows` (motion/placement-keys.js). Traced: 16 samples.
pub fn placement_rows(ik_keys: &TVal) -> TVal {
	todo!("motion/placement-keys.js placementRows")
}

/// `samplePlacement` (motion/placement-keys.js). Traced: 16 samples.
pub fn sample_placement(rows: &TVal, frame: f64) -> TVal {
	todo!("motion/placement-keys.js samplePlacement")
}

/// `placementTrackKey` (motion/placement-keys.js). Traced: 16 samples.
pub fn placement_track_key(arg0: &TVal) -> TVal {
	todo!("motion/placement-keys.js placementTrackKey")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("placementRows", |c: &mut Call| -> Res<TVal> { Ok(placement_rows(c.arg(0))) }),
	("samplePlacement", |c: &mut Call| -> Res<TVal> { Ok(sample_placement(c.arg(0), trace::num(c.arg(1)))) }),
	("placementTrackKey", |c: &mut Call| -> Res<TVal> { Ok(placement_track_key(c.arg(0))) }),
];
