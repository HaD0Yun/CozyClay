//! qa/finger-collide.js: COLLIDE for the fingers (#1113): the phalanx capsules (geometry.js fingerCapsules) against the
//! scene bodies, as "fingers_<k> x <id>". The fingers are the hand's: a spec's allow entry for the hand lets them touch
//! as deep, and one for "fingers" sets theirs alone. Through a body's top face they may sit QA_LIMITS.groundAllow in it
//! (the floor's allowance); through a side face the usual allowance holds.
use super::checks::Sphere;
use super::geometry::{box_normal, finger_capsules, sd_box, seg_points};
use super::host::*;
use crate::math as jm;

const TOP: f64 = 0.7;

/// Push COLLIDE "fingers_<k> x <id>" for each hand in each body at frame f. spheres: the bodies (checks.js);
/// allowed(part, id) the spec's allow depth or None; allow and ground_allow the defaults (L.allow, L.groundAllow).
pub fn finger_collide(sk: &Skeleton, s: &Pose, f: i64, spheres: &[Sphere], allow: f64, ground_allow: f64, allowed: &dyn Fn(&str, &str) -> Option<f64>, push: &mut Push) {
	for side in ["Left", "Right"] {
		let caps = finger_capsules(sk, s, side);
		if caps.is_empty() {
			continue;
		}
		let k = if side == "Left" { "l" } else { "r" };
		let part = format!("fingers_{k}");
		let wrist = s.p[sk.ix(&format!("{side}Hand"))];
		let reach = jm::max_of(&caps.iter().map(|(_, _, b, r)| dist(wrist, *b) + r).collect::<Vec<_>>());
		for (id, bx, c, rb) in spheres {
			if dist(wrist, *c) - rb > reach {
				continue;
			}
			let own = allowed(&part, id).or_else(|| allowed(&format!("hand_{k}"), id));
			let (mut excess, mut worst, mut limit) = (f64::NEG_INFINITY, 0.0, 0.0);
			for (_, a, b, r) in &caps {
				for p in seg_points(*a, *b, 4) {
					let depth = r - sd_box(p, bx);
					if depth <= 0.0 {
						continue;
					}
					let lim = own.unwrap_or_else(|| if dot(box_normal(p, bx), [0.0, 1.0, 0.0]) > TOP { ground_allow } else { allow });
					if depth - lim > excess {
						excess = depth - lim;
						worst = depth;
						limit = lim;
					}
				}
			}
			if excess > 0.0 {
				push("COLLIDE", format!("{part} x {id}"), f, worst, limit);
			}
		}
	}
}
