//! Port of src/motion3/bricks/fill-despike.js: body-angle spikes out of a MotionBricks fill. A frame whose angle is more
//! than SPIKE deg off the median of its WINDOW neighbours is an outlier; outlier runs are redrawn as a straight line
//! between the good frames around them. The heading (yaw) stays within MAX_TURN deg of the compiler's curve between the
//! authored keys. Only the root angles: the limbs follow them.
use super::{gn, put, Baked, Ch, Dense};
use cc_doc::math;

const CHANNELS: [&str; 3] = ["yaw", "pitch", "roll"];
const WINDOW: usize = 3;
const SPIKE: f64 = 15.0;
const MAX_TURN: f64 = 45.0;

fn wrap(d: f64) -> f64 {
	d - 360.0 * math::round(d / 360.0)
}

fn median(xs: &[f64]) -> f64 {
	let mut s = xs.to_vec();
	cc_pose::m::motion3_take_edit::js::sort_by(&mut s, |a, b| a - b);
	let m = s.len() >> 1;
	if s.len() % 2 == 1 {
		s[m]
	} else {
		(s[m - 1] + s[m]) / 2.0
	}
}

/// `despikeAngles(dense, baked, fa)`: row i is frame fa + i; baked the compiled channels without this gap's fill.
pub fn despike_angles(dense: &mut Dense, baked: Option<&Baked>, fa: f64) {
	let n = dense.rows.len();
	for ch in CHANNELS {
		if !dense.rows.iter().all(|r| gn(r, ch).is_some_and(f64::is_finite)) {
			continue;
		}
		let mut v: Vec<f64> = dense.rows.iter().map(|r| gn(r, ch).unwrap()).collect();
		for i in 1..n {
			v[i] -= 360.0 * math::round((v[i] - v[i - 1]) / 360.0);
		}
		let reference = if ch == "yaw" { baked.filter(|b| b.0.get("yaw").is_some_and(|y| !y.is_null())) } else { None };
		if let Some(r) = reference {
			let at = |i: usize| r.n("yaw", fa + i as f64).filter(|x| x.is_finite());
			if (0..n).all(|i| at(i).is_some()) {
				for (i, x) in v.iter_mut().enumerate() {
					let base = at(i).unwrap();
					*x = base + (-MAX_TURN).max(MAX_TURN.min(wrap(*x - base)));
				}
			}
		}
		let mut bad: Vec<bool> = (0..n).map(|i| (v[i] - median(&v[i.saturating_sub(WINDOW)..(i + WINDOW + 1).min(n)])).abs() > SPIKE).collect();
		if n > 0 {
			bad[0] = false;
			bad[n - 1] = false;
		}
		let mut i = 1;
		while i + 1 < n {
			if !bad[i] {
				i += 1;
				continue;
			}
			let mut j = i;
			while j < n - 1 && bad[j] {
				j += 1;
			}
			for k in i..j {
				v[k] = v[i - 1] + (v[j] - v[i - 1]) * (k - i + 1) as f64 / (j - i + 1) as f64;
			}
			i = j + 1;
		}
		for (row, x) in dense.rows.iter_mut().zip(v) {
			put(row, ch, Ch::Num(x));
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_spike_is_redrawn_and_a_wrap_unwrapped() {
		let yaw = [0.0, 1.0, 2.0, 90.0, 4.0, 5.0, 6.0, 7.0];
		let mut dense = Dense { rows: yaw.iter().map(|y| vec![("yaw".to_string(), Ch::Num(*y)), ("pitch".to_string(), Ch::Num(if *y == 5.0 { 355.0 } else { -4.0 }))]).collect(), holds: None };
		despike_angles(&mut dense, None, 0.0);
		assert_eq!(gn(&dense.rows[3], "yaw"), Some(3.0));
		// 355 after -4 is -5 once unwrapped
		assert_eq!(gn(&dense.rows[5], "pitch"), Some(-5.0));
	}
}
