//! Port of `src/motion/fingers.js` (169 lines at 7ce50923), lane pose-rig. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `resolveFingers` (motion/fingers.js). Traced: 16 samples.
pub fn resolve_fingers(rig: &TVal, fk_joints: &TVal) -> TVal {
	todo!("motion/fingers.js resolveFingers")
}

/// `fingerTip` (motion/fingers.js). Not traced: no run reached it.
pub fn finger_tip(finger: &TVal, out: &TVal) -> TVal {
	todo!("motion/fingers.js fingerTip")
}

/// `solveFingerCurl` (motion/fingers.js). Not traced: no run reached it.
pub fn solve_finger_curl(finger: &TVal, amount: &TVal) -> TVal {
	todo!("motion/fingers.js solveFingerCurl")
}

/// `restFingers` (motion/fingers.js). Traced: 16 samples.
pub fn rest_fingers(fk_joints: &TVal) -> TVal {
	todo!("motion/fingers.js restFingers")
}

/// `fingerCurl` (motion/fingers.js). Traced: 16 samples.
pub fn finger_curl(finger: &TVal) -> f64 {
	todo!("motion/fingers.js fingerCurl")
}

/// `solveFingerReach` (motion/fingers.js). Not traced: no run reached it.
pub fn solve_finger_reach(finger: &TVal, target: &TVal, iterations: &TVal) -> TVal {
	todo!("motion/fingers.js solveFingerReach")
}

/// `solveFingerGesture` (motion/fingers.js). Not traced: no run reached it.
pub fn solve_finger_gesture(finger: &TVal, target: &TVal, touch: &TVal) -> TVal {
	todo!("motion/fingers.js solveFingerGesture")
}

/// `fingersOf` (motion/fingers.js). Traced: 16 samples.
pub fn fingers_of(fk_joints: &TVal) -> TVal {
	todo!("motion/fingers.js fingersOf")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("resolveFingers", |c: &mut Call| -> Res<TVal> { Ok(resolve_fingers(c.arg(0), c.arg(1))) }),
	("restFingers", |c: &mut Call| -> Res<TVal> { Ok(rest_fingers(c.arg(0))) }),
	("fingerCurl", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(finger_curl(c.arg(0)))) }),
	("fingersOf", |c: &mut Call| -> Res<TVal> { Ok(fingers_of(c.arg(0))) }),
];
