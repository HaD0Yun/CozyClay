//! Port of `src/commands/motion.js` (96 lines at 7ce50923), lane pose-domain. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `register` (commands/motion.js). Traced: 1 samples.
pub fn register(registry: &TVal, ports: &TVal) -> TVal {
	todo!("commands/motion.js register")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("register", |c: &mut Call| -> Res<TVal> { Ok(register(c.arg(0), c.arg(1))) }),
];
