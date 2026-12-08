//! Port of `src/motion/contact-project.js` (143 lines at 7ce50923), lane pose-collide. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `createContactProjector` (motion/contact-project.js). Traced: 16 samples.
pub fn create_contact_projector(arg0: &TVal) -> TVal {
	todo!("motion/contact-project.js createContactProjector")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("createContactProjector", |c: &mut Call| -> Res<TVal> { Ok(create_contact_projector(c.arg(0))) }),
];
