//! three.js r187 `src/math/Color.js` (the parts the colours use: a hex in sRGB to linear, lerp, offsetHSL,
//! multiplyScalar) with `ColorManagement`'s sRGB transfer. Lane shapes-surface.
//!
//! The working colour space is three's default, linear sRGB: a hex string is converted from sRGB to linear when it
//! is read, and `getHSL` / `setHSL` (so `offsetHSL`) read and write HSL of the linear values, as the JS does with
//! `ColorManagement.workingColorSpace` left at its default.

/// A three.js `Color`: linear RGB, float64.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
	pub r: f64,
	pub g: f64,
	pub b: f64,
}

/// `SRGBToLinear(c)` (ColorManagement.js).
pub fn srgb_to_linear(c: f64) -> f64 {
	if c < 0.04045 {
		c * 0.0773993808
	} else {
		cc_doc::math::pow(c * 0.9478672986 + 0.0521327014, 2.4)
	}
}

/// `new Color("#rrggbb")` (`setStyle`: a 6-digit hex through `setHex`, a 3-digit one through `setRGB`, both from
/// sRGB). Anything else leaves the colour white (the JS warns and keeps its start value, 1, 1, 1).
pub fn color_from_hex(hex: &str) -> Color {
	let digits = hex.strip_prefix('#').unwrap_or("");
	let valid = !digits.is_empty() && digits.chars().all(|c| c.is_ascii_hexdigit());
	if valid && digits.len() == 6 {
		let v = u32::from_str_radix(digits, 16).unwrap_or(0);
		let srgb = [((v >> 16) & 255) as f64 / 255.0, ((v >> 8) & 255) as f64 / 255.0, (v & 255) as f64 / 255.0];
		return Color { r: srgb_to_linear(srgb[0]), g: srgb_to_linear(srgb[1]), b: srgb_to_linear(srgb[2]) };
	}
	if valid && digits.len() == 3 {
		let d: Vec<f64> = digits.chars().map(|c| c.to_digit(16).unwrap_or(0) as f64 / 15.0).collect();
		return Color { r: srgb_to_linear(d[0]), g: srgb_to_linear(d[1]), b: srgb_to_linear(d[2]) };
	}
	Color { r: 1.0, g: 1.0, b: 1.0 }
}

fn js_max3(a: f64, b: f64, c: f64) -> f64 {
	if a.is_nan() || b.is_nan() || c.is_nan() {
		return f64::NAN;
	}
	a.max(b).max(c)
}

fn js_min3(a: f64, b: f64, c: f64) -> f64 {
	if a.is_nan() || b.is_nan() || c.is_nan() {
		return f64::NAN;
	}
	a.min(b).min(c)
}

/// `MathUtils.euclideanModulo(n, m)`: `((n % m) + m) % m`.
fn euclidean_modulo(n: f64, m: f64) -> f64 {
	((n % m) + m) % m
}

/// `MathUtils.clamp(value, min, max)`: `Math.max(min, Math.min(max, value))`.
fn clamp(value: f64, min: f64, max: f64) -> f64 {
	if value.is_nan() {
		return f64::NAN;
	}
	min.max(max.min(value))
}

fn hue2rgb(p: f64, q: f64, mut t: f64) -> f64 {
	if t < 0.0 {
		t += 1.0;
	}
	if t > 1.0 {
		t -= 1.0;
	}
	if t < 1.0 / 6.0 {
		return p + (q - p) * 6.0 * t;
	}
	if t < 1.0 / 2.0 {
		return q;
	}
	if t < 2.0 / 3.0 {
		return p + (q - p) * 6.0 * (2.0 / 3.0 - t);
	}
	p
}

impl Color {
	/// `getHSL(target)` in the working (linear) space: `[h, s, l]`.
	pub fn get_hsl(&self) -> [f64; 3] {
		let (r, g, b) = (self.r, self.g, self.b);
		let max = js_max3(r, g, b);
		let min = js_min3(r, g, b);
		let lightness = (min + max) / 2.0;
		let (mut hue, saturation);
		if min == max {
			hue = 0.0;
			saturation = 0.0;
		} else {
			let delta = max - min;
			saturation = if lightness <= 0.5 { delta / (max + min) } else { delta / (2.0 - max - min) };
			hue = f64::NAN;
			if max == r {
				hue = (g - b) / delta + if g < b { 6.0 } else { 0.0 };
			} else if max == g {
				hue = (b - r) / delta + 2.0;
			} else if max == b {
				hue = (r - g) / delta + 4.0;
			}
			hue /= 6.0;
		}
		[hue, saturation, lightness]
	}

	/// `setHSL(h, s, l)` in the working (linear) space.
	pub fn set_hsl(&mut self, h: f64, s: f64, l: f64) -> &mut Color {
		let h = euclidean_modulo(h, 1.0);
		let s = clamp(s, 0.0, 1.0);
		let l = clamp(l, 0.0, 1.0);
		if s == 0.0 {
			self.r = l;
			self.g = l;
			self.b = l;
		} else {
			let p = if l <= 0.5 { l * (1.0 + s) } else { l + s - (l * s) };
			let q = (2.0 * l) - p;
			self.r = hue2rgb(q, p, h + 1.0 / 3.0);
			self.g = hue2rgb(q, p, h);
			self.b = hue2rgb(q, p, h - 1.0 / 3.0);
		}
		self
	}

	/// `offsetHSL(h, s, l)`.
	pub fn offset_hsl(&mut self, h: f64, s: f64, l: f64) -> &mut Color {
		let [hh, ss, ll] = self.get_hsl();
		self.set_hsl(hh + h, ss + s, ll + l)
	}

	/// `multiplyScalar(s)`.
	pub fn multiply_scalar(&mut self, s: f64) -> &mut Color {
		self.r *= s;
		self.g *= s;
		self.b *= s;
		self
	}

	/// `lerp(color, alpha)`.
	pub fn lerp(&mut self, c: &Color, alpha: f64) -> &mut Color {
		self.r += (c.r - self.r) * alpha;
		self.g += (c.g - self.g) * alpha;
		self.b += (c.b - self.b) * alpha;
		self
	}
}
