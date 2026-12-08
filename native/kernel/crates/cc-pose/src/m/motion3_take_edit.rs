//! Port of `src/motion3/take-edit.js` (155 lines at 7ce50923), lane pose-take. Stubs written by tools/oracle/pose/stubs.mjs:
//! retype freely (and the adapter with it), except a function another lane calls (PORT-pose.md, calls across lanes).
#![allow(unused_variables, unused_imports, clippy::all)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;

/// `createTakeEdit` (motion3/take-edit.js). Traced: 4 samples.
pub fn create_take_edit(frames: f64) -> TVal {
	todo!("motion3/take-edit.js createTakeEdit")
}

/// `takeEditLayout` (motion3/take-edit.js). Traced: 4 samples.
pub fn take_edit_layout(edit: &TVal) -> TVal {
	todo!("motion3/take-edit.js takeEditLayout")
}

/// `timelineToSource` (motion3/take-edit.js). Traced: 16 samples.
pub fn timeline_to_source(edit: &TVal, frame: f64) -> f64 {
	todo!("motion3/take-edit.js timelineToSource")
}

/// `sourceToTimeline` (motion3/take-edit.js). Traced: 16 samples.
pub fn source_to_timeline(edit: &TVal, source: f64) -> f64 {
	todo!("motion3/take-edit.js sourceToTimeline")
}

/// `remapFrameKeys` (motion3/take-edit.js). Traced: 16 samples.
pub fn remap_frame_keys(keys: &TVal, previous: &TVal, next: &TVal) -> TVal {
	todo!("motion3/take-edit.js remapFrameKeys")
}

/// `splitTakeEdit` (motion3/take-edit.js). Traced: 4 samples.
pub fn split_take_edit(edit: &TVal, frame: f64) -> TVal {
	todo!("motion3/take-edit.js splitTakeEdit")
}

/// `setSegmentSpeed` (motion3/take-edit.js). Traced: 1 samples.
pub fn set_segment_speed(edit: &TVal, id: &str, speed: f64) -> TVal {
	todo!("motion3/take-edit.js setSegmentSpeed")
}

/// `removeSegment` (motion3/take-edit.js). Not traced: no run reached it.
pub fn remove_segment(edit: &TVal, id: &TVal) -> TVal {
	todo!("motion3/take-edit.js removeSegment")
}

/// `segmentSpeedForFrames` (motion3/take-edit.js). Not traced: no run reached it.
pub fn segment_speed_for_frames(segment: &TVal, frames: &TVal) -> TVal {
	todo!("motion3/take-edit.js segmentSpeedForFrames")
}

/// `trimTakeEdit` (motion3/take-edit.js). Traced: 4 samples.
pub fn trim_take_edit(edit: &TVal, start: f64, end: f64) -> TVal {
	todo!("motion3/take-edit.js trimTakeEdit")
}

/// `normalizeTakeEdit` (motion3/take-edit.js). Traced: 4 samples.
pub fn normalize_take_edit(value: &TVal, frames: f64) -> TVal {
	todo!("motion3/take-edit.js normalizeTakeEdit")
}

/// `renderTakeEdit` (motion3/take-edit.js). Traced: 16 samples.
pub fn render_take_edit(take: &TVal) -> TVal {
	todo!("motion3/take-edit.js renderTakeEdit")
}

/// `takeEditDuration` (motion3/take-edit.js). Traced: 9 samples.
pub fn take_edit_duration(edit: &TVal) -> f64 {
	todo!("motion3/take-edit.js takeEditDuration")
}

/// `isIdentityEdit` (motion3/take-edit.js). Traced: 9 samples.
pub fn is_identity_edit(edit: &TVal, frames: f64) -> bool {
	todo!("motion3/take-edit.js isIdentityEdit")
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("createTakeEdit", |c: &mut Call| -> Res<TVal> { Ok(create_take_edit(trace::num(c.arg(0)))) }),
	("takeEditLayout", |c: &mut Call| -> Res<TVal> { Ok(take_edit_layout(c.arg(0))) }),
	("timelineToSource", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(timeline_to_source(c.arg(0), trace::num(c.arg(1))))) }),
	("sourceToTimeline", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(source_to_timeline(c.arg(0), trace::num(c.arg(1))))) }),
	("remapFrameKeys", |c: &mut Call| -> Res<TVal> { Ok(remap_frame_keys(c.arg(0), c.arg(1), c.arg(2))) }),
	("splitTakeEdit", |c: &mut Call| -> Res<TVal> { Ok(split_take_edit(c.arg(0), trace::num(c.arg(1)))) }),
	("setSegmentSpeed", |c: &mut Call| -> Res<TVal> { Ok(set_segment_speed(c.arg(0), trace::string(c.arg(1)), trace::num(c.arg(2)))) }),
	("trimTakeEdit", |c: &mut Call| -> Res<TVal> { Ok(trim_take_edit(c.arg(0), trace::num(c.arg(1)), trace::num(c.arg(2)))) }),
	("normalizeTakeEdit", |c: &mut Call| -> Res<TVal> { Ok(normalize_take_edit(c.arg(0), trace::num(c.arg(1)))) }),
	("renderTakeEdit", |c: &mut Call| -> Res<TVal> { Ok(render_take_edit(c.arg(0))) }),
	("takeEditDuration", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(take_edit_duration(c.arg(0)))) }),
	("isIdentityEdit", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(is_identity_edit(c.arg(0), trace::num(c.arg(1))))) }),
];
