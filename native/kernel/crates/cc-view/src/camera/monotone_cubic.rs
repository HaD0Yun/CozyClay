//! Port of `src/monotone-cubic.js` (40 lines at 251d40bb), which the crane profile (camera-follow.js
//! `craneHeightAt`) and the rail head's turns (camera-rail-head.js) read; ported here for them (screen-scene's
//! routes may call it). The JS is the specification.

/// JS `monotoneCubicAt(knots, x, read)` over `(t, value)` knots.
pub fn monotone_cubic_at(knots: &[(f64, f64)], x: f64) -> f64 {
	let last = knots.len() - 1;
	// Math.max / Math.min: a NaN position stays NaN (and so does the answer), as in the JS
	let clamped = super::three_math::js_max(knots[0].0, super::three_math::js_min(knots[last].0, x));
	if clamped <= knots[0].0 {
		return knots[0].1;
	}
	if clamped >= knots[last].0 {
		return knots[last].1;
	}
	let mut i = 0;
	while i < knots.len() - 2 && clamped > knots[i + 1].0 {
		i += 1;
	}
	let (p0, p1) = (knots[i], knots[i + 1]);
	let h = p1.0 - p0.0;
	if h < 1e-9 {
		return p1.1;
	}
	let (v0, v1) = (p0.1, p1.1);
	let secant = |a: (f64, f64), b: (f64, f64)| (b.1 - a.1) / (b.0 - a.0).max(1e-9);
	let d = secant(p0, p1);
	let mono = |sa: f64, sb: f64| if sa * sb <= 0.0 { 0.0 } else { (2.0 * sa * sb) / (sa + sb) };
	let m0 = if i > 0 { mono(secant(knots[i - 1], p0), d) } else { d };
	let m1 = if i < knots.len() - 2 { mono(d, secant(p1, knots[i + 2])) } else { d };
	let u = (clamped - p0.0) / h;
	let u2 = u * u;
	let u3 = u2 * u;
	(2.0 * u3 - 3.0 * u2 + 1.0) * v0 + (u3 - 2.0 * u2 + u) * h * m0 + (-2.0 * u3 + 3.0 * u2) * v1 + (u3 - u2) * h * m1
}
