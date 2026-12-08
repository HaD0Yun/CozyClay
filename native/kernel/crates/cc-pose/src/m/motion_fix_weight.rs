//! Port of `src/motion/fix-weight.js` (92 lines at 7ce50923), lane pose-ik. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `fixHeld` (motion/fix-weight.js). Traced: 16 samples.
pub fn fix_held(keys: &TVal, track_id: &str, frame: f64) -> bool {
	todo!("motion/fix-weight.js fixHeld")
}

/// `fixWeight` (motion/fix-weight.js). Traced: 16 samples.
pub fn fix_weight(keys: &TVal, track_id: &str, frame: f64, ik_state: &TVal) -> TVal {
	todo!("motion/fix-weight.js fixWeight")
}

/// `partKeyFrames` (motion/fix-weight.js). Traced: 16 samples.
pub fn part_key_frames(rows: &TVal) -> TVal {
	todo!("motion/fix-weight.js partKeyFrames")
}

/// `islandsOf` (motion/fix-weight.js). Traced: 1 samples.
pub fn islands_of(rows: &TVal, frame_count: &TVal) -> TVal {
	todo!("motion/fix-weight.js islandsOf")
}

/// `holdBones` (motion/fix-weight.js). Traced: 16 samples.
pub fn hold_bones(rig: &TVal) -> TVal {
	todo!("motion/fix-weight.js holdBones")
}

/// `partOf` (motion/fix-weight.js). Traced: 12 samples.
pub fn part_of(track: &str) -> TVal {
	todo!("motion/fix-weight.js partOf")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("fixHeld", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(fix_held(c.arg(0), trace::string(c.arg(1)), trace::num(c.arg(2))))) }),
	("fixWeight", |c: &mut Call| -> Res<TVal> { Ok(fix_weight(c.arg(0), trace::string(c.arg(1)), trace::num(c.arg(2)), c.arg(3))) }),
	("partKeyFrames", |c: &mut Call| -> Res<TVal> { Ok(part_key_frames(c.arg(0))) }),
	("islandsOf", |c: &mut Call| -> Res<TVal> { Ok(islands_of(c.arg(0), c.arg(1))) }),
	("holdBones", |c: &mut Call| -> Res<TVal> { Ok(hold_bones(c.arg(0))) }),
	("partOf", |c: &mut Call| -> Res<TVal> { Ok(part_of(trace::string(c.arg(0)))) }),
];
