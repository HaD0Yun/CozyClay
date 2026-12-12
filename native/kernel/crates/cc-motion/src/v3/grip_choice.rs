//! src/motion3/grip-choice.js. The grip a keyed carry keeps (C18). Without at/along a carry keeps the palm-object
//! transform of its grab frame (object_keys.rs attach), and nothing chose that grip. A person picks the grip for where
//! the object is going (end-state comfort), so for a keyed carry whose grip is free the grab offset is chosen here over
//! the carry's keyed path:
//!   cost      at the grab (the hand takes the grip on the body at rest) and along the keys, the arm's wrist need at the
//!             elbow the hold solve takes (arm_orient.rs landscape) priced against the comfortable ranges
//!             (WRIST_COMFORT: z^2 inside, STEEP to the anatomical limits, OVER past them), plus REACH per squared
//!             centimetre the arm is short or folded and BODY per squared centimetre the arm or the hand goes into the
//!             body (body.rs)
//!   faithful  the keys as the compile resolves them (key_aim.rs), priced every STEP frames; today's grip that keeps
//!             every frame comfortable stays
//!   search    from today's grip, turns of STEPS degrees about the palm axes while the rough cost (the grab and KEYS
//!             keys, an aim key at the best of ROLLS rolls by the strain) drops
//!   pick      the found grip only when its faithful cost beats today's by MARGIN or SHARE of it (no flip for less)
//! Deterministic. Ported as it is: a default for one kind of hold, its constants from one bench (rules 1, 2).
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::body::{body_for, segment_depth};
use super::carried::{compose, invert, relative};
use super::compiler::arm_orient::{landscape, ELBOW_REST, WRIST_COMFORT, WRIST_LIMITS};
use super::compiler::hold::{aim_arm, hold_cost, Pose3};
use super::compiler::limbs::{reach_at, ELBOW_FOLD};
use super::compiler::math::{axis_rot, col, len, mat_from_quat, mul, norm, quat_from_mat, sub, t, M3, V3};
use super::compiler::pose::Res;
use super::compiler::quat::{arc_quat, axis_quat, qdot, qlog, qmul, qrot, slerp};
use super::compiler::skeleton::{Skeleton, State};
use super::edit_vals::{arr, entries, get, v3_of};
use super::object_keys::{aim_key, curve_of, keyed_pose, sorted_keys};
use crate::math as jm;
use cc_doc::json::Value;

const THIN: f64 = 0.045;
const ROLLS: usize = 4;
const KEYS: usize = 8;
const STEPS: [f64; 2] = [30.0, 10.0];
const TRIES: usize = 2;
const STEP: f64 = 4.0;
const MARGIN: f64 = 2.0;
const SHARE: f64 = 0.1;
const COMFORTABLE: f64 = 1.5;
const REACH: f64 = 20.0;
const BODY: f64 = 4.0;
const STEEP: f64 = 8.0;
const OVER: f64 = 400.0;
/// The palm frame's columns (carriedPose): the fingers' line, the palm normal, the knuckle line (reversed).
const AXES: [&str; 3] = ["the fingers' line", "the palm normal", "the knuckle line"];

fn r2(v: f64) -> f64 {
	jm::round(v * 100.0) / 100.0
}

/// between(A, B, t): the rotation a fraction t of the way from A to B.
pub fn between(a: &M3, b: &M3, tt: f64) -> M3 {
	let qa = quat_from_mat(a);
	let mut qb = quat_from_mat(b);
	if qdot(qa, qb) < 0.0 {
		qb = qb.map(|v| -v);
	}
	mat_from_quat(slerp(qa, qb, tt))
}

/// price(v, comfort, limits): one wrist turn v (deg) against its comfortable range and anatomical limits.
fn price(v: f64, [clo, chi]: [f64; 2], [llo, lhi]: [f64; 2]) -> f64 {
	let c = if v >= 0.0 { chi } else { -clo };
	let l = if v >= 0.0 { lhi } else { -llo };
	let a = v.abs();
	if a <= c {
		return jm::pow(a / c, 2.0);
	}
	let e = (jm::min(a, l) - c) / jm::max(1e-6, l - c);
	1.0 + STEEP * e * e + if a > l { OVER * jm::pow((a - l) / l, 2.0) } else { 0.0 }
}

/// comfortCost(sk, s, side, palm, now): the arm's comfort-priced cost of holding palm frame `palm` on pose s (the plain
/// arm of `side`, `now` its palm frame there).
fn comfort_cost(sk: &Skeleton, s: &State, side: &str, palm: &Pose3, now: &Pose3) -> f64 {
	let aim = aim_arm(sk, s, side, palm, now, 1.0, None);
	let w = aim.wrist_at(&aim.goal);
	let land = landscape(sk, s, side, &aim.goal, w, aim.plane, ELBOW_REST, 0.0, false);
	let arm = land.at(land.softmin());
	let sp = s.p[sk.i(&format!("{side}Arm"))];
	let fa = s.p[sk.i(&format!("{side}ForeArm"))];
	let a = len(sub(fa, sp));
	let b = len(sub(s.p[sk.i(&format!("{side}Hand"))], fa));
	let fold = jm::max(0.0, reach_at(a, b, ELBOW_FOLD) - len(sub(w, sp)));
	let into = match body_for(sk) {
		Some(body) => jm::max_of(&[
			segment_depth(&body, sk, s, sk.i(&format!("{side}Arm")), sp, arm.elbow),
			segment_depth(&body, sk, s, sk.i(&format!("{side}ForeArm")), arm.elbow, w),
			segment_depth(&body, sk, s, sk.i(&format!("{side}Hand")), w, palm.pos),
		]),
		None => 0.0,
	};
	["twist", "flex", "dev"].iter().fold(0.0, |c, k| c + price(arm.need.get(k), WRIST_COMFORT.of(k), WRIST_LIMITS.of(k)))
		+ REACH * (jm::pow(land.miss * 100.0, 2.0) + jm::pow(fold * 100.0, 2.0))
		+ BODY * jm::pow(into * 100.0, 2.0)
}

/// keyCost(sk, s, side, key, now, A, priceOf): the rough cost of a key with offset A: a rot key at its rot; an aim key
/// turned from where the carry holds it, at its roll or at the best of ROLLS rolls by the arm's strain.
fn key_cost(sk: &Skeleton, s: &State, side: &str, key: &Value, now: &Pose3, a: &Pose3, price_of: &dyn Fn(&Pose3) -> f64) -> f64 {
	let k = aim_key(key);
	let Some(aim) = k.aim else { return price_of(&Pose3 { pos: k.pos, r: mat_from_quat(k.rot.unwrap_or([f64::NAN; 4])) }) };
	let from = quat_from_mat(&compose(now, a).r);
	let d = norm(aim);
	let q0 = qmul(arc_quat(norm(qrot(from, [0.0, 1.0, 0.0])), d), from);
	let pose = |r: f64| Pose3 { pos: k.pos, r: mat_from_quat(qmul(axis_quat(d, r), q0)) };
	if let Some(roll) = k.roll {
		return price_of(&pose(roll));
	}
	let mut best: Option<(Pose3, f64)> = None;
	for j in 0..ROLLS {
		let p = pose(j as f64 * (360.0 / ROLLS as f64) - 180.0);
		let strain = hold_cost(sk, s, side, &compose(&p, &invert(a)), now, false);
		if best.as_ref().map_or(true, |b| strain < b.1) {
			best = Some((p, strain));
		}
	}
	price_of(&best.unwrap().0)
}

/// thinBody(scene, id): body or group `id` is thin (two half sizes under THIN m: a cup, a can, a bar, a handle); a
/// group by its largest part. A box keeps the grip grip.js gives it at the grab.
pub fn thin_body(scene: &Value, id: &str) -> bool {
	let halves: Vec<V3> = entries(get(scene, "objects"))
		.iter()
		.filter(|(k, o)| (k == id || arr(get(o, "ancestors")).iter().any(|a| a.as_str() == Some(id))) && super::edit_vals::truthy(get(o, "half")))
		.map(|(_, o)| v3_of(get(o, "half")).unwrap_or([f64::NAN; 3]))
		.collect();
	if halves.is_empty() {
		return false;
	}
	let half = halves[1..].iter().fold(halves[0], |m, h| if h[0] * h[1] * h[2] > m[0] * m[1] * m[2] { *h } else { m });
	let long = (1..3).fold(0, |a, i| if half[i] > half[a] { i } else { a });
	(0..3).filter(|&i| i != long).all(|i| half[i] < THIN)
}

/// spread(keys, n): at most n of the keys, spread over them (the first and the last kept).
fn spread<T: Copy>(keys: &[T], n: usize) -> Vec<T> {
	if keys.len() <= n {
		return keys.to_vec();
	}
	(0..n).map(|i| keys[jm::round((i as f64 * (keys.len() as f64 - 1.0)) / (n as f64 - 1.0)) as usize]).collect()
}

/// named(R0, R): how the found rotation R differs from today's R0, in words.
fn named(r0: &M3, r: &M3) -> String {
	let v = qlog(quat_from_mat(&mul(&t(r0), r)));
	let deg = jm::round((2.0 * len(v) * 180.0) / jm::PI);
	let i = (1..3).fold(0, |m, j| if v[j].abs() > v[m].abs() { j } else { m });
	format!("today's grip turned {} deg, mostly about {}", jm::num_str(deg), AXES[i])
}

/// The rest pose a grip is chosen against: the body's pose at the grab and its half sizes (None: a group, or a pose read
/// without them).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RestPose {
	pub pose: Pose3,
	pub half: Option<V3>,
}

/// chooseGrip's arguments: plain(f) solves frame f without keys, palm_of(s) is the carry's palm frame on a pose, rest
/// the body's pose at the grab, map a key frame to its timeline frame.
pub struct GripArgs<'a> {
	pub sk: &'a Skeleton,
	pub o: &'a Value,
	pub side: &'a str,
	pub grab: f64,
	pub rest: Option<&'a RestPose>,
	pub plain: &'a dyn Fn(f64) -> Res<Rc<State>>,
	pub palm_of: &'a dyn Fn(&State) -> Pose3,
	pub map: &'a dyn Fn(f64) -> f64,
}

/// chooseGrip's answer: { offset, name, cost, today }.
#[derive(Clone, Debug, PartialEq)]
pub struct GripChoice {
	pub offset: Pose3,
	pub name: String,
	pub cost: f64,
	pub today: f64,
}

struct Faithful {
	a: Pose3,
	cost: f64,
	worst: f64,
}

/// chooseGrip({ sk, o, side, grab, rest, plain, palmOf, map }) -> { offset, name, cost, today }: the grab offset a keyed
/// carry with a free grip keeps (see the module head).
pub fn choose_grip(g: GripArgs) -> Res<GripChoice> {
	let GripArgs { sk, o, side, grab, rest, plain, palm_of, map } = g;
	let solved: RefCell<HashMap<i64, (Rc<State>, Pose3)>> = RefCell::new(HashMap::new());
	let err: RefCell<Option<String>> = RefCell::new(None);
	let at = |f: f64| -> Option<(Rc<State>, Pose3)> {
		let g = jm::round(f) as i64;
		if let Some(v) = solved.borrow().get(&g) {
			return Some(v.clone());
		}
		match plain(g as f64) {
			Ok(s) => {
				let now = palm_of(&s);
				solved.borrow_mut().insert(g, (s.clone(), now));
				Some((s, now))
			}
			Err(e) => {
				err.borrow_mut().get_or_insert(e);
				None
			}
		}
	};
	let fail = || err.borrow_mut().take().unwrap_or_default();
	let Some((s0, now0)) = at(grab) else { return Err(fail()) };
	let keys = sorted_keys(o);
	let key_vals: Vec<&Value> = keys.iter().map(|(_, k)| *k).collect();
	let some = spread(&key_vals, KEYS);
	let rest_pose = rest.map(|r| r.pose).unwrap_or(Pose3 { pos: [f64::NAN; 3], r: [[f64::NAN; 3]; 3] });
	let offset_of = |r: &M3| relative(&Pose3 { pos: now0.pos, r: *r }, &rest_pose);
	let held = |a: &Pose3, f: f64, pose: &Pose3| match at(f) {
		Some((s, now)) => comfort_cost(sk, &s, side, &compose(pose, &invert(a)), &now),
		None => f64::NAN,
	};
	let grab_cost = |a: &Pose3| comfort_cost(sk, &s0, side, &compose(&rest_pose, &invert(a)), &now0);
	let rough = |r: &M3| {
		let a = offset_of(r);
		grab_cost(&a)
			+ some.iter().fold(0.0, |sum, key| {
				let f = map(get(key, "f").as_f64().unwrap_or(f64::NAN));
				match at(f) {
					Some((s, now)) => sum + key_cost(sk, &s, side, key, &now, &a, &|pose| held(&a, f, pose)),
					None => f64::NAN,
				}
			})
	};
	let top = 2.0 * rest.and_then(|r| r.half).map(|h| h[1]).unwrap_or(0.0);
	let faithful = |r: &M3| {
		let a = offset_of(r);
		let t0 = jm::round(map(keys[0].0));
		let t1 = jm::round(map(keys[keys.len() - 1].0));
		let plain_q = |tt: f64| match at(tt) {
			Some((_, now)) => quat_from_mat(&compose(&now, &a).r),
			None => [f64::NAN; 4],
		};
		let strain = |tt: f64, pos: V3, q: [f64; 4], shoulder: bool| match at(tt) {
			Some((s, now)) => hold_cost(sk, &s, side, &compose(&Pose3 { pos, r: mat_from_quat(q) }, &invert(&a)), &now, shoulder),
			None => f64::NAN,
		};
		let curve = curve_of(o, map, &plain_q, Some(&strain), top);
		let mut cost = grab_cost(&a);
		let mut worst = cost;
		let mut f = t0;
		while f <= t1 {
			let c = held(&a, f, &keyed_pose(&curve, f));
			cost += c;
			worst = jm::max(worst, c);
			f += STEP;
		}
		Faithful { a, cost, worst }
	};
	// today's grip that keeps every frame comfortable (each turn inside its range) stays as it is
	let today = faithful(&now0.r);
	if let Some(e) = err.borrow_mut().take() {
		return Err(e);
	}
	if today.worst <= COMFORTABLE {
		return Ok(GripChoice { offset: today.a, name: "today".into(), cost: r2(today.cost), today: r2(today.cost) });
	}
	let mut cur_r = now0.r;
	let mut cur_rough = rough(&now0.r);
	let mut moved = false;
	for step in STEPS {
		let mut better = true;
		let mut tries = 0;
		while better && tries < TRIES {
			better = false;
			for i in 0..3 {
				for sign in [1.0, -1.0] {
					let r = mul(&axis_rot(col(&cur_r, i), sign * step), &cur_r);
					let c = rough(&r);
					if c < cur_rough - 1e-6 {
						cur_r = r;
						cur_rough = c;
						better = true;
						moved = true;
					}
				}
			}
			tries += 1;
		}
	}
	let (found_name, found) = if moved { (named(&now0.r, &cur_r), faithful(&cur_r)) } else { ("today".to_string(), Faithful { a: today.a, cost: today.cost, worst: today.worst }) };
	if let Some(e) = err.borrow_mut().take() {
		return Err(e);
	}
	let today_cost = today.cost;
	let (name, pick) = if found.cost < today_cost - jm::max(MARGIN, SHARE * today_cost) { (found_name, found) } else { ("today".to_string(), today) };
	Ok(GripChoice { offset: pick.a, name, cost: r2(pick.cost), today: r2(today_cost) })
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn prices() {
		// inside the comfortable range: (v / c)^2; at the limit: 1 + STEEP; past it, OVER on top
		assert_eq!(price(25.0, [-50.0, 50.0], [-85.0, 85.0]), 0.25);
		assert_eq!(price(-85.0, [-50.0, 50.0], [-85.0, 85.0]), 1.0 + STEEP);
		assert!((price(102.0, [-50.0, 50.0], [-85.0, 85.0]) - (1.0 + STEEP + OVER * 0.04)).abs() < 1e-9);
	}

	#[test]
	fn thin_bodies() {
		let scene = parse(r#"{"objects":{"cup":{"half":[0.04,0.06,0.04]},"box":{"half":[0.2,0.2,0.2]},"h":{"half":[0.01,0.02,0.01],"ancestors":["mug"]},"b":{"half":[0.03,0.05,0.03],"ancestors":["mug"]}}}"#).unwrap();
		assert!(thin_body(&scene, "cup"));
		assert!(!thin_body(&scene, "box"));
		assert!(thin_body(&scene, "mug"));
		assert!(!thin_body(&scene, "none"));
	}

	#[test]
	fn spreads_and_names() {
		let k: Vec<usize> = (0..20).collect();
		assert_eq!(spread(&k, 8), vec![0, 3, 5, 8, 11, 14, 16, 19]);
		assert_eq!(spread(&k[..5], 8), vec![0, 1, 2, 3, 4]);
		let r0 = super::super::compiler::math::i3();
		let r = super::super::compiler::math::ry(40.0);
		// the JS doubles the rotation vector qlog already gives in full: a 40 deg turn reads 80 (kept as it is)
		assert_eq!(named(&r0, &r), "today's grip turned 80 deg, mostly about the palm normal");
		let m = between(&r0, &r, 0.5);
		let want = super::super::compiler::math::ry(20.0);
		for i in 0..3 {
			for j in 0..3 {
				assert!((m[i][j] - want[i][j]).abs() < 1e-12);
			}
		}
	}
}
