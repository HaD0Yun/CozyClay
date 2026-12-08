//! Slot `overlays` of the pass graph (after the read-back). Owner: lane bind-export (PORT-BIND.md).
//!
//! Lays the list's overlays (`frame::Overlay`: the editor furniture's lines, points and fills, which cc-view's
//! furniture slots hand over, and text and images) on the read-back picture. Today: `overlay::composite` (lines,
//! points, fills; text and images give nothing). To bind: text and images (lettering.rs), and the same picture in
//! the page's read-back (cc-viewport paint.rs `finish` calls this).
use crate::frame::{DrawList, Pixels};

pub fn compose(pixels: &mut Pixels, list: &DrawList) {
	if !list.overlays.is_empty() {
		crate::overlay::composite(pixels, &list.overlays, &list.camera);
	}
}
