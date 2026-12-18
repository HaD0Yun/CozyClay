//! fix/slide.js. Planted-foot lock: while a heel or ball is planted (QA's own definition, over the ground under it: the
//! floor or an object's top, qa/ground.js) and drifts less than 1 cm, the ankle target is shifted so the planted point
//! stays where it landed. The foot pose depends only on the ankle target, fyaw and fpitch, so the shift moves the sole
//! rigidly. A pivot (the planted point is the only one down: the heel is up over a planted ball, or the ball over a
//! planted heel) is held whatever the drift: fyaw and fpitch then turn the foot about that point, as a batter's back foot
//! turns on its ball, instead of about the ankle. A pivot that held more than 1 cm keeps holding while its point stays
//! under PIVOT_H (a hover, not a step) and lets go no faster than EASE_STEP a frame.

use std::collections::BTreeSet;

use cc_doc::Value;

use super::ease::round4;
use super::ext::{add, qa_limit, sub, Host, Sole, V3};
use super::take::{n, obj, s, v3, vv, Out};
use crate::math as jm;

// a pivot the keys carry farther than PIVOT_MAX is not a turn on the spot but the foot going somewhere (a kneel, a step back): let it go
const MAX_DRIFT: f64 = 0.01;
const DECAY: f64 = 4.0;
const PIVOT_H: f64 = 0.03;
const EASE_STEP: f64 = 0.02;
const PIVOT_MAX: f64 = 0.15;

/// lockFeet(out, engine).
pub fn lock_feet<H: Host>(out: &mut Out<H::X>, engine: &mut H) -> Option<Value> {
	let nf = out.n();
	let h = qa_limit("plantH");
	let (mut plants, mut pivots, mut worst) = (0usize, 0usize, 0.0f64);
	let mut touched = BTreeSet::new();
	let mut order = vec![];
	for (k, side) in [("l", "Left"), ("r", "Right")] {
		let ch_name = format!("foot_{k}");
		if !out.baked.contains_key(&ch_name) {
			continue;
		}
		let sole: Vec<Sole> = (0..nf).map(|i| engine.ground_sole(out, i as i64, side)).collect();
		let planted = |i: usize, key: &str| {
			let (a, b) = (sole[i].get(key)[1], sole[i - 1].get(key)[1]);
			a < h && b < h && (a - b).abs() < 0.0005
		};
		let mut delta: Vec<Option<V3>> = vec![None; nf];
		let mut i = 1;
		while i < nf {
			if !planted(i, "ball") && !planted(i, "heel") {
				i += 1;
				continue;
			}
			// one contact run: the ball wins over the heel; a switch re-anchors on the new point
			let mut key: Option<&str> = None;
			let mut rf: V3 = [0.0; 3];
			let mut j = i;
			let mut max: f64 = 0.0;
			let mut last: V3 = [0.0, 0.0, 0.0];
			let mut pivot = false;
			let mut run: Vec<(usize, V3)> = vec![];
			let hold = |jj: usize, key: &str, rf: V3, last: &mut V3, max: &mut f64, run: &mut Vec<(usize, V3)>| {
				let mut d = sub(rf, sole[jj].get(key));
				d[1] = 0.0;
				*last = d;
				run.push((jj, d));
				*max = jm::max(*max, jm::hypot2(d[0], d[2]));
			};
			while j < nf && (planted(j, "ball") || planted(j, "heel")) {
				let kj = if planted(j, "ball") { "ball" } else { "heel" };
				pivot = pivot || sole[j].get(if kj == "ball" { "heel" } else { "ball" })[1] >= h;
				// on a switch the new point is anchored where the previous frame's shift put it
				if key != Some(kj) {
					key = Some(kj);
					rf = add(sole[j - 1].get(kj), last);
				}
				hold(j, kj, rf, &mut last, &mut max, &mut run);
				j += 1;
			}
			let key = key.unwrap();
			if pivot && max >= MAX_DRIFT {
				while j < nf && sole[j].get(key)[1] < PIVOT_H {
					hold(j, key, rf, &mut last, &mut max, &mut run);
					j += 1;
				}
			}
			if max > 2e-4 && (max < MAX_DRIFT || (pivot && max < PIVOT_MAX)) {
				plants += 1;
				worst = jm::max(worst, max);
				if max >= MAX_DRIFT {
					pivots += 1;
				}
				for (jj, d) in &run {
					delta[*jj] = Some(*d);
				}
				let decay = jm::max(DECAY, jm::ceil(jm::hypot2(last[0], last[2]) / EASE_STEP)) as usize;
				let mut m = 1;
				while m <= decay && j - 1 + m < nf {
					if delta[j - 1 + m].is_some() {
						break;
					}
					let t = m as f64 / (decay as f64 + 1.0);
					let e = 1.0 - t * t * (3.0 - 2.0 * t);
					delta[j - 1 + m] = Some([last[0] * e, 0.0, last[2] * e]);
					m += 1;
				}
			}
			i = j;
		}
		let f0 = out.f0;
		let ch = out.baked.get_mut(&ch_name).unwrap();
		for (i, d) in delta.iter().enumerate() {
			let Some(d) = d else { continue };
			let f = f0 + i as i64;
			let c = v3(&ch[f as usize]).unwrap_or([f64::NAN; 3]);
			ch[f as usize] = vv(add(c, *d));
			if touched.insert(f) {
				order.push(f);
			}
		}
	}
	if plants == 0 {
		return None;
	}
	engine.solve(out, &order);
	let mut fields = vec![("plants", n(plants as f64))];
	if pivots > 0 {
		fields.push(("pivots", n(pivots as f64)));
	}
	fields.push(("frames", n(touched.len() as f64)));
	fields.push(("max", n(round4(worst))));
	fields.push(("how", s(if pivots > 0 { "planted heel/ball held in place; turning feet pivot on it" } else { "planted heel/ball held in place" })));
	Some(obj(fields))
}
