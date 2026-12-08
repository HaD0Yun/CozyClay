//! Port of `src/domains/motion/motion-intent-codec.js` (64 lines at 7ce50923), lane pose-take. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `sameMotionIntent` (domains/motion/motion-intent-codec.js). Traced: 16 samples.
pub fn same_motion_intent(a: &TVal, b: &TVal) -> bool {
	todo!("domains/motion/motion-intent-codec.js sameMotionIntent")
}

/// `emptyMotionLayer` (domains/motion/motion-intent-codec.js). Traced: 16 samples.
pub fn empty_motion_layer(id: &str) -> TVal {
	todo!("domains/motion/motion-intent-codec.js emptyMotionLayer")
}

/// `encodeMotionKeys` (domains/motion/motion-intent-codec.js). Traced: 16 samples.
pub fn encode_motion_keys(keys: &TVal) -> TVal {
	todo!("domains/motion/motion-intent-codec.js encodeMotionKeys")
}

/// `decodeMotionKeys` (domains/motion/motion-intent-codec.js). Traced: 16 samples.
pub fn decode_motion_keys(rows: &TVal) -> TVal {
	todo!("domains/motion/motion-intent-codec.js decodeMotionKeys")
}

/// `cloneRangePin` (domains/motion/motion-intent-codec.js). Traced: 16 samples.
pub fn clone_range_pin(pin: &TVal) -> TVal {
	todo!("domains/motion/motion-intent-codec.js cloneRangePin")
}

/// `encodeRangePins` (domains/motion/motion-intent-codec.js). Traced: 16 samples.
pub fn encode_range_pins(pins: &TVal) -> TVal {
	todo!("domains/motion/motion-intent-codec.js encodeRangePins")
}

/// `decodeRangePins` (domains/motion/motion-intent-codec.js). Traced: 16 samples.
pub fn decode_range_pins(rows: &TVal) -> TVal {
	todo!("domains/motion/motion-intent-codec.js decodeRangePins")
}

/// `encodeRangePinResiduals` (domains/motion/motion-intent-codec.js). Traced: 16 samples.
pub fn encode_range_pin_residuals(values: &TVal) -> TVal {
	todo!("domains/motion/motion-intent-codec.js encodeRangePinResiduals")
}

/// `decodeRangePinResiduals` (domains/motion/motion-intent-codec.js). Traced: 16 samples.
pub fn decode_range_pin_residuals(rows: &TVal) -> TVal {
	todo!("domains/motion/motion-intent-codec.js decodeRangePinResiduals")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("sameMotionIntent", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(same_motion_intent(c.arg(0), c.arg(1)))) }),
	("emptyMotionLayer", |c: &mut Call| -> Res<TVal> { Ok(empty_motion_layer(trace::string(c.arg(0)))) }),
	("encodeMotionKeys", |c: &mut Call| -> Res<TVal> { Ok(encode_motion_keys(c.arg(0))) }),
	("decodeMotionKeys", |c: &mut Call| -> Res<TVal> { Ok(decode_motion_keys(c.arg(0))) }),
	("cloneRangePin", |c: &mut Call| -> Res<TVal> { Ok(clone_range_pin(c.arg(0))) }),
	("encodeRangePins", |c: &mut Call| -> Res<TVal> { Ok(encode_range_pins(c.arg(0))) }),
	("decodeRangePins", |c: &mut Call| -> Res<TVal> { Ok(decode_range_pins(c.arg(0))) }),
	("encodeRangePinResiduals", |c: &mut Call| -> Res<TVal> { Ok(encode_range_pin_residuals(c.arg(0))) }),
	("decodeRangePinResiduals", |c: &mut Call| -> Res<TVal> { Ok(decode_range_pin_residuals(c.arg(0))) }),
];
