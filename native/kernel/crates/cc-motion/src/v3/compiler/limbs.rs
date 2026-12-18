//! src/motion3/compiler/limbs.js: two-bone limb IK, foot orientation, wrist and finger posing on a world-space state.
//! Every edit rotates a bone's subtree about that bone's own joint, so the result maps exactly back to local
//! quaternions (skeleton.rs to_local).
use std::cell::RefCell;
use std::collections::HashMap;

use super::math::{add, align, apply, axis_rot, clamp, cross, dot, len, norm, rx, ry, scale, sub, t, M3, V3};
use super::skeleton::{rest_state, rig_scale, rotate_subtree, Skeleton, State};
use super::vocab::grasp_points;
use crate::math as jm;

/// Finger preset weights { preset: weight }, in the object's order.
pub type Weights = Vec<(String, f64)>;

/// `w || 0`.
fn or0(w: f64) -> f64 {
	if w.is_nan() {
		0.0
	} else {
		w
	}
}

/// Direction fixed to bone b that points along `restDir` in the rest pose.
pub fn carried(sk: &Skeleton, s: &State, b: usize, rest_dir: V3) -> V3 {
	apply(&s.r[b], apply(&t(&sk.rest_world_rot[b]), rest_dir))
}

// Elbow flexion (deg, 0 straight): an arm IK follows its wrist target freely to ELBOW_FOLD, eases onto ELBOW_STOP
// and leaves a target nearer the shoulder as a residual (limbs.js); the knee the same with KNEE_FOLD and KNEE_STOP.
pub const ELBOW_FOLD: f64 = 145.0;
pub const ELBOW_STOP: f64 = 150.0;
pub const KNEE_FOLD: f64 = 150.0;
pub const KNEE_STOP: f64 = 160.0;

/// The flexion (deg) that puts the wrist d metres from the shoulder of an arm with bones a, b (180 at |a - b| or nearer).
pub fn flexion_at(a: f64, b: f64, d: f64) -> f64 {
	(jm::acos(clamp((d * d - a * a - b * b) / (2.0 * a * b), -1.0, 1.0)) * 180.0) / jm::PI
}
/// The shoulder-wrist distance of an arm with bones a, b folded `deg` degrees.
pub fn reach_at(a: f64, b: f64, deg: f64) -> f64 {
	jm::sqrt(a * a + b * b + 2.0 * a * b * jm::cos((deg * jm::PI) / 180.0))
}
/// The shoulder-wrist distance an arm with bones a, b takes for a wrist target d metres away (limbs.js armReach).
pub fn arm_reach(a: f64, b: f64, d: f64, fold: f64, stop: f64) -> f64 {
	let k = reach_at(a, b, fold);
	if d >= k {
		return d;
	}
	let w = k - reach_at(a, b, stop);
	if d > k - 2.0 * w {
		d + ((k - d) * (k - d)) / (4.0 * w)
	} else {
		k - w
	}
}
/// The wrist point an arm (shoulder S, bones a, b) reaches for a wrist target T (limbs.js foldPoint); None where it is
/// T itself (the JS's `W === target`).
pub fn fold_point_or(s: V3, tg: V3, a: f64, b: f64, back: V3, fold: f64, stop: f64) -> Option<V3> {
	let k = reach_at(a, b, fold);
	let d = len(sub(tg, s));
	if d >= k {
		return None;
	}
	let r = arm_reach(a, b, d, fold, stop);
	let m = scale(back, reach_at(a, b, stop));
	let c = add(s, m);
	let e = sub(tg, c);
	let u = if len(e) > 1e-9 { norm(e) } else { scale(back, -1.0) };
	let em = dot(u, m);
	Some(add(c, scale(u, -em + jm::sqrt(jm::max(0.0, em * em - dot(m, m) + r * r)))))
}
pub fn fold_point(s: V3, tg: V3, a: f64, b: f64, back: V3) -> V3 {
	fold_point_or(s, tg, a, b, back, ELBOW_FOLD, ELBOW_STOP).unwrap_or(tg)
}
/// The direction behind the shoulders on pose s (the chest bone's rest -Z), where foldPoint's rays start.
pub fn back_of(sk: &Skeleton, s: &State) -> V3 {
	carried(sk, s, sk.idx("Spine2").unwrap_or_else(|| sk.i("Hips")), [0.0, 0.0, -1.0])
}
/// The direction up from the hips on pose s (the pelvis's rest +Y), where a knee's foldPoint rays start.
fn up_of(sk: &Skeleton, s: &State) -> V3 {
	carried(sk, s, sk.i("Hips"), [0.0, 1.0, 0.0])
}
/// The flexion (deg) an arm with bones a, b takes when `deg` is asked (armReach as an angle).
pub fn elbow_fold(a: f64, b: f64, deg: f64) -> f64 {
	flexion_at(a, b, arm_reach(a, b, reach_at(a, b, deg), ELBOW_FOLD, ELBOW_STOP))
}
pub const ARM_CHAIN: [&str; 3] = ["Arm", "ForeArm", "Hand"];
pub const LEG_CHAIN: [&str; 3] = ["UpLeg", "Leg", "Foot"];
/// The flexion (deg) a wrist target asks of the arm of `side` on pose s (a leg's ankle target: LEG_CHAIN).
pub fn asked_fold(sk: &Skeleton, s: &State, side: &str, target: V3, chain: [&str; 3]) -> f64 {
	let a = s.p[sk.i(&format!("{side}{}", chain[0]))];
	let e = s.p[sk.i(&format!("{side}{}", chain[1]))];
	let w = s.p[sk.i(&format!("{side}{}", chain[2]))];
	flexion_at(len(sub(e, a)), len(sub(w, e)), len(sub(target, a)))
}

/// Ease an elbow folded past ELBOW_FOLD (an FK abend) back as the IK would (elbowFold), the forearm turning in its bend plane.
pub fn limit_fold(sk: &Skeleton, s: &mut State, side: &str) {
	let a = sk.i(&format!("{side}Arm"));
	let fa = sk.i(&format!("{side}ForeArm"));
	let up = sub(s.p[fa], s.p[a]);
	let down = sub(s.p[sk.i(&format!("{side}Hand"))], s.p[fa]);
	let deg = (jm::acos(clamp(dot(norm(up), norm(down)), -1.0, 1.0)) * 180.0) / jm::PI;
	let n = cross(up, down);
	if deg > ELBOW_FOLD && len(n) > 1e-12 {
		let pv = s.p[fa];
		rotate_subtree(sk, s, fa, pv, &axis_rot(n, elbow_fold(len(up), len(down), deg) - deg));
	}
}

/// The stops twoBone keeps to (STOPS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
	Elbow,
	Knee,
}

/// Solve root-mid-end so `end` lands on `target` (clamped to reach), bending toward `pole`; returns the miss (m).
#[allow(clippy::too_many_arguments)]
pub fn two_bone(sk: &Skeleton, s: &mut State, root: usize, mid: usize, end: usize, target: V3, pole: V3, rest_bend: V3, stop: Option<Stop>) -> f64 {
	let (rt, m, e) = (s.p[root], s.p[mid], s.p[end]);
	let a = len(sub(m, rt));
	let b = len(sub(e, m));
	let folded = match stop {
		Some(Stop::Elbow) => fold_point_or(rt, target, a, b, back_of(sk, s), ELBOW_FOLD, ELBOW_STOP),
		Some(Stop::Knee) => fold_point_or(rt, target, a, b, up_of(sk, s), KNEE_FOLD, KNEE_STOP),
		None => None,
	};
	let (w, inside) = match folded {
		Some(w) => (w, len(sub(w, target))),
		None => (target, 0.0),
	};
	let v = sub(w, rt);
	let d = len(v);
	let u = scale(v, 1.0 / jm::max(d, 1e-9));
	let dc = clamp(d, (a - b).abs() + 1e-4, (a + b) * 0.9995);
	let l = (a * a - b * b + dc * dc) / (2.0 * dc);
	let h = jm::sqrt(jm::max(a * a - l * l, 0.0));
	let pv = norm(sub(pole, scale(u, dot(pole, u))));
	let mn = add(rt, add(scale(u, l), scale(pv, h)));
	let p0 = carried(sk, s, root, rest_bend);
	rotate_subtree(sk, s, root, rt, &align(sub(m, rt), p0, sub(mn, rt), pv));
	let p1 = carried(sk, s, mid, rest_bend);
	let tn = add(rt, scale(u, dc));
	let pm = s.p[mid];
	rotate_subtree(sk, s, mid, pm, &align(sub(s.p[end], pm), p1, sub(tn, pm), pv));
	// `inside || d - dc`
	if inside != 0.0 && !inside.is_nan() {
		inside
	} else {
		d - dc
	}
}

/// pose.js tiltFrame's answer: the root's yaw and the frame the poles and feet are read in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tilt {
	pub yaw: f64,
	pub r: M3,
}

/// Aim a foot: Foot->ToeBase along yaw/pitch of its rest direction, sole kept level (limbs.js orientFoot).
pub fn orient_foot(sk: &Skeleton, s: &mut State, side: &str, yaw_deg: f64, pitch_deg: f64, tilt: Option<&Tilt>) {
	let foot = sk.i(&format!("{side}Foot"));
	let toe = sk.i(&format!("{side}ToeBase"));
	let rest = sub(sk.rest_world_pos[toe], sk.rest_world_pos[foot]);
	let want = match tilt {
		Some(tl) => apply(&tl.r, apply(&ry(yaw_deg - tl.yaw), apply(&rx(pitch_deg), rest))),
		None => apply(&ry(yaw_deg), apply(&rx(pitch_deg), rest)),
	};
	let up = match tilt {
		Some(tl) => apply(&tl.r, [0.0, 1.0, 0.0]),
		None => [0.0, 1.0, 0.0],
	};
	// level the sole: the foot's own carried up vector goes to world up (no roll from the leg IK)
	let pf = s.p[foot];
	let r = align(sub(s.p[toe], pf), carried(sk, s, foot, [0.0, 1.0, 0.0]), want, up);
	rotate_subtree(sk, s, foot, pf, &r);
	// Toe-off: bend the toe joint so the toes stay flat on the ground while the heel rises.
	if let Some(tip) = sk.idx(&format!("{side}Toe_End")) {
		if tilt.is_none() && pitch_deg > 0.0 {
			let pt = s.p[toe];
			let seg = sub(s.p[tip], pt);
			let flat = [seg[0], 0.0, seg[2]];
			if len(flat) > 1e-6 {
				rotate_subtree(sk, s, toe, pt, &align(seg, [0.0, 1.0, 0.0], flat, [0.0, 1.0, 0.0]));
			}
		}
	}
}

/// The palm's axes { d, l, n } on pose s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PalmAxes {
	pub d: V3,
	pub l: V3,
	pub n: V3,
}
pub fn palm_axes(sk: &Skeleton, s: &State, side: &str) -> PalmAxes {
	let h = sk.i(&format!("{side}Hand"));
	let m1 = sk.i(&format!("{side}HandMiddle1"));
	let d = norm(sub(s.p[m1], s.p[h]));
	let mut l = sub(s.p[sk.i(&format!("{side}HandIndex1"))], s.p[sk.i(&format!("{side}HandPinky1"))]);
	l = norm(sub(l, scale(d, dot(l, d))));
	PalmAxes { d, l, n: cross(d, l) }
}

thread_local! {
	static PALM_POINTS: RefCell<HashMap<(usize, String, String), V3>> = RefCell::new(HashMap::new());
	static FINGER_REACHES: RefCell<HashMap<(usize, String, String), f64>> = RefCell::new(HashMap::new());
}
/// A per-rig cache key (the JS's WeakMap on sk): the skeleton's address and model.
pub(crate) fn rig_key(sk: &Skeleton) -> (usize, String) {
	(sk as *const Skeleton as usize, sk.model.clone())
}

/// The palm's own point for a grasp that presses a face, [d, l, n] on the palm axes from the knuckles of the index
/// and middle fingers (limbs.js palmPoint). Cached per rig and side.
pub fn palm_point(sk: &Skeleton, side: &str, grasp: &str) -> V3 {
	let (addr, model) = rig_key(sk);
	let key = (addr, model, format!("{side}:{grasp}"));
	if let Some(v) = PALM_POINTS.with(|m| m.borrow().get(&key).copied()) {
		return v;
	}
	let mut s = rest_state(sk);
	fingers(sk, &mut s, side, Some(&vec![("flat".to_string(), 1.0)]));
	let p = |s: &State, j: &str| s.p[sk.i(&format!("{side}Hand{j}"))];
	// the grasp offsets are the X Bot hand's: an adapted rig scales them by its hand
	let ax = palm_axes(sk, &s, side);
	let k = rig_scale(sk, "hand");
	let g0 = grasp_points(grasp).unwrap_or([0.0, 0.0, 0.0]);
	let g = [g0[0] * k, g0[1] * k, g0[2] * k];
	let n = if side == "Right" { -g[2] } else { g[2] };
	let pt = add(scale(add(p(&s, "Index2"), p(&s, "Middle2")), 0.5), add(scale(ax.d, g[0]), add(scale(ax.l, g[1]), scale(ax.n, n))));
	let v = sub(pt, scale(add(p(&s, "Index1"), p(&s, "Middle1")), 0.5));
	let out = [dot(v, ax.d), dot(v, ax.l), dot(v, ax.n)];
	PALM_POINTS.with(|m| m.borrow_mut().insert(key, out));
	out
}

/// How far the flat fingers reach past a grasp's palm point along the palm axis d, m (limbs.js fingerReach).
pub fn finger_reach(sk: &Skeleton, side: &str, grasp: &str, preset: &str) -> f64 {
	let (addr, model) = rig_key(sk);
	let key = (addr, model, format!("{side}:{grasp}:{preset}"));
	if let Some(v) = FINGER_REACHES.with(|m| m.borrow().get(&key).copied()) {
		return v;
	}
	let mut s = rest_state(sk);
	let pp = palm_point(sk, side, grasp);
	fingers(sk, &mut s, side, Some(&vec![(preset.to_string(), 1.0)]));
	let p = |j: &str| s.p[sk.i(&format!("{side}Hand{j}"))];
	let ax = palm_axes(sk, &s, side);
	let knuckles = scale(add(p("Index1"), p("Middle1")), 0.5);
	let pt = add(knuckles, add(scale(ax.d, pp[0]), add(scale(ax.l, pp[1]), scale(ax.n, pp[2]))));
	let vals: Vec<f64> = ["Index", "Middle", "Ring", "Pinky"]
		.iter()
		.map(|x| {
			let tip = p(&format!("{x}4"));
			if preset == "flat" {
				dot(sub(tip, pt), ax.d)
			} else {
				len(sub(tip, pt))
			}
		})
		.collect();
	let out = jm::max_of(&vals);
	FINGER_REACHES.with(|m| m.borrow_mut().insert(key, out));
	out
}

/// Turn the elbow `deg` about the shoulder-wrist line: the hand keeps its place and its world turn.
pub fn swivel_elbow(sk: &Skeleton, s: &mut State, side: &str, deg: f64) {
	let a = sk.i(&format!("{side}Arm"));
	let h = sk.i(&format!("{side}Hand"));
	let r = axis_rot(sub(s.p[h], s.p[a]), deg);
	let pa = s.p[a];
	rotate_subtree(sk, s, a, pa, &r);
	let ph = s.p[h];
	rotate_subtree(sk, s, h, ph, &t(&r));
}

/// Wrist twist (about the forearm) and flex (about the knuckle line), degrees, clamped.
pub fn wrist(sk: &Skeleton, s: &mut State, side: &str, twist_deg: f64, flex_deg: f64) {
	let truthy = |x: f64| x != 0.0 && !x.is_nan();
	if !truthy(twist_deg) && !truthy(flex_deg) {
		return;
	}
	let h = sk.i(&format!("{side}Hand"));
	let fa = sk.i(&format!("{side}ForeArm"));
	let ax_t = norm(sub(s.p[h], s.p[fa]));
	let l = palm_axes(sk, s, side).l;
	let ax_f = norm(sub(l, scale(ax_t, dot(l, ax_t))));
	let ph = s.p[h];
	rotate_subtree(sk, s, h, ph, &axis_rot(ax_f, clamp(flex_deg, -70.0, 70.0)));
	let ph = s.p[h];
	rotate_subtree(sk, s, h, ph, &axis_rot(ax_t, clamp(twist_deg, -85.0, 85.0)));
}

/// The fingers in FINGER_PRESETS' order.
pub const FINGER_NAMES: [&str; 5] = ["Index", "Middle", "Ring", "Pinky", "Thumb"];
fn finger_slot(f: &str) -> Option<usize> {
	FINGER_NAMES.iter().position(|x| *x == f)
}
/// Finger curl presets, degrees per phalanx (1, 2, 3) for Index, Middle, Ring, Pinky, Thumb (thumb: [opposition, curl, curl]).
fn finger_preset(p: &str) -> Option<[[f64; 3]; 5]> {
	Some(match p {
		"relaxed" => [[12.0, 18.0, 10.0], [15.0, 20.0, 12.0], [18.0, 22.0, 12.0], [20.0, 24.0, 14.0], [15.0, 10.0, 8.0]],
		"fist" => [[80.0, 95.0, 60.0], [85.0, 95.0, 60.0], [85.0, 95.0, 60.0], [85.0, 95.0, 60.0], [15.0, 10.0, 8.0]],
		"grip" => [[55.0, 60.0, 35.0], [60.0, 62.0, 35.0], [62.0, 62.0, 35.0], [65.0, 62.0, 35.0], [15.0, 10.0, 8.0]],
		"cigarette" => [[8.0, 10.0, 6.0], [10.0, 12.0, 8.0], [60.0, 75.0, 45.0], [65.0, 80.0, 45.0], [35.0, 25.0, 20.0]],
		"point" => [[0.0, 0.0, 0.0], [80.0, 95.0, 60.0], [85.0, 95.0, 60.0], [85.0, 95.0, 60.0], [40.0, 30.0, 30.0]],
		"spherical" => [[35.0, 40.0, 25.0], [38.0, 42.0, 25.0], [40.0, 42.0, 25.0], [42.0, 44.0, 25.0], [15.0, 10.0, 8.0]],
		"flat" => [[3.0, 4.0, 2.0], [3.0, 4.0, 2.0], [3.0, 4.0, 2.0], [3.0, 4.0, 2.0], [55.0, 3.0, 2.0]],
		"hook" => [[5.0, 85.0, 25.0], [5.0, 88.0, 25.0], [5.0, 88.0, 25.0], [5.0, 85.0, 25.0], [55.0, 5.0, 3.0]],
		_ => return None,
	})
}
/// A ball's fingers fan out round it: degrees about the palm normal at the knuckle by preset weight (SPREAD).
pub fn spread_of(p: &str, f: &str) -> Option<f64> {
	if p != "spherical" {
		return None;
	}
	Some(match f {
		"Index" => 9.0,
		"Middle" => 2.0,
		"Ring" => -5.0,
		"Pinky" => -12.0,
		_ => return None,
	})
}

/// Past a sum of 1 the preset weights (relaxed aside) share it, so a blend never curls further than its strongest preset.
pub fn shares(weights: Option<&Weights>) -> Option<Weights> {
	let w = weights?;
	let sum = w.iter().fold(0.0, |acc, (p, v)| acc + if p == "relaxed" { 0.0 } else { or0(*v) });
	if sum > 1.0 {
		Some(w.iter().map(|(p, v)| (p.clone(), if p == "relaxed" { *v } else { or0(*v) / sum })).collect())
	} else {
		Some(w.clone())
	}
}

/// Degrees phalanx k (0..2) of finger f curls at preset weights `weights` (blended over relaxed).
pub fn finger_curl(weights: Option<&Weights>, f: &str, k: usize) -> f64 {
	let fi = finger_slot(f).expect("finger name");
	let base = finger_preset("relaxed").unwrap();
	let sh = shares(weights).unwrap_or_default();
	base[fi][k] + sh.iter().fold(0.0, |acc, (p, w)| acc + or0(*w) * (finger_preset(p).map(|t| t[fi][k]).unwrap_or(base[fi][k]) - base[fi][k]))
}
/// The fist's curl of phalanx k of finger f: as far as a finger closes.
pub fn fist_curl(f: &str, k: usize) -> f64 {
	finger_preset("fist").unwrap()[finger_slot(f).expect("finger name")][k]
}

/// A closing hand's thumb, by preset weight: [oppose, across, flex2, flex3] degrees (THUMB_WRAP).
pub fn thumb_wrap(p: &str) -> Option<[f64; 4]> {
	Some(match p {
		"fist" => [-70.0, -5.0, 5.0, 80.0],
		"grip" => [-30.0, -30.0, 30.0, 10.0],
		"spherical" => [-40.0, -20.0, 20.0, 10.0],
		_ => return None,
	})
}

/// Blend presets by weight over `relaxed` and curl every finger toward the palm.
pub fn fingers(sk: &Skeleton, s: &mut State, side: &str, given: Option<&Weights>) {
	let weights = shares(given);
	let sign = if side == "Left" { -1.0 } else { 1.0 };
	let list = weights.clone().unwrap_or_default();
	for f in ["Index", "Middle", "Ring", "Pinky"] {
		let spread = list.iter().fold(0.0, |acc, (p, w)| acc + or0(*w) * spread_of(p, f).unwrap_or(0.0));
		if let Some(j) = sk.idx(&format!("{side}Hand{f}1")) {
			if spread != 0.0 && !spread.is_nan() {
				let n = palm_axes(sk, s, side).n;
				let pj = s.p[j];
				rotate_subtree(sk, s, j, pj, &axis_rot(n, spread));
			}
		}
	}
	for f in FINGER_NAMES {
		for k in 0..3 {
			let Some(j) = sk.idx(&format!("{side}Hand{f}{}", k + 1)) else { continue };
			let ax = palm_axes(sk, s, side);
			let axis = if f == "Thumb" && k == 0 { ax.d } else { ax.l };
			let pj = s.p[j];
			rotate_subtree(sk, s, j, pj, &axis_rot(axis, sign * finger_curl(weights.as_ref(), f, k)));
		}
	}
	let wrap: Vec<f64> = (0..4).map(|i| list.iter().fold(0.0, |acc, (p, w)| acc + or0(*w) * thumb_wrap(p).map(|t| t[i]).unwrap_or(0.0))).collect();
	if wrap.iter().any(|&w| w != 0.0 && !w.is_nan()) {
		wrap_thumb(sk, s, side, [wrap[0], wrap[1], wrap[2], wrap[3]]);
	}
}

fn wrap_thumb(sk: &Skeleton, s: &mut State, side: &str, [oppose, across, flex2, flex3]: [f64; 4]) {
	let sign = if side == "Left" { -1.0 } else { 1.0 };
	let j = |k: usize| sk.idx(&format!("{side}HandThumb{k}"));
	let Some(j1) = j(1) else { return };
	let ax = palm_axes(sk, s, side);
	let p1 = s.p[j1];
	rotate_subtree(sk, s, j1, p1, &axis_rot(ax.d, sign * oppose));
	// n = d x l flips with the mirror, so the turn across the palm keeps its sign on both hands
	let p1 = s.p[j1];
	rotate_subtree(sk, s, j1, p1, &axis_rot(ax.n, across));
	for (k, deg) in [(2usize, flex2), (3usize, flex3)] {
		let jk = j(k).expect("thumb joint");
		let next = j(k + 1).expect("thumb joint");
		let pk = s.p[jk];
		let axis = norm(cross(norm(sub(s.p[next], pk)), ax.n));
		rotate_subtree(sk, s, jk, pk, &axis_rot(axis, sign * deg));
	}
}

#[cfg(test)]
mod tests {
	use super::super::skeleton::x_bot;
	use super::*;
	#[test]
	fn reach_and_fold() {
		let (a, b) = (0.28, 0.27);
		assert!((flexion_at(a, b, reach_at(a, b, 90.0)) - 90.0).abs() < 1e-9);
		assert_eq!(arm_reach(a, b, 0.5, ELBOW_FOLD, ELBOW_STOP), 0.5);
		let k = reach_at(a, b, ELBOW_FOLD);
		let w = k - reach_at(a, b, ELBOW_STOP);
		assert!((arm_reach(a, b, 0.0, ELBOW_FOLD, ELBOW_STOP) - (k - w)).abs() < 1e-12);
	}
	#[test]
	fn curls_and_shares() {
		let w = vec![("fist".to_string(), 1.0), ("grip".to_string(), 1.0)];
		let sh = shares(Some(&w)).unwrap();
		assert_eq!(sh[0].1, 0.5);
		assert!((finger_curl(Some(&w), "Index", 1) - (18.0 + 0.5 * (95.0 - 18.0) + 0.5 * (60.0 - 18.0))).abs() < 1e-12);
		assert_eq!(finger_curl(None, "Thumb", 0), 15.0);
		assert_eq!(fist_curl("Pinky", 0), 85.0);
	}
	#[test]
	fn arm_ik_lands() {
		let sk = x_bot();
		let mut s = rest_state(sk);
		let (a, fa, h) = (sk.i("RightArm"), sk.i("RightForeArm"), sk.i("RightHand"));
		let target = add(s.p[a], [-0.1, -0.3, 0.25]);
		let miss = two_bone(sk, &mut s, a, fa, h, target, [0.0, -1.0, -0.3], [0.0, 0.0, -1.0], Some(Stop::Elbow));
		assert!(miss.abs() < 1e-9);
		assert!(len(sub(s.p[h], target)) < 1e-9);
		let pp = palm_point(sk, "Right", "palm");
		assert!(pp.iter().all(|v| v.is_finite()));
		assert!(finger_reach(sk, "Right", "support", "flat") > 0.0);
	}
}
