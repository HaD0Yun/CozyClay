//! fix/ground.js. Soles on the floor: where a foot's lowest sole point (qa/geometry.js solePoints: heel, ball, tip, on the
//! skin's sole) is under the floor, its ankle target goes up until that point is on the floor. A squat on the balls of
//! the feet (fpitch +) stands on the balls instead of sinking them. The sole's shape under the ankle depends only on fyaw
//! and fpitch, so the lift is measured at the target, not where an out-of-reach leg left the ankle. The lift eases in and
//! out over EASE frames, so a foot keyed into the floor lands, not stops dead.

use std::collections::BTreeSet;

use cc_doc::Value;

use super::ease::{ease_around, round4};
use super::ext::{Host, SIDES};
use super::take::{n, obj, s, v3, vv, Out};
use crate::math as jm;

/// Depth (m) a sole point may keep under the floor; lifts past MAX_LIFT stop there for QA (GROUND).
const GROUND_EPS: f64 = 0.001;
const MAX_LIFT: f64 = 0.15;
const EASE: i64 = 2;

/// liftSoles(out, engine).
pub fn lift_soles<H: Host>(out: &mut Out<H::X>, engine: &mut H) -> Option<Value> {
	let sk = out.ctx.sk.clone();
	let nf = out.n();
	let mut touched = BTreeSet::new();
	let mut order = vec![];
	let mut worst: f64 = 0.0;
	for (k, side) in SIDES {
		let ch_name = format!("foot_{k}");
		if !out.baked.contains_key(&ch_name) {
			continue;
		}
		let ankle = sk.i(&format!("{side}Foot"));
		let need: Vec<f64> = (0..nf)
			.map(|i| {
				let fr = &out.frames[i];
				let sp = engine.sole_points(out, &fr.s, side);
				let ch = v3(&out.baked[&ch_name][(out.f0 + i as i64) as usize]).unwrap_or([f64::NAN; 3]);
				let low = jm::min_of(&[sp.heel[1], sp.ball[1], sp.tip[1]]) - fr.s.p[ankle][1] + ch[1];
				jm::min(MAX_LIFT, -low - GROUND_EPS)
			})
			.collect();
		if !need.iter().any(|d| *d > 0.0) {
			continue;
		}
		let lift = ease_around(&need, EASE);
		let f0 = out.f0;
		let ch = out.baked.get_mut(&ch_name).unwrap();
		for i in 0..nf {
			if !(lift[i] > 0.0) {
				continue;
			}
			let f = f0 + i as i64;
			let c = v3(&ch[f as usize]).unwrap_or([f64::NAN; 3]);
			ch[f as usize] = vv([c[0], c[1] + lift[i], c[2]]);
			worst = jm::max(worst, need[i]);
			if touched.insert(f) {
				order.push(f);
			}
		}
	}
	if touched.is_empty() {
		return None;
	}
	engine.solve(out, &order);
	Some(obj(vec![("frames", n(touched.len() as f64)), ("max", n(round4(worst))), ("how", s("soles lifted onto the floor"))]))
}
