//! Port of `src/motion/collision-blockers.js` (290 lines at 7ce50923), lane pose-collide. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `objectBlockerId` (motion/collision-blockers.js). Not traced: no run reached it.
pub fn object_blocker_id(scene_object_id: &TVal) -> TVal {
	todo!("motion/collision-blockers.js objectBlockerId")
}

/// `characterBlockerId` (motion/collision-blockers.js). Traced: 16 samples.
pub fn character_blocker_id(character_id: &str, capsule_id: &str) -> TVal {
	todo!("motion/collision-blockers.js characterBlockerId")
}

/// `blockerCharacterId` (motion/collision-blockers.js). Traced: 16 samples.
pub fn blocker_character_id(blocker_id: &str) -> TVal {
	todo!("motion/collision-blockers.js blockerCharacterId")
}

/// `sceneObjectBlockers` (motion/collision-blockers.js). Not traced: no run reached it.
pub fn scene_object_blockers(scene_objects: &TVal, arg1: &TVal) -> TVal {
	todo!("motion/collision-blockers.js sceneObjectBlockers")
}

/// `characterBlockers` (motion/collision-blockers.js). Traced: 16 samples.
pub fn character_blockers(rigs: &TVal, active_id: &str, arg2: &TVal) -> TVal {
	todo!("motion/collision-blockers.js characterBlockers")
}

/// `collisionBlockers` (motion/collision-blockers.js). Not traced: no run reached it.
pub fn collision_blockers(arg0: &TVal) -> TVal {
	todo!("motion/collision-blockers.js collisionBlockers")
}

/// `blockerSummary` (motion/collision-blockers.js). Not traced: no run reached it.
pub fn blocker_summary(blockers: &TVal) -> TVal {
	todo!("motion/collision-blockers.js blockerSummary")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("characterBlockerId", |c: &mut Call| -> Res<TVal> { Ok(character_blocker_id(trace::string(c.arg(0)), trace::string(c.arg(1)))) }),
	("blockerCharacterId", |c: &mut Call| -> Res<TVal> { Ok(blocker_character_id(trace::string(c.arg(0)))) }),
	("characterBlockers", |c: &mut Call| -> Res<TVal> { Ok(character_blockers(c.arg(0), trace::string(c.arg(1)), c.arg(2))) }),
];
