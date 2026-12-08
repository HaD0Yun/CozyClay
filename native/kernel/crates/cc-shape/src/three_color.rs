//! three.js r187 `src/math/Color.js` (the parts the colours use: a hex in sRGB to linear, lerp, offsetHSL,
//! multiplyScalar) with `ColorManagement`'s sRGB transfer. Lane shapes-surface.

/// A three.js `Color`: linear RGB, float64.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
	pub r: f64,
	pub g: f64,
	pub b: f64,
}

/// `new Color("#rrggbb")`.
pub fn color_from_hex(_hex: &str) -> Color {
	todo!("shapes-surface: three Color.setStyle / setHex")
}
