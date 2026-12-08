//! Port of `src/motion/pose-key-door.js` (32 lines at 7ce50923), lane pose-take. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `registerPoseKeyer` (motion/pose-key-door.js). Traced: 1 samples.
pub fn register_pose_keyer(fn_: &TVal) -> TVal {
	todo!("motion/pose-key-door.js registerPoseKeyer")
}

/// `ikLanePress` (motion/pose-key-door.js). Traced: 9 samples.
pub fn ik_lane_press(event: &TVal, frame: f64) -> TVal {
	todo!("motion/pose-key-door.js ikLanePress")
}

/// `setPoseGhosts` (motion/pose-key-door.js). Traced: 2 samples.
pub fn set_pose_ghosts(value: bool) -> TVal {
	todo!("motion/pose-key-door.js setPoseGhosts")
}

/// `usePoseGhosts` (motion/pose-key-door.js). Not traced: no run reached it.
pub fn use_pose_ghosts() -> TVal {
	todo!("motion/pose-key-door.js usePoseGhosts")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("registerPoseKeyer", |c: &mut Call| -> Res<TVal> { Ok(register_pose_keyer(c.arg(0))) }),
	("ikLanePress", |c: &mut Call| -> Res<TVal> { Ok(ik_lane_press(c.arg(0), trace::num(c.arg(1)))) }),
	("setPoseGhosts", |c: &mut Call| -> Res<TVal> { Ok(set_pose_ghosts(trace::boolean(c.arg(0)))) }),
];
