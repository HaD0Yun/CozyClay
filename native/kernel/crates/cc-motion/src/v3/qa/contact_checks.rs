//! qa/contact-checks.js: contact checks on top of the general set: held prop points entering the torso, the two hands
//! overlapping, and hinged scene objects (spec.objects, e.g. a door) passing through the rest of the scene. Corners
//! only for objects.
use super::geometry::{capsules_for, sd_box, seg_dist};
use super::host::*;
use crate::math as jm;

const PROP_R: f64 = 0.004;

fn point_seg_dist(p: V3, a: V3, b: V3) -> f64 {
	let ab = sub(b, a);
	let t = clamp(dot(sub(p, a), ab) / jm::max(dot(ab, ab), 1e-12), 0.0, 1.0);
	len(sub(p, add(a, scale(ab, t))))
}

fn corners(o: &ObjBox) -> Vec<V3> {
	let h = o.h();
	let mut out = Vec::new();
	for x in [-1.0, 1.0] {
		for y in [0.0, 2.0] {
			for z in [-1.0, 1.0] {
				out.push(add(o.pos, apply(&o.r, [x * h[0], y * h[1], z * h[2]])));
			}
		}
	}
	out
}

/// The held prop points of a frame's diag as probes [name, point, radius] (origin aside).
pub fn prop_probes(diag: &Value, r: f64, skip: &dyn Fn(&str, &str) -> bool) -> Vec<(String, V3, f64)> {
	let mut probes = Vec::new();
	for (pn, pts) in entries(get(diag, "props")) {
		for (k, p) in entries(pts) {
			if let Some(q) = v3(p) {
				if k != "origin" && !skip(pn, k) {
					probes.push((format!("prop_{pn}"), q, r));
				}
			}
		}
	}
	probes
}

use cc_doc::Value;

/// L: limits { body, hands, object } (m); push(kind, msg, frame, value, limit); allowed(part, into): a declared depth or None.
pub fn contact_checks(sk: &Skeleton, out: &dyn Out, l_body: f64, l_hands: f64, l_object: f64, push: &mut Push, allowed: &dyn Fn(&str, &str) -> Option<f64>) {
	let caps = capsules_for(sk);
	let torso: Vec<_> = caps.iter().filter(|c| c.0.starts_with("torso")).collect();
	let hand_r = caps.iter().find(|c| c.0 == "hand_l").map(|c| c.3).unwrap_or(f64::NAN);
	let hinged: Vec<String> = entries(get(out.spec(), "objects")).iter().filter(|(_, o)| out.moves_record(o)).map(|(id, _)| id.clone()).collect();
	for (f, fr) in out.frames().iter().enumerate() {
		let p = &fr.s.p;
		// hands into the torso: body-checks.js, on the fitted skin; held prop points stay on the capsules
		let probes = prop_probes(&fr.diag, PROP_R, &|_, _| false);
		for (part, a, b, r) in &torso {
			let mut worst: Vec<(String, f64)> = Vec::new();
			for (nm, q, pr) in &probes {
				let d = r + pr - point_seg_dist(*q, p[sk.ix(a)], p[sk.ix(b)]);
				match worst.iter_mut().find(|(n, _)| n == nm) {
					Some(w) => w.1 = jm::max(w.1, d),
					None => worst.push((nm.clone(), jm::max(f64::NEG_INFINITY, d))),
				}
			}
			for (nm, d) in worst {
				if d > l_body {
					push("BODY", format!("{nm} into {part}"), f as i64, d, l_body);
				}
			}
		}
		let overlap = 2.0 * hand_r - seg_dist(p[sk.ix("LeftHand")], p[sk.ix("LeftHandMiddle3")], p[sk.ix("RightHand")], p[sk.ix("RightHandMiddle3")]);
		let hands_lim = jm::max(allowed("hand_l", "hand_r").unwrap_or(0.0), l_hands);
		if overlap > hands_lim {
			push("SELF", "hands overlap".into(), f as i64, overlap, hands_lim);
		}
		if hinged.is_empty() {
			continue;
		}
		let objs = out.objects_at(f);
		for id in &hinged {
			let Some((_, o)) = objs.iter().find(|(k, _)| k == id) else { continue };
			if o.half.is_none() {
				continue;
			}
			let cs = corners(o);
			for (oid, b) in &objs {
				if hinged.contains(oid) || b.half.is_none() || b.ignore {
					continue;
				}
				let depth = -jm::min_of(&cs.iter().map(|q| sd_box(*q, b)).collect::<Vec<_>>());
				if depth > l_object {
					push("OBJECT", format!("{id} into {oid}"), f as i64, depth, l_object);
				}
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::super::geometry::tests::cube;
	use super::*;
	#[test]
	fn corners_and_segments() {
		let c = corners(&cube([1.0, 0.0, 0.0], [0.5, 0.5, 0.5]));
		assert_eq!(c.len(), 8);
		assert_eq!(c[0], [0.5, 0.0, -0.5]);
		assert_eq!(c[7], [1.5, 1.0, 0.5]);
		assert!((point_seg_dist([0.5, 1.0, 0.0], [0.0; 3], [1.0, 0.0, 0.0]) - 1.0).abs() < 1e-12);
		assert!((point_seg_dist([2.0, 0.0, 0.0], [0.0; 3], [1.0, 0.0, 0.0]) - 1.0).abs() < 1e-12);
	}
}
