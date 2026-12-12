//! fix/ease.js: small helpers the auto-fixes share.

use crate::math as jm;

/// easeAround(values, w): eased dilation of a per-frame amount; every frame gets at least amount * ease over +-w frames.
pub fn ease_around(values: &[f64], w: i64) -> Vec<f64> {
	let n = values.len() as i64;
	let mut out = vec![0.0; values.len()];
	for i in 0..n {
		let v = values[i as usize];
		if !(v > 0.0) {
			continue;
		}
		let lo = (i - w - 1).max(0);
		let hi = (i + w + 1).min(n - 1);
		for j in lo..=hi {
			let t = 1.0 - ((i - j).abs() as f64) / ((w + 1) as f64);
			let e = t * t * (3.0 - 2.0 * t);
			out[j as usize] = jm::max(out[j as usize], v * e);
		}
	}
	out
}

/// round4(x): x to 4 decimals (Math.round(x * 1e4) / 1e4).
pub fn round4(x: f64) -> f64 {
	jm::round(x * 1e4) / 1e4
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn ease_around_spreads_a_peak() {
		// node: easeAround([0, 0, 1, 0, 0], 1) -> [0, 0.5, 1, 0.5, 0]
		assert_eq!(ease_around(&[0.0, 0.0, 1.0, 0.0, 0.0], 1), vec![0.0, 0.5, 1.0, 0.5, 0.0]);
		// the larger of two overlapping eases stands
		let e = ease_around(&[2.0, 0.0, 0.0, 0.0, 1.0], 2);
		assert_eq!(e[0], 2.0);
		assert_eq!(e[4], 1.0);
		assert!((e[1] - 2.0 * (2.0 / 3.0f64).powi(2) * (3.0 - 4.0 / 3.0)).abs() < 1e-15);
	}

	#[test]
	fn round4_rounds_halves_up() {
		assert_eq!(round4(0.12345), 0.1235);
		assert_eq!(round4(-0.00004), -0.0);
		assert_eq!(round4(1.0 / 3.0), 0.3333);
	}
}
