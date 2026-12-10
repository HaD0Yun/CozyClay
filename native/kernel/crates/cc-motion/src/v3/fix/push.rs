//! fix/push.js. Shallow penetration push-out (spec.fix.penetration = max depth in metres past the allowance): a hand or
//! forearm capsule inside a scene box moves its wrist IK target out along the box normal, eased over neighbouring frames.
//! Deeper hits are staging problems and stay for QA. Frames where that arm is FK (armw 0) cannot be pushed and are
//! counted as skipped.

use std::collections::BTreeSet;

use cc_doc::Value;

use super::ease::round4;
use super::ext::{add, allowance, len, qa_limit, scale, Host, V3};
use super::take::{n, num, obj, s, Out};
use crate::math as jm;

const EASE: i64 = 4;
const MARGIN: f64 = 0.002;
const PASSES: usize = 3;

#[derive(Default)]
struct Stats {
	deep: usize,
	skipped: usize,
}

/// armParts(sk, k): the hand and forearm capsules of side k.
fn arm_parts<H: Host>(host: &H, out: &Out<H::X>, k: &str) -> Vec<(String, String, String, f64)> {
	host.capsules_for(out).into_iter().filter(|c| c.0 == format!("hand_{k}") || c.0 == format!("farm_{k}")).collect()
}

/// needs(out, k, maxDepth, allow, stats): per-frame push vectors for side k, the needed exit (normal * excess) summed
/// over boxes.
fn needs<H: Host>(host: &H, out: &Out<H::X>, k: &str, max_depth: f64, allow: Option<&Value>, stats: &mut Stats) -> Vec<Option<V3>> {
	let sk = out.sk();
	let nf = out.n();
	let mut v = vec![None; nf];
	let arm = arm_parts(host, out, k);
	for i in 0..nf {
		let fr = &out.frames[i];
		let mut sum: Option<V3> = None;
		for (id, b) in host.objects_at(out, i as i64) {
			if b.half.is_none() || b.ignore {
				continue;
			}
			let mut best: Option<(f64, V3)> = None;
			for (part, a, bb, r) in &arm {
				let lim = allowance(allow, part, &id).unwrap_or(qa_limit("allow"));
				let pts = host.seg_points(fr.s.p[sk.i(a)], fr.s.p[sk.i(bb)], 9);
				let ds: Vec<f64> = pts.iter().map(|p| host.sd_box(*p, &b)).collect();
				let m = jm::min_of(&ds);
				let excess = r - m - lim;
				if excess <= 0.0 || excess.is_nan() {
					continue;
				}
				if excess > max_depth {
					stats.deep += 1;
					continue;
				}
				if best.is_none_or(|bb| excess > bb.0) {
					let at = ds.iter().position(|d| *d == m).map(|x| pts[x]).unwrap_or([f64::NAN; 3]);
					best = Some((excess, at));
				}
			}
			if let Some((e, p)) = best {
				sum = Some(add(sum.unwrap_or([0.0; 3]), scale(host.box_normal(p, &b), e + MARGIN)));
			}
		}
		let Some(sum) = sum else { continue };
		if !(num(&fr.c, &format!("armw_{k}")).unwrap_or(f64::NAN) > 1e-4) {
			stats.skipped += 1;
			continue;
		}
		v[i] = Some(sum);
	}
	v
}

/// The eased dilation push.js and person.js share: neighbours get the strongest nearby push, scaled down.
pub(crate) fn dilate(v: &[Option<V3>], ease: i64) -> Vec<Option<V3>> {
	let nf = v.len() as i64;
	let mut eased: Vec<Option<V3>> = vec![None; v.len()];
	for i in 0..nf {
		let Some(p) = v[i as usize] else { continue };
		for j in (i - ease - 1).max(0)..=(i + ease + 1).min(nf - 1) {
			let t = 1.0 - ((i - j).abs() as f64) / ((ease + 1) as f64);
			let w = scale(p, t * t * (3.0 - 2.0 * t));
			if eased[j as usize].is_none_or(|e| len(w) > len(e)) {
				eased[j as usize] = Some(w);
			}
		}
	}
	eased
}

/// pushOut(out, engine, maxDepth).
pub fn push_out<H: Host>(out: &mut Out<H::X>, engine: &mut H, max_depth: f64) -> Option<Value> {
	let spec = out.ctx.spec.clone();
	let allow = spec.get("checks").and_then(|c| c.get("allow"));
	let nf = out.n();
	let mut stats = Stats::default();
	let mut hit = BTreeSet::new();
	let mut max: f64 = 0.0;
	for _ in 0..PASSES {
		stats.deep = 0;
		stats.skipped = 0;
		let mut touched = BTreeSet::new();
		let mut order = vec![];
		for k in ["l", "r"] {
			let v = needs(engine, out, k, max_depth, allow, &mut stats);
			for (i, p) in v.iter().enumerate() {
				if p.is_some() {
					hit.insert(format!("{k}{i}"));
				}
			}
			let eased = dilate(&v, EASE);
			for i in 0..nf {
				let Some(e) = eased[i] else { continue };
				let f = out.f0 + i as i64;
				let push = out.ctx.push.of_mut(k);
				let next = add(push.get(&f).copied().unwrap_or([0.0; 3]), e);
				push.insert(f, next);
				max = jm::max(max, len(next));
				if touched.insert(f) {
					order.push(f);
				}
			}
		}
		if order.is_empty() {
			break;
		}
		engine.solve(out, &order);
	}
	if hit.is_empty() && stats.skipped == 0 {
		return None;
	}
	Some(obj(vec![
		("frames", n(hit.len() as f64)),
		("max", n(round4(max))),
		("skipped", n(stats.skipped as f64)),
		("tooDeep", n(stats.deep as f64)),
		("how", s("hand pushed out along the box normal")),
	]))
}
