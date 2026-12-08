//! Port of `src/motion3/compiler/skeleton.js` (128 lines at 7ce50923), lane pose-rig. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `createSkeleton` (motion3/compiler/skeleton.js). Traced: 1 samples.
pub fn create_skeleton(rig_json: &TVal) -> TVal {
	todo!("motion3/compiler/skeleton.js createSkeleton")
}

/// `restState` (motion3/compiler/skeleton.js). Not traced: no run reached it.
pub fn rest_state(sk: &TVal) -> TVal {
	todo!("motion3/compiler/skeleton.js restState")
}

/// `rotateSubtree` (motion3/compiler/skeleton.js). Not traced: no run reached it.
pub fn rotate_subtree(sk: &TVal, s: &TVal, b: &TVal, pivot: &TVal, r: &TVal) -> TVal {
	todo!("motion3/compiler/skeleton.js rotateSubtree")
}

/// `toLocal` (motion3/compiler/skeleton.js). Not traced: no run reached it.
pub fn to_local(sk: &TVal, s: &TVal) -> TVal {
	todo!("motion3/compiler/skeleton.js toLocal")
}

/// `fk` (motion3/compiler/skeleton.js). Traced: 8 samples.
pub fn fk(sk: &TVal, quats: &TVal, hips: &TVal) -> TVal {
	todo!("motion3/compiler/skeleton.js fk")
}

/// `rigScale` (motion3/compiler/skeleton.js). Traced: 1 samples.
pub fn rig_scale(sk: &TVal, part: &str) -> f64 {
	todo!("motion3/compiler/skeleton.js rigScale")
}

/// `soleHeel` (motion3/compiler/skeleton.js). Traced: 1 samples.
pub fn sole_heel(sk: &TVal) -> TVal {
	todo!("motion3/compiler/skeleton.js soleHeel")
}

/// `bonePoint` (motion3/compiler/skeleton.js). Traced: 4 samples.
pub fn bone_point(s: &TVal, b: f64, local: &TVal) -> TVal {
	todo!("motion3/compiler/skeleton.js bonePoint")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("createSkeleton", |c: &mut Call| -> Res<TVal> { Ok(create_skeleton(c.arg(0))) }),
	("fk", |c: &mut Call| -> Res<TVal> { Ok(fk(c.arg(0), c.arg(1), c.arg(2))) }),
	("rigScale", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(rig_scale(c.arg(0), trace::string(c.arg(1))))) }),
	("soleHeel", |c: &mut Call| -> Res<TVal> { Ok(sole_heel(c.arg(0))) }),
	("bonePoint", |c: &mut Call| -> Res<TVal> { Ok(bone_point(c.arg(0), trace::num(c.arg(1)), c.arg(2))) }),
];
