//! A built-in 3 x 5 pixel font for the digits a contact sheet writes in each tile's corner.

use crate::Image;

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
