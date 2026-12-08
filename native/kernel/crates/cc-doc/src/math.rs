//! The kernel's arithmetic. Every crate takes its transcendental functions from here and never from `f64`'s
//! methods: those call the platform's C library natively and another routine in WASM, and their last bit differs.
//! `sin cos tan asin acos atan atan2 exp log` are the JS engine's own algorithms (`elementary`), bit for bit; `pow` is
//! correctly rounded (`pow`), `hypot` is the JS engine's Math.hypot. All are pure Rust, so a script gives the same
//! document on every machine and in the page.
//! `+ - * /` and `sqrt` are exact IEEE operations everywhere and may be used directly.

mod elementary;
mod pow;

pub const PI: f64 = core::f64::consts::PI;
/// Degrees to radians, as the Studio's `deg * Math.PI / 180`.
pub fn rad(deg: f64) -> f64 {
	deg * PI / 180.0
}
/// Radians to degrees, as the Studio's `rad * 180 / Math.PI`.
pub fn deg(rad: f64) -> f64 {
	rad * 180.0 / PI
}
pub use elementary::{acos, asin, atan, atan2, cos, exp, log, sin, tan};
pub use pow::pow;
pub fn sqrt(x: f64) -> f64 {
	libm::sqrt(x)
}
pub fn floor(x: f64) -> f64 {
	libm::floor(x)
}
pub fn ceil(x: f64) -> f64 {
	libm::ceil(x)
}
/// `Math.hypot` of any count of terms as the JS engine computes it: an infinity first, then NaN, then the terms
/// scaled by the largest and summed with compensation.
pub fn hypot_of(v: &[f64]) -> f64 {
	let mut max = 0.0f64;
	let mut one_nan = false;
	for &x in v {
		let a = x.abs();
		if x.is_nan() {
			one_nan = true;
		} else if a > max {
			max = a;
		}
	}
	if max == f64::INFINITY {
		return f64::INFINITY;
	}
	if one_nan {
		return f64::NAN;
	}
	if max == 0.0 {
		return 0.0;
	}
	let mut sum = 0.0f64;
	let mut compensation = 0.0f64;
	for &x in v {
		let n = x.abs() / max;
		let summand = n * n - compensation;
		let preliminary = sum + summand;
		compensation = (preliminary - sum) - summand;
		sum = preliminary;
	}
	sqrt(sum) * max
}
/// `Math.hypot` of two terms.
pub fn hypot(a: f64, b: f64) -> f64 {
	hypot_of(&[a, b])
}
/// `Math.hypot` of three terms.
pub fn hypot3(a: f64, b: f64, c: f64) -> f64 {
	hypot_of(&[a, b, c])
}
/// `Math.round`: the nearest integer, a half going up (-2.5 gives -2, 2.5 gives 3).
pub fn round(x: f64) -> f64 {
	if !x.is_finite() {
		return x;
	}
	let down = libm::floor(x);
	if x - down >= 0.5 {
		down + 1.0
	} else {
		down
	}
}
/// `Math.round(x * 10^places) / 10^places`, the Studio's way to round a stored or told number.
pub fn round_to(x: f64, places: u32) -> f64 {
	let scale = [1.0, 10.0, 100.0, 1000.0, 10000.0, 100000.0, 1000000.0][places.min(6) as usize];
	round(x * scale) / scale
}
/// JS `%` on numbers followed by the Studio's wrap to 0..b: `((a % b) + b) % b`.
pub fn modulo(a: f64, b: f64) -> f64 {
	libm::fmod(libm::fmod(a, b) + b, b)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn round_is_javascript_round() {
		assert_eq!(round(2.5), 3.0);
		assert_eq!(round(-2.5), -2.0);
		assert_eq!(round(-2.6), -3.0);
		assert_eq!(round(0.49999999999999994), 0.0);
		assert_eq!(round_to(1.005, 2), 1.0); // 1.005 * 100 is 100.49999999999999 in doubles, as in JS
		assert_eq!(round_to(0.7449999, 2), 0.74);
	}

	#[test]
	fn modulo_wraps_into_the_positive_range() {
		assert_eq!(modulo(-90.0, 360.0), 270.0);
		assert_eq!(modulo(450.0, 360.0), 90.0);
	}

	#[test]
	fn trigonometry_is_pinned() {
		// Bits pinned so a change of the math crate is seen: these are the values every surface must give.
		assert_eq!(sin(rad(30.0)).to_bits(), 0.49999999999999994f64.to_bits());
		assert_eq!(cos(rad(60.0)).to_bits(), 0.5000000000000001f64.to_bits());
		assert_eq!(atan2(1.0, 1.0).to_bits(), (PI / 4.0).to_bits());
	}
}
