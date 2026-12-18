//! The contact sheet of the agent's `render sheet`: several frames as tiles of one picture, each tile with its frame
//! number in a corner (a built-in 3 x 5 pixel font for the digits). The tiles are the Studio's pictures, drawn by the
//! pictures the binary installed; this lays them out. Moved here from the CPU box renderer (crate cc-render, deleted:
//! lane plan-picture), unchanged.

use cc_doc::{ErrorCode, KernelError, KernelResult};

/// An image: rows top to bottom, 4 bytes per pixel (red, green, blue, alpha), no premultiplication.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
	pub width: u32,
	pub height: u32,
	pub rgba: Vec<u8>,
}

/// What a sheet shows around its tiles.
const SURROUND: [u8; 3] = [0x1c, 0x1d, 0x20];

fn invalid(message: &str) -> KernelError {
	KernelError::new(ErrorCode::InvalidArgument, message)
}

/// A picture side is a whole number of pixels from 16 to 4096.
pub fn check_size(width: u32, height: u32) -> KernelResult<()> {
	if !(16..=4096).contains(&width) || !(16..=4096).contains(&height) {
		return Err(invalid("a picture side is a whole number of pixels from 16 to 4096"));
	}
	Ok(())
}

/// Several frames as tiles of one picture, left to right then top to bottom, each tile with its frame number drawn in
/// a corner: what the agent's `render sheet` shows. `frames` holds 1 to 8 frames; `tile(frame, width, height)` gives
/// a tile's RGBA bytes (the kernel draws them as the Studio's pictures through the shot cameras, on the GPU: the
/// sheet shows what a shot picture shows, sculpt parts and effects included).
pub fn sheet(frames: &[u32], width: u32, height: u32, tile: &mut dyn FnMut(u32, u32, u32) -> KernelResult<Vec<u8>>) -> KernelResult<Image> {
	check_size(width, height)?;
	if frames.is_empty() || frames.len() > 8 {
		return Err(invalid("a sheet shows 1 to 8 frames"));
	}
	let cols = frames.len().min(4) as u32;
	let rows = (frames.len() as u32).div_ceil(cols);
	let (tw, th) = (width / cols, height / rows);
	if tw < 16 || th < 16 {
		return Err(invalid("a sheet tile would be under 16 pixels"));
	}
	let mut rgba = vec![0u8; (width * height * 4) as usize];
	for px in rgba.chunks_mut(4) {
		px.copy_from_slice(&[SURROUND[0], SURROUND[1], SURROUND[2], 255]);
	}
	for (i, frame) in frames.iter().enumerate() {
		let bytes = tile(*frame, tw, th)?;
		if bytes.len() != (tw * th * 4) as usize {
			return Err(KernelError::new(ErrorCode::Io, format!("a sheet tile of frame {frame} came back {} bytes, not {tw} x {th} x 4", bytes.len())));
		}
		let mut tile = Image { width: tw, height: th, rgba: bytes };
		label(&mut tile, &format!("{frame}"));
		let (ox, oy) = ((i as u32 % cols) * tw, (i as u32 / cols) * th);
		for y in 0..th {
			let from = (y * tw * 4) as usize;
			let to = (((oy + y) * width + ox) * 4) as usize;
			rgba[to..to + (tw * 4) as usize].copy_from_slice(&tile.rgba[from..from + (tw * 4) as usize]);
		}
	}
	Ok(Image { width, height, rgba })
}

/// The PNG bytes of an image (8-bit RGBA, no interlace). The same image gives the same bytes on every machine.
pub fn encode_png(image: &Image) -> Vec<u8> {
	crate::png::encode(image.width, image.height, &image.rgba)
}

const DIGITS: [[u8; 5]; 10] = [
	[0b111, 0b101, 0b101, 0b101, 0b111],
	[0b010, 0b110, 0b010, 0b010, 0b111],
	[0b111, 0b001, 0b111, 0b100, 0b111],
	[0b111, 0b001, 0b111, 0b001, 0b111],
	[0b101, 0b101, 0b111, 0b001, 0b001],
	[0b111, 0b100, 0b111, 0b001, 0b111],
	[0b111, 0b100, 0b111, 0b101, 0b111],
	[0b111, 0b001, 0b010, 0b010, 0b010],
	[0b111, 0b101, 0b111, 0b101, 0b111],
	[0b111, 0b101, 0b111, 0b001, 0b111],
];

/// Writes `text` (digits; anything else is a gap) white on a dark plate in the top left corner, 2 pixels per
/// font pixel.
pub fn label(image: &mut Image, text: &str) {
	let scale = 2u32;
	let (pad, advance) = (3u32, 4 * scale);
	let plate_w = (pad * 2 + advance * text.chars().count() as u32).min(image.width);
	let plate_h = (pad * 2 + 5 * scale).min(image.height);
	let mut put = |x: u32, y: u32, c: [u8; 3]| {
		if x < image.width && y < image.height {
			let o = ((y * image.width + x) * 4) as usize;
			image.rgba[o..o + 3].copy_from_slice(&c);
			image.rgba[o + 3] = 255;
		}
	};
	for y in 0..plate_h {
		for x in 0..plate_w {
			put(x, y, [0x14, 0x15, 0x18]);
		}
	}
	for (i, ch) in text.chars().enumerate() {
		let Some(d) = ch.to_digit(10) else { continue };
		let glyph = DIGITS[d as usize];
		for (row, bits) in glyph.iter().enumerate() {
			for col in 0..3u32 {
				if bits & (0b100 >> col) != 0 {
					for sy in 0..scale {
						for sx in 0..scale {
							put(pad + i as u32 * advance + col * scale + sx, pad + row as u32 * scale + sy, [0xf2, 0xf2, 0xf2]);
						}
					}
				}
			}
		}
	}
}
