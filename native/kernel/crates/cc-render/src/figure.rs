//! The rig figure in its jointed-box look: the boxes cc-render draws for each body at a frame, the same boxes
//! cc-measure reads (cc_body::parts_at). CONTRACT-HUMAN.md, section 6.1. Draw lane.
//!
//! Contract skeleton: the signature is fixed; the body answers `NOT_BUILT` until the draw lane writes it.

use cc_doc::model::Document;
use cc_doc::{KernelError, KernelResult};

pub use cc_body::PartBox;

/// One box of a figure, ready to draw: world centre, turn, half sizes and colour.
#[derive(Clone, Debug, PartialEq)]
pub struct FigureBox {
	/// The cast row the box belongs to.
	pub character_id: String,
	/// The joint's name the part is drawn on.
	pub part: String,
	pub centre: [f64; 3],
	/// [x, y, z, w]
	pub quat: [f64; 4],
	pub half: [f64; 3],
	pub rgb: [u8; 3],
}

/// The boxes of every shown rig figure at `frame`: a posed body's drawn parts (the row's tint, else the look's
/// colour; the right side a shade darker so left and right read, as src/lowvis/pi/render.mjs:143 draws them); a
/// body with no take as the one box it is told as (cc_body::bounds_at). A figure the kernel does not read gives
/// none.
pub fn figure_boxes(_doc: &Document, _frame: u32) -> KernelResult<Vec<FigureBox>> {
	Err(KernelError::not_built("cc_render::figure::figure_boxes"))
}
