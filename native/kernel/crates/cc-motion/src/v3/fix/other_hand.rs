//! fix/other-hand.js. The second hand on a carried object (fix.grasp): an object rides the hand that carries it
//! (objects.<id>.prop), so a box held on its sides by both hands follows the carrying palm while the other hand follows
//! its own keys, and the two part. When the other hand is on IK and within REACH of the object a few frames after the
//! grab, its wrist is held where the carrying wrist sits, mirrored across the object's middle plane (the face opposite the
//! carrying palm), in the object's frame on every carried frame: a two-hand hold. It eases in over EASE frames from the
//! grab and stays to the release.

use std::collections::BTreeSet;

use cc_doc::Value;

use super::ease::round4;
use super::ext::{add, apply, max_of, scale, sub, tr, Host, V3};
use super::take::{fields, n, obj, s, v3, vv, ObjBox, Out};
use crate::math as jm;

const EASE: i64 = 4;
const REACH: f64 = 0.1;
const MARGIN: f64 = 0.004;
const PASSES: usize = 3;

fn hand(k: &str) -> &'static str {
	if k == "l" {
		"LeftHand"
	} else {
		"RightHand"
	}
}

/// PARTS(S): the other hand's capsules (qa/geometry.js CAPSULES): its fingers and forearm stay out of the box it holds.
fn parts(side: &str) -> [(String, String, f64); 2] {
	[(format!("{side}Hand"), format!("{side}HandMiddle3"), 0.022), (format!("{side}ForeArm"), format!("{side}Hand"), 0.033)]
}

fn smooth(t: f64) -> f64 {
	t * t * (3.0 - 2.0 * t)
}

struct Held {
	id: String,
	other: &'static str,
	axis: usize,
	sign: f64,
	half: V3,
}

/// otherHandHold(out, engine).
pub fn other_hand_hold<H: Host>(out: &mut Out<H::X>, engine: &mut H) -> Option<Value> {
	let sk = out.ctx.sk.clone();
	let spec = out.ctx.spec.clone();
	let f0 = out.f0;
	let nf = out.n() as i64;
	let mut touched = BTreeSet::new();
	let mut order = vec![];
	let mut held = vec![];
	for (id, o) in fields(spec.get("objects")) {
		let k = o.get("prop").and_then(|p| p.as_str()).and_then(|p| spec.path(&["props", p, "hand"])).and_then(|h| h.as_str());
		let other = match k {
			Some("l") => "r",
			Some("r") => "l",
			_ => continue,
		};
		let k = k.unwrap();
		let ch_name = format!("hand_{other}");
		let part_half = out.ctx.scene.objects.get(id).and_then(|p| p.half);
		if o.get("grab").is_none() || !out.baked.contains_key(&ch_name) {
			continue;
		}
		let Some(half) = part_half else { continue };
		let weight = out.baked.get(&format!("armw_{other}")).cloned();
		let w_at = |f: i64| weight.as_ref().and_then(|w| w.get(f as usize)).and_then(|x| x.as_f64()).unwrap_or(0.0);
		let (grab, release) = engine.span_of(out, o);
		let at = (grab + EASE).min(f0 + nf - 1);
		let pose = engine.root_pose_at(out, id, at);
		let Some(fr) = out.fr(at - f0) else { continue };
		let Some((pos, r)) = pose else { continue };
		if !(w_at(at) >= 0.5) {
			continue;
		}
		let local = |p: V3| apply(tr(r), sub(p, pos));
		let mine = local(fr.s.p[sk.i(hand(k))]);
		let theirs = local(fr.s.p[sk.i(hand(other))]);
		// the other hand is holding only when it is near the box at the grab (a free hand swinging by is left alone)
		let out_ = max_of((0..3).map(|i| (theirs[i] - if i == 1 { half[1] } else { 0.0 }).abs() - half[i]));
		if out_ > REACH {
			continue;
		}
		let axis = [0usize, 2].into_iter().fold(0, |m, i| if mine[i].abs() > mine[m].abs() { i } else { m });
		let mut want = mine;
		want[axis] = -mine[axis];
		let sg = jm::sign(want[axis]);
		held.push(Held { id: id.clone(), other, axis, sign: if sg == 0.0 || sg.is_nan() { 1.0 } else { sg }, half });
		for f in grab.max(f0)..=release.min(f0 + nf - 1) {
			let Some((ppos, pr)) = engine.root_pose_at(out, id, f) else { continue };
			if !(w_at(f) >= 0.5) {
				continue;
			}
			let target = add(ppos, apply(pr, want));
			let w = smooth(jm::min(1.0, (f - grab + 1) as f64 / EASE as f64));
			let ch = out.baked.get_mut(&ch_name).unwrap();
			let c = v3(&ch[f as usize]).unwrap_or([f64::NAN; 3]);
			ch[f as usize] = vv([0, 1, 2].map(|i| round4(c[i] + (target[i] - c[i]) * w)));
			if touched.insert(f) {
				order.push(f);
			}
		}
	}
	if touched.is_empty() {
		return None;
	}
	engine.solve(out, &order);
	// the wrist sits mirrored, but the fingers may point into the box: move the wrist out through the face until they clear it
	for _ in 0..PASSES {
		let mut moved = vec![];
		for h in &held {
			let ch_name = format!("hand_{}", h.other);
			let side = hand(h.other).replace("Hand", "");
			for &f in &order {
				let Some((pos, r)) = engine.root_pose_at(out, &h.id, f) else { continue };
				let Some(fr) = out.fr(f - f0) else { continue };
				let b = ObjBox { pos, r, half: Some(h.half), ignore: false, carried: false };
				let mut depths = vec![0.0];
				for (a, bb, rad) in parts(&side) {
					for q in engine.seg_points(fr.s.p[sk.i(&a)], fr.s.p[sk.i(&bb)], 5) {
						depths.push(rad - engine.sd_box(q, &b));
					}
				}
				let depth = max_of(depths);
				if depth <= MARGIN / 2.0 {
					continue;
				}
				let mut nn = [0.0; 3];
				nn[h.axis] = h.sign;
				let ch = out.baked.get_mut(&ch_name).unwrap();
				let c = v3(&ch[f as usize]).unwrap_or([f64::NAN; 3]);
				let a = add(c, scale(apply(r, nn), depth + MARGIN));
				ch[f as usize] = vv(a.map(round4));
				moved.push(f);
			}
		}
		if moved.is_empty() {
			break;
		}
		engine.solve(out, &moved);
	}
	Some(obj(vec![("frames", n(touched.len() as f64)), ("how", s("the other hand held on the carried object, opposite the carrying palm, its fingers out of it"))]))
}
