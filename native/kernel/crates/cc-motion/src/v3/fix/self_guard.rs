//! fix/self-guard.js. What one move of the self repair (self_repair.rs) must not do to its arm around the frames it
//! moved, read as QA reads it: a POP of the elbow or the wrist (qa/style.js isPop on QA's kinematics, past L.accLimb) or
//! a FLIP of the elbow's bend plane (more than L.flip deg a frame, read where the arm is bent FLIP_BEND or more). A move
//! that adds one there, or makes one worse (more pops, or a harder one than its hardest in the take), is not made.

use super::ext::{angle, cross, is_fill_key, len, norm, qa_limit, side_of, sub, Host, Kin, V3};
use super::self_hits::{clasp_at, hand_hold};
use super::take::{num_or, v3, Out};
use crate::math as jm;

const FLIP_BEND: f64 = 20.0;
/// popLevel (qa/style.js) reads 3 frames either side; the bend plane is read from the last bent frame within LOOK back.
const POP_REACH: i64 = 3;
const LOOK: i64 = 8;

fn bent() -> f64 {
	jm::sin((FLIP_BEND * std::f64::consts::PI) / 180.0)
}

/// kin(F, j, lo, hi): QA's acceleration of joint j over frame indices lo..hi and the POP_REACH frames either side.
fn kin<X: Clone>(out: &Out<X>, j: usize, lo: i64, hi: i64) -> Kin {
	let nf = out.n() as i64;
	let mut a = vec![0.0; nf as usize];
	let mut acc = vec![[0.0; 3]; nf as usize];
	let mut f = (lo - POP_REACH).max(2);
	while f <= (nf - 1).min(hi + POP_REACH) {
		let x = |g: i64| out.frames[g as usize].s.p[j];
		let (x0, x1, x2) = (x(f - 2), x(f - 1), x(f));
		acc[f as usize] = sub(sub(x2, x1), sub(x1, x0));
		a[f as usize] = len(acc[f as usize]);
		f += 1;
	}
	Kin { a, acc }
}

/// armMotion's reading over frame indices lo..hi: each joint's pop (elbow, wrist; 0 where none) and the bend plane's turn.
#[derive(Clone, Debug, PartialEq)]
pub struct ArmMotion {
	pub pops: [Vec<f64>; 2],
	pub turns: Vec<f64>,
	pub lo: i64,
	pub hi: i64,
}

/// armMotion(out, k, lo, hi).
pub fn arm_motion<H: Host>(host: &H, out: &Out<H::X>, k: &str, lo: i64, hi: i64) -> ArmMotion {
	let nf = out.n() as i64;
	let sk = out.sk();
	let side = side_of(k);
	let mut turns = vec![0.0; nf as usize];
	let lo = lo.max(0);
	let hi = hi.min(nf - 1);
	let pops = [sk.i(&format!("{side}ForeArm")), sk.i(&format!("{side}Hand"))].map(|j| {
		let m = kin(out, j, lo, hi);
		let mut p = vec![0.0; nf as usize];
		let mut f = lo.max(2);
		while f <= hi {
			if host.is_pop(&m, f as usize, qa_limit("accLimb")) {
				p[f as usize] = m.a[f as usize];
			}
			f += 1;
		}
		p
	});
	let (s, e, w) = (sk.i(&format!("{side}Arm")), sk.i(&format!("{side}ForeArm")), sk.i(&format!("{side}Hand")));
	let mut prev: Option<V3> = None;
	let mut at = 0i64;
	let mut f = (lo - LOOK).max(0);
	while f <= hi {
		let p = &out.frames[f as usize].s.p;
		let (up, down) = (sub(p[e], p[s]), sub(p[w], p[e]));
		let nv = cross(up, down);
		if len(nv) < bent() * len(up) * len(down) {
			f += 1;
			continue;
		}
		let u = norm(nv);
		if let Some(pv) = prev {
			if f >= lo {
				turns[f as usize] = angle(u, pv) / (f - at) as f64;
			}
		}
		prev = Some(u);
		at = f;
		f += 1;
	}
	ArmMotion { pops, turns, lo, hi }
}

/// popsOutside(m, lo, hi): each joint's hardest pop outside frame indices lo..hi (0 when none).
pub fn pops_outside(m: &ArmMotion, lo: i64, hi: i64) -> [f64; 2] {
	[0, 1].map(|j| m.pops[j].iter().enumerate().fold(0.0, |x, (f, v)| if (f as i64) < lo || (f as i64) > hi { jm::max(x, *v) } else { x }))
}

/// moveWorse(prev, next, rest): why the arm moves worse in `next` than in `prev`, or "" when it does not.
pub fn move_worse(prev: &ArmMotion, next: &ArmMotion, rest: [f64; 2]) -> &'static str {
	let read = |p: &[f64], r: f64| {
		let (mut n, mut max) = (0usize, r);
		let mut f = next.lo;
		while f <= next.hi {
			if p[f as usize] > 0.0 {
				n += 1;
				max = jm::max(max, p[f as usize]);
			}
			f += 1;
		}
		(n, max)
	};
	for j in 0..next.pops.len() {
		let (a, b) = (read(&prev.pops[j], rest[j]), read(&next.pops[j], rest[j]));
		if b.0 > a.0 || b.1 > a.1 + 1e-9 {
			return "a pop";
		}
	}
	let flip = qa_limit("flip");
	let mut f = next.lo;
	while f <= next.hi {
		let (t, p) = (next.turns[f as usize], prev.turns[f as usize]);
		if t > flip && t > p + 1e-9 {
			return "a flip";
		}
		f += 1;
	}
	""
}

/// A keyed free hand (keyedHands): frame index j, side k, the keyed target t, the hand bone, the wrist's distance from its
/// key then (d0) and now (d, keyOff).
#[derive(Clone, Debug, PartialEq)]
pub struct KeyedHand {
	pub j: usize,
	pub k: String,
	pub t: V3,
	pub b: usize,
	pub d0: f64,
	pub d: f64,
}

/// `/^keys\[\d+\]$/`.
fn is_own_key(src: &str) -> bool {
	src.strip_prefix("keys[").and_then(|r| r.strip_suffix(']')).is_some_and(|d| !d.is_empty() && d.bytes().all(|c| c.is_ascii_digit()))
}

/// keyedHands(out, body): the key frames of free IK hands whose keyed target is outside the skin.
pub fn keyed_hands<H: Host>(host: &H, out: &Out<H::X>, body: &H::Body) -> Vec<KeyedHand> {
	let sk = out.sk();
	let spec = out.spec();
	let f0 = out.f0;
	let mut list: Vec<KeyedHand> = vec![];
	for key in out.keys.iter().filter(|x| x.src.as_deref().is_none_or(is_own_key) && !is_fill_key(x) && !x.fill) {
		for k in ["r", "l"] {
			let j = key.f - f0 as f64;
			if j.fract() != 0.0 || j < 0.0 {
				continue;
			}
			let j = j as usize;
			let Some(fr) = out.frames.get(j) else { continue };
			let ch = format!("hand_{k}");
			let b = sk.i(&format!("{}Hand", side_of(k)));
			if key.set.get(&ch).is_none() {
				continue;
			}
			let Some(t) = fr.c.get(&ch).and_then(v3) else { continue };
			if num_or(&fr.c, &format!("armw_{k}"), 0.0) < 0.5 || hand_hold(spec, fr, f0 + j as i64, k, clasp_at(out, j)).0.is_some() {
				continue;
			}
			if host.body_distance(body, &fr.s, t, &host.body_skip(body, b)).1 >= 0.0 && !list.iter().any(|x| x.j == j && x.k == k) {
				list.push(KeyedHand { j, k: k.into(), t, b, d0: len(sub(fr.s.p[b], t)), d: 0.0 });
			}
		}
	}
	list
}

/// keyOff(out, keyed, a, b): how far (m) each keyed hand on frame indices a..b is from its key now.
pub fn key_off<X: Clone>(out: &Out<X>, keyed: &[KeyedHand], a: usize, b: usize) -> Vec<KeyedHand> {
	keyed.iter().filter(|x| x.j >= a && x.j <= b).map(|x| KeyedHand { d: len(sub(out.frames[x.j].s.p[x.b], x.t)), ..x.clone() }).collect()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn move_worse_reads_more_or_harder_pops_and_flips() {
		let m = |p: Vec<f64>, t: Vec<f64>| ArmMotion { pops: [p.clone(), vec![0.0; p.len()]], turns: t, lo: 0, hi: 3 };
		let base = m(vec![0.0, 0.1, 0.0, 0.0], vec![0.0; 4]);
		assert_eq!(move_worse(&base, &m(vec![0.0, 0.1, 0.0, 0.0], vec![0.0; 4]), [0.0, 0.0]), "");
		assert_eq!(move_worse(&base, &m(vec![0.0, 0.1, 0.1, 0.0], vec![0.0; 4]), [0.0, 0.0]), "a pop");
		assert_eq!(move_worse(&base, &m(vec![0.0, 0.2, 0.0, 0.0], vec![0.0; 4]), [0.0, 0.0]), "a pop");
		// a harder pop than the take's hardest elsewhere only
		assert_eq!(move_worse(&base, &m(vec![0.0, 0.2, 0.0, 0.0], vec![0.0; 4]), [0.3, 0.0]), "");
		assert_eq!(move_worse(&base, &m(vec![0.0, 0.1, 0.0, 0.0], vec![0.0, 70.0, 0.0, 0.0]), [0.0, 0.0]), "a flip");
	}

	#[test]
	fn own_keys_are_keys_entries() {
		assert!(is_own_key("keys[12]"));
		assert!(!is_own_key("keys[]"));
		assert!(!is_own_key("use[0]"));
	}
}
