//! Port of `src/motion/range-pin.js` (299 lines at 7ce50923), lane pose-drag. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `rangePinTracks` (motion/range-pin.js). Traced: 16 samples.
pub fn range_pin_tracks(pin: &TVal) -> TVal {
	todo!("motion/range-pin.js rangePinTracks")
}

/// `normalizeRangePin` (motion/range-pin.js). Traced: 16 samples.
pub fn normalize_range_pin(pin: &TVal, arg1: &TVal) -> TVal {
	todo!("motion/range-pin.js normalizeRangePin")
}

/// `rangePinTargetWorld` (motion/range-pin.js). Traced: 16 samples.
pub fn range_pin_target_world(pin: &TVal, frame: f64, arg2: &TVal) -> V3 {
	todo!("motion/range-pin.js rangePinTargetWorld")
}

/// `captureRangePinTarget` (motion/range-pin.js). Not traced: no run reached it.
pub fn capture_range_pin_target(arg0: &TVal) -> TVal {
	todo!("motion/range-pin.js captureRangePinTarget")
}

/// `removeRangePinKeys` (motion/range-pin.js). Traced: 16 samples.
pub fn remove_range_pin_keys(ik_state: &TVal, pin_id: &str) -> f64 {
	todo!("motion/range-pin.js removeRangePinKeys")
}

/// `applyRangePin` (motion/range-pin.js). Traced: 16 samples.
pub fn apply_range_pin(arg0: &TVal) -> TVal {
	todo!("motion/range-pin.js applyRangePin")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("rangePinTracks", |c: &mut Call| -> Res<TVal> { Ok(range_pin_tracks(c.arg(0))) }),
	("normalizeRangePin", |c: &mut Call| -> Res<TVal> { Ok(normalize_range_pin(c.arg(0), c.arg(1))) }),
	("rangePinTargetWorld", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(range_pin_target_world(c.arg(0), trace::num(c.arg(1)), c.arg(2)))) }),
	("removeRangePinKeys", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(remove_range_pin_keys(c.arg(0), trace::string(c.arg(1))))) }),
	("applyRangePin", |c: &mut Call| -> Res<TVal> { Ok(apply_range_pin(c.arg(0))) }),
];
