//! Port of `src/motion3/compiler/math.js` (72 lines at 7ce50923), lane pose-rig. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `norm` (motion3/compiler/math.js). Traced: 16 samples.
pub fn norm(a: &TVal) -> TVal {
	todo!("motion3/compiler/math.js norm")
}

/// `mul` (motion3/compiler/math.js). Traced: 16 samples.
pub fn mul(a: &TVal, b: &TVal) -> TVal {
	todo!("motion3/compiler/math.js mul")
}

/// `rx` (motion3/compiler/math.js). Traced: 1 samples.
pub fn rx(d: f64) -> TVal {
	todo!("motion3/compiler/math.js rx")
}

/// `ry` (motion3/compiler/math.js). Traced: 16 samples.
pub fn ry(d: f64) -> TVal {
	todo!("motion3/compiler/math.js ry")
}

/// `rz` (motion3/compiler/math.js). Traced: 1 samples.
pub fn rz(d: f64) -> TVal {
	todo!("motion3/compiler/math.js rz")
}

/// `axisRot` (motion3/compiler/math.js). Traced: 16 samples.
pub fn axis_rot(ax: &TVal, d: f64) -> TVal {
	todo!("motion3/compiler/math.js axisRot")
}

/// `quatFromMat` (motion3/compiler/math.js). Traced: 16 samples.
pub fn quat_from_mat(r: &TVal) -> TVal {
	todo!("motion3/compiler/math.js quatFromMat")
}

/// `matFromQuat` (motion3/compiler/math.js). Traced: 15 samples.
pub fn mat_from_quat(arg0: &TVal) -> TVal {
	todo!("motion3/compiler/math.js matFromQuat")
}

/// `add` (motion3/compiler/math.js). Traced: 16 samples.
pub fn add(a: &TVal, b: &TVal) -> TVal {
	todo!("motion3/compiler/math.js add")
}

/// `sub` (motion3/compiler/math.js). Traced: 16 samples.
pub fn sub(a: &TVal, b: &TVal) -> TVal {
	todo!("motion3/compiler/math.js sub")
}

/// `scale` (motion3/compiler/math.js). Traced: 16 samples.
pub fn scale(a: &TVal, s: f64) -> TVal {
	todo!("motion3/compiler/math.js scale")
}

/// `dot` (motion3/compiler/math.js). Traced: 16 samples.
pub fn dot(a: &TVal, b: &TVal) -> f64 {
	todo!("motion3/compiler/math.js dot")
}

/// `cross` (motion3/compiler/math.js). Traced: 16 samples.
pub fn cross(a: &TVal, b: &TVal) -> TVal {
	todo!("motion3/compiler/math.js cross")
}

/// `len` (motion3/compiler/math.js). Traced: 16 samples.
pub fn len(a: &TVal) -> f64 {
	todo!("motion3/compiler/math.js len")
}

/// `dist` (motion3/compiler/math.js). Not traced: no run reached it.
pub fn dist(a: &TVal, b: &TVal) -> TVal {
	todo!("motion3/compiler/math.js dist")
}

/// `clamp` (motion3/compiler/math.js). Traced: 16 samples.
pub fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
	todo!("motion3/compiler/math.js clamp")
}

/// `I3` (motion3/compiler/math.js). Not traced: no run reached it.
pub fn i3() -> TVal {
	todo!("motion3/compiler/math.js I3")
}

/// `apply` (motion3/compiler/math.js). Traced: 16 samples.
pub fn apply(r: &TVal, v: &TVal) -> TVal {
	todo!("motion3/compiler/math.js apply")
}

/// `T` (motion3/compiler/math.js). Not traced: no run reached it.
pub fn t(r: &TVal) -> TVal {
	todo!("motion3/compiler/math.js T")
}

/// `align` (motion3/compiler/math.js). Not traced: no run reached it.
pub fn align(d0: &TVal, p0: &TVal, d1: &TVal, p1: &TVal) -> TVal {
	todo!("motion3/compiler/math.js align")
}

/// `angle` (motion3/compiler/math.js). Not traced: no run reached it.
pub fn angle(a: &TVal, b: &TVal) -> TVal {
	todo!("motion3/compiler/math.js angle")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("norm", |c: &mut Call| -> Res<TVal> { Ok(norm(c.arg(0))) }),
	("mul", |c: &mut Call| -> Res<TVal> { Ok(mul(c.arg(0), c.arg(1))) }),
	("rx", |c: &mut Call| -> Res<TVal> { Ok(rx(trace::num(c.arg(0)))) }),
	("ry", |c: &mut Call| -> Res<TVal> { Ok(ry(trace::num(c.arg(0)))) }),
	("rz", |c: &mut Call| -> Res<TVal> { Ok(rz(trace::num(c.arg(0)))) }),
	("axisRot", |c: &mut Call| -> Res<TVal> { Ok(axis_rot(c.arg(0), trace::num(c.arg(1)))) }),
	("quatFromMat", |c: &mut Call| -> Res<TVal> { Ok(quat_from_mat(c.arg(0))) }),
	("matFromQuat", |c: &mut Call| -> Res<TVal> { Ok(mat_from_quat(c.arg(0))) }),
	("add", |c: &mut Call| -> Res<TVal> { Ok(add(c.arg(0), c.arg(1))) }),
	("sub", |c: &mut Call| -> Res<TVal> { Ok(sub(c.arg(0), c.arg(1))) }),
	("scale", |c: &mut Call| -> Res<TVal> { Ok(scale(c.arg(0), trace::num(c.arg(1)))) }),
	("dot", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(dot(c.arg(0), c.arg(1)))) }),
	("cross", |c: &mut Call| -> Res<TVal> { Ok(cross(c.arg(0), c.arg(1))) }),
	("len", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(len(c.arg(0)))) }),
	("clamp", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(clamp(trace::num(c.arg(0)), trace::num(c.arg(1)), trace::num(c.arg(2))))) }),
	("apply", |c: &mut Call| -> Res<TVal> { Ok(apply(c.arg(0), c.arg(1))) }),
];
