//! The rig figure in its jointed-box look: the boxes cc-render draws for each body at a frame, the same boxes
//! cc-measure reads (cc_body::boxes_at). CONTRACT-HUMAN.md, section 6.1. Draw lane.

use cc_doc::model::{Document, Form};
use cc_doc::KernelResult;
use cc_measure::set::parse_color;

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

/// The look's own colour of a figure with no tint (src/lowvis/looks/cube.js:30 WHITE).
pub const LOOK_WHITE: [u8; 3] = [0xf4, 0xf4, 0xf2];
/// The right side's parts are drawn this bright, in thousandths, so left and right read
/// (src/lowvis/pi/render.mjs:143, `part.right ? 0.72`).
pub const RIGHT_SIDE_MILLI: u32 = 720;

/// The colour of one part of a figure of colour `base`.
pub fn part_color(base: [u8; 3], part: &str) -> [u8; 3] {
	if part.starts_with("Right") {
		base.map(|c| ((c as u32 * RIGHT_SIDE_MILLI + 500) / 1000) as u8)
	} else {
		base
	}
}

/// The boxes of every shown rig figure at `frame`: a posed body's drawn parts (the row's tint, else the look's
/// colour; the right side a shade darker so left and right read, as src/lowvis/pi/render.mjs:143 draws them); a
/// body with no take as the one box it is told as (cc_body::boxes_at). A figure the kernel does not read gives
/// none, and a box project gives none (its rig rows are carried, CONTRACT.md 2).
pub fn figure_boxes(doc: &Document, frame: u32) -> KernelResult<Vec<FigureBox>> {
	if doc.form() != Form::Human {
		return Ok(Vec::new());
	}
	Ok(boxes_of(doc, &cc_body::bodies(doc)?, frame))
}

/// `figure_boxes` of bodies already read (a range of frames reads them once).
pub fn boxes_of(doc: &Document, bodies: &[cc_body::Body], frame: u32) -> Vec<FigureBox> {
	let mut out = Vec::new();
	for body in bodies {
		// NOT_FOUND for a body the kernel does not read: it is in notMeasured and not drawn
		let Ok(parts) = cc_body::boxes_at(doc, body, frame) else { continue };
		let base = body.tint.as_deref().and_then(parse_color).unwrap_or(LOOK_WHITE);
		for p in parts {
			out.push(FigureBox { character_id: body.id.clone(), rgb: part_color(base, &p.name), part: p.name, centre: p.centre, quat: p.quat, half: p.half });
		}
	}
	out
}
