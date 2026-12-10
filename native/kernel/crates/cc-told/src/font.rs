//! Tile labels for render sheets: port of `src/motion-v4/render/font.js` (40 lines). A built-in 5x7 bitmap font, so
//! every picture the kernel labels draws the same pixels with no canvas and no font file. Characters: 0-9 a-z A-Z
//! space : - / . _ #; any other character draws as a hollow box.
//! FONT packs 8 characters per glyph: the character, then 7 rows top to bottom, each a base-32 digit of 5 bits (16 =
//! the left pixel).
use crate::pi::render::u8js;
use cc_motion::math::round;

const FONT: &str = "0ehjlphe14c4444e2eh1248v3v2421he426aiv225vgu11he668guhhe7v1248888ehhehhe9ehhf12cAehhhvhhBuhhuhhuCehgggheDsihhhisEvgguggvFvggugggGehgnhhfHhhhvhhhIe44444eJ72222icKhikokihLggggggvMhrllhhhNhhpljhhOehhhhhePuhhugggQehhhlidRuhhukihSfgge11uTv444444UhhhhhheVhhhhha4WhhhlllaXhha4ahhYhhha444Zv1248gva00e1fhfbggmphhuc00egghed11djhhfe00ehvgef698s888g0fhhf1ehggmphhhi40c444ej20622ickggikokilc44444em00qllhhn00mphhho00ehhhep00uhuggq00djf11r00mpgggs00ege1ut88s8896u00hhhjdv00hhha4w00hhllax00ha4ahy00hhf1ez00v248v 0000000:0cc0cc0-000v000/01248g0.00000cc_000000v#aavavaa";
const UNKNOWN: [u32; 7] = [31, 17, 17, 17, 17, 17, 31];
const ADVANCE: i64 = 6;
const ROWS: i64 = 7;

/// `GLYPHS`: the character -> its 7 rows (a later entry of the same character wins, as `Map.set` does).
fn glyphs() -> &'static Vec<(char, [u32; 7])> {
	static G: std::sync::OnceLock<Vec<(char, [u32; 7])>> = std::sync::OnceLock::new();
	G.get_or_init(|| {
		let f: Vec<char> = FONT.chars().collect();
		let mut out: Vec<(char, [u32; 7])> = Vec::new();
		for i in (0..f.len()).step_by(8) {
			let mut rows = [0u32; 7];
			for (r, row) in rows.iter_mut().enumerate() {
				// parseInt(c, 32): every FONT digit is a base-32 digit
				*row = f.get(i + 1 + r).and_then(|c| c.to_digit(32)).unwrap_or(0);
			}
			match out.iter_mut().find(|x| x.0 == f[i]) {
				Some(e) => e.1 = rows,
				None => out.push((f[i], rows)),
			}
		}
		out
	})
}

/// paintLabel's options: `{ scale = 2, pad = 2, color = [255, 255, 255], background = [16, 16, 16], alpha = 0.72,
/// bottomUp = true }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
	pub scale: i64,
	pub pad: i64,
	pub color: [f64; 3],
	pub background: [f64; 3],
	pub alpha: f64,
	pub bottom_up: bool,
}

impl Default for Style {
	fn default() -> Self {
		Style { scale: 2, pad: 2, color: [255.0, 255.0, 255.0], background: [16.0, 16.0, 16.0], alpha: 0.72, bottom_up: true }
	}
}

/// `labelSize(text, scale, pad)`: width and height in pixels of `text` drawn by paint_label with this scale and pad.
pub fn label_size(text: &str, scale: i64, pad: i64) -> (i64, i64) {
	let n = text.chars().count() as i64;
	(pad * 2 + (n * ADVANCE - 1).max(0) * scale, pad * 2 + ROWS * scale)
}

/// The strip a label covered, clipped to the image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
	pub x: i64,
	pub y: i64,
	pub width: i64,
	pub height: i64,
}

/// `paintLabel(data, width, height, x, y, text, opts)`: `text` on an RGBA buffer on a dark strip whose top-left corner
/// is pixel (x, y), counted from the image's top row. bottom_up says the buffer's rows run bottom-up. Nothing outside the
/// strip changes. Answers the strip, clipped to the image.
pub fn paint_label(data: &mut [u8], width: usize, height: usize, x: i64, y: i64, text: &str, style: &Style) -> Strip {
	let (w0, h0) = label_size(text, style.scale, style.pad);
	let (wi, hi) = (width as i64, height as i64);
	let (x0, y0, x1, y1) = (x.max(0), y.max(0), wi.min(x + w0), hi.min(y + h0));
	let mut put = |px: i64, py: i64, rgb: [f64; 3], a: f64| {
		if px < x0 || py < y0 || px >= x1 || py >= y1 {
			return;
		}
		let row = if style.bottom_up { hi - 1 - py } else { py };
		let i = ((row * wi + px) * 4) as usize;
		for k in 0..3 {
			let d = data[i + k] as f64;
			data[i + k] = u8js(round(d + (rgb[k] - d) * a));
		}
		data[i + 3] = 255;
	};
	for py in y0..y1 {
		for px in x0..x1 {
			put(px, py, style.background, style.alpha);
		}
	}
	for (n, ch) in text.chars().enumerate() {
		let rows = glyphs().iter().find(|g| g.0 == ch).map(|g| g.1).unwrap_or(UNKNOWN);
		for (r, bits) in rows.iter().enumerate() {
			for c in 0..5 {
				if bits & (16 >> c) == 0 {
					continue;
				}
				let gx = x + style.pad + (n as i64 * ADVANCE + c) * style.scale;
				let gy = y + style.pad + r as i64 * style.scale;
				for sy in 0..style.scale {
					for sx in 0..style.scale {
						put(gx + sx, gy + sy, style.color, 1.0);
					}
				}
			}
		}
	}
	Strip { x: x0, y: y0, width: (x1 - x0).max(0), height: (y1 - y0).max(0) }
}

#[cfg(test)]
mod tests {
	use super::*;

	// Expected values from font.js run once in Node: paintLabel on a 20 x 12 black RGBA buffer.
	#[test]
	fn a_label_on_a_small_buffer() {
		assert_eq!(label_size("ab", 2, 2), (26, 18));
		assert_eq!(label_size("", 1, 2), (4, 11));
		let mut data = vec![0u8; 20 * 12 * 4];
		let strip = paint_label(&mut data, 20, 12, 0, 0, "1", &Style { scale: 1, bottom_up: false, ..Style::default() });
		assert_eq!(strip, Strip { x: 0, y: 0, width: 9, height: 11 });
		// the background strip: 0 + (16 - 0) * 0.72 = 11.52 -> 12
		assert_eq!(&data[0..4], &[12, 12, 12, 255]);
		// "1" is 4,c,4,4,4,4,e: row 0 has the middle pixel (bit 4) at column 2, drawn at (pad + 2, pad + 0)
		let at = |x: usize, y: usize| data[(y * 20 + x) * 4];
		assert_eq!(at(4, 2), 255);
		assert_eq!(at(3, 2), 12);
		// row 6 "e" = 01110: columns 1..3
		assert_eq!((at(3, 8), at(4, 8), at(5, 8), at(6, 8)), (255, 255, 255, 12));
		// outside the strip nothing changed
		assert_eq!(&data[(0 * 20 + 9) * 4..(0 * 20 + 9) * 4 + 4], &[0, 0, 0, 0]);
	}

	#[test]
	fn bottom_up_and_unknown_characters() {
		let mut up = vec![0u8; 16 * 16 * 4];
		paint_label(&mut up, 16, 16, 1, 1, "\u{e9}", &Style { scale: 1, ..Style::default() });
		// the hollow box: its top row (row 0) at y = 1 + pad = 3, from the top; bottom-up that is buffer row 12
		let at = |x: usize, row: usize| up[(row * 16 + x) * 4];
		assert_eq!((at(3, 12), at(7, 12)), (255, 255));
		// the box's second row is 10001: its middle stays the strip's grey
		assert_eq!((at(3, 11), at(5, 11), at(7, 11)), (255, 12, 255));
		// clipped: a label at x = -3 starts its strip at 0
		let mut data = vec![0u8; 8 * 8 * 4];
		let strip = paint_label(&mut data, 8, 8, -3, 0, "ab", &Style::default());
		assert_eq!(strip, Strip { x: 0, y: 0, width: 8, height: 8 });
	}
}
