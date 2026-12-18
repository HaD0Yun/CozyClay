//! src/motion3/compiler/gait-rhythm.js: the walk's rhythm. When each step lifts off, how long the foot is in the air,
//! how far it goes, how high it lifts and how much the arms swing: build-up, slow-down, a quicker side, step-to-step
//! variation and slower, shorter steps in a turn; deterministic (a hash of the walk's parameters) and zero-sum.
use super::overlap::{fnv, mulberry};
use crate::math as jm;

fn clamp(x: f64, a: f64, b: f64) -> f64 {
	jm::min(b, jm::max(a, x))
}

/// text -> a generator of numbers in [-1, 1) (FNV-1a hash, then mulberry32).
struct Noise(u32);
impl Noise {
	fn next(&mut self) -> f64 {
		self.0 = self.0.wrapping_add(0x6d2b79f5);
		mulberry(self.0) * 2.0 - 1.0
	}
}

// Sizes at vary 1, as fractions of the step's time or length.
const TIME_NOISE: f64 = 0.02;
const TIME_SIDE: f64 = 0.03;
const TIME_FIRST: f64 = 0.22;
const TIME_SECOND: f64 = 0.08;
const TIME_LAST: f64 = 0.22;
const TIME_BEFORE_LAST: f64 = 0.08;
const TIME_TURN: f64 = 0.0;
const LENGTH_NOISE: f64 = 0.025;
const LENGTH_SIDE: f64 = 0.012;
const LENGTH_STRIDE: f64 = 0.035;
const LENGTH_SECOND: f64 = 0.05;
const LENGTH_BEFORE_LAST: f64 = 0.06;
const LENGTH_TURN: f64 = 0.06;
const LIFT_NOISE: f64 = 0.1;
const LIFT_FIRST: f64 = 0.1;
const LIFT_LAST: f64 = 0.25;
const ARM: f64 = 0.1;
/// frames the closing step may swing longer than swing
const CLOSE: f64 = 3.0;
/// degrees turned in one step at which a step is as slow and short as a turn makes it
const TURN_FULL: f64 = 60.0;

/// The walk's fields the rhythm reads.
#[derive(Clone, Copy, Debug)]
pub struct WalkFields {
	pub steps: usize,
	pub vary: f64,
	pub first_step: f64,
	pub step: f64,
	pub period: f64,
	pub swing: f64,
	pub lift: f64,
}

/// Per step: lift-off frame after f0 + 16, frames in the air, metres advanced, lift height and arm swing factor.
#[derive(Clone, Debug, PartialEq)]
pub struct Rhythm {
	pub lift: Vec<f64>,
	pub air: Vec<f64>,
	pub inc: Vec<f64>,
	pub height: Vec<f64>,
	pub arm: Vec<f64>,
}

/// walkRhythm(W, { s0, turn, seed }).
pub fn walk_rhythm(w: &WalkFields, s0: f64, turn: &dyn Fn(f64, f64) -> f64, seed: &str) -> Rhythm {
	let n = w.steps;
	let v = clamp(w.vary, 0.0, 2.0);
	let mut noise = Noise(fnv(seed));
	struct Row {
		time: f64,
		length: f64,
		lift: f64,
		arm: f64,
	}
	let rows: Vec<Row> = (0..n).map(|_| Row { time: noise.next(), length: noise.next(), lift: noise.next(), arm: noise.next() }).collect();
	let quick = if noise.next() < 0.0 { 1.0 } else { -1.0 };
	let side = |i: usize| if i % 2 == 0 { quick } else { -quick };
	// one draw per stride (steps 1-2, 3-4, ...), after the step draws so those stay as they were
	let strides: Vec<f64> = (0..n.div_ceil(2)).map(|_| noise.next()).collect();
	// strides[Math.floor((i - 1) / 2)] (i >= 1 for a middle stride)
	let stride_of = |i: usize| strides[(i - 1) / 2];
	let inc0: Vec<f64> = (0..n).map(|i| if i == n - 1 { 0.0 } else if i == 0 { w.first_step } else { w.step }).collect();
	let mut s = s0;
	let turned: Vec<f64> = inc0
		.iter()
		.map(|d| {
			let deg = turn(s, s + d).abs();
			s += d;
			jm::min(1.0, deg / TURN_FULL)
		})
		.collect();
	let long = n >= 4;
	// time: a share of the walk's steps * period frames per step, the shares summing to steps
	let share: Vec<f64> = rows
		.iter()
		.enumerate()
		.map(|(i, r)| {
			if n < 2 {
				return 1.0;
			}
			let ends = if i == 0 || i == n - 1 { 0.5 } else { 1.0 };
			let mut x = ends * (TIME_NOISE * r.time + TIME_SIDE * side(i)) + TIME_TURN * turned[i];
			if i == 0 {
				x += TIME_FIRST * (1.0 - turned[0]);
			}
			if i == 1 && long {
				x += TIME_SECOND;
			}
			if i == n - 1 {
				x += TIME_LAST;
			}
			if i + 2 == n && long {
				x += TIME_BEFORE_LAST;
			}
			1.0 + v * x
		})
		.collect();
	let total: f64 = share.iter().fold(0.0, |a, b| a + b);
	let span = n as f64 * w.period;
	let mut lift = Vec::with_capacity(n);
	let mut t = 0.0;
	for sh in &share {
		lift.push(jm::round(t));
		t += (span * sh) / total;
	}
	let support = w.period - w.swing;
	let air: Vec<f64> = lift
		.iter()
		.enumerate()
		.map(|(i, &t)| {
			if v == 0.0 {
				return w.swing;
			}
			let gap = (if i < n - 1 { lift[i + 1] } else { span }) - t;
			jm::min_of(&[gap - 2.0, jm::max(w.swing, gap - support), if i == n - 1 { w.swing + CLOSE } else { f64::INFINITY }])
		})
		.collect();
	// length: the middle strides (not the first, not the closing one) keep their sum
	let mid: Vec<bool> = (0..n).map(|i| i > 0 && i < n - 1).collect();
	let g: Vec<f64> = rows
		.iter()
		.enumerate()
		.map(|(i, r)| {
			if !mid[i] {
				return 1.0;
			}
			let mut x = LENGTH_NOISE * (0.7 * r.length + 0.3 * r.time) + LENGTH_SIDE * side(i) + LENGTH_STRIDE * stride_of(i) - LENGTH_TURN * turned[i];
			if i == 1 && long {
				x -= LENGTH_SECOND;
			}
			if i + 2 == n && long {
				x -= LENGTH_BEFORE_LAST;
			}
			1.0 + v * x
		})
		.collect();
	let count = mid.iter().filter(|m| **m).count() as f64;
	let sum = g.iter().enumerate().fold(0.0, |a, (i, b)| a + if mid[i] { *b } else { 0.0 });
	let inc: Vec<f64> = inc0.iter().enumerate().map(|(i, d)| if mid[i] && v > 0.0 { (d * g[i] * count) / sum } else { *d }).collect();
	let height: Vec<f64> = rows
		.iter()
		.enumerate()
		.map(|(i, r)| w.lift * (1.0 + v * (LIFT_NOISE * r.lift - if i == 0 { LIFT_FIRST } else { 0.0 } - if i == n - 1 && n > 1 { LIFT_LAST } else { 0.0 })))
		.collect();
	let arm: Vec<f64> = rows.iter().map(|r| 1.0 + v * ARM * r.arm).collect();
	Rhythm { lift, air, inc, height, arm }
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn metronome_at_vary_zero() {
		let w = WalkFields { steps: 6, vary: 0.0, first_step: 0.4, step: 0.5, period: 20.0, swing: 14.0, lift: 0.08 };
		let r = walk_rhythm(&w, 0.07, &|_, _| 0.0, "x");
		assert_eq!(r.lift, vec![0.0, 20.0, 40.0, 60.0, 80.0, 100.0]);
		assert_eq!(r.air, vec![14.0; 6]);
		assert_eq!(r.inc, vec![0.4, 0.5, 0.5, 0.5, 0.5, 0.0]);
		let w = WalkFields { vary: 1.0, ..w };
		let r = walk_rhythm(&w, 0.07, &|_, _| 0.0, "seed");
		let mid: f64 = r.inc[1..5].iter().sum();
		assert!((mid - 2.0).abs() < 1e-12);
		assert_eq!(r.lift[0], 0.0);
	}
}
