//! Port of `src/motion/physics-review.js` (118 lines at 7ce50923), lane pose-drag. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `copyPhysicsKeys` (motion/physics-review.js). Traced: 16 samples.
pub fn copy_physics_keys(keys: &TVal) -> TVal {
	todo!("motion/physics-review.js copyPhysicsKeys")
}

/// `physicsKeyStamp` (motion/physics-review.js). Traced: 16 samples.
pub fn physics_key_stamp(keys: &TVal) -> TVal {
	todo!("motion/physics-review.js physicsKeyStamp")
}

/// `createSupportSampler` (motion/physics-review.js). Not traced: no run reached it.
pub fn create_support_sampler(rig: &TVal) -> TVal {
	todo!("motion/physics-review.js createSupportSampler")
}

/// `supportIntervals` (motion/physics-review.js). Not traced: no run reached it.
pub fn support_intervals(samples: &TVal, fps: &TVal, overrides: &TVal, floor_y: &TVal, ground_at: &TVal) -> TVal {
	todo!("motion/physics-review.js supportIntervals")
}

/// `physicsMetrics` (motion/physics-review.js). Not traced: no run reached it.
pub fn physics_metrics(samples: &TVal, masks: &TVal, fps: &TVal, floor_y: &TVal) -> TVal {
	todo!("motion/physics-review.js physicsMetrics")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("copyPhysicsKeys", |c: &mut Call| -> Res<TVal> { Ok(copy_physics_keys(c.arg(0))) }),
	("physicsKeyStamp", |c: &mut Call| -> Res<TVal> { Ok(physics_key_stamp(c.arg(0))) }),
];
