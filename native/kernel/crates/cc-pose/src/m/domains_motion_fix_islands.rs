//! Port of `src/domains/motion/fix-islands.js` (166 lines at 7ce50923), lane pose-take. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `bakeFixIsland` (domains/motion/fix-islands.js). Traced: 16 samples.
pub fn bake_fix_island(arg0: &TVal) -> bool {
	todo!("domains/motion/fix-islands.js bakeFixIsland")
}

/// `moveFixKey` (domains/motion/fix-islands.js). Not traced: no run reached it.
pub fn move_fix_key(owner: &TVal, character_id: &TVal, part: &TVal, from: &TVal, to: &TVal, copy: &TVal) -> TVal {
	todo!("domains/motion/fix-islands.js moveFixKey")
}

/// `removeFixKey` (domains/motion/fix-islands.js). Not traced: no run reached it.
pub fn remove_fix_key(owner: &TVal, character_id: &TVal, part: &TVal, frame: &TVal) -> TVal {
	todo!("domains/motion/fix-islands.js removeFixKey")
}

/// `addRestKey` (domains/motion/fix-islands.js). Not traced: no run reached it.
pub fn add_rest_key(owner: &TVal, character_id: &TVal, part: &TVal, frame: &TVal) -> TVal {
	todo!("domains/motion/fix-islands.js addRestKey")
}

/// `mergeFixKeys` (domains/motion/fix-islands.js). Not traced: no run reached it.
pub fn merge_fix_keys(owner: &TVal, character_id: &TVal, part: &TVal) -> TVal {
	todo!("domains/motion/fix-islands.js mergeFixKeys")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("bakeFixIsland", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(bake_fix_island(c.arg(0)))) }),
];
