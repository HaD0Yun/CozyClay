//! engine-simple/math.js and rig17.js's quaternion functions, one to one, and the JavaScript number semantics the
//! engine leans on. Every lane takes its arithmetic from here (and its sine and the like from `cc_doc::math`, the
//! workspace's one path, through the wrappers below), so a port gives the JS's doubles:
//!   - `+ - * /` and `sqrt` are exact IEEE operations in both, and every function here keeps the JS's order of them;
//!   - `hypot` is the JS engine's Math.hypot (scaled by the largest term, compensated sum): the same bits;
//!   - `sin cos tan asin acos atan atan2 exp log pow` come from `libm` (a port of the classic C math routines, as the JS engine's are): the same
//!     bits nearly always, in rare cases one unit in the last place apart;
//!   - `min max round sign trunc` and `%` are the JS ones (NaN, -0 and halves as JS has them).
//! Where a last-bit difference can grow: a comparison against a threshold that a value sits on (a branch then
//! differs), and long feedback loops (a line's steps, a launched prop's bounces). The oracle's 1e-5 holds as long
//! as no such branch flips; a pair where one does is listed by the comparer, not hidden.
use cc_doc::math as m;

pub type V3 = [f64; 3];
pub type Q = [f64; 4];

pub const PI: f64 = std::f64::consts::PI;
pub const X: V3 = [1.0, 0.0, 0.0];
pub const Y: V3 = [0.0, 1.0, 0.0];
pub const Z: V3 = [0.0, 0.0, 1.0];

// ---- JS number semantics ----

pub fn sin(x: f64) -> f64 {
	m::sin(x)
}
pub fn cos(x: f64) -> f64 {
	m::cos(x)
}
pub fn tan(x: f64) -> f64 {
	m::tan(x)
}
pub fn atan(x: f64) -> f64 {
	m::atan(x)
}
pub fn atan2(y: f64, x: f64) -> f64 {
	m::atan2(y, x)
}
// cc_doc::math has no asin, acos, exp or log: these are the same crate's (libm, the workspace's math dependency).
pub fn asin(x: f64) -> f64 {
	libm::asin(x)
}
pub fn acos(x: f64) -> f64 {
	libm::acos(x)
}
pub fn exp(x: f64) -> f64 {
	libm::exp(x)
}
pub fn ln(x: f64) -> f64 {
	libm::log(x)
}
/// `x ** y` and Math.pow.
pub fn pow(x: f64, y: f64) -> f64 {
	m::pow(x, y)
}
pub fn sqrt(x: f64) -> f64 {
	m::sqrt(x)
}
pub fn floor(x: f64) -> f64 {
	m::floor(x)
}
pub fn ceil(x: f64) -> f64 {
	m::ceil(x)
}

/// Math.hypot as the JS engine computes it: NaN or infinity first, then the terms scaled by the
/// largest and summed with compensation.
pub fn hypot(v: &[f64]) -> f64 {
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
pub fn hypot2(a: f64, b: f64) -> f64 {
	hypot(&[a, b])
}
pub fn hypot3(a: f64, b: f64, c: f64) -> f64 {
	hypot(&[a, b, c])
}
/// Math.max of any count (-Infinity for none): NaN if any is NaN, +0 over -0.
pub fn max_of(v: &[f64]) -> f64 {
	let mut r = f64::NEG_INFINITY;
	for &x in v {
		if x.is_nan() {
			return f64::NAN;
		}
		if x > r || (x == 0.0 && r == 0.0 && r.is_sign_negative() && x.is_sign_positive()) {
			r = x;
		}
	}
	r
}
/// Math.min of any count (Infinity for none): NaN if any is NaN, -0 under +0.
pub fn min_of(v: &[f64]) -> f64 {
	let mut r = f64::INFINITY;
	for &x in v {
		if x.is_nan() {
			return f64::NAN;
		}
		if x < r || (x == 0.0 && r == 0.0 && r.is_sign_positive() && x.is_sign_negative()) {
			r = x;
		}
	}
	r
}
pub fn max(a: f64, b: f64) -> f64 {
	max_of(&[a, b])
}
pub fn min(a: f64, b: f64) -> f64 {
	min_of(&[a, b])
}
/// Math.round: the nearest integer, a half going up; -0 for -0.5 <= x < 0 (and for -0).
pub fn round(x: f64) -> f64 {
	if !x.is_finite() || x == 0.0 {
		return x;
	}
	if (-0.5..0.0).contains(&x) {
		return -0.0;
	}
	let down = floor(x);
	if x - down >= 0.5 {
		down + 1.0
	} else {
		down
	}
}
/// Math.sign.
pub fn sign(x: f64) -> f64 {
	if x.is_nan() || x == 0.0 {
		x
	} else if x > 0.0 {
		1.0
	} else {
		-1.0
	}
}
/// Math.trunc.
pub fn trunc(x: f64) -> f64 {
	if !x.is_finite() || x == 0.0 {
		x
	} else if x > 0.0 {
		floor(x)
	} else {
		-floor(-x)
	}
}
/// JS `a % b` on numbers (the sign of a; fmod is exact).
pub fn rem(a: f64, b: f64) -> f64 {
	libm::fmod(a, b)
}
/// Number.prototype.toFixed(digits) for |x| < 1e21: the exact decimal value of the double rounded to `digits`
/// places, a tie going to the larger magnitude (the spec's "larger n"); a negative value keeps its "-" even when it
/// rounds to 0, as JS does: (-0.001).toFixed(2) is "-0.00", (-0).toFixed(2) is "0.00".
pub fn to_fixed(x: f64, digits: usize) -> String {
	if x.is_nan() {
		return "NaN".into();
	}
	if x.abs() >= 1e21 || x.is_infinite() {
		return cc_doc::json::fmt_number(x);
	}
	let neg = x < 0.0;
	// the exact decimal expansion of |x|: 1100 places hold every double's
	let exact = format!("{:.1100}", x.abs());
	let (int, frac) = exact.split_once('.').unwrap_or((&exact, ""));
	let mut digits_all: Vec<u8> = int.bytes().chain(frac.bytes().take(digits)).map(|b| b - b'0').collect();
	let rest = &frac[digits.min(frac.len())..];
	let up = rest.as_bytes().first().is_some_and(|d| *d >= b'5');
	if up {
		let mut i = digits_all.len();
		loop {
			if i == 0 {
				digits_all.insert(0, 1);
				break;
			}
			i -= 1;
			if digits_all[i] == 9 {
				digits_all[i] = 0;
			} else {
				digits_all[i] += 1;
				break;
			}
		}
	}
	let n_int = digits_all.len() - digits;
	let mut s = String::new();
	if neg {
		s.push('-');
	}
	for d in &digits_all[..n_int] {
		s.push((b'0' + d) as char);
	}
	if digits > 0 {
		s.push('.');
		for d in &digits_all[n_int..] {
			s.push((b'0' + d) as char);
		}
	}
	s
}
/// String(x) and a number in a template literal: ECMAScript Number::toString.
pub fn num_str(x: f64) -> String {
	if x.is_nan() {
		"NaN".into()
	} else if x == f64::INFINITY {
		"Infinity".into()
	} else if x == f64::NEG_INFINITY {
		"-Infinity".into()
	} else {
		cc_doc::json::fmt_number(x)
	}
}

// ---- math.js ----

pub fn add(a: V3, b: V3) -> V3 {
	[a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn mul(a: V3, s: f64) -> V3 {
	[a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn len(a: V3) -> f64 {
	hypot3(a[0], a[1], a[2])
}
/// norm(a, fallback = Y).
pub fn norm(a: V3) -> V3 {
	norm_or(a, Y)
}
pub fn norm_or(a: V3, fallback: V3) -> V3 {
	let l = len(a);
	if l > 1e-9 {
		mul(a, 1.0 / l)
	} else {
		fallback
	}
}
pub fn mix(a: f64, b: f64, t: f64) -> f64 {
	a + (b - a) * t
}
pub fn mix_v(a: V3, b: V3, t: f64) -> V3 {
	[a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
/// mixV of arrays of any length (`a.map((v, i) => v + (b[i] - v) * t)`).
pub fn mix_n(a: &[f64], b: &[f64], t: f64) -> Vec<f64> {
	a.iter().enumerate().map(|(i, v)| v + (b.get(i).copied().unwrap_or(f64::NAN) - v) * t).collect()
}
/// clamp(v, lo = 0, hi = 1) = Math.min(hi, Math.max(lo, v)).
pub fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
	min(hi, max(lo, v))
}
pub fn clamp01(v: f64) -> f64 {
	clamp(v, 0.0, 1.0)
}
pub fn smooth(t: f64) -> f64 {
	let t = clamp01(t);
	t * t * (3.0 - 2.0 * t)
}
pub fn rad(d: f64) -> f64 {
	d * PI / 180.0
}
/// Wraps an angle to (-PI, PI].
pub fn wrap(a: f64) -> f64 {
	let a = rem(a + PI, 2.0 * PI);
	(if a < 0.0 { a + 2.0 * PI } else { a }) - PI
}

/// The easing curves by name (EASE): linear, inout, in, out, over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ease {
	Linear,
	Inout,
	In,
	Out,
	Over,
}
impl Ease {
	pub fn by_name(name: &str) -> Option<Ease> {
		Some(match name {
			"linear" => Ease::Linear,
			"inout" => Ease::Inout,
			"in" => Ease::In,
			"out" => Ease::Out,
			"over" => Ease::Over,
			_ => return None,
		})
	}
	pub const NAMES: [&'static str; 5] = ["linear", "inout", "in", "out", "over"];
	pub fn at(self, t: f64) -> f64 {
		match self {
			Ease::Linear => clamp01(t),
			Ease::Inout => smooth(t),
			Ease::In => pow(clamp01(t), 2.0),
			Ease::Out => 1.0 - pow(1.0 - clamp01(t), 2.0),
			Ease::Over => {
				let t = clamp01(t);
				let c = 1.70158;
				1.0 + (c + 1.0) * pow(t - 1.0, 3.0) + c * pow(t - 1.0, 2.0)
			}
		}
	}
}
pub fn min_jerk(t: f64) -> f64 {
	let t = clamp01(t);
	t * t * t * (10.0 + t * (6.0 * t - 15.0))
}
/// poseEase(name, a = 1): inout as far as a toward the minimum-jerk curve; any other name its EASE curve.
pub fn pose_ease(name: Ease, a: f64, t: f64) -> f64 {
	if name == Ease::Inout && a > 0.0 {
		smooth(t) + a * (min_jerk(t) - smooth(t))
	} else {
		name.at(t)
	}
}
pub fn to_jerk(mean: f64, most: f64) -> f64 {
	clamp01((most / mean - 1.5) / 0.375)
}

// ---- rig17.js quaternions ----

pub const Q_IDENTITY: Q = [0.0, 0.0, 0.0, 1.0];
pub fn q_conj(q: Q) -> Q {
	[-q[0], -q[1], -q[2], q[3]]
}
pub fn q_mul(a: Q, b: Q) -> Q {
	[
		a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
		a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
		a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
		a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
	]
}
/// qRotate, term for term (the zero products of the JS are kept: 0 * x can be -0 or NaN).
pub fn q_rotate(q: Q, v: V3) -> V3 {
	let (a0, a1, a2, a3, v0, v1, v2) = (q[0], q[1], q[2], q[3], v[0], v[1], v[2]);
	let t0 = a3 * v0 + a0 * 0.0 + a1 * v2 - a2 * v1;
	let t1 = a3 * v1 - a0 * v2 + a1 * 0.0 + a2 * v0;
	let t2 = a3 * v2 + a0 * v1 - a1 * v0 + a2 * 0.0;
	let t3 = a3 * 0.0 - a0 * v0 - a1 * v1 - a2 * v2;
	let (c0, c1, c2) = (-a0, -a1, -a2);
	[t3 * c0 + t0 * a3 + t1 * c2 - t2 * c1, t3 * c1 - t0 * c2 + t1 * a3 + t2 * c0, t3 * c2 + t0 * c1 - t1 * c0 + t2 * a3]
}
pub fn q_axis_angle(axis: V3, angle: f64) -> Q {
	let s = sin(angle / 2.0);
	[axis[0] * s, axis[1] * s, axis[2] * s, cos(angle / 2.0)]
}
pub fn q_x(a: f64) -> Q {
	q_axis_angle(X, a)
}
pub fn q_y(a: f64) -> Q {
	q_axis_angle(Y, a)
}
pub fn q_z(a: f64) -> Q {
	q_axis_angle(Z, a)
}
/// qSlerp for two 4-arrays.
pub fn q_slerp(a: Q, b: Q, t: f64) -> Q {
	let mut b = b;
	let mut d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
	if d < 0.0 {
		b = [-b[0], -b[1], -b[2], -b[3]];
		d = -d;
	}
	let (mut wa, mut wb) = (1.0 - t, t);
	if d < 0.9995 {
		let th = acos(d);
		let s = sin(th);
		wa = sin((1.0 - t) * th) / s;
		wb = sin(t * th) / s;
	}
	let (q0, q1, q2, q3) = (a[0] * wa + b[0] * wb, a[1] * wa + b[1] * wb, a[2] * wa + b[2] * wb, a[3] * wa + b[3] * wb);
	let l = hypot(&[q0, q1, q2, q3]);
	[q0 / l, q1 / l, q2 / l, q3 / l]
}
/// Quaternion of the rotation matrix whose columns are the orthonormal, right-handed x, y, z.
pub fn q_basis(x: V3, y: V3, z: V3) -> Q {
	let tr = x[0] + y[1] + z[2];
	let q = if tr > 0.0 {
		let s = sqrt(tr + 1.0) * 2.0;
		[(y[2] - z[1]) / s, (z[0] - x[2]) / s, (x[1] - y[0]) / s, s / 4.0]
	} else if x[0] > y[1] && x[0] > z[2] {
		let s = sqrt(1.0 + x[0] - y[1] - z[2]) * 2.0;
		[s / 4.0, (y[0] + x[1]) / s, (z[0] + x[2]) / s, (y[2] - z[1]) / s]
	} else if y[1] > z[2] {
		let s = sqrt(1.0 + y[1] - x[0] - z[2]) * 2.0;
		[(y[0] + x[1]) / s, s / 4.0, (z[1] + y[2]) / s, (z[0] - x[2]) / s]
	} else {
		let s = sqrt(1.0 + z[2] - x[0] - y[1]) * 2.0;
		[(z[0] + x[2]) / s, (z[1] + y[2]) / s, s / 4.0, (x[1] - y[0]) / s]
	};
	let l = hypot(&q);
	[q[0] / l, q[1] / l, q[2] / l, q[3] / l]
}
/// qFrame: the frame whose first axis is `axis` and whose second is `pole` made square to it.
pub fn q_frame(axis: V3, pole: V3) -> Q {
	let x = norm(axis);
	let y0 = sub(pole, mul(x, dot(pole, x)));
	let l = len(y0);
	let y = if l < 1e-6 { norm(cross(x, if x[1].abs() < 0.9 { Y } else { Z })) } else if l > 1e-9 { mul(y0, 1.0 / l) } else { Y };
	q_basis(x, y, cross(x, y))
}
/// restFrame: qConj(qFrame(axis, pole)) (the JS keeps a list of the pairs it has worked out; the doubles are the same).
pub fn rest_frame(axis: V3, pole: V3) -> Q {
	q_conj(q_frame(axis, pole))
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn hypot_is_the_js_engines() {
		// values from node: Math.hypot(...)
		assert_eq!(hypot3(1.0, 2.0, 3.0).to_bits(), 3.741657386773941f64.to_bits());
		assert_eq!(hypot3(0.1, 0.2, 0.3).to_bits(), 0.37416573867739417f64.to_bits());
		assert_eq!(hypot(&[]), 0.0);
	}
	#[test]
	fn to_fixed_is_javascripts() {
		assert_eq!(to_fixed(0.125, 2), "0.13");
		assert_eq!(to_fixed(1.005, 2), "1.00");
		assert_eq!(to_fixed(-0.001, 2), "-0.00");
		assert_eq!(to_fixed(2.5, 0), "3");
		assert_eq!(to_fixed(-2.5, 0), "-3");
		assert_eq!(to_fixed(99.995, 2), "100.00");
		assert_eq!(to_fixed(9.995, 2), "9.99");
		assert_eq!(to_fixed(0.0, 1), "0.0");
	}
	#[test]
	fn round_and_min_max_are_javascripts() {
		assert!(round(-0.4).is_sign_negative());
		assert_eq!(round(2.5), 3.0);
		assert_eq!(round(-2.5), -2.0);
		assert!(max(-0.0, 0.0).is_sign_positive());
		assert!(min(0.0, -0.0).is_sign_negative());
		assert!(max(f64::NAN, 1.0).is_nan());
	}
}
