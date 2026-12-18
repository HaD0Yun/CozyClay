//! src/motion3/hold-plan.js (C14, lane K8): the arms' paths over a keyed span. A cost per frame on the pose that frame
//! starts from, and the path minimises, over all frames at once, the cost of each frame plus SMOOTH times the squared
//! acceleration of the point that choice moves (the elbow). Solved by NEWTON Gauss-Newton steps from each frame's soft
//! minimum, each a banded (5-diagonal) linear solve. steady_path: a path that jumps is solved again from the cheapest
//! path that never turns more than JUMP a frame (continuous_path), and if the cost pulls that back into a jump, with the
//! smoothing BOOST times stronger around it.
//! polePlan stays in the JS until compiler/hold.js holdLandscape is Rust (the compiler lane): it is these functions
//! over that landscape.
use crate::v3::compiler::math::{add, angle, dot, len, scale, sub, V};
use crate::v3::jsv;
use cc_doc::math as m;

const SMOOTH: f64 = 1000.0;
const NEWTON: usize = 4;
const STEP: f64 = 0.03;
const MAX_STEP: f64 = 0.6;
const MIN_CURVE: f64 = 0.05;
const SIGMA: f64 = 2.0;
const JUMP: f64 = 45.0;
const SPIKE: f64 = 2.0;
const FLOOR: f64 = 0.05;
const TURN: f64 = 10.0;
const OVER_TURN: f64 = 400.0;
const BOOST: f64 = 16.0;
const AROUND: f64 = 4.0;

/// The poles continuous_path reads (radians from the landscape's th 0), 5 deg apart.
pub fn pole_grid() -> Vec<f64> {
	(0..72).map(|i| (2.0 * m::PI * i as f64) / 72.0 - m::PI).collect()
}

/// Solve the symmetric 5-diagonal system A x = b; a[i][k] is the entry (i, i + k - 2).
fn solve_band(a: &mut [[f64; 5]], b: &[f64]) -> Vec<f64> {
	let n = b.len();
	let mut x = b.to_vec();
	for i in 0..n {
		for j in i + 1..=(i + 2).min(n.saturating_sub(1)) {
			let mm = a[j][i + 2 - j] / a[i][2];
			for k in i..=(i + 2).min(n - 1) {
				a[j][k + 2 - j] -= mm * a[i][k + 2 - i];
			}
			x[j] -= mm * x[i];
		}
	}
	for i in (0..n).rev() {
		for k in i + 1..=(i + 2).min(n - 1) {
			x[i] -= a[i][k + 2 - i] * x[k];
		}
		x[i] /= a[i][2];
	}
	x
}

/// The angle per frame that minimises sum cost(i, x_i) + SMOOTH * sum weight_r |P(r) - 2 P(r+1) + P(r+2)|^2 with
/// P(i) = point(i, x_i), from x0 (unwrapped here so neighbours differ by less than half a turn); weight 1 when None.
pub fn smooth_path(cost: &dyn Fn(usize, f64) -> f64, point: &dyn Fn(usize, f64) -> V, x0: &[f64], weight: Option<&[f64]>) -> Vec<f64> {
	let n = x0.len();
	let mut x = x0.to_vec();
	for i in 1..n {
		x[i] = x[i - 1] + m::atan2(m::sin(x[i] - x[i - 1]), m::cos(x[i] - x[i - 1]));
	}
	let mut it = 0;
	while it < NEWTON && n > 2 {
		let mut a = vec![[0.0f64; 5]; n];
		let mut b = vec![0.0f64; n];
		for (i, &t) in x.iter().enumerate() {
			let (c0, cp, cm) = (cost(i, t), cost(i, t + STEP), cost(i, t - STEP));
			a[i][2] = jsv::max(MIN_CURVE, (cp + cm - 2.0 * c0) / (STEP * STEP));
			b[i] = -(cp - cm) / (2.0 * STEP);
		}
		// linearised: the point moves along tan = dP/dx
		let p: Vec<V> = x.iter().enumerate().map(|(i, &t)| point(i, t)).collect();
		let tan: Vec<V> = x.iter().enumerate().map(|(i, &t)| scale(sub(point(i, t + STEP), point(i, t - STEP)), 1.0 / (2.0 * STEP))).collect();
		let c = [1.0, -2.0, 1.0];
		let mut r = 0;
		while r + 2 < n {
			let acc = add(sub(p[r], scale(p[r + 1], 2.0)), p[r + 2]);
			let k = match weight { Some(w) => 2.0 * SMOOTH * w[r], None => 2.0 * SMOOTH };
			for pp in 0..3 {
				b[r + pp] -= k * c[pp] * dot(acc, tan[r + pp]);
				for q in 0..3 {
					a[r + pp][q + 2 - pp] += k * c[pp] * c[q] * dot(tan[r + pp], tan[r + q]);
				}
			}
			r += 1;
		}
		let step = solve_band(&mut a, &b);
		for i in 0..n {
			x[i] += jsv::max(-MAX_STEP, jsv::min(MAX_STEP, step[i]));
		}
		it += 1;
	}
	x
}

/// The frames i where the path jumps from i to i + 1: dir turns more than JUMP deg and the point moves more than SPIKE
/// times as far as in the frame before or after, and more than FLOOR m.
fn jumps_in(x: &[f64], dir: &dyn Fn(usize, f64) -> V, point: &dyn Fn(usize, f64) -> V) -> Vec<usize> {
	let p: Vec<V> = x.iter().enumerate().map(|(i, &t)| point(i, t)).collect();
	let step = |i: isize| if i >= 0 && (i as usize) + 1 < p.len() { len(sub(p[i as usize + 1], p[i as usize])) } else { 0.0 };
	(0..x.len().saturating_sub(1))
		.filter(|&i| {
			let s = step(i as isize);
			s > FLOOR && s > SPIKE * jsv::max(step(i as isize - 1), step(i as isize + 1)) && angle(dir(i, x[i]), dir(i + 1, x[i + 1])) > JUMP
		})
		.collect()
}

/// The path over the candidate angles `grid` minimising sum cost + TURN * a^2 (+ OVER_TURN * (a - JUMP)^2 past JUMP),
/// a the turn of dir between neighbouring frames (dynamic programming).
fn continuous_path(cost: &dyn Fn(usize, f64) -> f64, dir: &dyn Fn(usize, f64) -> V, n: usize, grid: &[f64]) -> Vec<f64> {
	let kk = grid.len();
	let lim = JUMP * m::PI / 180.0;
	let cc: Vec<Vec<f64>> = (0..n).map(|i| grid.iter().map(|&t| cost(i, t)).collect()).collect();
	let u: Vec<Vec<V>> = (0..n).map(|i| grid.iter().map(|&t| dir(i, t)).collect()).collect();
	let mut total = cc[0].clone();
	let mut back: Vec<Vec<usize>> = Vec::new();
	for i in 1..n {
		let mut next = vec![0.0; kk];
		let mut from = vec![0usize; kk];
		for k in 0..kk {
			let mut best = f64::INFINITY;
			for j in 0..kk {
				let a = m::acos(jsv::max(-1.0, jsv::min(1.0, dot(u[i - 1][j], u[i][k]))));
				let t = total[j] + TURN * a * a + if a > lim { OVER_TURN * (a - lim).powi(2) } else { 0.0 };
				if t < best {
					best = t;
					from[k] = j;
				}
			}
			next[k] = best + cc[i][k];
		}
		back.push(from);
		total = next;
	}
	let mut pick = vec![0usize; n];
	let low = total.iter().cloned().fold(f64::INFINITY, jsv::min);
	pick[n - 1] = total.iter().position(|&t| t == low).unwrap_or(usize::MAX);
	for i in (1..n).rev() {
		pick[i - 1] = back[i - 1][pick[i]];
	}
	pick.into_iter().map(|k| grid[k]).collect()
}

/// smooth_path that never jumps: dir(i, x) the world direction choice x gives frame i, grid the candidate angles.
pub fn steady_path(cost: &dyn Fn(usize, f64) -> f64, point: &dyn Fn(usize, f64) -> V, x0: &[f64], dir: &dyn Fn(usize, f64) -> V, grid: &[f64]) -> Vec<f64> {
	let x = smooth_path(cost, point, x0, None);
	if jumps_in(&x, dir, point).is_empty() {
		return x;
	}
	let y0 = continuous_path(cost, dir, x.len(), grid);
	let y = smooth_path(cost, point, &y0, None);
	let jumps = jumps_in(&y, dir, point);
	if jumps.is_empty() {
		return y;
	}
	let weight: Vec<f64> = (0..y.len().saturating_sub(2))
		.map(|r| if jumps.iter().any(|&j| j as f64 >= r as f64 - AROUND && j as f64 <= r as f64 + 1.0 + AROUND) { BOOST } else { 1.0 })
		.collect();
	let z = smooth_path(cost, point, &y0, Some(&weight));
	if jumps_in(&z, dir, point).is_empty() { z } else { x }
}

/// Values over frames in a row, smoothed by a Gaussian of SIGMA frames (the weights renormalised at the ends).
pub fn smoothed(v: &[f64]) -> Vec<f64> {
	let reach = (3.0 * SIGMA) as usize;
	(0..v.len())
		.map(|i| {
			let (mut sum, mut wsum) = (0.0, 0.0);
			for j in i.saturating_sub(reach)..=(i + reach).min(v.len() - 1) {
				let d = j as f64 - i as f64;
				let g = m::exp(-(d * d) / (2.0 * SIGMA * SIGMA));
				sum += g * v[j];
				wsum += g;
			}
			sum / wsum
		})
		.collect()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn paths_as_the_js() {
		// a cost whose minimum is 0.5 rad on every frame, a point on a unit circle: the path settles there
		let cost = |_: usize, t: f64| (t - 0.5) * (t - 0.5);
		let point = |_: usize, t: f64| [m::cos(t), m::sin(t), 0.0];
		let x = smooth_path(&cost, &point, &[0.0, 0.2, 0.4, 0.6, 0.8], None);
		assert!(x.iter().all(|t| (t - 0.5).abs() < 0.05), "{x:?}");
		let y = steady_path(&cost, &point, &[0.4; 6], &point, &pole_grid());
		assert!(y.iter().all(|t| (t - 0.5).abs() < 0.05), "{y:?}");
		let s = smoothed(&[0.0, 0.0, 1.0, 0.0, 0.0]);
		assert!((s.iter().sum::<f64>() - 1.0).abs() < 0.2 && s[2] < 1.0 && s[2] > s[0]);
	}
}

// ---- lane rest-core: polePlan, now that compiler/hold.js holdLandscape is Rust (object_keys.rs calls it)
/// polePlan(sk, side, frames, frameAt): the holding elbow's planned pole per frame, f -> world direction, over `frames`
/// (ascending and contiguous, the frames the keys lead). frame_at(f) -> (the plain pose of frame f, what the hand holds
/// there).
pub fn pole_plan(
	sk: &crate::v3::compiler::skeleton::Skeleton,
	side: &str,
	frames: &[i64],
	frame_at: &mut dyn FnMut(i64) -> Result<(std::rc::Rc<crate::v3::compiler::skeleton::State>, crate::v3::compiler::hold::Held), String>,
) -> Result<std::collections::BTreeMap<i64, V>, String> {
	let mut lands = Vec::with_capacity(frames.len());
	for &f in frames {
		let (s, held) = frame_at(f)?;
		lands.push(crate::v3::compiler::hold::hold_landscape(sk, &s, side, &held));
	}
	let x0: Vec<f64> = lands.iter().map(|l| l.softmin()).collect();
	let th = steady_path(&|i, t| lands[i].at(t).cost, &|i, t| lands[i].at(t).elbow, &x0, &|i, t| lands[i].at(t).pv, &pole_grid());
	Ok(frames.iter().enumerate().map(|(i, &f)| (f, lands[i].at(th[i]).pv)).collect())
}
