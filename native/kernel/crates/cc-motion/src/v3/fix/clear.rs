//! fix/clear.js. Swinging feet out of scene bodies (fix.clear, after the planted feet are held): a moving foot whose skin
//! goes into a box (QA COLLIDE "foot_<k> x <id>", the same probes and depths, qa/foot-checks.js) moves its ankle target
//! out: up over the box (a toe that catches a stair edge steps over it), or back out through the side it entered when the
//! box is too tall to clear. A still foot only comes back up onto a top it sank into; one in a side is the stance's
//! (fix.stance moves a standing pose out of a body; with it off QA reports the foot). The move eases in and out over EASE
//! frames and a few passes settle what a move uncovers.

use std::collections::BTreeSet;

use cc_doc::Value;

use super::ease::{ease_around, round4};
use super::ext::{add, hyp, qa_limit, scale, Host, SIDES, V3};
use super::take::ObjBox;
use super::take::{fields, n, obj, s, v3, vv, Out};
use crate::math as jm;

const EASE: i64 = 3;
const MAX_LIFT: f64 = 0.3;
const SWING: f64 = 0.008;
const MARGIN: f64 = 0.006;
const PASSES: usize = 3;
const FOOT: f64 = 0.3;

/// moveOut(probes, box, swinging): the ankle move (world [x, y, z]) that takes one foot out of one box at one frame.
fn move_out<H: Host>(host: &H, probes: &[V3], b: &ObjBox, swinging: bool) -> Option<V3> {
	let d = host.foot_depths(probes, b);
	let half = b.half.unwrap();
	let (side, top) = (d.side > qa_limit("allow"), d.top > qa_limit("groundAllow"));
	if !side && !top {
		return None;
	}
	let upright = b.r[1][1].abs() > 0.99;
	let top_y = b.pos[1] + 2.0 * half[1];
	let low = jm::min_of(&probes.iter().filter(|p| p[1] < top_y).map(|p| p[1]).collect::<Vec<_>>());
	let lift = if upright && low.is_finite() { top_y - low + MARGIN } else { f64::INFINITY };
	if top && !side {
		return Some([0.0, d.top + MARGIN, 0.0]);
	}
	if (swinging || lift <= d.side * 2.0) && lift <= MAX_LIFT {
		return Some([0.0, lift, 0.0]);
	}
	let nrm = host.box_normal(d.side_at, b);
	let h = jm::hypot2(nrm[0], nrm[2]);
	let h = if h == 0.0 || h.is_nan() { 1.0 } else { h };
	Some([nrm[0] / h * (d.side + MARGIN), 0.0, nrm[2] / h * (d.side + MARGIN)])
}

/// sunk(probes, box): the lift that puts a still foot sunk into a box's top back on it (a foot in a side is left to the
/// stance and QA).
fn sunk<H: Host>(host: &H, probes: &[V3], b: &ObjBox) -> Option<V3> {
	let d = host.foot_depths(probes, b);
	if d.top > qa_limit("groundAllow") && !(d.side > qa_limit("allow")) {
		Some([0.0, d.top + MARGIN, 0.0])
	} else {
		None
	}
}

fn pass<H: Host>(out: &mut Out<H::X>, engine: &mut H, skip: &BTreeSet<String>) -> (Vec<i64>, f64) {
	let sk = out.ctx.sk.clone();
	let nf = out.n() as i64;
	let mut touched = BTreeSet::new();
	let mut order = vec![];
	let mut worst: f64 = 0.0;
	for (k, side) in SIDES {
		let ch_name = format!("foot_{k}");
		let Some(ch) = out.baked.get(&ch_name) else { continue };
		let ch = ch.clone();
		let ankle = sk.i(&format!("{side}Foot"));
		let f0 = out.f0;
		let at = |f: i64| v3(&ch[f as usize]).unwrap_or([f64::NAN; 3]);
		let moves: Vec<Option<V3>> = (0..nf)
			.map(|i| {
				let s_ = &out.frames[i as usize].s;
				let f = f0 + i;
				let (prev, next) = (at((f - 1).max(f0)), at((f + 1).min(f0 + nf - 1)));
				let swinging = jm::hypot2(next[0] - prev[0], next[2] - prev[2]) / 2.0 > SWING || (next[1] - prev[1]).abs() / 2.0 > SWING;
				let a = s_.p[ankle];
				let mut best: Option<V3> = None;
				let mut probes: Option<Vec<V3>> = None;
				for (id, b) in engine.objects_at(out, i) {
					let Some(half) = b.half else { continue };
					if b.ignore || b.carried || skip.contains(&id) {
						continue;
					}
					// a box whose bounding sphere is farther than a foot's length from the ankle cannot hold it
					let c = [b.pos[0] + b.r[0][1] * half[1], b.pos[1] + b.r[1][1] * half[1], b.pos[2] + b.r[2][1] * half[1]];
					if jm::hypot3(a[0] - c[0], a[1] - c[1], a[2] - c[2]) > hyp(half) + FOOT {
						continue;
					}
					let pr = probes.get_or_insert_with(|| engine.foot_probes(out, s_, side));
					// a still foot only comes up onto a top it sank into (as fix.ground lifts it onto the floor); sides are the stance's
					let m = if swinging { move_out(engine, pr, &b, true) } else { sunk(engine, pr, &b) };
					if let Some(m) = m {
						if best.is_none_or(|bb| hyp(m) > hyp(bb)) {
							best = Some(m);
						}
					}
				}
				best
			})
			.collect();
		let size: Vec<f64> = moves.iter().map(|m| m.map_or(0.0, hyp)).collect();
		if !size.iter().any(|v| *v > 0.0) {
			continue;
		}
		let eased = ease_around(&size, EASE);
		let mv = |x: i64| if x >= 0 && x < nf { moves[x as usize] } else { None };
		let chm = out.baked.get_mut(&ch_name).unwrap();
		for i in 0..nf {
			if !(eased[i as usize] > 0.0) {
				continue;
			}
			let mut j = i;
			let mut r = 0;
			while r <= EASE + 1 && mv(j).is_none() {
				j = if mv(i - r).is_some() {
					i - r
				} else if mv(i + r).is_some() {
					i + r
				} else {
					j
				};
				r += 1;
			}
			let Some(m) = mv(j) else { continue };
			let f = f0 + i;
			let v = scale(m, eased[i as usize] / hyp(m));
			let c = v3(&chm[f as usize]).unwrap_or([f64::NAN; 3]);
			let a = add(c, v);
			chm[f as usize] = vv([round4(a[0]), round4(a[1]), round4(a[2])]);
			worst = jm::max(worst, size[i as usize]);
			if touched.insert(f) {
				order.push(f);
			}
		}
	}
	if !order.is_empty() {
		engine.solve(out, &order);
	}
	(order, worst)
}

/// clearFeet(out, engine).
pub fn clear_feet<H: Host>(out: &mut Out<H::X>, engine: &mut H) -> Option<Value> {
	let skip: BTreeSet<String> = fields(out.spec().get("objects")).iter().filter(|(_, o)| super::take::truthy(o.get("prop"))).map(|(id, _)| id.clone()).collect();
	let mut all = BTreeSet::new();
	let mut worst: f64 = 0.0;
	for _ in 0..PASSES {
		let (touched, w) = pass(out, engine, &skip);
		if touched.is_empty() {
			break;
		}
		all.extend(touched);
		worst = jm::max(worst, w);
	}
	if all.is_empty() {
		return None;
	}
	Some(obj(vec![("frames", n(all.len() as f64)), ("max", n(round4(worst))), ("how", s("swinging feet moved out of scene bodies: over the box, or back out of a tall one"))]))
}
