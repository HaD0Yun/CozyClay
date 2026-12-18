//! Port of `src/motion3/seat.js` (84 lines). A carried object rests in the hand that holds it (#816). On the grasp path
//! (a carry with no at/along, or naming a carry grasp) with fix.grasp on:
//!   frame  the palm frame stands on the Hand bone: the prop origin where the bind pose has it against the hand
//!   seat   the grab-frame offset slides along the palm normal until the palm and the knuckles just touch the object
//!          (their skin TOUCH m off it): found once per offset by bisection on the bind hand
//!   settle over SETTLE frames from the grab the object eases from where it rests into its seat (smoothstep)
use super::edit_lanes::{Lanes, Pose};
use super::edit_vals::{entries, get, text, truthy};
use super::shapes::{capsule_depth, shape_of, Entry, Shape};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, scale, sub, t, V};
use cc_pose::m::motion3_compiler_skeleton::{rest_state, Skeleton};
use std::collections::HashMap;

const TOUCH: f64 = 0.002;
const PALM: f64 = 0.022;
const KNUCKLE: f64 = 0.012;
const NEAR: f64 = 0.04;
const FAR: f64 = 0.15;
const STEPS: usize = 12;
pub const SETTLE: f64 = 4.0;

/// compiler/pose.js SIDES: hand key -> bone side.
fn side_of(hand: &str) -> &'static str {
	if hand == "l" {
		"Left"
	} else {
		"Right"
	}
}

/// The parts of body or group `id`: [(id, entry)] of scene.objects that are it or under it.
fn parts<'a>(scene: &'a Value, id: &str) -> Vec<(&'a String, &'a Value)> {
	entries(get(scene, "objects")).iter().filter(|(k, e)| k == id || super::edit_vals::arr(get(e, "ancestors")).iter().any(|a| a.as_str() == Some(id))).map(|(k, e)| (k, e)).collect()
}

/// `seatsInHand(spec, o, scene, id)`: carry entry o of body or group `id` rests in its hand: grasp physics on, and a
/// carry grasp named, or no pinned at/along on one round body.
pub fn seats_in_hand(spec: &Value, o: &Value, scene: &Value, id: &str) -> bool {
	let fix = get(spec, "fix");
	fix != &Value::Bool(false) && get(fix, "grasp") != &Value::Bool(false) && truthy(get(o, "prop")) && (super::edit_vals::has(o, "grasp") || (!super::edit_vals::has(o, "at") && !super::edit_vals::has(o, "along") && round_body(scene, id)))
}
fn round_body(scene: &Value, id: &str) -> bool {
	let p = parts(scene, id);
	p.len() == 1 && shape_of(&Entry::from_value(p[0].1)) != Shape::Box
}

/// The seats found so far, per scene (the JS keeps them in a WeakMap on the scene object): the caller holds one per
/// scene.
#[derive(Default)]
pub struct SeatCache(HashMap<String, Pose>);

/// `seatOffset(sk, spec, scene, id, o, offset)`: the offset (in the palm frame of carry o's prop) that seats body or
/// group `id` against the palm: `offset` moved along the palm normal until the palm (Hand to Middle1) and the knuckles
/// (Index1 to Pinky1) touch it from outside.
pub fn seat_offset<L: Lanes>(l: &L, cache: &mut SeatCache, sk: &Skeleton, spec: &Value, scene: &Value, id: &str, o: &Value, offset: &Pose) -> Pose {
	let prop_name = text(get(o, "prop"));
	let key = format!("{id}|{prop_name}|{}", offset.pos.iter().map(|v| crate::math::to_fixed(*v, 6)).collect::<Vec<_>>().join(","));
	if let Some(p) = cache.0.get(&key) {
		return *p;
	}
	let prop = get(get(spec, "props"), &prop_name);
	let hand_key = text(get(prop, "hand"));
	let side = side_of(&hand_key);
	let s0 = rest_state(sk);
	let frame = l.carried_pose(sk, spec, &s0, &prop_name, true);
	let local = |p: V| apply(&t(&frame.r), sub(p, frame.pos));
	let j = |n: &str| local(sk.idx(&format!("{side}{n}")).and_then(|i| s0.p.get(i).copied().flatten()).unwrap_or([f64::NAN; 3]));
	let hand = [(j("Hand"), j("HandMiddle1"), PALM), (j("HandIndex1"), j("HandPinky1"), KNUCKLE)];
	let root = rest_of(scene, id);
	let parts = parts(scene, id);
	let y = [0.0, 1.0, 0.0];
	let depth_at = |u: f64| {
		let at = Pose { pos: add(offset.pos, scale(y, u)), r: offset.r };
		let mut d = f64::NEG_INFINITY;
		for (_, e) in &parts {
			let mut entry = Entry::from_value(e);
			let placed = l.compose(&at, &l.relative(&root, &Pose { pos: entry.body.pos, r: entry.body.r }));
			entry.body.pos = placed.pos;
			entry.body.r = placed.r;
			for (a, b, r) in hand {
				d = crate::math::max(d, capsule_depth(l, &entry, a, b, r));
			}
		}
		d
	};
	// out of the hand is the palm's side: -n on the right hand, +n on the left
	let d0 = depth_at(0.0);
	let outward = if hand_key == "l" { 1.0 } else { -1.0 };
	let inside = d0 > -TOUCH;
	let (mut lo, mut hi) = (0.0, if inside { FAR } else { NEAR });
	let sign = if inside { outward } else { -outward };
	if inside || depth_at(sign * hi) > -TOUCH {
		for _ in 0..STEPS {
			let mid = (lo + hi) / 2.0;
			if (depth_at(sign * mid) > -TOUCH) == inside {
				lo = mid;
			} else {
				hi = mid;
			}
		}
	} else {
		lo = 0.0;
	}
	let seated = Pose { pos: add(offset.pos, scale(y, sign * if inside { hi } else { lo })), r: offset.r };
	cache.0.insert(key, seated);
	seated
}

/// `restOf(scene, id)`: the rest pose of a body or a group root (a group: its parts' ancestor pose).
pub fn rest_of(scene: &Value, id: &str) -> Pose {
	let e = get(get(scene, "objects"), id);
	if !e.is_null() {
		return Pose::from_value(e);
	}
	let g = entries(get(scene, "objects")).iter().find(|(_, x)| super::edit_vals::at(get(x, "ancestors"), 0).as_str() == Some(id));
	match g.map(|(_, x)| super::edit_vals::at(get(x, "ancestorPoses"), 0)) {
		Some(p) if !p.is_null() => Pose::from_value(p),
		_ => Pose::identity(),
	}
}

/// `settleAt(grab, f)`: how far into its seat a carried object is at absolute frame f (0 at the grab, 1 from SETTLE
/// frames on).
pub fn settle_at(grab: f64, f: f64) -> f64 {
	let t = crate::math::min(1.0, crate::math::max(0.0, (f - grab) / SETTLE));
	t * t * (3.0 - 2.0 * t)
}

/// `between(from, to, t)`: the world pose t of the way (same turn: the seat only slides).
pub fn between(from: &Pose, to: &Pose, t: f64) -> Pose {
	Pose { pos: add(from.pos, scale(sub(to.pos, from.pos), t)), r: to.r }
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn settle_eases_over_four_frames() {
		assert_eq!(settle_at(10.0, 9.0), 0.0);
		assert_eq!(settle_at(10.0, 12.0), 0.5);
		assert_eq!(settle_at(10.0, 20.0), 1.0);
		let a = Pose { pos: [0.0; 3], r: Pose::identity().r };
		let b = Pose { pos: [2.0, 0.0, 0.0], r: Pose::identity().r };
		assert_eq!(between(&a, &b, 0.25).pos, [0.5, 0.0, 0.0]);
	}

	#[test]
	fn round_bodies_seat() {
		let scene = parse(r#"{"objects":{"ball":{"renderer":"sphere","half":[0.1,0.1,0.1],"pos":[0,0,0],"R":[[1,0,0],[0,1,0],[0,0,1]]},"box":{"renderer":"box","half":[0.1,0.1,0.1],"pos":[0,0,0],"R":[[1,0,0],[0,1,0],[0,0,1]]}}}"#).unwrap();
		let spec = parse(r#"{"props":{"p":{"hand":"r"}}}"#).unwrap();
		assert!(seats_in_hand(&spec, &parse(r#"{"prop":"p"}"#).unwrap(), &scene, "ball"));
		assert!(!seats_in_hand(&spec, &parse(r#"{"prop":"p"}"#).unwrap(), &scene, "box"));
		assert!(seats_in_hand(&spec, &parse(r#"{"prop":"p","grasp":"power"}"#).unwrap(), &scene, "box"));
		assert!(!seats_in_hand(&parse(r#"{"fix":{"grasp":false}}"#).unwrap(), &parse(r#"{"prop":"p"}"#).unwrap(), &scene, "ball"));
		assert_eq!(rest_of(&scene, "nothing"), Pose::identity());
	}
}
