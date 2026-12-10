//! Port of the plain predicates of `src/motion3/carried.js`: what kind of `spec.objects` entry an entry is (a carry, a
//! follow, a switch) and whether it moves its record. The rest of carried.js (carriedPose, hingePose, compose,
//! relative) is reached through the compiler's seam and is not here. A field the JS reads as `undefined` is a field the
//! JSON value does not have (`has`); a field written as null counts as written, as in the JS.
use super::edit_vals::{get, has, plain};
use cc_doc::json::Value;

const MOVERS: [&str; 7] = ["prop", "follow", "pivot", "axis", "channel", "keys", "fall"];

/// `isCarried(o)`: the entry names a prop (a string).
pub fn is_carried(o: &Value) -> bool {
	get(o, "prop").as_str().is_some()
}

/// `isFollow(o)`: not carried, and `follow` is written.
pub fn is_follow(o: &Value) -> bool {
	!is_carried(o) && has(o, "follow")
}

/// `isSwitch(o)`: a plain object with none of prop, follow, pivot, axis, channel, keys or fall.
pub fn is_switch(o: &Value) -> bool {
	plain(o) && MOVERS.iter().all(|k| !has(o, k))
}

/// `movesRecord(o)`: a plain object that is not a switch (a carry, a follow or a hinge).
pub fn moves_record(o: &Value) -> bool {
	plain(o) && !is_switch(o)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn v(s: &str) -> Value {
		cc_doc::json::parse(s).unwrap()
	}

	/// The JS's answers for each kind of entry.
	#[test]
	fn kinds() {
		let carry = v(r#"{"prop":"hand","grab":3}"#);
		assert!(is_carried(&carry) && !is_follow(&carry) && !is_switch(&carry) && moves_record(&carry));
		let follow = v(r#"{"follow":"LeftHand"}"#);
		assert!(!is_carried(&follow) && is_follow(&follow) && !is_switch(&follow) && moves_record(&follow));
		let hinge = v(r#"{"pivot":[0,1,0],"axis":[0,1,0],"channel":"door"}"#);
		assert!(!is_carried(&hinge) && !is_follow(&hinge) && !is_switch(&hinge) && moves_record(&hinge));
		let switch = v(r#"{"visible":"lamp"}"#);
		assert!(is_switch(&switch) && !moves_record(&switch));
		// a prop that is no string is not a carry, but it is written: no switch
		let odd = v(r#"{"prop":3}"#);
		assert!(!is_carried(&odd) && !is_switch(&odd) && moves_record(&odd));
		// null counts as written (o.follow !== undefined)
		let null_follow = v(r#"{"follow":null}"#);
		assert!(is_follow(&null_follow) && moves_record(&null_follow));
		for x in [v("null"), v("[1]"), v("3")] {
			assert!(!is_switch(&x) && !moves_record(&x) && !is_carried(&x));
		}
	}
}

// ---- lane rest-core: the rigid-pose algebra and carriedPose of carried.js (the compiler's types: Pose3 { pos, R },
// the compiler skeleton and pose state), read by object-keys.rs, object_pose.rs, free_motion.rs and grip_choice.rs.
pub use self::poses::{carried_pose, compose, invert, prop_origin, relative};

mod poses {
	use super::super::compiler::hold::Pose3;
	use super::super::compiler::limbs::palm_axes;
	use super::super::compiler::math::{add, apply, cross, dot, mul, norm, scale, sub, t, V3};
	use super::super::compiler::pose::side_name;
	use super::super::compiler::skeleton::{bone_point, Skeleton, State};
	use super::super::edit_vals::{arr, get, v3_of};
	use cc_doc::json::Value;

	/// compose(a, b): a * b for rigid poses { pos, R }.
	pub fn compose(a: &Pose3, b: &Pose3) -> Pose3 {
		Pose3 { pos: add(a.pos, apply(&a.r, b.pos)), r: mul(&a.r, &b.r) }
	}
	/// relative(a, b): a^-1 * b, b in a's frame.
	pub fn relative(a: &Pose3, b: &Pose3) -> Pose3 {
		Pose3 { pos: apply(&t(&a.r), sub(b.pos, a.pos)), r: mul(&t(&a.r), &b.r) }
	}
	/// invert(p) (object-keys.js, grip-choice.js): p^-1.
	pub fn invert(p: &Pose3) -> Pose3 {
		let rt = t(&p.r);
		Pose3 { pos: scale(apply(&rt, p.pos), -1.0), r: rt }
	}

	fn origin_mean(sk: &Skeleton, prop: &Value, at: &dyn Fn(usize) -> V3) -> V3 {
		let names = arr(get(prop, "origin"));
		let sum = names.iter().fold([0.0, 0.0, 0.0], |a, b| add(a, at(b.as_str().and_then(|n| sk.idx(n)).unwrap_or(usize::MAX))));
		scale(sum, 1.0 / names.len() as f64)
	}

	/// propOrigin(sk, spec, s, o): the mean of the prop's origin joints on pose s (the point the hand holds the prop by).
	pub fn prop_origin(sk: &Skeleton, spec: &Value, s: &State, o: &Value) -> V3 {
		let prop = get(get(spec, "props"), get(o, "prop").as_str().unwrap_or_default());
		origin_mean(sk, prop, &|b| s.p.get(b).copied().unwrap_or([f64::NAN; 3]))
	}

	/// handOrigin: the prop origin carried by its hand's bone on pose s, where the bind pose has it against the hand.
	fn hand_origin(sk: &Skeleton, prop: &Value, s: &State) -> V3 {
		let h = sk.i(&format!("{}Hand", side_name(get(prop, "hand").as_str().unwrap_or_default())));
		let rest = &sk.rest_world_pos;
		let mean = origin_mean(sk, prop, &|b| rest.get(b).copied().unwrap_or([f64::NAN; 3]));
		bone_point(s, h, apply(&t(&sk.rest_world_rot[h]), sub(mean, rest[h])))
	}

	/// carriedPose(sk, spec, s, o, fixed): the world { pos, R } of a carried record on pose s (at/along offset); `fixed`:
	/// the origin rides the hand bone (seat.js).
	pub fn carried_pose(sk: &Skeleton, spec: &Value, s: &State, o: &Value, fixed: bool) -> Pose3 {
		let prop = get(get(spec, "props"), get(o, "prop").as_str().unwrap_or_default());
		let ax = palm_axes(sk, s, side_name(get(prop, "hand").as_str().unwrap_or_default()));
		let origin = if fixed { hand_origin(sk, prop, s) } else { origin_mean(sk, prop, &|b| s.p.get(b).copied().unwrap_or([f64::NAN; 3])) };
		let palm = |v: V3| add(scale(ax.d, v[0]), add(scale(ax.l, v[1]), scale(ax.n, v[2])));
		let y = norm(palm(v3_of(get(o, "along")).unwrap_or([0.0, 0.0, 1.0])));
		let mut x = sub(ax.d, scale(y, dot(ax.d, y)));
		if crate::math::hypot3(x[0], x[1], x[2]) < 1e-6 {
			x = sub(ax.l, scale(y, dot(ax.l, y)));
		}
		x = norm(x);
		let z = cross(x, y);
		Pose3 { pos: add(origin, palm(v3_of(get(o, "at")).unwrap_or([0.0; 3]))), r: [[x[0], y[0], z[0]], [x[1], y[1], z[1]], [x[2], y[2], z[2]]] }
	}

	#[cfg(test)]
	mod tests {
		use super::super::super::compiler::math::i3;
		use super::super::super::compiler::skeleton::{rest_state, x_bot};
		use super::*;

		#[test]
		fn algebra() {
			let a = Pose3 { pos: [1.0, 2.0, 3.0], r: super::super::super::compiler::math::ry(90.0) };
			let b = Pose3 { pos: [0.5, 0.0, -1.0], r: i3() };
			let ab = compose(&a, &b);
			let back = relative(&a, &ab);
			for i in 0..3 {
				assert!((back.pos[i] - b.pos[i]).abs() < 1e-12);
			}
			let id = compose(&a, &invert(&a));
			assert!(id.pos.iter().all(|v| v.abs() < 1e-12));
		}

		#[test]
		fn carried_pose_sits_at_the_origin() {
			let sk = x_bot();
			let s = rest_state(sk);
			let spec = cc_doc::json::parse(r#"{"props":{"cup":{"hand":"r","origin":["RightHandMiddle1","RightHandIndex1"]}}}"#).unwrap();
			let o = cc_doc::json::parse(r#"{"prop":"cup"}"#).unwrap();
			let p = carried_pose(sk, &spec, &s, &o, false);
			let want = scale(add(s.p[sk.i("RightHandMiddle1")], s.p[sk.i("RightHandIndex1")]), 0.5);
			for i in 0..3 {
				assert!((p.pos[i] - want[i]).abs() < 1e-12);
			}
			// at rest the fixed origin is the same point
			let f = carried_pose(sk, &spec, &s, &o, true);
			for i in 0..3 {
				assert!((f.pos[i] - want[i]).abs() < 1e-9);
			}
		}
	}
}

// ---- lane bind-env: hingePose of carried.js (the compiler's baked channels), read by compiler/compile.rs objectTracks.
pub use self::hinge::hinge_pose;

mod hinge {
	use super::super::compiler::channels::Baked;
	use super::super::compiler::hold::Pose3;
	use super::super::compiler::math::{add, apply, axis_rot, i3, mul, sub};
	use super::super::compiler::pose::Ch;
	use super::super::edit_vals::{get, m3_of, v3_of};
	use cc_doc::json::Value;

	/// hingePose(hinge, rest, baked, f): a record at `rest` turned by hinge { pivot, axis, channel } at frame f of the
	/// baked channels -> ({ pos, R }, angle). The angle is baked[channel][f] ?? 0 (degrees).
	pub fn hinge_pose(hinge: &Value, rest: &Value, baked: &Baked, f: f64) -> (Pose3, f64) {
		let channel = crate::v3::jsv::js_string(hinge.get("channel"));
		let at = if f >= 0.0 && f.fract() == 0.0 { baked.get(&channel).and_then(|v| v.get(f as usize)) } else { None };
		let angle = match at {
			None => 0.0,
			Some(Ch::Num(x)) => *x,
			Some(_) => f64::NAN,
		};
		let r = axis_rot(v3_of(get(hinge, "axis")).unwrap_or([0.0, 1.0, 0.0]), angle);
		let pivot = v3_of(get(hinge, "pivot")).unwrap_or([f64::NAN; 3]);
		let pos = v3_of(get(rest, "pos")).unwrap_or([f64::NAN; 3]);
		(Pose3 { pos: add(pivot, apply(&r, sub(pos, pivot))), r: mul(&r, &m3_of(get(rest, "R")).unwrap_or_else(i3)) }, angle)
	}
}
