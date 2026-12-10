//! src/motion3/compiler/walk-pelvis.js: the walk's hips, heel rise and swings, hips first, the way a person walks.
//! fitPelvis: the hips' height as high as the legs holding them allow with the knee a person keeps through stance, on a
//! C2 spline through a trough at each strike and the highest point between; fitTrail: the planted foot's heel rises
//! about the ball just as far as the leg needs; fitSwing: each swing on a clamped cubic spline through walk.rs's swing
//! keys into the strike, its pitch following the shank.
use std::collections::HashSet;

use super::channels::{bake_channels, Baked, Flow, Key};
use super::math::{add, apply, dot, len, rx, ry, rz, scale, sub, V3};
use super::pose::{Ch, Chans};
use super::skeleton::{sole_heel, Skeleton};
use crate::math as jm;

const KNEE_STRIKE: f64 = 18.0;
const KNEE_LOAD: f64 = 22.0;
const KNEE_MID: f64 = 7.0;
const KNEE_TOEOFF: f64 = 45.0;
const TRAIL_POW: f64 = 1.0;
const LOAD_SPAN: f64 = 0.4;
const PITCH_MAX: f64 = 50.0;
const PITCH_RATE: f64 = 15.0;
const SLOW: f64 = 13.0;
const FAST: f64 = 9.0;
const FAST_STRIKE: f64 = 4.0;
const FAST_LOAD: f64 = 4.0;
const FAST_MID: f64 = 3.0;
const FAST_TOE_OFF: f64 = 5.0;
const STROLL_STRIKE: f64 = 2.0;
const STROLL_LOAD: f64 = 14.0;
const STROLL_MID: f64 = 7.0;
const STROLL_TOE_OFF: f64 = 48.0;
const STROLL_POW: f64 = 1.8;
const PACE: [f64; 2] = [1.0, 2.2];
/// 0 at a stroll's pace, 1 at a brisk walk's, smooth between.
pub fn brisk(pace: Option<f64>) -> f64 {
	let t = jm::min(1.0, jm::max(0.0, (pace.unwrap_or(PACE[1]) - PACE[0]) / (PACE[1] - PACE[0])));
	t * t * (3.0 - 2.0 * t)
}
const SOFT: f64 = 0.004;
const EASE: f64 = 8.0;
const BELOW_STAND: f64 = 0.008;
const REACH_IN: f64 = 0.35;
const MARGIN: f64 = 0.001;
const XZ_BLUR: i64 = 2;
const TROUGH_SPAN: f64 = 0.25;
const PEAK: [f64; 2] = [0.25, 0.5];
const CURVE: f64 = 0.008;
fn smoother(t: f64) -> f64 {
	t * t * t * (t * (6.0 * t - 15.0) + 10.0)
}

/// A foot's span on the ground: from a (a heel strike, or f0) to b (its lift-off); heel the frame its heel starts up,
/// ball, yw and flat the planted foot's ball, heading and ankle, free the frame the hips pass over it.
#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
	pub a: f64,
	pub b: f64,
	pub strike: bool,
	pub heel: Option<f64>,
	pub ball: Option<V3>,
	pub yw: Option<f64>,
	pub flat: Option<V3>,
	pub free: Option<f64>,
}
impl Ground {
	pub fn new(a: f64, strike: bool) -> Ground {
		Ground { a, b: f64::INFINITY, strike, heel: None, ball: None, yw: None, flat: None, free: None }
	}
}

/// A foot pitched `deg` about a point on the ground (its heel or ball), heading yw: where the ankle goes.
pub fn pivot(p: V3, yw: f64, deg: f64, from: V3) -> V3 {
	add(p, apply(&ry(yw), apply(&rx(deg), apply(&ry(-yw), sub(from, p)))))
}

struct Leg {
	a: f64,
	b: f64,
	hip_off: [V3; 2],
	strike: f64,
	load: f64,
	mid: f64,
	toe_off: f64,
	pow: f64,
}
impl Leg {
	fn reach(&self, deg: f64) -> f64 {
		jm::sqrt(self.a * self.a + self.b * self.b + 2.0 * self.a * self.b * jm::cos((deg * jm::PI) / 180.0))
	}
	fn trail(&self, u: f64) -> f64 {
		self.mid + (self.toe_off - self.mid) * jm::pow(jm::min(1.0, jm::max(0.0, u)), self.pow)
	}
}

/// The leg's reach at a knee flexion, the hip joints from the hips, and the knee schedule of a walk of this period.
fn leg_of(sk: &Skeleton, period: f64, pace: f64) -> Leg {
	let p = &sk.rest_world_pos;
	let a = len(sub(p[sk.i("LeftLeg")], p[sk.i("LeftUpLeg")]));
	let b = len(sub(p[sk.i("LeftFoot")], p[sk.i("LeftLeg")]));
	let q = jm::min(1.0, jm::max(0.0, (SLOW - period) / (SLOW - FAST)));
	let u = brisk(Some(pace));
	let mix = |s: f64, k: f64| s + (k - s) * u;
	Leg {
		a,
		b,
		hip_off: [sub(p[sk.i("LeftUpLeg")], p[sk.i("Hips")]), sub(p[sk.i("RightUpLeg")], p[sk.i("Hips")])],
		strike: mix(STROLL_STRIKE, KNEE_STRIKE) + q * FAST_STRIKE,
		load: mix(STROLL_LOAD, KNEE_LOAD) + q * FAST_LOAD,
		mid: mix(STROLL_MID, KNEE_MID) + q * FAST_MID,
		toe_off: mix(STROLL_TOE_OFF, KNEE_TOEOFF) + q * FAST_TOE_OFF,
		pow: mix(STROLL_POW, TRAIL_POW),
	}
}

fn num_at(ch: &Baked, name: &str, f: f64) -> Option<f64> {
	if f < 0.0 || f.fract() != 0.0 {
		return None;
	}
	ch.get(name).and_then(|v| v.get(f as usize)).and_then(Ch::as_num)
}
fn v3_at(ch: &Baked, name: &str, f: f64) -> V3 {
	if f < 0.0 || f.fract() != 0.0 {
		return [f64::NAN; 3];
	}
	ch.v3_at(name, f as usize).unwrap_or([f64::NAN; 3])
}
fn hip_at(ch: &Baked, f: f64, off: V3) -> V3 {
	add(v3_at(ch, "root", f), apply(&ry(num_at(ch, "yaw", f).unwrap_or(0.0)), apply(&rz(num_at(ch, "roll", f).unwrap_or(0.0)), off)))
}

/// /\ step \d+$/
fn step_tagged(src: &str) -> bool {
	let digits = src.bytes().rev().take_while(u8::is_ascii_digit).count();
	digits > 0 && src[..src.len() - digits].ends_with(" step ")
}

/// Appends a root key per frame between f0 and end to `out` (the walk's keys): the hips' height from the legs on the
/// ground; across the floor the walk's path, blurred.
#[allow(clippy::too_many_arguments)]
pub fn fit_pelvis(sk: &Skeleton, out: &mut Vec<Key>, f0: f64, end: f64, period: f64, pace: f64, ground: &mut [Vec<Ground>; 2], start: &str) {
	let p = &sk.rest_world_pos;
	let leg = leg_of(sk, period, pace);
	let lead = jm::max(2.0, jm::round(REACH_IN * period));
	let knee = |g: &Ground, f: f64| -> f64 {
		if f < g.a {
			return leg.strike;
		}
		if let Some(heel) = g.heel {
			if f >= heel {
				return leg.trail((f - heel) / jm::max(1.0, g.b - heel));
			}
		}
		// loading: from the strike's knee up to the loading peak half way through LOAD_SPAN, then down to mid-stance's
		let u = (f - g.a) / period / LOAD_SPAN;
		if g.strike && u < 1.0 {
			let from = if u < 0.5 { leg.strike } else { leg.mid };
			from + (leg.load - from) * jm::sin(jm::PI * u)
		} else {
			leg.mid
		}
	};
	let ch = bake_channels(out, (end + 1.0) as usize, &Flow::default());
	let top = p[sk.i("Hips")][1] - BELOW_STAND;
	let n = (end + 1.0) as usize;
	// the path across the floor, blurred twice (ends held), so the forward speed has no kink
	let mut xz: Vec<[f64; 2]> = (0..n).map(|f| { let r = v3_at(&ch, "root", f as f64); [r[0], r[2]] }).collect();
	for _ in 0..2 {
		let prev = xz.clone();
		xz = prev
			.iter()
			.enumerate()
			.map(|(f, pt)| {
				let f = f as f64;
				if f <= f0 || f >= end {
					return *pt;
				}
				let (mut sx, mut sz, mut w) = (0.0, 0.0, 0.0);
				for d in -3 * XZ_BLUR..=3 * XZ_BLUR {
					let g = jm::min(end, jm::max(f0, f + d as f64)) as usize;
					let k = jm::exp(-((d * d) as f64) / (2.0 * (XZ_BLUR * XZ_BLUR) as f64));
					sx += k * prev[g][0];
					sz += k * prev[g][1];
					w += k;
				}
				let t = jm::min_of(&[1.0, (f - f0) / EASE, (end - f) / EASE]);
				let e = t * t * (3.0 - 2.0 * t);
				[pt[0] + (sx / w - pt[0]) * e, pt[1] + (sz / w - pt[1]) * e]
			})
			.collect();
	}
	// the frame the hips pass over each planted foot (its ankle along the foot's heading)
	for side in ground.iter_mut() {
		for g in side.iter_mut() {
			let (Some(heel), Some(flat)) = (g.heel, g.flat) else { continue };
			let fw = apply(&ry(g.yw.unwrap_or(f64::NAN)), [0.0, 0.0, 1.0]);
			let mut f = jm::max(f0 + 1.0, g.a);
			while f < heel && (xz[f as usize][0] - flat[0]) * fw[0] + (xz[f as usize][1] - flat[2]) * fw[2] < 0.0 {
				f += 1.0;
			}
			g.free = Some(f);
		}
	}
	// the highest the hips may be at frame f, eased in from the pose before the walk and out into the stand after it
	let limit = |f: f64| -> f64 {
		let fi = f as usize;
		let r = v3_at(&ch, "root", f);
		let root = [xz[fi][0], r[1], xz[fi][1]];
		let yaw = num_at(&ch, "yaw", f).unwrap_or(0.0);
		let roll = num_at(&ch, "roll", f).unwrap_or(0.0);
		let mut ys = Vec::new();
		for (si, k) in ["l", "r"].iter().enumerate() {
			let Some(g) = ground[si].iter().find(|x| f >= x.a - if x.strike { lead } else { 0.0 } && f <= x.b) else { continue };
			// once the hips pass over a planted foot it no longer holds them down (fitTrail)
			if g.free.is_some_and(|fr| f >= fr) {
				continue;
			}
			let ankle = v3_at(&ch, &format!("foot_{k}"), f);
			let off = apply(&ry(yaw), apply(&rz(roll), leg.hip_off[si]));
			let d = leg.reach(knee(g, f));
			let dh = jm::hypot2(root[0] + off[0] - ankle[0], root[2] + off[2] - ankle[2]);
			if dh < d {
				ys.push(ankle[1] + jm::sqrt(d * d - dh * dh) - off[1]);
			}
		}
		if ys.is_empty() {
			return top;
		}
		let m = jm::min_of(&ys);
		let sum = ys.iter().fold(0.0, |s, y| s + jm::exp(-(y - m) / SOFT));
		let fit = jm::min(top, m - SOFT * jm::ln(sum)) - MARGIN;
		let t = jm::min_of(&[1.0, (f - f0) / EASE, (end - f) / EASE]);
		let w = t * t * (3.0 - 2.0 * t);
		root[1] + (fit - root[1]) * w
	};
	let mut low = vec![f64::NAN; n];
	let mut f = f0;
	while f <= end {
		low[f as usize] = limit(f);
		f += 1.0;
	}
	// extrema: the pose before the walk, a trough over each strike's loading, the highest point between, the stand after
	let load_span = jm::max(2.0, jm::round(TROUGH_SPAN * period));
	let lowest = |a: f64, b: f64| {
		let mut m = a;
		let mut f = a;
		while f <= b {
			if low[f as usize] < low[m as usize] {
				m = f;
			}
			f += 1.0;
		}
		m
	};
	let mut strikes: Vec<f64> = Vec::new();
	for side in ground.iter() {
		for g in side {
			if g.strike && g.a > f0 + 2.0 && g.a < end - 2.0 && !strikes.contains(&g.a) {
				strikes.push(g.a);
			}
		}
	}
	strikes.sort_by(|p, q| (p - q).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	#[derive(Clone, Copy)]
	struct Knot {
		f: f64,
		y: f64,
	}
	let mut knots = vec![Knot { f: f0, y: low[f0 as usize] }];
	for (ni, &a) in strikes.iter().enumerate() {
		let last = *knots.last().unwrap();
		let t = lowest(jm::max(last.f + 2.0, a - 2.0), jm::min(end - 2.0, a + load_span));
		// the peak between two troughs: of the frames PEAK of the way between them, the one whose highest smootherstep
		// rise from the last trough and fall to this one both stay under the limit is highest
		if ni > 0 {
			let ka = last;
			let kb = Knot { f: t, y: low[t as usize] };
			let span = kb.f - ka.f;
			let mut best: Option<Knot> = None;
			let mut c = jm::ceil(ka.f + PEAK[0] * span);
			while c <= jm::floor(ka.f + PEAK[1] * span) {
				let mut tp = low[c as usize];
				let mut f = ka.f + 1.0;
				while f < c {
					let w = smoother((f - ka.f) / (c - ka.f));
					if w > 1e-6 {
						tp = jm::min(tp, ka.y + (low[f as usize] - ka.y) / w);
					}
					f += 1.0;
				}
				let mut f = c + 1.0;
				while f < kb.f {
					let w = smoother((f - c) / (kb.f - c));
					if w < 1.0 - 1e-6 {
						tp = jm::min(tp, (low[f as usize] - kb.y * w) / (1.0 - w));
					}
					f += 1.0;
				}
				if best.map(|b| tp > b.y).unwrap_or(true) {
					best = Some(Knot { f: c, y: tp });
				}
				c += 1.0;
			}
			if let Some(b) = best {
				if b.y > jm::max(ka.y, kb.y) {
					knots.push(b);
				}
			}
		}
		if t > knots.last().unwrap().f {
			knots.push(Knot { f: t, y: low[t as usize] });
		}
	}
	knots.push(Knot { f: end, y: low[end as usize] });
	// no half-step bends the hips harder than CURVE: a peak too high for the frames it has to the next trough comes down
	for i in 1..knots.len().saturating_sub(1) {
		let k = knots[i];
		let room = jm::min_of(&[knots[i - 1], knots[i + 1]].iter().map(|o| o.y + (CURVE * jm::pow(k.f - o.f, 2.0)) / 2.0).collect::<Vec<_>>());
		if k.y > jm::max(knots[i - 1].y, knots[i + 1].y) {
			knots[i].y = jm::min(k.y, room);
		}
	}
	// the spline through the knots; a segment that rises past the limit lowers its higher knot by the excess
	let mut y = vec![f64::NAN; n];
	for _ in 0..30 {
		let mut worst: f64 = 0.0;
		let s = Spline::new(&knots.iter().map(|k| k.f).collect::<Vec<_>>(), &knots.iter().map(|k| k.y).collect::<Vec<_>>(), 0.0, 0.0);
		for i in 0..knots.len() - 1 {
			let (ka, kb) = (knots[i], knots[i + 1]);
			let mut ex: f64 = 0.0;
			let mut f = ka.f;
			while f <= kb.f {
				y[f as usize] = s.at(f);
				ex = jm::max(ex, y[f as usize] - low[f as usize]);
				f += 1.0;
			}
			if ex > 0.0003 {
				let hi = if ka.y > kb.y && i > 0 { i } else if kb.f == end { i } else { i + 1 };
				if knots[hi].f != f0 && knots[hi].f != end {
					knots[hi].y -= ex;
					worst = jm::max(worst, ex);
				}
			}
		}
		if worst == 0.0 {
			break;
		}
	}
	let mut f = f0;
	while f <= end {
		y[f as usize] = jm::min(y[f as usize], low[f as usize]);
		f += 1.0;
	}
	// each key names the step it falls in, so QA's causes and hints still point at that step of the walk
	let mut steps: Vec<(f64, Option<String>)> = out.iter().filter(|k| step_tagged(k.src.as_deref().unwrap_or(""))).map(|k| (k.f, k.src.clone())).collect();
	steps.sort_by(|p, q| (p.0 - q.0).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	let mut i = 0;
	let mut src = Some(start.to_string());
	let mut f = f0 + 1.0;
	while f < end {
		while i < steps.len() && steps[i].0 <= f {
			src = steps[i].1.clone();
			i += 1;
		}
		let fi = f as usize;
		out.push(Key::new(f, Chans(vec![("root".into(), Ch::Vec(vec![xz[fi][0], y[fi], xz[fi][1]]))]), src.clone()));
		f += 1.0;
	}
}

/// new Map(out.map(x => [x.f, x.src])): the last key's src at each frame.
fn src_at(out: &[Key]) -> Vec<(f64, Option<String>)> {
	let mut m: Vec<(f64, Option<String>)> = Vec::new();
	for k in out {
		match m.iter_mut().find(|(f, _)| *f == k.f) {
			Some(slot) => slot.1 = k.src.clone(),
			None => m.push((k.f, k.src.clone())),
		}
	}
	m
}
fn src_of(m: &[(f64, Option<String>)], f: f64) -> Option<String> {
	m.iter().find(|(g, _)| *g == f).and_then(|(_, s)| s.clone())
}

/// The planted foot's heel rise, once the hips are set: each frame from the hips passing over it to lift-off pitches the
/// foot about its ball just far enough that the leg reaches it, never lowering the heel again, never past PITCH_MAX.
pub fn fit_trail(sk: &Skeleton, out: &mut Vec<Key>, end: f64, period: f64, pace: f64, ground: &[Vec<Ground>; 2]) {
	let leg = leg_of(sk, period, pace);
	let ch = bake_channels(out, (end + 1.0) as usize, &Flow::default());
	let srcs = src_at(out);
	for (si, k) in ["l", "r"].iter().enumerate() {
		for g in &ground[si] {
			let Some(free) = g.free else { continue };
			if !g.b.is_finite() || g.b > end {
				continue;
			}
			let (heel, ball, yw, flat) = (g.heel.unwrap_or(f64::NAN), g.ball.unwrap_or([f64::NAN; 3]), g.yw.unwrap_or(f64::NAN), g.flat.unwrap_or([f64::NAN; 3]));
			// the pitch each frame needs (never lowering), then raised ahead of any rise faster than PITCH_RATE a frame
			let mut need: Vec<f64> = Vec::new();
			let mut frames: Vec<(f64, V3, f64)> = Vec::new();
			let mut prev = 0.0;
			let mut f = free;
			while f <= g.b {
				let hip = hip_at(&ch, f, leg.hip_off[si]);
				let want = leg.reach(leg.trail((f - heel) / jm::max(1.0, g.b - heel)));
				let far = |p: f64| len(sub(hip, pivot(ball, yw, p, flat))) - want;
				let (mut lo, mut hi) = (prev, PITCH_MAX);
				if far(lo) <= 0.0 {
					hi = lo;
				} else if far(hi) <= 0.0 {
					for _ in 0..24 {
						let m = (lo + hi) / 2.0;
						if far(m) > 0.0 {
							lo = m;
						} else {
							hi = m;
						}
					}
				}
				prev = hi;
				need.push(hi);
				frames.push((f, hip, want));
				f += 1.0;
			}
			let mut pitch: Vec<f64> = (0..need.len()).map(|i| jm::max_of(&need[i..].iter().enumerate().map(|(j, p)| p - j as f64 * PITCH_RATE).collect::<Vec<_>>())).collect();
			// eased (never under the need): the rise starts and ends without a kink, which would jolt the knee
			for _ in 0..2 {
				let prevp = pitch.clone();
				pitch = prevp
					.iter()
					.enumerate()
					.map(|(i, p)| {
						let before = if i > 0 { prevp[i - 1] } else { 0.0 };
						let after = prevp.get(i + 1).copied().unwrap_or(*p);
						jm::max(need[i], (before + p + after) / 3.0)
					})
					.collect();
			}
			for (i, (f, hip, want)) in frames.into_iter().enumerate() {
				// out of reach even at PITCH_MAX: the toe comes off the floor, the foot drawn toward the hip
				let mut ankle = pivot(ball, yw, pitch[i], flat);
				let gap = len(sub(hip, ankle)) - want;
				if gap > 0.0 {
					ankle = add(ankle, scale(sub(hip, ankle), gap / len(sub(hip, ankle))));
				}
				out.push(Key::new(
					f,
					Chans(vec![(format!("foot_{k}"), Ch::Vec(ankle.to_vec())), (format!("fpitch_{k}"), Ch::Num(pitch[i])), (format!("fyaw_{k}"), Ch::Num(yw))]),
					src_of(&srcs, f),
				));
			}
		}
	}
}

/// A clamped cubic spline through (xs, ys) with end slopes d0, dn: C2 inside.
pub struct Spline {
	xs: Vec<f64>,
	ys: Vec<f64>,
	h: Vec<f64>,
	m: Vec<f64>,
}
impl Spline {
	pub fn new(xs: &[f64], ys: &[f64], d0: f64, dn: f64) -> Spline {
		let n = xs.len() - 1;
		let h: Vec<f64> = (0..n).map(|i| xs[i + 1] - xs[i]).collect();
		let (mut a, mut b, mut c, mut r) = (vec![0.0; n + 1], vec![0.0; n + 1], vec![0.0; n + 1], vec![0.0; n + 1]);
		for i in 0..=n {
			if i == 0 {
				a[i] = 0.0;
				b[i] = 2.0 * h[0];
				c[i] = h[0];
				r[i] = 6.0 * ((ys[1] - ys[0]) / h[0] - d0);
			} else if i == n {
				a[i] = h[n - 1];
				b[i] = 2.0 * h[n - 1];
				c[i] = 0.0;
				r[i] = 6.0 * (dn - (ys[n] - ys[n - 1]) / h[n - 1]);
			} else {
				a[i] = h[i - 1];
				b[i] = 2.0 * (h[i - 1] + h[i]);
				c[i] = h[i];
				r[i] = 6.0 * ((ys[i + 1] - ys[i]) / h[i] - (ys[i] - ys[i - 1]) / h[i - 1]);
			}
		}
		for i in 1..=n {
			let m = a[i] / b[i - 1];
			b[i] -= m * c[i - 1];
			r[i] -= m * r[i - 1];
		}
		let mut m = vec![0.0; n + 1];
		m[n] = r[n] / b[n];
		for i in (0..n).rev() {
			m[i] = (r[i] - c[i] * m[i + 1]) / b[i];
		}
		Spline { xs: xs.to_vec(), ys: ys.to_vec(), h, m }
	}
	pub fn at(&self, x: f64) -> f64 {
		let (xs, ys, h, m) = (&self.xs, &self.ys, &self.h, &self.m);
		let n = xs.len() - 1;
		let mut i = 0;
		while i + 1 < n && x > xs[i + 1] {
			i += 1;
		}
		let t = x - xs[i];
		let hh = h[i];
		let a = (xs[i + 1] - x) / hh;
		let b = t / hh;
		a * ys[i] + b * ys[i + 1] + ((jm::pow(a, 3.0) - a) * m[i] + (jm::pow(b, 3.0) - b) * m[i + 1]) * hh * hh / 6.0
	}
}

const SWING_DORSI: f64 = 3.0;
const FOLLOW_IN: f64 = 0.35;
const FOLLOW_OUT: f64 = 0.2;
const BALL_CLEAR: f64 = 0.03;
const HEEL_FREE: f64 = 0.04;
const HEEL_LOW: f64 = 0.025;
const HOVER: f64 = 0.001;
fn deg(r: f64) -> f64 {
	(r * 180.0) / jm::PI
}
fn ease(x: f64) -> f64 {
	let t = jm::min(1.0, jm::max(0.0, x));
	t * t * (3.0 - 2.0 * t)
}

/// The shank's tilt (deg, + with the ankle behind the knee) of a leg from hip H to ankle A, thigh a, shank b, knee fw.
fn shank_tilt(hp: V3, ap: V3, fw: V3, a: f64, b: f64) -> f64 {
	let d = sub(ap, hp);
	let l = jm::min(a + b - 1e-6, jm::max((a - b).abs() + 1e-6, len(d)));
	let u = scale(d, 1.0 / len(d));
	let mut v = sub(fw, scale(u, dot(fw, u)));
	let lv = len(v);
	v = scale(v, 1.0 / if lv != 0.0 && !lv.is_nan() { lv } else { 1.0 });
	let c = (a * a + l * l - b * b) / (2.0 * a * l);
	let k = add(hp, add(scale(u, a * c), scale(v, a * jm::sqrt(jm::max(0.0, 1.0 - c * c)))));
	let sh = sub(ap, k);
	deg(jm::atan2(-dot(sh, fw), -sh[1]))
}

/// Each swing (lift-off to the next strike of that foot): the ankle on a clamped cubic spline through walk.rs's swing
/// keys, keyed every frame; given the skeleton, the foot's pitch follows the shank too. `swung` marks the keys a pass
/// wrote (the JS's SWUNG set), so a second pass reads the walk's swing keys only.
pub fn fit_swing(out: &mut Vec<Key>, end: f64, ground: &[Vec<Ground>; 2], sk: Option<&Skeleton>, swung: &mut HashSet<usize>) {
	let ch = bake_channels(out, (end + 2.0) as usize, &Flow::default());
	let srcs = src_at(out);
	let legs = sk.map(|sk| {
		let p = &sk.rest_world_pos;
		(len(sub(p[sk.i("LeftLeg")], p[sk.i("LeftUpLeg")])), len(sub(p[sk.i("LeftFoot")], p[sk.i("LeftLeg")])))
	});
	for (si, k) in ["l", "r"].iter().enumerate() {
		let spans = &ground[si];
		let side = if *k == "l" { "Left" } else { "Right" };
		let rig = sk.map(|sk| {
			let p = &sk.rest_world_pos;
			let hip_off = sub(p[sk.i(&format!("{side}UpLeg"))], p[sk.i("Hips")]);
			let ball = sub(p[sk.i(&format!("{side}ToeBase"))], p[sk.i(&format!("{side}Foot"))]);
			let ball_y = p[sk.i(&format!("{side}ToeBase"))][1];
			let sh = sole_heel(sk);
			let heel = [0.0, sh[1] - p[sk.i(&format!("{side}Foot"))][1], -sh[0]];
			(hip_off, ball, ball_y, heel)
		});
		let foot_ch = format!("foot_{k}");
		let foot: Vec<V3> = ch.get(&foot_ch).map(|v| v.iter().map(|x| x.as_v3().unwrap_or([f64::NAN; 3])).collect()).unwrap_or_default();
		for n in 0..spans.len().saturating_sub(1) {
			let (g, h) = (&spans[n], &spans[n + 1]);
			if !g.b.is_finite() || !h.strike || h.a > end || h.a - g.b < 3.0 {
				continue;
			}
			let mut via: Vec<f64> = Vec::new();
			for (i, x) in out.iter().enumerate() {
				if !swung.contains(&i) && x.f > g.b && x.f < h.a && x.set.get(&foot_ch).is_some() && !via.contains(&x.f) {
					via.push(x.f);
				}
			}
			via.sort_by(|p, q| (p - q).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
			let mut xs = vec![g.b];
			xs.extend(via);
			xs.push(h.a);
			let at = |f: f64| foot[jm::max(0.0, jm::min(foot.len() as f64 - 1.0, f)) as usize];
			let v0 = sub(at(g.b), at(g.b - 1.0));
			let vn = sub(at(h.a + 1.0), at(h.a));
			let axes: Vec<Spline> = (0..3).map(|i| Spline::new(&xs, &xs.iter().map(|f| at(*f)[i]).collect::<Vec<_>>(), v0[i], vn[i])).collect();
			let yaw_at = |f: f64| num_at(&ch, &format!("fyaw_{k}"), f).unwrap_or(0.0);
			let pitch_at = |f: f64| num_at(&ch, &format!("fpitch_{k}"), f).unwrap_or(0.0);
			let follow = |f: f64, p: V3| -> f64 {
				let (hip_off, _, _, _) = rig.unwrap();
				let (a, b) = legs.unwrap();
				shank_tilt(hip_at(&ch, f, hip_off), p, apply(&ry(yaw_at(f)), [0.0, 0.0, 1.0]), a, b) - SWING_DORSI
			};
			let span = h.a - g.b;
			let (off0, off1) = if sk.is_some() { (pitch_at(g.b) - follow(g.b, at(g.b)), pitch_at(h.a) - follow(h.a, at(h.a))) } else { (0.0, 0.0) };
			let mut prev_p = pitch_at(g.b);
			let mut heel_prev = f64::INFINITY;
			let mut f = g.b + 1.0;
			while f < h.a {
				let p = [axes[0].at(f), axes[1].at(f), axes[2].at(f)];
				let mut set = Chans(vec![(foot_ch.clone(), Ch::Vec(p.to_vec()))]);
				if let Some((_, ball, ball_y, heel)) = rig {
					// never past PITCH_MAX (QA would read the bent knee as bending backward)
					let mut pitch = jm::min(PITCH_MAX, follow(f, p) + off0 * (1.0 - ease((f - g.b) / (FOLLOW_IN * span))) + off1 * (1.0 - ease((h.a - f) / (FOLLOW_OUT * span))));
					// the ball no lower than its flat height plus BALL_CLEAR (eased in and out over 3 frames at the ends)
					let floor = ball_y + BALL_CLEAR * ease(jm::min(f - g.b, h.a - f) / 3.0);
					let ball_at = |d: f64| p[1] + apply(&rx(d), ball)[1];
					if ball_at(pitch) < floor {
						let (mut lo, mut hi) = (-30.0, pitch);
						for _ in 0..20 {
							let m = (lo + hi) / 2.0;
							if ball_at(m) < floor {
								hi = m;
							} else {
								lo = m;
							}
						}
						pitch = lo;
					}
					// toes up lowers the heel: it comes no lower than HEEL_LOW (or the walk's keys, if they had it lower)
					let was = pitch_at(f);
					let heel_at = |d: f64| p[1] + apply(&rx(d), heel)[1];
					let low = jm::min(HEEL_FREE, jm::max(heel_at(was), HEEL_LOW));
					if pitch < was && heel_at(pitch) < low {
						let (mut lo, mut hi) = (pitch, was);
						for _ in 0..20 {
							let m = (lo + hi) / 2.0;
							if heel_at(m) < low {
								lo = m;
							} else {
								hi = m;
							}
						}
						pitch = hi;
					}
					// the heel comes down onto the floor, not along it
					if f > h.a - 3.0 && heel_at(pitch) < HEEL_LOW && heel_prev - heel_at(pitch) < HOVER {
						let pa = pitch_at(h.a);
						pitch = jm::min(jm::max(pitch, jm::min(prev_p, pa)), jm::max(prev_p, pa));
					}
					prev_p = pitch;
					heel_prev = heel_at(pitch);
					set.set(&format!("fpitch_{k}"), Ch::Num(pitch));
				}
				swung.insert(out.len());
				out.push(Key::new(f, set, src_of(&srcs, f)));
				f += 1.0;
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn spline_and_brisk() {
		let s = Spline::new(&[0.0, 1.0, 2.0], &[0.0, 1.0, 0.0], 0.0, 0.0);
		assert_eq!(s.at(0.0), 0.0);
		assert!((s.at(1.0) - 1.0).abs() < 1e-12);
		assert_eq!(brisk(Some(1.0)), 0.0);
		assert_eq!(brisk(None), 1.0);
		let p = pivot([0.0, 0.0, 0.0], 0.0, 90.0, [0.0, 0.0, 1.0]);
		assert!((p[1] + 1.0).abs() < 1e-12);
		assert!(step_tagged("walk step 12") && !step_tagged("walk step"));
	}
}
