//! qa/ballistic.js: the ballistic arc a FLOAT run should follow (style.js floatChecks reads the run, this file says how
//! to fix it). Off the ground the hips ride a gravity parabola anchored at the frame just before takeoff (A = a - 1)
//! and the frame just after landing (B = b + 1), with g = 9.81 / fps^2 m per frame^2:
//!   y(f) = yA + v0 (f - A) - g/2 (f - A)^2,   v0 = (yB - yA) / T + g T / 2,   T = B - A.
//! The fix is that parabola minus the hips height, per frame, vertical only. No anchor, or a correction past MAX_FIX,
//! means no fix; past MAX_FIX arcPrescription gives the apex the run needs, or the run the hips' own apex fits.
use crate::math as jm;

/// A correction past this (m) is not a fix: the run needs fewer frames, not a higher arc.
pub const MAX_FIX: f64 = 0.5;

/// ballisticArc's answer: delta[i] = fitted - actual height at frame a + i; worst = the frame of the largest |delta|;
/// from/to the anchor frames; v0 the launch speed (m per frame).
#[derive(Clone, Debug, PartialEq)]
pub struct Arc {
	pub from: i64,
	pub to: i64,
	pub v0: f64,
	pub delta: Vec<f64>,
	pub worst: i64,
}

/// ballisticArc(y, a, b, g, maxFix = MAX_FIX).
pub fn ballistic_arc(y: &[f64], a: i64, b: i64, g: f64, max_fix: f64) -> Option<Arc> {
	if b < a || !(g > 0.0) {
		return None;
	}
	let (fa, fb) = (a - 1, b + 1);
	if fa < 0 || fb > y.len() as i64 - 1 {
		return None;
	}
	let (ya, yb) = (y[fa as usize], y[fb as usize]);
	let tt = (fb - fa) as f64;
	if !ya.is_finite() || !yb.is_finite() {
		return None;
	}
	let v0 = (yb - ya) / tt + g * tt / 2.0;
	let mut delta: Vec<f64> = Vec::new();
	let mut worst = a;
	for f in a..=b {
		let yf = y[f as usize];
		if !yf.is_finite() {
			return None;
		}
		let t = (f - fa) as f64;
		let d = ya + v0 * t - g / 2.0 * t * t - yf;
		delta.push(d);
		if d.abs() > delta[(worst - a) as usize].abs() {
			worst = f;
		}
	}
	if delta[(worst - a) as usize].abs() > max_fix {
		return None;
	}
	Some(Arc { from: fa, to: fb, v0, delta, worst })
}

/// The frames at 1/4, 1/2 and 3/4 of the way between the anchors, each once, inside the run.
pub fn arc_frames(arc: &Arc) -> Vec<i64> {
	let (fa, fb) = (arc.from, arc.to);
	let (a, b) = (fa + 1, fb - 1);
	let mut out = Vec::new();
	for q in [0.25, 0.5, 0.75] {
		let f = jm::min(b as f64, jm::max(a as f64, jm::round(fa as f64 + (fb - fa) as f64 * q))) as i64;
		if !out.contains(&f) {
			out.push(f);
		}
	}
	out
}

/// arcPrescription's answer: off = the arc minus the hips at the worst frame; frames anchor to anchor; apex = g N^2 / 8;
/// height = the hips' own apex above takeoff; fits = the run that apex fits (0 when the hips never rise).
#[derive(Clone, Debug, PartialEq)]
pub struct Prescription {
	pub off: f64,
	pub frames: i64,
	pub apex: f64,
	pub height: f64,
	pub fits: f64,
}

/// arcPrescription(y, a, b, g): for an arc past MAX_FIX, the numbers that fix the run instead; None when there is no
/// anchor or the arc fits.
pub fn arc_prescription(y: &[f64], a: i64, b: i64, g: f64) -> Option<Prescription> {
	let arc = ballistic_arc(y, a, b, g, f64::INFINITY)?;
	let off = arc.delta[(arc.worst - a) as usize];
	if off.abs() <= MAX_FIX {
		return None;
	}
	let frames = arc.to - arc.from;
	let tops: Vec<f64> = (0..arc.delta.len()).map(|i| y[a as usize + i]).collect();
	let height = jm::max_of(&tops) - y[arc.from as usize];
	let fn_ = frames as f64;
	Some(Prescription { off, frames, apex: g * fn_ * fn_ / 8.0, height, fits: if height > 0.0 { jm::round(jm::sqrt(8.0 * height / g)) } else { 0.0 } })
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn arc_through_anchors() {
		// a true parabola: the fit is zero everywhere
		let g = 9.81 / 576.0;
		let y: Vec<f64> = (0..10).map(|f| { let t = f as f64; 1.0 + 0.05 * t - g / 2.0 * t * t }).collect();
		let arc = ballistic_arc(&y, 2, 6, g, MAX_FIX).unwrap();
		assert_eq!((arc.from, arc.to), (1, 7));
		assert!(arc.delta.iter().all(|d| d.abs() < 1e-12));
		assert_eq!(arc_frames(&arc), vec![3, 4, 6]);
		assert!(ballistic_arc(&y, 0, 4, g, MAX_FIX).is_none());
		assert!(ballistic_arc(&y, 5, 9, g, MAX_FIX).is_none());
	}
	#[test]
	fn prescription() {
		// hips held flat for 40 frames: the arc throws them far past MAX_FIX
		let g = 9.81 / 576.0;
		let y = vec![1.0; 50];
		let p = arc_prescription(&y, 5, 44, g).unwrap();
		assert_eq!(p.frames, 41);
		assert!(p.off > MAX_FIX);
		assert_eq!(p.height, 0.0);
		assert_eq!(p.fits, 0.0);
		assert!((p.apex - g * 41.0 * 41.0 / 8.0).abs() < 1e-12);
	}
}
