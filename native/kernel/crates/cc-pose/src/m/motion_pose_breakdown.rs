//! Port of `src/motion/pose-breakdown.js` (54 lines at 7ce50923), lane pose-take. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `breakdownNeighbors` (motion/pose-breakdown.js). Traced: 16 samples.
pub fn breakdown_neighbors(keyed_frames: &TVal, frame: f64) -> TVal {
	todo!("motion/pose-breakdown.js breakdownNeighbors")
}

/// `snapshotLocalRig` (motion/pose-breakdown.js). Traced: 16 samples.
pub fn snapshot_local_rig(rig: &TVal) -> TVal {
	todo!("motion/pose-breakdown.js snapshotLocalRig")
}

/// `restoreLocalRig` (motion/pose-breakdown.js). Traced: 16 samples.
pub fn restore_local_rig(rig: &TVal, snapshot: &TVal) -> TVal {
	todo!("motion/pose-breakdown.js restoreLocalRig")
}

/// `applyBreakdownPose` (motion/pose-breakdown.js). Traced: 16 samples.
pub fn apply_breakdown_pose(rig: &TVal, before: &TVal, after: &TVal, weight: f64) -> TVal {
	todo!("motion/pose-breakdown.js applyBreakdownPose")
}

/// `breakdownPlacement` (motion/pose-breakdown.js). Traced: 16 samples.
pub fn breakdown_placement(before: &TVal, after: &TVal, weight: f64) -> TVal {
	todo!("motion/pose-breakdown.js breakdownPlacement")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("breakdownNeighbors", |c: &mut Call| -> Res<TVal> { Ok(breakdown_neighbors(c.arg(0), trace::num(c.arg(1)))) }),
	("snapshotLocalRig", |c: &mut Call| -> Res<TVal> { Ok(snapshot_local_rig(c.arg(0))) }),
	("restoreLocalRig", |c: &mut Call| -> Res<TVal> { Ok(restore_local_rig(c.arg(0), c.arg(1))) }),
	("applyBreakdownPose", |c: &mut Call| -> Res<TVal> { Ok(apply_breakdown_pose(c.arg(0), c.arg(1), c.arg(2), trace::num(c.arg(3)))) }),
	("breakdownPlacement", |c: &mut Call| -> Res<TVal> { Ok(breakdown_placement(c.arg(0), c.arg(1), trace::num(c.arg(2)))) }),
];
