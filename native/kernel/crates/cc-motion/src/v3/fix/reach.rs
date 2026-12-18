//! fix/reach.js. Reach fixes: the legs lower the hips (eased over neighbouring frames) until every ankle target is
//! reachable; the arms are clamped inline by pose.js (hooks.softReach), counted here. Both only take misses up to 5 cm:
//! anything farther is a staging error that QA must keep reporting.

use cc_doc::Value;

use super::ease::{ease_around, round4};
use super::ext::{dot, len, sub, Host, REACH_FIX_MAX, SIDES};
use super::take::{n, num, obj, s, v3, vv, Out};
use crate::math as jm;

const EASE: i64 = 6;

/// lowerHips(out, engine).
pub fn lower_hips<H: Host>(out: &mut Out<H::X>, engine: &mut H) -> Option<Value> {
	let sk = out.ctx.sk.clone();
	let p = &sk.rest_world_pos;
	out.baked.get("root")?;
	let nf = out.n();
	let mut need = vec![0.0; nf];
	for i in 0..nf {
		let fr = &out.frames[i];
		for (k, side) in SIDES {
			let miss = num(&fr.diag, &format!("leg_miss_{k}")).unwrap_or(f64::NAN);
			let foot = fr.c.get(&format!("foot_{k}")).and_then(v3);
			let Some(foot) = foot.filter(|_| miss > 5e-4) else { continue };
			let (up, leg, ft) = (sk.i(&format!("{side}UpLeg")), sk.i(&format!("{side}Leg")), sk.i(&format!("{side}Foot")));
			let r = 0.999 * (len(sub(p[leg], p[up])) + len(sub(p[ft], p[leg])));
			let v = sub(foot, fr.s.p[up]);
			let disc = v[1] * v[1] - dot(v, v) + r * r;
			// hips go down by d so that |v + d*up| = R (the smaller root); sideways misses only get closer
			let d = if disc >= 0.0 { -v[1] - jm::sqrt(disc) } else { -v[1] };
			if d > 0.0 && d <= REACH_FIX_MAX {
				need[i] = jm::max(need[i], d + 5e-4);
			}
		}
	}
	let frames = need.iter().filter(|d| **d > 0.0).count();
	if frames == 0 {
		return None;
	}
	let drop = ease_around(&need, EASE);
	let mut touched = vec![];
	let root = out.baked.get_mut("root").unwrap();
	for i in 0..nf {
		if !(drop[i] > 0.0) {
			continue;
		}
		let f = out.f0 + i as i64;
		let r = v3(&root[f as usize]).unwrap_or([f64::NAN; 3]);
		root[f as usize] = vv([r[0], r[1] - drop[i], r[2]]);
		touched.push(f);
	}
	engine.solve(out, &touched);
	Some(obj(vec![("frames", n(frames as f64)), ("eased", n(touched.len() as f64)), ("max", n(round4(jm::max_of(&need)))), ("how", s("hips lowered"))]))
}

/// armReach(out): frames whose wrist target was past reach and got the soft clamp.
pub fn arm_reach<X: Clone>(out: &Out<X>) -> Option<Value> {
	let (mut frames, mut max) = (0usize, 0.0);
	for fr in &out.frames {
		for k in ["l", "r"] {
			let over = num(&fr.diag, &format!("reach_over_{k}")).unwrap_or(0.0);
			if over > 1e-3 {
				frames += 1;
				max = jm::max(max, over);
			}
		}
	}
	if frames > 0 {
		Some(obj(vec![("frames", n(frames as f64)), ("max", n(round4(max))), ("how", s("wrist target clamped to reach"))]))
	} else {
		None
	}
}
