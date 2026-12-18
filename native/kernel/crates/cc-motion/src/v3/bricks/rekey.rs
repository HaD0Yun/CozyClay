//! Port of src/motion3/bricks/rekey.js: dense channel frames -> the fewest keys that bring every frame back within a
//! tolerance, using the monotone cubic (PCHIP) the compiler interpolates position channels with. Greedy: the worst frame
//! gets a key until none is off by more than the tolerance. Mid tolerance only: 1.5 cm, 2.5 deg, poles 0.08, foot pitch
//! 4 deg.
use super::{hypot, Ch};
use cc_doc::math;

const TOL_POINT: f64 = 0.015;
const TOL_ANGLE: f64 = 2.5;
const TOL_POLE: f64 = 0.08;
const TOL_FPITCH: f64 = 4.0;

fn side(ch: &str, families: &[&str]) -> bool {
	families.iter().any(|f| ch.len() == f.len() + 2 && ch.starts_with(f) && ch[f.len()..].starts_with('_') && matches!(&ch[f.len() + 1..], "l" | "r"))
}

fn tol_for(ch: &str) -> f64 {
	if ch == "root" || side(ch, &["foot", "hand"]) {
		return TOL_POINT;
	}
	if side(ch, &["knee", "elbow"]) {
		return TOL_POLE;
	}
	if ch.starts_with("fpitch_") {
		TOL_FPITCH
	} else {
		TOL_ANGLE
	}
}

fn slopes(x: &[f64], y: &[f64]) -> Vec<f64> {
	let mut m = vec![0.0; y.len()];
	for i in 1..y.len().saturating_sub(1) {
		let (h0, h1) = (x[i] - x[i - 1], x[i + 1] - x[i]);
		let (d0, d1) = ((y[i] - y[i - 1]) / h0, (y[i + 1] - y[i]) / h1);
		if d0 * d1 > 0.0 {
			let (w1, w2) = (2.0 * h1 + h0, h1 + 2.0 * h0);
			m[i] = (w1 + w2) / (w1 / d0 + w2 / d1);
		}
	}
	m
}

fn eval_at(x: &[f64], y: &[f64], m: &[f64], q: f64) -> f64 {
	if q <= x[0] {
		return y[0];
	}
	if q >= x[x.len() - 1] {
		return y[y.len() - 1];
	}
	let mut i = 0;
	while q > x[i + 1] {
		i += 1;
	}
	let h = x[i + 1] - x[i];
	let t = (q - x[i]) / h;
	let (t2, t3) = (t * t, t * t * t);
	(2.0 * t3 - 3.0 * t2 + 1.0) * y[i] + (t3 - 2.0 * t2 + t) * h * m[i] + (-2.0 * t3 + 3.0 * t2) * y[i + 1] + (t3 - t2) * h * m[i + 1]
}

fn comps(v: &Ch) -> Vec<f64> {
	match v {
		Ch::Vec(p) => p.to_vec(),
		Ch::Num(x) => vec![*x],
	}
}

/// Per-frame error of the curve through `keys` (indices into values) against every frame.
fn errors(values: &[Ch], keys: &[usize]) -> Vec<f64> {
	let dims = comps(&values[0]).len();
	let mut err = vec![0.0; values.len()];
	let x: Vec<f64> = keys.iter().map(|k| *k as f64).collect();
	for d in 0..dims {
		let y: Vec<f64> = keys.iter().map(|k| comps(&values[*k]).get(d).copied().unwrap_or(f64::NAN)).collect();
		let m = slopes(&x, &y);
		for (i, v) in values.iter().enumerate() {
			let e = eval_at(&x, &y, &m, i as f64) - comps(v).get(d).copied().unwrap_or(f64::NAN);
			err[i] += e * e;
		}
	}
	err.into_iter().map(math::sqrt).collect()
}

/// `pickKeys(ch, values, forced, tolScale)`: one channel's dense values over a span, first and last fixed (the authored
/// keys around the gap); `forced` must be keys (a held foot's contact edges). -> the interior indices to key.
pub fn pick_keys(ch: &str, values: &[Ch], forced: &[usize], tol_scale: f64) -> Vec<usize> {
	if values.is_empty() {
		return Vec::new();
	}
	let n = values.len();
	let tol = tol_for(ch) * tol_scale;
	let mut keys: Vec<usize> = vec![0, n - 1];
	keys.extend(forced.iter().copied().filter(|i| *i > 0 && *i < n - 1));
	if side(ch, &["knee", "elbow"]) {
		// never interpolate across a pole that swings past ~60 deg between frames: key both sides of the swing
		for i in 1..n {
			let (a, b) = (comps(&values[i - 1]), comps(&values[i]));
			let at = |v: &[f64], k: usize| v.get(k).copied().unwrap_or(f64::NAN);
			let denom = hypot(&a) * hypot(&b);
			let denom = if denom == 0.0 || denom.is_nan() { 1.0 } else { denom };
			let c = (at(&a, 0) * at(&b, 0) + at(&a, 1) * at(&b, 1) + at(&a, 2) * at(&b, 2)) / denom;
			if c < 0.5 {
				keys.push(i - 1);
				keys.push(i);
			}
		}
	}
	let mut set: Vec<usize> = Vec::new();
	for k in keys {
		if !set.contains(&k) {
			set.push(k);
		}
	}
	set.sort_unstable();
	while set.len() < n {
		let err = errors(values, &set);
		let mut w = 0;
		for i in 1..err.len() {
			if err[i] > err[w] {
				w = i;
			}
		}
		if err[w] <= tol {
			break;
		}
		set.push(w);
		set.sort();
	}
	set.into_iter().filter(|i| *i > 0 && *i < n - 1).collect()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_straight_line_needs_no_inner_key() {
		let values: Vec<Ch> = (0..20).map(|i| Ch::Num(i as f64)).collect();
		assert_eq!(pick_keys("yaw", &values, &[], 1.0), Vec::<usize>::new());
	}

	#[test]
	fn a_bump_gets_its_peak_keyed() {
		let values: Vec<Ch> = (0..21).map(|i| Ch::Num(if i == 10 { 30.0 } else { 0.0 })).collect();
		let keys = pick_keys("yaw", &values, &[], 1.0);
		assert!(keys.contains(&10), "{keys:?}");
		// forced keys stay, the ends never come back
		let forced = pick_keys("foot_l", &(0..5).map(|i| Ch::Vec([i as f64 * 0.1, 0.0, 0.0])).collect::<Vec<_>>(), &[2, 0, 4], 1.0);
		assert_eq!(forced, vec![1, 2, 3]);
	}

	#[test]
	fn a_pole_that_swings_is_keyed_both_sides() {
		let mut values: Vec<Ch> = (0..10).map(|_| Ch::Vec([0.0, 0.0, 1.0])).collect();
		for v in values.iter_mut().skip(5) {
			*v = Ch::Vec([0.0, 0.0, -1.0]);
		}
		let keys = pick_keys("knee_l", &values, &[], 1.0);
		assert!(keys.contains(&4) && keys.contains(&5), "{keys:?}");
		assert_eq!(tol_for("fpitch_r"), 4.0);
		assert_eq!(tol_for("hand_r"), 0.015);
		assert_eq!(tol_for("elbow_l"), 0.08);
		assert_eq!(tol_for("spine_yaw"), 2.5);
	}
}
