//! Port of `src/poses.js` (315 lines at 7ce50923), lane pose-rig. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `normalizeBoneName` (poses.js). Traced: 11 samples.
pub fn normalize_bone_name(name: &str) -> TVal {
	todo!("poses.js normalizeBoneName")
}

/// `primeBindPose` (poses.js). Traced: 16 samples.
pub fn prime_bind_pose(root: &TVal) -> TVal {
	todo!("poses.js primeBindPose")
}

/// `applyPose` (poses.js). Traced: 16 samples.
pub fn apply_pose(root: &TVal, pose: &TVal) -> TVal {
	todo!("poses.js applyPose")
}

/// `capturePose` (poses.js). Not traced: no run reached it.
pub fn capture_pose(root: &TVal) -> TVal {
	todo!("poses.js capturePose")
}

/// `captureHipsOffset` (poses.js). Not traced: no run reached it.
pub fn capture_hips_offset(root: &TVal) -> TVal {
	todo!("poses.js captureHipsOffset")
}

/// `restoreBindPositions` (poses.js). Traced: 16 samples.
pub fn restore_bind_positions(root: &TVal) -> TVal {
	todo!("poses.js restoreBindPositions")
}

/// `applyHipsOffset` (poses.js). Traced: 16 samples.
pub fn apply_hips_offset(root: &TVal, root_y: f64) -> TVal {
	todo!("poses.js applyHipsOffset")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("normalizeBoneName", |c: &mut Call| -> Res<TVal> { Ok(normalize_bone_name(trace::string(c.arg(0)))) }),
	("primeBindPose", |c: &mut Call| -> Res<TVal> { Ok(prime_bind_pose(c.arg(0))) }),
	("applyPose", |c: &mut Call| -> Res<TVal> { Ok(apply_pose(c.arg(0), c.arg(1))) }),
	("restoreBindPositions", |c: &mut Call| -> Res<TVal> { Ok(restore_bind_positions(c.arg(0))) }),
	("applyHipsOffset", |c: &mut Call| -> Res<TVal> { Ok(apply_hips_offset(c.arg(0), trace::num(c.arg(1)))) }),
];
