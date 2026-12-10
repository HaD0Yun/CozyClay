//! fix/person.js. Person push-out (spec.fix.person, on by default): an arm capsule (upper arm, forearm, hand) inside
//! another character (scene.people, their installed take; qa/people-checks.js PERSON) moves its wrist IK target out by
//! the depth plus a margin, eased over neighbouring frames, the same way push.rs takes a hand out of a box. No depth
//! limit. The escape keeps the side the hand came from: a normal that points the opposite way from the previous frame's
//! (the first frame of a pass: from their hips to mine, level), or away from my side of them, is replaced by the previous
//! one. Fixed passes and fixed order (people by id, their capsules in CAPSULES order): the same spec gives the same take.
//! Frames where that arm is FK (armw 0) are counted as skipped. An intended touch (checks.allow { part, object:
//! "person:<id>", depth }) may go that deep.

use std::collections::{BTreeMap, BTreeSet};

use cc_doc::Value;

use super::ease::round4;
use super::ext::{add, allowance, capsules, clamp, dot, len, limits_with, scale, sub, Host, V3};
use super::push::dilate;
use super::take::{n, num, obj, s, Out};
use crate::math as jm;

const EASE: i64 = 4;
const MARGIN: f64 = 0.004;
const PASSES: usize = 6;

fn arm_parts<H: Host>(host: &H, out: &Out<H::X>, k: &str) -> Vec<(String, String, String, f64)> {
	host.capsules_for(out).into_iter().filter(|c| c.0 == format!("uarm_{k}") || c.0 == format!("farm_{k}") || c.0 == format!("hand_{k}")).collect()
}

struct Hit {
	a: V3,
	b: V3,
	d: f64,
}

/// closest(P, Q, C, D): the closest points of segment PQ (sampled as qa/geometry.js segDist does) and segment CD.
fn closest<H: Host>(host: &H, p: V3, q: V3, c: V3, d: V3) -> Hit {
	let d2 = sub(d, c);
	let dd = dot(d2, d2);
	let mut best: Option<Hit> = None;
	for a in host.seg_points(p, q, 9) {
		let u = if dd < 1e-12 { 0.0 } else { clamp(dot(sub(a, c), d2) / dd, 0.0, 1.0) };
		let b = add(c, scale(d2, u));
		let dist = len(sub(a, b));
		if best.as_ref().is_none_or(|bb| dist < bb.d) {
			best = Some(Hit { a, b, d: dist });
		}
	}
	best.unwrap()
}

/// level(a, b): the level unit vector from a to b (their hips to mine), or None when they are on top of each other.
fn level(a: V3, b: V3) -> Option<V3> {
	let v = [b[0] - a[0], 0.0, b[2] - a[2]];
	let l = len(v);
	if l > 1e-6 {
		Some(scale(v, 1.0 / l))
	} else {
		None
	}
}

/// bodies(out): the people to keep out of, sorted by id, only those whose take has every capsule joint.
fn bodies<X: Clone>(out: &Out<X>) -> Vec<String> {
	let caps = capsules();
	let mut people: Vec<&(String, super::take::Person)> = out.ctx.scene.people.iter().collect();
	people.sort_by(|a, b| a.0.cmp(&b.0));
	people.into_iter().filter(|(_, p)| caps.iter().all(|(_, a, b, _)| p.names.contains(a) && p.names.contains(b))).map(|(id, _)| id.clone()).collect()
}

/// needs(out, k, people, lim, allow, stats): per-frame push vectors for side k.
fn needs<H: Host>(host: &H, out: &Out<H::X>, k: &str, people: &[String], lim: f64, allow: Option<&Value>, skipped: &mut usize) -> Vec<Option<V3>> {
	let sk = out.sk();
	let nf = out.n();
	let f0 = out.f0;
	let mut v = vec![None; nf];
	let arm = arm_parts(host, out, k);
	let mut prev: BTreeMap<String, V3> = BTreeMap::new();
	let hips_i = sk.i("Hips");
	for i in 0..nf {
		let fr = &out.frames[i];
		let mut sum: Option<V3> = None;
		for id in people {
			let theirs = host.person_capsules(out, id, i as i64 + f0);
			let hips = theirs.iter().find(|t| t.0 == "hips").unwrap().1;
			if len(sub(fr.s.p[hips_i], hips)) > host.apart_of(out, id) {
				continue;
			}
			let mut best: Option<(f64, Hit)> = None;
			for (part, a, b, r) in &arm {
				let meant = allowance(allow, part, &format!("person:{id}"));
				let limit = meant.unwrap_or(lim);
				let (pa, pb) = (fr.s.p[sk.i(a)], fr.s.p[sk.i(b)]);
				for (_, c, d, q) in &theirs {
					let hit = closest(host, pa, pb, *c, *d);
					let depth = r + q - hit.d;
					let need = depth - meant.unwrap_or(0.0);
					if depth > limit && best.as_ref().is_none_or(|bb| need > bb.0) {
						best = Some((need, hit));
					}
				}
			}
			let Some((need, hit)) = best else { continue };
			let side = level(hips, fr.s.p[hips_i]).unwrap_or([0.0; 3]);
			let rf = prev.get(id).copied().unwrap_or(side);
			let mut nrm = if hit.d > 1e-6 { scale(sub(hit.a, hit.b), 1.0 / hit.d) } else { rf };
			if dot(nrm, rf) < 0.0 || dot(nrm, side) < 0.0 {
				nrm = rf;
			}
			prev.insert(id.clone(), nrm);
			sum = Some(add(sum.unwrap_or([0.0; 3]), scale(nrm, need + MARGIN)));
		}
		let Some(sum) = sum else { continue };
		if !(num(&fr.c, &format!("armw_{k}")).unwrap_or(f64::NAN) > 1e-4) {
			*skipped += 1;
			continue;
		}
		v[i] = Some(sum);
	}
	v
}

/// personOut(out, engine).
pub fn person_out<H: Host>(out: &mut Out<H::X>, engine: &mut H) -> Option<Value> {
	let people = bodies(out);
	if people.is_empty() {
		return None;
	}
	let spec = out.ctx.spec.clone();
	let checks = spec.get("checks");
	let lim = limits_with(checks.and_then(|c| c.get("limits"))).get("allow").and_then(|x| x.as_f64()).unwrap_or(f64::NAN);
	let allow = checks.and_then(|c| c.get("allow"));
	let nf = out.n();
	let mut skipped = 0usize;
	let mut hit = BTreeSet::new();
	let (mut max, mut passes): (f64, usize) = (0.0, 0);
	for _ in 0..PASSES {
		skipped = 0;
		let mut touched = BTreeSet::new();
		let mut order = vec![];
		for k in ["l", "r"] {
			let v = needs(engine, out, k, &people, lim, allow, &mut skipped);
			for (i, p) in v.iter().enumerate() {
				if p.is_some() {
					hit.insert(format!("{k}{i}"));
				}
			}
			// eased dilation of the vectors: neighbours get the strongest nearby push, scaled down (push.rs)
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
		passes += 1;
		engine.solve(out, &order);
	}
	if hit.is_empty() && skipped == 0 {
		return None;
	}
	Some(obj(vec![
		("frames", n(hit.len() as f64)),
		("max", n(round4(max))),
		("passes", n(passes as f64)),
		("skipped", n(skipped as f64)),
		("how", s("hand pushed out of the other person, back the way it came")),
	]))
}
