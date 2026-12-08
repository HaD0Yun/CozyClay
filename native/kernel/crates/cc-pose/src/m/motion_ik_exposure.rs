//! Port of `src/motion/ik-exposure.js` (48 lines at 7ce50923), lane pose-ghosts. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `blockerDistanceTo` (motion/ik-exposure.js). Traced: 16 samples.
pub fn blocker_distance_to(ray: &TVal, camera_pos: V3, direction: V3, target_distance: f64, static_blockers: &TVal, skinned_proxies: &TVal) -> TVal {
	todo!("motion/ik-exposure.js blockerDistanceTo")
}

/// `exposureProbe` (motion/ik-exposure.js). Traced: 16 samples.
pub fn exposure_probe(camera: &TVal, occluders: &TVal) -> TVal {
	todo!("motion/ik-exposure.js exposureProbe")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("blockerDistanceTo", |c: &mut Call| -> Res<TVal> { Ok(blocker_distance_to(c.arg(0), trace::v3(c.arg(1)), trace::v3(c.arg(2)), trace::num(c.arg(3)), c.arg(4), c.arg(5))) }),
	("exposureProbe", |c: &mut Call| -> Res<TVal> { Ok(exposure_probe(c.arg(0), c.arg(1))) }),
];
