//! Port of `src/motion3/qa/checks.js` (193 lines at 7ce50923), lane pose-drag. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `kneeFront` (motion3/qa/checks.js). Not traced: no run reached it.
pub fn knee_front(sk: &TVal, s: &TVal, s_: &TVal, toward: &TVal) -> TVal {
	todo!("motion3/qa/checks.js kneeFront")
}

/// `worldChecks` (motion3/qa/checks.js). Not traced: no run reached it.
pub fn world_checks(sk: &TVal, arg1: &TVal, f: &TVal, objs: &TVal, l: &TVal, allow: &TVal, push: &TVal) -> TVal {
	todo!("motion3/qa/checks.js worldChecks")
}

/// `generalChecks` (motion3/qa/checks.js). Not traced: no run reached it.
pub fn general_checks(sk: &TVal, out: &TVal, opts: &TVal) -> TVal {
	todo!("motion3/qa/checks.js generalChecks")
}

/// `allowance` (motion3/qa/checks.js). Traced: 16 samples.
pub fn allowance(allow: &TVal, part: &str, obj: &str) -> TVal {
	todo!("motion3/qa/checks.js allowance")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("allowance", |c: &mut Call| -> Res<TVal> { Ok(allowance(c.arg(0), trace::string(c.arg(1)), trace::string(c.arg(2)))) }),
];
