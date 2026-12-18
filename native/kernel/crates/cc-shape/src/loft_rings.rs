//! `src/sculpt-loft-rings.js` (225 lines). Lane shapes-recipe.
//! A loft's section outlines resampled into rings of one point count, bottom to top.

use crate::recipe_read::{f, hypot, js_round, max_of, min_of, points2, size_of, truthy};
use crate::Json;
use std::f64::consts::PI;

/// `loftRings(part)`: `{ rings, at }`, rings as `[x, y, z]` metres in the part's frame, `at` the ring each authored
/// section became. Shared boundary: lane shapes-cut (loft geometry).
#[derive(Clone, Debug, PartialEq)]
pub struct LoftRings {
	pub rings: Vec<Vec<[f64; 3]>>,
	pub at: Vec<usize>,
}

/// Samples per ring.
const RING_POINTS: usize = 48;
/// Rings per section-to-section span when smooth.
const SPAN_STEPS: usize = 6;
/// Curve samples per outline edge before resampling.
const CURVE_STEPS: usize = 8;
/// Segments per rounded corner of a rectangle section.
const CORNER_STEPS: usize = 6;

type P = [f64; 2];

fn lerp(a: P, b: P, t: f64) -> P {
	[a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

fn distance(a: P, b: P) -> f64 {
	hypot(&[b[0] - a[0], b[1] - a[1]])
}

/// `signedArea(ring)` of this file: twice the signed area in (x, z), positive from +x toward +z.
pub fn signed_area(ring: &[[f64; 2]]) -> f64 {
	let mut sum = 0.0;
	for i in 0..ring.len() {
		let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
		sum += a[0] * b[1] - b[0] * a[1];
	}
	sum
}

fn centroid(ring: &[P]) -> P {
	let (mut cx, mut cz) = (0.0, 0.0);
	for i in 0..ring.len() {
		let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
		let cross = a[0] * b[1] - b[0] * a[1];
		cx += (a[0] + b[0]) * cross;
		cz += (a[1] + b[1]) * cross;
	}
	let area = signed_area(ring);
	[cx / (3.0 * area), cz / (3.0 * area)]
}

/// Drops repeated points, including a last point that repeats the first.
fn dedupe(ring: &[P]) -> Vec<P> {
	let mut out: Vec<P> = ring.iter().enumerate().filter(|(i, p)| *i == 0 || distance(**p, ring[i - 1]) > 1e-9).map(|(_, p)| *p).collect();
	while out.len() > 1 && distance(out[0], out[out.len() - 1]) <= 1e-9 {
		out.pop();
	}
	out
}

/// w by d, centred on (x, z), corners rounded by roundness x half the short side.
fn rounded_rect(section: &Json) -> Vec<P> {
	let (w, d, x, z, roundness) = (f(section, "w"), f(section, "d"), f(section, "x"), f(section, "z"), f(section, "roundness"));
	let (hx, hz) = (w / 2.0, d / 2.0);
	let r = roundness * hx.min(hz);
	let steps = if r > 0.0 { CORNER_STEPS } else { 0 };
	let mut points = Vec::new();
	for (cx, cz, start) in [(hx - r, hz - r, 0.0), (r - hx, hz - r, 1.0), (r - hx, r - hz, 2.0), (hx - r, r - hz, 3.0)] {
		for i in 0..=steps {
			let angle = (start + if steps > 0 { i as f64 / steps as f64 } else { 0.5 }) * (PI / 2.0);
			points.push([x + cx + r * cc_doc::math::cos(angle), z + cz + r * cc_doc::math::sin(angle)]);
		}
	}
	points
}

/// A closed centripetal Catmull-Rom curve through `points` (three.js's formulation).
fn catmull_rom(points: &[P]) -> Vec<P> {
	let n = points.len();
	let mut out = Vec::new();
	for i in 0..n {
		let (p0, p1, p2, p3) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n], points[(i + 2) % n]);
		let mut dt1 = libm::sqrt(distance(p1, p2));
		let mut dt0 = libm::sqrt(distance(p0, p1));
		let mut dt2 = libm::sqrt(distance(p2, p3));
		if dt1 < 1e-4 {
			dt1 = 1.0;
		}
		if dt0 < 1e-4 {
			dt0 = dt1;
		}
		if dt2 < 1e-4 {
			dt2 = dt1;
		}
		let axis = |k: usize| {
			let t1 = ((p1[k] - p0[k]) / dt0 - (p2[k] - p0[k]) / (dt0 + dt1) + (p2[k] - p1[k]) / dt1) * dt1;
			let t2 = ((p2[k] - p1[k]) / dt1 - (p3[k] - p1[k]) / (dt1 + dt2) + (p3[k] - p2[k]) / dt2) * dt1;
			[p1[k], t1, -3.0 * p1[k] + 3.0 * p2[k] - 2.0 * t1 - t2, 2.0 * p1[k] - 2.0 * p2[k] + t1 + t2]
		};
		let (cx, cz) = (axis(0), axis(1));
		for s in 0..CURVE_STEPS {
			let t = s as f64 / CURVE_STEPS as f64;
			out.push([cx[0] + t * (cx[1] + t * (cx[2] + t * cx[3])), cz[0] + t * (cz[1] + t * (cz[2] + t * cz[3]))]);
		}
	}
	out
}

fn extent(ring: &[P], k: usize) -> [f64; 2] {
	[min_of(ring.iter().map(|p| p[k])), max_of(ring.iter().map(|p| p[k]))]
}

/// Maps the curve's box onto the outline's box.
fn fit_into(curve: &[P], outline: &[P]) -> Vec<P> {
	let ranges: Vec<([f64; 2], [f64; 2])> = (0..2).map(|k| (extent(curve, k), extent(outline, k))).collect();
	curve
		.iter()
		.map(|point| {
			let mut out = [0.0; 2];
			for k in 0..2 {
				let ([from0, from1], [to0, to1]) = ranges[k];
				let value = point[k];
				out[k] = if from1 - from0 > 1e-12 { to0 + ((value - from0) * (to1 - to0)) / (from1 - from0) } else { value };
			}
			out
		})
		.collect()
}

/// The ring rotated to start where the line x = centroid x leaves its front (+z).
fn start_at_front(ring: &[P]) -> Vec<P> {
	let cx = centroid(ring)[0];
	let mut best: Option<(usize, f64, f64)> = None;
	for i in 0..ring.len() {
		let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
		if (a[0] - cx) * (b[0] - cx) > 0.0 {
			continue;
		}
		let t = if a[0] == b[0] { 0.0 } else { (cx - a[0]) / (b[0] - a[0]) };
		let z = a[1] + (b[1] - a[1]) * t;
		if best.is_none_or(|(_, _, bz)| z > bz) {
			best = Some((i, t, z));
		}
	}
	let Some((i, t, _)) = best else { return ring.to_vec() };
	let start = lerp(ring[i], ring[(i + 1) % ring.len()], t);
	let mut rotated = vec![start];
	rotated.extend_from_slice(&ring[i + 1..]);
	rotated.extend_from_slice(&ring[..i + 1]);
	dedupe(&rotated)
}

/// `count` samples spaced evenly by arc length in the unit box; each sharp corner takes its nearest sample's place.
fn resample(ring: &[P], count: usize) -> Vec<P> {
	let n = ring.len();
	let span: Vec<f64> = (0..2).map(|k| crate::recipe_read::js_max(1e-9, extent(ring, k)[1] - extent(ring, k)[0])).collect();
	let lengths: Vec<f64> = ring.iter().enumerate().map(|(i, p)| hypot(&[(ring[(i + 1) % n][0] - p[0]) / span[0], (ring[(i + 1) % n][1] - p[1]) / span[1]])).collect();
	let total = lengths.iter().fold(0.0, |sum, l| sum + l);
	let mut out = Vec::with_capacity(count);
	let (mut edge, mut walked) = (0usize, 0.0);
	for j in 0..count {
		let target = (j as f64 / count as f64) * total;
		while edge < n - 1 && walked + lengths[edge] < target {
			walked += lengths[edge];
			edge += 1;
		}
		out.push(lerp(ring[edge], ring[(edge + 1) % n], if lengths[edge] > 0.0 { crate::recipe_read::js_min(1.0, (target - walked) / lengths[edge]) } else { 0.0 }));
	}
	let sharp_turn = cc_doc::math::cos(PI / 6.0);
	let mut taken: Vec<usize> = Vec::new();
	walked = 0.0;
	for (i, &point) in ring.iter().enumerate() {
		let (before, after) = (ring[(i + n - 1) % n], ring[(i + 1) % n]);
		let turn = ((point[0] - before[0]) * (after[0] - point[0]) + (point[1] - before[1]) * (after[1] - point[1])) / (distance(before, point) * distance(point, after));
		let k = js_round((walked / total) * count as f64) % count as f64;
		if turn < sharp_turn && k.is_finite() && !taken.contains(&(k as usize)) {
			taken.push(k as usize);
			out[k as usize] = point;
		}
		walked += lengths[i];
	}
	out
}

/// One section as RING_POINTS [x, z] fractions, wound the way LoftGeometry faces outward.
fn section_ring(section: &Json, smooth: bool) -> Vec<P> {
	let has_points = section.get("points").is_some_and(|p| !p.is_null());
	let outline = if has_points { points2(section.get("points")) } else { rounded_rect(section) };
	let mut ring = dedupe(&if has_points && smooth { fit_into(&catmull_rom(&outline), &outline) } else { outline.clone() });
	if signed_area(&ring) > 0.0 {
		ring.reverse();
	}
	resample(&start_at_front(&ring), RING_POINTS)
}

/// Fritsch-Carlson tangents, limited so each span stays monotone.
fn monotone_slopes(ys: &[f64], values: &[f64]) -> Vec<f64> {
	let n = ys.len();
	let delta: Vec<f64> = (0..n - 1).map(|k| (values[k + 1] - values[k]) / (ys[k + 1] - ys[k])).collect();
	let mut slopes: Vec<f64> = (0..n)
		.map(|k| {
			if k == 0 {
				delta[0]
			} else if k == n - 1 {
				delta[n - 2]
			} else if delta[k - 1] * delta[k] <= 0.0 {
				0.0
			} else {
				(delta[k - 1] + delta[k]) / 2.0
			}
		})
		.collect();
	for (k, &d) in delta.iter().enumerate() {
		if d == 0.0 {
			slopes[k] = 0.0;
			slopes[k + 1] = 0.0;
			continue;
		}
		let (a, b) = (slopes[k] / d, slopes[k + 1] / d);
		let s = a * a + b * b;
		if s > 9.0 {
			slopes[k] = (3.0 * a * d) / libm::sqrt(s);
			slopes[k + 1] = (3.0 * b * d) / libm::sqrt(s);
		}
	}
	slopes
}

#[allow(clippy::too_many_arguments)]
fn hermite(y0: f64, y1: f64, v0: f64, v1: f64, m0: f64, m1: f64, y: f64) -> f64 {
	let h = y1 - y0;
	let t = (y - y0) / h;
	let t2 = t * t;
	let t3 = t2 * t;
	(2.0 * t3 - 3.0 * t2 + 1.0) * v0 + (t3 - 2.0 * t2 + t) * h * m0 + (-2.0 * t3 + 3.0 * t2) * v1 + (t3 - t2) * h * m1
}

pub fn loft_rings(part: &Json) -> LoftRings {
	let [sx, sy, sz] = size_of(part);
	let smooth = truthy(part.get("smooth"));
	let list = part.get("sections").and_then(Json::as_arr).unwrap_or(&[]);
	let ys: Vec<f64> = list.iter().map(|s| f(s, "y")).collect();
	let sections: Vec<Vec<P>> = list.iter().map(|s| section_ring(s, smooth)).collect();
	let mut levels: Vec<(f64, Vec<P>)> = Vec::new();
	let mut at = Vec::new();
	if !smooth {
		for (k, ring) in sections.iter().enumerate() {
			at.push(levels.len());
			levels.push((ys[k], ring.clone()));
		}
	} else {
		let slopes: Vec<[Vec<f64>; 2]> = (0..sections[0].len())
			.map(|j| [0, 1].map(|axis| monotone_slopes(&ys, &sections.iter().map(|ring| ring[j][axis]).collect::<Vec<_>>())))
			.collect();
		for k in 0..ys.len() {
			at.push(levels.len());
			levels.push((ys[k], sections[k].clone()));
			if k == ys.len() - 1 {
				break;
			}
			for s in 1..SPAN_STEPS {
				let y = ys[k] + ((ys[k + 1] - ys[k]) * s as f64) / SPAN_STEPS as f64;
				let ring = (0..sections[k].len())
					.map(|j| [0, 1].map(|axis| hermite(ys[k], ys[k + 1], sections[k][j][axis], sections[k + 1][j][axis], slopes[j][axis][k], slopes[j][axis][k + 1], y)))
					.collect();
				levels.push((y, ring));
			}
		}
	}
	let rings = levels.into_iter().map(|(y, ring)| ring.into_iter().map(|[x, z]| [x * sx, (y - 0.5) * sy, z * sz]).collect()).collect();
	LoftRings { rings, at }
}
