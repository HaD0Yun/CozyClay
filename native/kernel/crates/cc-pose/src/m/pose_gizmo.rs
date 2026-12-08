//! Port of `src/pose-gizmo.js` (96 lines at 7ce50923), lane pose-ghosts. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `backFaceFade` (pose-gizmo.js). Traced: 4 samples.
pub fn back_face_fade(material: &TVal) -> TVal {
	todo!("pose-gizmo.js backFaceFade")
}

/// `handleColor` (pose-gizmo.js). Traced: 5 samples.
pub fn handle_color(id: &str) -> TVal {
	todo!("pose-gizmo.js handleColor")
}

/// `ringAngle` (pose-gizmo.js). Traced: 16 samples.
pub fn ring_angle(axis: V3, origin: V3, start: V3, current: V3) -> f64 {
	todo!("pose-gizmo.js ringAngle")
}

/// `rotationFromBindDeg` (pose-gizmo.js). Traced: 16 samples.
pub fn rotation_from_bind_deg(bind_quat: Q, quat: Q) -> TVal {
	todo!("pose-gizmo.js rotationFromBindDeg")
}

/// `rotationReadout` (pose-gizmo.js). Traced: 16 samples.
pub fn rotation_readout(deg: &TVal, drag: &TVal) -> TVal {
	todo!("pose-gizmo.js rotationReadout")
}

/// `bindQuaternionOf` (pose-gizmo.js). Traced: 16 samples.
pub fn bind_quaternion_of(bone: &TVal) -> Q {
	todo!("pose-gizmo.js bindQuaternionOf")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("backFaceFade", |c: &mut Call| -> Res<TVal> { Ok(back_face_fade(c.arg(0))) }),
	("handleColor", |c: &mut Call| -> Res<TVal> { Ok(handle_color(trace::string(c.arg(0)))) }),
	("ringAngle", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(ring_angle(trace::v3(c.arg(0)), trace::v3(c.arg(1)), trace::v3(c.arg(2)), trace::v3(c.arg(3))))) }),
	("rotationFromBindDeg", |c: &mut Call| -> Res<TVal> { Ok(rotation_from_bind_deg(trace::quat(c.arg(0)), trace::quat(c.arg(1)))) }),
	("rotationReadout", |c: &mut Call| -> Res<TVal> { Ok(rotation_readout(c.arg(0), c.arg(1))) }),
	("bindQuaternionOf", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(bind_quaternion_of(c.arg(0)))) }),
];
