//! Port of `src/motion/fix-collisions.js` (849 lines at 7ce50923), lane pose-collide. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `supportsCollisionCleanup` (motion/fix-collisions.js). Not traced: no run reached it.
pub fn supports_collision_cleanup(rig: &TVal) -> TVal {
	todo!("motion/fix-collisions.js supportsCollisionCleanup")
}

/// `buildCollisionCapsules` (motion/fix-collisions.js). Traced: 16 samples.
pub fn build_collision_capsules(rig: &TVal, radii: &TVal) -> TVal {
	todo!("motion/fix-collisions.js buildCollisionCapsules")
}

/// `closestPointsSegmentSegment` (motion/fix-collisions.js). Traced: 16 samples.
pub fn closest_points_segment_segment(p1: V3, q1: V3, p2: V3, q2: V3, out_a: V3, out_b: V3) -> f64 {
	todo!("motion/fix-collisions.js closestPointsSegmentSegment")
}

/// `detectPenetrations` (motion/fix-collisions.js). Not traced: no run reached it.
pub fn detect_penetrations(capsules: &TVal, arg1: &TVal) -> TVal {
	todo!("motion/fix-collisions.js detectPenetrations")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("buildCollisionCapsules", |c: &mut Call| -> Res<TVal> { Ok(build_collision_capsules(c.arg(0), c.arg(1))) }),
	("closestPointsSegmentSegment", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(closest_points_segment_segment(trace::v3(c.arg(0)), trace::v3(c.arg(1)), trace::v3(c.arg(2)), trace::v3(c.arg(3)), trace::v3(c.arg(4)), trace::v3(c.arg(5))))) }),
];
