//! Port of `src/studio-motion-visual.js` `traceRgba` (lane tr-assets): verify_result's "trace" visual, line series on
//! a dark plot as RGBA rows bottom-up (the read-back order the page's PNG encoder flips). x is frames lo..hi, y one
//! metre scale for every series; grey lines mark each second (24 frames) and every 0.1 m; marks are frames drawn as
//! light verticals (beat starts, grab, release).

/// JS `TIMELINE_FPS`, `TRACE_WIDTH`, `TRACE_HEIGHT`, `PAD`.
pub const TIMELINE_FPS: f64 = 24.0;
pub const TRACE_WIDTH: usize = 960;
pub const TRACE_HEIGHT: usize = 360;
const PAD: f64 = 12.0;

/// One series: its colour (`#rrggbb`), its least and greatest value, and a value per frame from lo (None: no value).
#[derive(Debug, Clone)]
pub struct Series {
	pub color: String,
	pub min: f64,
	pub max: f64,
	pub values: Vec<Option<f64>>,
}

/// JS `Math.round`.
fn js_round(x: f64) -> f64 {
	(x + 0.5).floor()
}

/// JS `rgb(hex)`: `parseInt` of the three byte pairs (what does not read as hex is 0 once stored in a byte array).
pub fn rgb(hex: &str) -> [u8; 3] {
	let pair = |i: usize| -> u8 {
		let s = hex.get(i..(i + 2).min(hex.len())).unwrap_or("");
		let digits: String = s.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
		u8::from_str_radix(&digits, 16).unwrap_or(0)
	};
	[pair(1), pair(3), pair(5)]
}

/// JS `Math.min(...xs)` / `Math.max(...xs)`: NaN when any is NaN; +-Infinity for none.
fn js_min(xs: impl Iterator<Item = f64>) -> f64 {
	let mut m = f64::INFINITY;
	for x in xs {
		if x.is_nan() {
			return f64::NAN;
		}
		m = m.min(x);
	}
	m
}
fn js_max(xs: impl Iterator<Item = f64>) -> f64 {
	let mut m = f64::NEG_INFINITY;
	for x in xs {
		if x.is_nan() {
			return f64::NAN;
		}
		m = m.max(x);
	}
	m
}

/// `traceRgba(series, [lo, hi], { width, height, marks })`: the plot's RGBA bytes (width x height x 4). A mark that is
/// not a number (JS undefined) is NaN here and is not drawn.
pub fn trace_rgba(series: &[Series], lo: f64, hi: f64, width: usize, height: usize, marks: &[f64]) -> Vec<u8> {
	let mut data = vec![0u8; width * height * 4];
	let (w, h) = (width as f64, height as f64);
	let mut put = |x: f64, y: f64, c: [u8; 3]| {
		if !(x >= 0.0 && y >= 0.0 && x < w && y < h) {
			return;
		}
		let i = (y as usize * width + x as usize) * 4;
		data[i] = c[0];
		data[i + 1] = c[1];
		data[i + 2] = c[2];
		data[i + 3] = 255;
	};
	for y in 0..height {
		for x in 0..width {
			put(x as f64, y as f64, [22, 24, 29]);
		}
	}
	let mut bottom = js_min(series.iter().map(|s| s.min));
	let mut top = js_max(series.iter().map(|s| s.max));
	if !(top > bottom) {
		bottom = (if bottom.is_finite() { bottom } else { 0.0 }) - 0.05;
		top = bottom + 0.1;
	}
	let x_of = |f: f64| js_round(PAD + ((f - lo) / (hi - lo).max(1.0)) * (w - 2.0 * PAD));
	let y_of = |v: f64| js_round(PAD + ((v - bottom) / (top - bottom)) * (h - 2.0 * PAD));
	let mut m = (bottom * 10.0).ceil();
	while m <= top * 10.0 {
		let mut x = PAD;
		while x < w - PAD {
			put(x, y_of(m / 10.0), if m == 0.0 { [90, 94, 104] } else { [44, 47, 55] });
			x += 1.0;
		}
		m += 1.0;
	}
	let mut f = (lo / TIMELINE_FPS).ceil() * TIMELINE_FPS;
	while f <= hi {
		let mut y = PAD;
		while y < h - PAD {
			put(x_of(f), y, [44, 47, 55]);
			y += 1.0;
		}
		f += TIMELINE_FPS;
	}
	for &f in marks {
		if f >= lo && f <= hi {
			let mut y = PAD;
			while y < h - PAD {
				put(x_of(f), y, [150, 154, 164]);
				y += 1.0;
			}
		}
	}
	for s in series {
		let color = rgb(&s.color);
		for i in 1..s.values.len() {
			let (Some(a), Some(b)) = (s.values[i - 1], s.values[i]) else { continue };
			let (x0, y0, x1, y1) = (x_of(lo + i as f64 - 1.0), y_of(a), x_of(lo + i as f64), y_of(b));
			let n = 1f64.max((x1 - x0).abs()).max((y1 - y0).abs());
			let mut k = 0.0;
			while k <= n {
				let x = js_round(x0 + ((x1 - x0) * k) / n);
				let y = js_round(y0 + ((y1 - y0) * k) / n);
				put(x, y, color);
				put(x + 1.0, y, color);
				put(x, y + 1.0, color);
				put(x + 1.0, y + 1.0, color);
				k += 1.0;
			}
		}
	}
	data
}

#[cfg(test)]
mod tests {
	use super::*;

	fn px(d: &[u8], w: usize, x: usize, y: usize) -> [u8; 4] {
		let i = (y * w + x) * 4;
		[d[i], d[i + 1], d[i + 2], d[i + 3]]
	}

	#[test]
	fn colours() {
		assert_eq!(rgb("#2fc79a"), [0x2f, 0xc7, 0x9a]);
		assert_eq!(rgb("#zz0000"), [0, 0, 0]);
	}

	#[test]
	fn empty_plot_has_background_and_grid() {
		// no series: bottom -0.05, top 0.05; the 0 m line is the light grey at Y(0) = round(12 + 0.5 * 336) = 180
		let d = trace_rgba(&[], 0.0, 48.0, 960, 360, &[]);
		assert_eq!(px(&d, 960, 0, 0), [22, 24, 29, 255]);
		assert_eq!(px(&d, 960, 100, 180), [90, 94, 104, 255]);
		// seconds at frames 0, 24, 48: X(24) = round(12 + 0.5 * 936) = 480
		assert_eq!(px(&d, 960, 480, 100), [44, 47, 55, 255]);
	}

	#[test]
	fn a_series_and_a_mark() {
		let s = Series { color: "#ff0000".into(), min: 0.0, max: 1.0, values: vec![Some(0.0), Some(1.0), None, Some(0.5)] };
		let d = trace_rgba(&[s], 0.0, 3.0, 960, 360, &[2.0, f64::NAN]);
		// the first segment starts at (X(0), Y(0)) = (12, 12) and ends at (X(1), Y(1)) = (324, 348)
		assert_eq!(px(&d, 960, 12, 12), [255, 0, 0, 255]);
		assert_eq!(px(&d, 960, 324, 348), [255, 0, 0, 255]);
		// the mark at frame 2: X(2) = 636, drawn light grey where no series passes
		assert_eq!(px(&d, 960, 636, 100), [150, 154, 164, 255]);
	}
}
