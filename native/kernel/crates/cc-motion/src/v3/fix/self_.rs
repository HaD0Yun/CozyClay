//! fix/self.js. Self-collision auto-fix (spec.fix.self, on unless false): the arms keep out of the rest of the body, on
//! the fitted skin the BODY check measures (body.js, qa/body-checks.js). Wrist targets inside the body already went out
//! onto the skin when they were solved (compile.js keepOut); what is left here:
//!  - elbow: an upper arm or forearm inside the body turns the elbow about the shoulder-wrist line (ctx.swivel; the hand
//!    keeps its place and turn). The turn is planned over the whole take at once, absolute: each frame scores every turn
//!    in TURNS by the depth left, the size of the turn and how far the elbow rises past LOW under the shoulder, plus the
//!    change from the frame before, and the cheapest path wins (Viterbi), so the elbow eases in and out;
//!  - hand: a hand or forearm still a little inside moves its wrist IK target out along the skin's normal
//!    (ctx.skinPush), at most STEP a pass and REACH in all, eased over neighbouring frames. Deeper hits, and the head
//!    and neck (a hand at the mouth is on purpose), stay for QA.
//! Frames whose arm is FK (armw 0) only get the elbow turn.

use std::collections::BTreeSet;

use cc_doc::Value;

use super::ease::round4;
use super::ext::{add, allowance, apply, axis_rot, len, side_of, sub, turn_weight, Host, V3};
use super::push::dilate;
use super::take::{list, n, num, num_or, obj, s, ObjBox, Out, Solved};
use crate::math as jm;

/// TURNS: -90, -80, ..., 90.
fn turns() -> Vec<f64> {
	(0..19).map(|i| -90.0 + i as f64 * 10.0).collect()
}
const PASSES: usize = 3;
const EASE: i64 = 5;
const MARGIN: f64 = 0.003;
const ALLOW: f64 = 0.003;
const STEP: f64 = 0.03;
const REACH: f64 = 0.08;
/// The most of a declared allowance the push leaves alone (m): a touch (a hand in a pocket).
const TOUCH: f64 = 0.03;
/// Plan weights: per cm^2 of depth, per (10 deg)^2 of turn, per cm^2 of elbow over the shoulder, per (10 deg)^2 of change a frame.
const DEEP: f64 = 40.0;
const TURN: f64 = 0.05;
const RISE: f64 = 4.0;
const CHANGE: f64 = 2.0;
/// How far (m) under the shoulder the elbow may come before RISE counts; past a chicken-wing check's min WING_PRICE.
const LOW: f64 = 0.09;
const WING_PRICE: f64 = 400.0;
/// The most the turn changes in one frame (deg).
const STEP_TURN: f64 = 10.0;

/// A JS value in a template literal or String(x): a string as it is, a number as JS writes it, else "undefined" (no
/// field) or its JSON.
pub(crate) fn text(v: Option<&Value>) -> String {
	match v {
		None => "undefined".into(),
		Some(Value::Str(s)) => s.clone(),
		Some(Value::Num(x)) => super::take::js(*x),
		Some(Value::Null) => "null".into(),
		Some(Value::Bool(b)) => b.to_string(),
		Some(other) => other.to_json(),
	}
}

/// wingMin(out, i, side): the spec's chicken-wing min (m) for the elbow of `side` on frame index i, else None.
fn wing_min<X: Clone>(out: &Out<X>, i: usize, side: &str) -> Option<f64> {
	let mut min: Option<f64> = None;
	for b in list(out.spec().get("checks").and_then(|c| c.get("below"))) {
		let joint = text(b.get("joint"));
		let joint = joint.strip_prefix("joint:").unwrap_or(&joint);
		let rf = text(b.get("ref"));
		let rf = rf.strip_prefix("joint:").unwrap_or(&rf);
		let f = out.f0 + i as i64;
		let on = match b.get("when") {
			Some(Value::Arr(w)) => {
				let at = |x: usize| w.get(x).and_then(|v| v.as_f64()).unwrap_or(f64::NAN);
				f as f64 >= at(0) && f as f64 <= at(1)
			}
			w if super::take::truthy(w) => num_or(&out.frames[i].c, &text(w), 0.0) > 0.5,
			_ => true,
		};
		let bmin = b.get("min").and_then(|x| x.as_finite());
		if on && joint == format!("{side}ForeArm") && rf == format!("{side}Arm") {
			if let Some(m) = bmin {
				min = Some(jm::max(min.unwrap_or(0.0), m));
			}
		}
	}
	min
}

/// fitWeight(spec, c, k): how much hand k is on a measured target at channels c: a fit of its own (the mouth), or a fit
/// of the other hand anchored to a prop k holds. Such a hand is not moved.
pub fn fit_weight(spec: &Value, c: &Value, k: &str) -> f64 {
	let mut w: f64 = 0.0;
	for fit in list(spec.get("fits")) {
		let anchor = text(fit.get("anchor"));
		let side = text(fit.get("side"));
		let a = spec.get("anchors").and_then(|x| x.get(&anchor));
		let on = num_or(c, &format!("w_{anchor}_{side}"), 0.0);
		let prop_hand = a.filter(|a| a.get("kind").and_then(|x| x.as_str()) == Some("prop")).and_then(|a| a.get("prop")).map(|p| text(Some(p))).and_then(|p| spec.path(&["props", &p, "hand"])).and_then(|h| h.as_str());
		if side == k || prop_hand == Some(k) {
			w = jm::max(w, on);
		}
	}
	jm::min(1.0, w)
}

/// capR(sk, part): a capsule's radius.
fn cap_r<H: Host>(host: &H, out: &Out<H::X>, part: &str) -> f64 {
	host.capsules_for(out).into_iter().find(|c| c.0 == part).map(|c| c.3).unwrap_or(f64::NAN)
}

/// sceneDepth(boxes, A, B, r): how deep segment A-B of radius r goes into the scene's boxes.
fn scene_depth<H: Host>(host: &H, boxes: &[ObjBox], a: V3, b: V3, r: f64) -> f64 {
	let mut worst: f64 = 0.0;
	for bx in boxes {
		let m = jm::min_of(&host.seg_points(a, b, 5).iter().map(|p| host.sd_box(*p, bx)).collect::<Vec<_>>());
		worst = jm::max(worst, r - m);
	}
	worst
}

struct ElbowDepth {
	depth: f64,
	scene: f64,
	rise: f64,
	under: f64,
}

/// elbowDepth(body, sk, s, side, deg, boxes): the deepest skin depth of the upper arm and forearm with the elbow turned
/// `deg` more about the shoulder-wrist line, and how deep they go into the scene's boxes.
fn elbow_depth<H: Host>(host: &H, body: &H::Body, out: &Out<H::X>, s_: &Solved, side: &str, deg: f64, boxes: &[ObjBox]) -> ElbowDepth {
	let sk = out.sk();
	let (a, fa) = (sk.i(&format!("{side}Arm")), sk.i(&format!("{side}ForeArm")));
	let (sh, w) = (s_.p[a], s_.p[sk.i(&format!("{side}Hand"))]);
	let e = if deg != 0.0 && !deg.is_nan() { add(sh, apply(axis_rot(sub(w, sh), deg), sub(s_.p[fa], sh))) } else { s_.p[fa] };
	let worst = jm::max(host.segment_depth(body, out, s_, a, sh, e), host.segment_depth(body, out, s_, fa, e, w));
	let k = if side == "Left" { "l" } else { "r" };
	let scene = if boxes.is_empty() {
		0.0
	} else {
		jm::max(scene_depth(host, boxes, sh, e, cap_r(host, out, &format!("uarm_{k}"))), scene_depth(host, boxes, e, w, cap_r(host, out, &format!("farm_{k}"))))
	};
	ElbowDepth { depth: worst, scene, rise: jm::max(0.0, e[1] - (sh[1] - LOW)), under: sh[1] - e[1] }
}

/// armLength(sk, side): shoulder to wrist at full stretch (m), at bind.
fn arm_length<X: Clone>(out: &Out<X>, side: &str) -> f64 {
	let sk = out.sk();
	let p = &sk.rest_world_pos;
	let (a, fa, h) = (sk.i(&format!("{side}Arm")), sk.i(&format!("{side}ForeArm")), sk.i(&format!("{side}Hand")));
	len(sub(p[fa], p[a])) + len(sub(p[h], p[fa]))
}

/// planTurns(out, body, k): absolute elbow turns (deg) for side k over the take, or None when no frame needs or has one.
fn plan_turns<H: Host>(host: &H, out: &Out<H::X>, body: &H::Body, k: &str) -> Option<Vec<f64>> {
	let side = side_of(k);
	let nf = out.n();
	let t = turns();
	let sk = out.sk();
	let cost: Vec<Option<Vec<f64>>> = (0..nf)
		.map(|i| {
			let fr = &out.frames[i];
			let tw = turn_weight(num_or(&fr.c, &format!("armw_{k}"), 0.0));
			let cur = out.ctx.swivel.of(k).get(&(out.f0 + i as i64)).copied().unwrap_or(0.0) * tw;
			if (cur == 0.0 || cur.is_nan()) && elbow_depth(host, body, out, &fr.s, side, 0.0, &[]).depth <= ALLOW {
				return None;
			}
			// only the boxes the arm can reach this frame (their bounding sphere within the arm's length of the shoulder)
			let sh = fr.s.p[sk.i(&format!("{side}Arm"))];
			let reach = arm_length(out, side) + 0.15;
			let boxes: Vec<ObjBox> = host
				.objects_at(out, i as i64)
				.into_iter()
				.map(|(_, b)| b)
				.filter(|b| b.half.is_some_and(|h| !b.ignore && len(sub(add(b.pos, apply(b.r, [0.0, h[1], 0.0])), sh)) - len(h) < reach))
				.collect();
			let base = elbow_depth(host, body, out, &fr.s, side, -cur, &boxes).scene;
			let wmin = wing_min(out, i, side);
			Some(
				t.iter()
					.map(|deg| {
						let ed = elbow_depth(host, body, out, &fr.s, side, deg * tw - cur, &boxes);
						let cm = jm::max(0.0, ed.depth - ALLOW) * 100.0;
						let wing = wmin.map_or(0.0, |m| jm::max(0.0, m - ed.under));
						// a box the arm was already in at no turn is QA's COLLIDE to report, not this plan's to avoid
						let hit = jm::max(0.0, ed.scene - jm::max(base, ALLOW)) * 100.0;
						let (d10, r100, w100) = (deg / 10.0, ed.rise * 100.0, wing * 100.0);
						DEEP * (cm * cm + hit * hit) + TURN * d10 * d10 + RISE * r100 * r100 + WING_PRICE * w100 * w100
					})
					.collect(),
			)
		})
		.collect();
	if cost.iter().all(|c| c.is_none()) {
		return None;
	}
	// a frame that needs no turn has none; the take may start already turned
	let zero = t.iter().position(|x| *x == 0.0).unwrap();
	let still: Vec<f64> = (0..t.len()).map(|j| if j == zero { 0.0 } else { f64::INFINITY }).collect();
	let mut acc = vec![0.0; t.len()];
	let mut back: Vec<Vec<usize>> = vec![];
	for c in &cost {
		let here = c.as_ref().unwrap_or(&still);
		let prev = acc.clone();
		let mut from = vec![];
		acc = here
			.iter()
			.enumerate()
			.map(|(j, h)| {
				let (mut best, mut arg) = (f64::INFINITY, zero);
				for p in 0..t.len() {
					if (t[j] - t[p]).abs() > STEP_TURN {
						continue;
					}
					let d = (t[j] - t[p]) / 10.0;
					let v = prev[p] + CHANGE * d * d;
					if v < best {
						best = v;
						arg = p;
					}
				}
				from.push(arg);
				best + h
			})
			.collect();
		back.push(from);
	}
	let mut path = vec![0.0; nf];
	let m = jm::min_of(&acc);
	let mut j = acc.iter().position(|x| *x == m).unwrap_or(0);
	for i in (0..nf).rev() {
		path[i] = t[j];
		j = back[i][j];
	}
	// the 10-degree steps, smoothed
	Some((0..nf).map(|i| (path[i.saturating_sub(1)] + 2.0 * path[i] + path[(i + 1).min(nf - 1)]) / 4.0).collect())
}

#[derive(Default)]
struct Stats {
	skipped: usize,
	deep: usize,
}

/// handPushes(out, body, k, stats): per-frame wrist pushes for side k: a hand or forearm a little inside the skin (not the
/// head or neck) goes out along its normal.
fn hand_pushes<H: Host>(host: &H, out: &Out<H::X>, body: &H::Body, k: &str, stats: &mut Stats) -> Vec<Option<V3>> {
	let sk = out.sk();
	let side = side_of(k);
	let nf = out.n();
	let mut v: Vec<Option<V3>> = vec![None; nf];
	let face: Vec<usize> = ["Head", "Neck", "HeadTop_End"].iter().filter_map(|b| sk.at(b)).collect();
	let spec = out.spec();
	let allow = spec.get("checks").and_then(|c| c.get("allow"));
	for i in 0..nf {
		let fr = &out.frames[i];
		let f = out.f0 + i as i64;
		// a hand on a measured target (a fit's anchor) stays where its goal needs it; on its way there the push fades out
		let free = 1.0 - fit_weight(spec, &fr.c, k);
		if free < 0.05 {
			continue;
		}
		let mut hit: Option<(super::ext::LimbDepth, usize, f64)> = None;
		for b in [sk.i(&format!("{side}Hand")), sk.i(&format!("{side}ForeArm"))] {
			let h = host.limb_depth(body, out, &fr.s, b);
			if h.into < 0 || face.contains(&(h.into as usize)) {
				continue;
			}
			let allowed = jm::min(TOUCH, allowance(allow, &host.region_of(out, b), &host.region_of(out, h.into as usize)).unwrap_or(0.0));
			let past = h.depth - jm::max(allowed, ALLOW);
			if past > 0.0 && hit.as_ref().is_none_or(|x| past > x.2) {
				hit = Some((h, b, past));
			}
		}
		let Some((h, b, past)) = hit else { continue };
		if !(num(&fr.c, &format!("armw_{k}")).unwrap_or(f64::NAN) > 1e-4) {
			stats.skipped += 1;
			continue;
		}
		let done = len(out.ctx.skin_push.of(k).get(&f).copied().unwrap_or([0.0; 3]));
		if done >= REACH {
			stats.deep += 1;
			continue;
		}
		let mut skip: Vec<usize> = host.body_skip(body, b);
		for x in &face {
			if !skip.contains(x) {
				skip.push(*x);
			}
		}
		if let Some(nrm) = host.body_normal(body, &fr.s, h.p, &skip) {
			v[i] = Some(super::ext::scale(nrm, free * jm::min_of(&[STEP, REACH - done, past + MARGIN])));
		}
	}
	// eased dilation: neighbours get the strongest nearby push, scaled down
	dilate(&v, EASE)
}

/// selfClear(out, engine).
pub fn self_clear<H: Host>(out: &mut Out<H::X>, engine: &mut H) -> Option<Value> {
	let body = engine.body_for(out)?;
	let nf = out.n();
	let mut stats = Stats::default();
	let mut turned = BTreeSet::new();
	let mut pushed = BTreeSet::new();
	let (mut max_turn, mut max_push): (f64, f64) = (0.0, 0.0);
	for _ in 0..PASSES {
		let mut touched = BTreeSet::new();
		let mut order = vec![];
		for k in ["r", "l"] {
			let Some(plan) = plan_turns(engine, out, &body, k) else { continue };
			for (i, deg) in plan.iter().enumerate() {
				let f = out.f0 + i as i64;
				let sw = out.ctx.swivel.of_mut(k);
				let cur = sw.get(&f).copied().unwrap_or(0.0);
				let next = if deg.abs() < 0.5 { 0.0 } else { *deg };
				if (next - cur).abs() < 0.5 {
					continue;
				}
				if next != 0.0 && !next.is_nan() {
					sw.insert(f, next);
				} else {
					sw.remove(&f);
				}
				max_turn = jm::max(max_turn, next.abs());
				if next != 0.0 && !next.is_nan() {
					turned.insert(format!("{k}{i}"));
				}
				if touched.insert(f) {
					order.push(f);
				}
			}
		}
		if !order.is_empty() {
			engine.solve(out, &order);
		}
		let mut touched = BTreeSet::new();
		let mut order = vec![];
		stats.skipped = 0;
		stats.deep = 0;
		for k in ["r", "l"] {
			let p = hand_pushes(engine, out, &body, k, &mut stats);
			for (i, p) in p.iter().enumerate() {
				let Some(p) = p else { continue };
				let f = out.f0 + i as i64;
				let sp = out.ctx.skin_push.of_mut(k);
				let next = add(sp.get(&f).copied().unwrap_or([0.0; 3]), *p);
				sp.insert(f, next);
				max_push = jm::max(max_push, len(next));
				pushed.insert(format!("{k}{i}"));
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
	// the pushes add up pass by pass from frames that read their normals apart: smoothed over time (1-4-6-4-1, twice)
	if !pushed.is_empty() {
		let mut touched = BTreeSet::new();
		let mut order = vec![];
		let f0 = out.f0;
		for k in ["r", "l"] {
			for _ in 0..2 {
				let sp = out.ctx.skin_push.of_mut(k);
				let was: Vec<V3> = (0..nf).map(|i| sp.get(&(f0 + i as i64)).copied().unwrap_or([0.0; 3])).collect();
				for i in 0..nf {
					let w = [1.0, 4.0, 6.0, 4.0, 1.0];
					let sm = [-2i64, -1, 0, 1, 2].iter().enumerate().fold([0.0; 3], |acc, (j, d)| {
						let x = (i as i64 + d).clamp(0, nf as i64 - 1) as usize;
						add(acc, super::ext::scale(was[x], w[j] / 16.0))
					});
					let f = f0 + i as i64;
					if len(sm) < 1e-5 && !sp.contains_key(&f) {
						continue;
					}
					sp.insert(f, sm);
					if touched.insert(f) {
						order.push(f);
					}
				}
			}
		}
		if !order.is_empty() {
			engine.solve(out, &order);
		}
	}
	if turned.is_empty() && pushed.is_empty() && stats.skipped == 0 {
		return None;
	}
	Some(obj(vec![
		("elbowFrames", n(turned.len() as f64)),
		("maxTurn", n(jm::round(max_turn))),
		("handFrames", n(pushed.len() as f64)),
		("maxPush", n(round4(max_push))),
		("skipped", n(stats.skipped as f64)),
		("tooDeep", n(stats.deep as f64)),
		("how", s("elbow turned about the shoulder-wrist line; a hand a little inside pushed out along the skin")),
	]))
}
