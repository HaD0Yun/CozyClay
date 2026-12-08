//! Lettering (PORT-BIND.md). Owner: lane bind-export.
//!
//! To bind: the flat lettering of text objects (text-object.jsx draws it with the browser's fonts; the kernel draws it
//! from the bundled typeface, `text.rs`) as the card's texture, and `frame::Overlay::Text` laid on a picture (labels
//! of the editor furniture). Answers `None` until bound: the caller keeps the card it has.
use crate::frame::{Rgba, Texture};

/// The flat card's texture of `text` at `size_px`, in `color`.
pub fn flat_card(_text: &str, _size_px: f32, _color: Rgba) -> Option<Texture> {
	None
}
