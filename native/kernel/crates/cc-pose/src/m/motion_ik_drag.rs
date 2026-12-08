//! Port of `src/motion/ik-drag.js` (278 lines at 7ce50923), lane pose-drag. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `ikDragRecord` (motion/ik-drag.js). Traced: 16 samples.
pub fn ik_drag_record(current: &TVal, frame: f64) -> TVal {
	todo!("motion/ik-drag.js ikDragRecord")
}

/// `solveDragTarget` (motion/ik-drag.js). Traced: 16 samples.
pub fn solve_drag_target(kind: &str, chain: &TVal, target: V3) -> TVal {
	todo!("motion/ik-drag.js solveDragTarget")
}

/// `clampDragTarget` (motion/ik-drag.js). Traced: 16 samples.
pub fn clamp_drag_target(arg0: &TVal) -> V3 {
	todo!("motion/ik-drag.js clampDragTarget")
}

/// `ikDragTouch` (motion/ik-drag.js). Traced: 16 samples.
pub fn ik_drag_touch(ik_state: &TVal, record: &TVal, id: &str) -> TVal {
	todo!("motion/ik-drag.js ikDragTouch")
}

/// `chainsChangedBy` (motion/ik-drag.js). Traced: 16 samples.
pub fn chains_changed_by(chains: &TVal, write: &TVal) -> TVal {
	todo!("motion/ik-drag.js chainsChangedBy")
}

/// `bakeIkDragKey` (motion/ik-drag.js). Traced: 16 samples.
pub fn bake_ik_drag_key(chains: &TVal, fk_joints: &TVal, frame: f64, ids: &TVal, apply_raw: &TVal) -> TVal {
	todo!("motion/ik-drag.js bakeIkDragKey")
}

/// `bakeIkDragRange` (motion/ik-drag.js). Traced: 16 samples.
pub fn bake_ik_drag_range(chains: &TVal, fk_joints: &TVal, source_entry: &TVal, start_frame: f64, end_frame: f64, ids: &TVal, apply_raw: &TVal) -> TVal {
	todo!("motion/ik-drag.js bakeIkDragRange")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("ikDragRecord", |c: &mut Call| -> Res<TVal> { Ok(ik_drag_record(c.arg(0), trace::num(c.arg(1)))) }),
	("solveDragTarget", |c: &mut Call| -> Res<TVal> { Ok(solve_drag_target(trace::string(c.arg(0)), c.arg(1), trace::v3(c.arg(2)))) }),
	("clampDragTarget", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(clamp_drag_target(c.arg(0)))) }),
	("ikDragTouch", |c: &mut Call| -> Res<TVal> { Ok(ik_drag_touch(c.arg(0), c.arg(1), trace::string(c.arg(2)))) }),
	("chainsChangedBy", |c: &mut Call| -> Res<TVal> { Ok(chains_changed_by(c.arg(0), c.arg(1))) }),
	("bakeIkDragKey", |c: &mut Call| -> Res<TVal> { Ok(bake_ik_drag_key(c.arg(0), c.arg(1), trace::num(c.arg(2)), c.arg(3), c.arg(4))) }),
	("bakeIkDragRange", |c: &mut Call| -> Res<TVal> { Ok(bake_ik_drag_range(c.arg(0), c.arg(1), c.arg(2), trace::num(c.arg(3)), trace::num(c.arg(4)), c.arg(5), c.arg(6))) }),
];
