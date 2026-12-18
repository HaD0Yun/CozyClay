//! qa/fmt.js: compact number formatting for QA hints (millimetre precision).
use super::host::ns;
use crate::math as jm;

/// m3(x): x to the millimetre, -0 as 0.
pub fn m3(x: f64) -> f64 {
	let r = jm::round(x * 1000.0) / 1000.0;
	if r == 0.0 {
		0.0
	} else {
		r
	}
}

/// Compact vector: [+0.021, 0, -0.004].
pub fn vec(v: &[f64]) -> String {
	let parts: Vec<String> = v
		.iter()
		.map(|x| {
			let r = m3(*x);
			if r > 0.0 {
				format!("+{}", ns(r))
			} else {
				ns(r)
			}
		})
		.collect();
	format!("[{}]", parts.join(", "))
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn formats() {
		assert_eq!(m3(-0.0001), 0.0);
		assert!(m3(-0.0001).is_sign_positive());
		assert_eq!(m3(0.0215), 0.022);
		assert_eq!(vec(&[0.021, 0.0, -0.004]), "[+0.021, 0, -0.004]");
		assert_eq!(vec(&[-0.0004, 1.5, 2.0]), "[0, +1.5, +2]");
	}
}
