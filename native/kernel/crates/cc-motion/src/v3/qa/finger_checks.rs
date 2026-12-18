//! qa/finger-checks.js: is each finger a finger a hand can make? These checks read the pose alone, on every frame of
//! either hand:
//!   FINGER_ROM   "<Bone> bent back" / "<Bone> curled past range": a joint's flexion about the hand's knuckle line,
//!                each phalanx against the one before (the first against the palm's finger axis), outside its band
//!   FINGER_SELF  "<Bone> into <Bone>": two phalanges of different fingers (the thumb aside) closer than two phalanx
//!                radii less PEN; the radius and PEN scale with the rig's hand (rigScale "hand")
//! A rig without finger joints is not judged.
use super::explain::{gi, gs, Ctx};
use super::host::*;
use crate::math as jm;

const PHALANX: f64 = 0.009;
const PEN: f64 = 0.004;
const SIDES: [&str; 2] = ["Left", "Right"];
const FINGERS: [&str; 4] = ["Index", "Middle", "Ring", "Pinky"];
/// degrees per joint (1 MCP, 2 PIP, 3 DIP): [most extension, most flexion]
const ROM: [[f64; 2]; 3] = [[-45.0, 100.0], [-5.0, 115.0], [-20.0, 90.0]];

fn deg(r: f64) -> f64 {
	(r * 180.0) / jm::PI
}

/// Signed angle (deg) from a to b about unit axis, both projected on the plane normal to it.
fn turn(a: V3, b: V3, axis: V3) -> f64 {
	let pa = norm(sub(a, scale(axis, dot(a, axis))));
	let pb = norm(sub(b, scale(axis, dot(b, axis))));
	deg(jm::atan2(dot(cross(pa, pb), axis), dot(pa, pb)))
}

/// The flexion (deg) of joints 1..3 of finger f of hand S on pose s; None when the rig lacks the finger.
pub fn finger_flexion(sk: &Skeleton, s: &Pose, side: &str, f: &str) -> Option<[f64; 3]> {
	let j: Vec<usize> = (1..=4).map(|i| sk.i(&format!("{side}Hand{f}{i}"))).collect::<Option<Vec<_>>>()?;
	let (d, l, _) = palm_axes(sk, s, side);
	let knuckle = scale(l, if side == "Left" { -1.0 } else { 1.0 });
	let bone: Vec<V3> = (0..3).map(|i| norm(sub(s.p[j[i + 1]], s.p[j[i]]))).collect();
	let prev = [d, bone[0], bone[1]];
	Some([turn(prev[0], bone[0], knuckle), turn(prev[1], bone[1], knuckle), turn(prev[2], bone[2], knuckle)])
}

fn segment_gap(p1: V3, q1: V3, p2: V3, q2: V3) -> f64 {
	let (d1, d2, r) = (sub(q1, p1), sub(q2, p2), sub(p1, p2));
	let (a, e, f, c, b) = (dot(d1, d1), dot(d2, d2), dot(d2, r), dot(d1, r), dot(d1, d2));
	let den = a * e - b * b;
	let cl = |x: f64| jm::min(1.0, jm::max(0.0, x));
	let mut s = if den > 1e-12 { cl((b * f - c * e) / den) } else { 0.0 };
	let mut t = if e > 1e-12 { (b * s + f) / e } else { 0.0 };
	if t < 0.0 {
		t = 0.0;
		s = cl(-c / a);
	} else if t > 1.0 {
		t = 1.0;
		s = cl((b - c) / a);
	}
	let d = sub(add(p1, scale(d1, s)), add(p2, scale(d2, t)));
	jm::hypot(&d)
}

fn hand_issues(sk: &Skeleton, s: &Pose, side: &str, push: &mut Push, frame: i64) {
	for f in FINGERS {
		let Some(flex) = finger_flexion(sk, s, side, f) else { return };
		for (i, a) in flex.iter().enumerate() {
			let [lo, hi] = ROM[i];
			let bone = format!("{side}Hand{f}{}", i + 1);
			if *a < lo {
				push("FINGER_ROM", format!("{bone} bent back"), frame, -a, -lo);
			} else if *a > hi {
				push("FINGER_ROM", format!("{bone} curled past range"), frame, *a, hi);
			}
		}
	}
	let p = |name: String| s.p[sk.ix(&format!("{side}Hand{name}"))];
	let k = rig_scale(sk, "hand");
	let (touch, pen) = (2.0 * PHALANX * k, PEN * k);
	for i in 0..FINGERS.len() {
		for j in i + 1..FINGERS.len() {
			let mut worst: Option<(f64, usize, usize)> = None;
			for a in 1..=3 {
				for b in 1..=3 {
					let overlap = touch - segment_gap(p(format!("{}{a}", FINGERS[i])), p(format!("{}{}", FINGERS[i], a + 1)), p(format!("{}{b}", FINGERS[j])), p(format!("{}{}", FINGERS[j], b + 1)));
					if overlap > pen && worst.is_none_or(|w| overlap > w.0) {
						worst = Some((overlap, a, b));
					}
				}
			}
			if let Some((overlap, a, b)) = worst {
				push("FINGER_SELF", format!("{side}Hand{}{a} into {side}Hand{}{b}", FINGERS[i], FINGERS[j]), frame, overlap, pen);
			}
		}
	}
}

/// FINGER_ROM and FINGER_SELF issues of both hands on every frame (frames index out.frames).
pub fn finger_checks(sk: &Skeleton, out: &dyn Out) -> Vec<Issue> {
	let mut issues = Vec::new();
	let mut push = |kind: &str, msg: String, frame: i64, value: f64, limit: f64| issues.push(Issue::new(kind, msg, frame, value, limit));
	let sides: Vec<&str> = SIDES.iter().copied().filter(|side| sk.i(&format!("{side}Hand")).is_some()).collect();
	for (i, fr) in out.frames().iter().enumerate() {
		for side in &sides {
			hand_issues(sk, &fr.s, side, &mut push, i as i64);
		}
	}
	issues
}

/// fingerHints: the hint of a FINGER_ROM or FINGER_SELF group.
pub fn finger_hint(kind: &str, x: &Ctx, g: &cc_doc::Value) -> Option<Hint> {
	let subject = gs(g, "subject");
	let k = if subject.starts_with("Left") { "l" } else { "r" };
	let cause = x.cause(&format!("fingers_{k}"), gi(g, "worstFrame"));
	let hint = match kind {
		"FINGER_ROM" => format!("fingers_{k}: a joint is past what a finger does ({subject}); keep the preset weights summing to at most 1 and do not turn a phalanx past its curl"),
		_ => format!("fingers_{k}: two fingers lie in each other ({subject}); give them one preset so they curl side by side"),
	};
	Some(Hint { cause, hint, fix: None })
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn gaps_and_turns() {
		assert!((segment_gap([0.0; 3], [1.0, 0.0, 0.0], [0.5, 1.0, -1.0], [0.5, 1.0, 1.0]) - 1.0).abs() < 1e-12);
		assert!((segment_gap([0.0; 3], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [3.0, 0.0, 0.0]) - 1.0).abs() < 1e-12);
		assert!((turn([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]) - 90.0).abs() < 1e-12);
		assert!((turn([1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]) + 90.0).abs() < 1e-12);
	}
}
