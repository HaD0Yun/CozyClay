//! Port of `src/motion/fix-keys.js` (89 lines at 7ce50923), lane pose-ik. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `fixKeySample` (motion/fix-keys.js). Traced: 16 samples.
pub fn fix_key_sample(keys: &TVal, track_id: &str, frame: f64, ik_state: &TVal) -> TVal {
	todo!("motion/fix-keys.js fixKeySample")
}

/// `partKeysOf` (motion/fix-keys.js). Traced: 16 samples.
pub fn part_keys_of(rows: &TVal) -> TVal {
	todo!("motion/fix-keys.js partKeysOf")
}

/// `convertBandKeys` (motion/fix-keys.js). Traced: 16 samples.
pub fn convert_band_keys(rows: &TVal, last: f64) -> TVal {
	todo!("motion/fix-keys.js convertBandKeys")
}

/// `isFixKey` (motion/fix-keys.js). Traced: 16 samples.
pub fn is_fix_key(key: &TVal) -> bool {
	todo!("motion/fix-keys.js isFixKey")
}

/// `isRestKey` (motion/fix-keys.js). Traced: 16 samples.
pub fn is_rest_key(key: &TVal) -> bool {
	todo!("motion/fix-keys.js isRestKey")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("fixKeySample", |c: &mut Call| -> Res<TVal> { Ok(fix_key_sample(c.arg(0), trace::string(c.arg(1)), trace::num(c.arg(2)), c.arg(3))) }),
	("partKeysOf", |c: &mut Call| -> Res<TVal> { Ok(part_keys_of(c.arg(0))) }),
	("convertBandKeys", |c: &mut Call| -> Res<TVal> { Ok(convert_band_keys(c.arg(0), trace::num(c.arg(1)))) }),
	("isFixKey", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(is_fix_key(c.arg(0)))) }),
	("isRestKey", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(is_rest_key(c.arg(0)))) }),
];
