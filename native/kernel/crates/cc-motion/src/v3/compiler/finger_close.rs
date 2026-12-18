//! src/motion3/compiler/finger-close.js: fingers close on what the hand holds (#816). After the arm, the hold and the
//! elbow's swivel have placed the hand, each finger closes phalanx by phalanx, from the knuckle out, until the rest of
//! the finger first touches a held shape (shapes.js, its skin within TOUCH m), never past the fist's curl; a finger that
//! cannot reach it keeps the preset's curl. Found by bisection (STEPS evaluations a joint), weighted by how far the hand
//! holds. A joint the preset curled into the body straightens when that leaves the finger shallower.
use super::compile::{entries, spread, truthy, v3_of, Out};
use super::limbs::{finger_curl, fist_curl, palm_axes, Weights};
use super::math::{add, apply, axis_rot, cross, dot, norm, scale, sub, M3, V3};
use super::overlap::prop_key;
use super::pose::{Chans, Res};
use super::seam::{self, Now};
use super::skeleton::{rig_scale, rotate_subtree, Skeleton, State};
use super::vocab::grasp_fingers;
use crate::js::JsVal;
use crate::math as jm;

const PHALANX: f64 = 0.009;
const TOUCH: f64 = 0.002;
const STEPS: usize = 8;
const THUMB_FLEX: f64 = 70.0;
const SPREAD_STEP: f64 = 5.0;
const SPREAD_MAX: f64 = 15.0;
const SELF_GAP: f64 = 0.014;
const FINGERS: [&str; 4] = ["Index", "Middle", "Ring", "Pinky"];
/// A phalanx's radius on rig sk (m): PHALANX scaled by its hand.
fn phalanx(sk: &Skeleton) -> f64 {
	PHALANX * rig_scale(sk, "hand")
}
const OPEN_UNTIL: f64 = 0.6;
const CLOSED_AT: f64 = 0.9;
fn closing(w: f64) -> f64 {
	let t = jm::min(1.0, jm::max(0.0, (w - OPEN_UNTIL) / (CLOSED_AT - OPEN_UNTIL)));
	t * t * (3.0 - 2.0 * t)
}

/// What a hand closes on: the shape entries (motion-scene entries at this frame), what they rest against, the weight
/// 0..1 and the hand's finger weights.
#[derive(Clone, Debug)]
pub struct Grasped {
	pub entries: Vec<JsVal>,
	pub stops: Vec<JsVal>,
	pub weight: f64,
	pub preset: Option<Weights>,
}

fn chain_depth(points: &[V3], ents: &[JsVal], r: f64) -> f64 {
	let env = seam::env();
	let mut depth = f64::NEG_INFINITY;
	for i in 0..points.len().saturating_sub(1) {
		for e in ents {
			depth = jm::max(depth, env.capsule_depth(e, points[i], points[i + 1], r));
		}
	}
	depth
}

fn turned(points: &[V3], pivot: V3, axis: V3, deg: f64) -> Vec<V3> {
	let r = axis_rot(axis, deg);
	points.iter().map(|p| add(pivot, apply(&r, sub(*p, pivot)))).collect()
}

/// The turn (deg, 0..limit) about unit `axis` at `pivot` at which the chain first touches: 0 when it already does, None
/// when it never does.
fn touch_turn(points: &[V3], pivot: V3, axis: V3, limit: f64, ents: &[JsVal], r: f64) -> Option<f64> {
	if limit <= 0.0 || chain_depth(points, ents, r) >= -TOUCH {
		return Some(0.0);
	}
	if chain_depth(&turned(points, pivot, axis, limit), ents, r) < -TOUCH {
		return None;
	}
	let (mut lo, mut hi) = (0.0, limit);
	for _ in 0..STEPS {
		let mid = (lo + hi) / 2.0;
		if chain_depth(&turned(points, pivot, axis, mid), ents, r) >= -TOUCH {
			hi = mid;
		} else {
			lo = mid;
		}
	}
	Some(hi)
}

/// The turn (deg, 0..limit) back about `axis` that takes a chain inside the body just out of it (0 when it is out, or
/// when no opening leaves it shallower).
fn clear_turn(points: &[V3], pivot: V3, axis: V3, limit: f64, ents: &[JsVal], r: f64) -> f64 {
	if chain_depth(points, ents, r) < -TOUCH {
		return 0.0;
	}
	let at = |deg: f64| turned(points, pivot, axis, -deg);
	let far = chain_depth(&at(limit), ents, r);
	if far >= -TOUCH {
		return if far < chain_depth(points, ents, r) { limit } else { 0.0 };
	}
	let (mut lo, mut hi) = (0.0, limit);
	for _ in 0..STEPS {
		let mid = (lo + hi) / 2.0;
		if chain_depth(&at(mid), ents, r) < -TOUCH {
			hi = mid;
		} else {
			lo = mid;
		}
	}
	hi
}

type Chain = Vec<(usize, V3, M3)>;
fn save_chain(sk: &Skeleton, s: &State, j: usize) -> Chain {
	sk.subtree[j].iter().map(|&i| (i, s.p[i], s.r[i])).collect()
}
fn restore_chain(s: &mut State, saved: &Chain) {
	for (i, p, r) in saved {
		s.p[*i] = *p;
		s.r[*i] = *r;
	}
}

/// Degrees each of joints 1..3 of finger f is flexed: each phalanx against the one before about the knuckle line.
fn flexion(sk: &Skeleton, s: &State, side: &str, f: &str) -> [f64; 3] {
	let p = |i: usize| s.p[sk.i(&format!("{side}Hand{f}{i}"))];
	let ax = palm_axes(sk, s, side);
	let axis = scale(ax.l, if side == "Left" { -1.0 } else { 1.0 });
	let flat = |v: V3| norm(sub(v, scale(axis, dot(v, axis))));
	let bone: Vec<V3> = [1, 2, 3].iter().map(|&i| flat(norm(sub(p(i + 1), p(i))))).collect();
	let a = [flat(ax.d), bone[0], bone[1]];
	let mut out = [0.0; 3];
	for i in 0..3 {
		out[i] = (jm::atan2(dot(cross(a[i], bone[i]), axis), dot(a[i], bone[i])) * 180.0) / jm::PI;
	}
	out
}

/// Closest distance between segments p1-q1 and p2-q2.
fn segment_gap(p1: V3, q1: V3, p2: V3, q2: V3) -> f64 {
	let d1 = sub(q1, p1);
	let d2 = sub(q2, p2);
	let r = sub(p1, p2);
	let (a, e, f, c, b) = (dot(d1, d1), dot(d2, d2), dot(d2, r), dot(d1, r), dot(d1, d2));
	let den = a * e - b * b;
	let clamp = |x: f64| jm::min(1.0, jm::max(0.0, x));
	let mut t1 = if den > 1e-12 { clamp((b * f - c * e) / den) } else { 0.0 };
	let mut t2 = if e > 1e-12 { (b * t1 + f) / e } else { 0.0 };
	if t2 < 0.0 {
		t2 = 0.0;
		t1 = clamp(-c / a);
	} else if t2 > 1.0 {
		t2 = 1.0;
		t1 = clamp((b - c) / a);
	}
	let v = sub(add(p1, scale(d1, t1)), add(p2, scale(d2, t2)));
	jm::hypot3(v[0], v[1], v[2])
}

/// True when no phalanx of finger f lies within SELF_GAP (scaled by the hand) of a phalanx of another finger.
fn clear_of_neighbours(sk: &Skeleton, s: &State, side: &str, f: &str) -> bool {
	let p = |name: String| s.p[sk.i(&format!("{side}Hand{name}"))];
	let gap = SELF_GAP * rig_scale(sk, "hand");
	for g in FINGERS {
		if g == f {
			continue;
		}
		for a in 1..=3 {
			for b in 1..=3 {
				if segment_gap(p(format!("{f}{a}")), p(format!("{f}{}", a + 1)), p(format!("{g}{b}")), p(format!("{g}{}", b + 1))) < gap {
					return false;
				}
			}
		}
	}
	true
}

/// Turns joint j by the touching turn about `axis` (or `limit` when it never touches, unless `air` is false), weighted;
/// true when it touched.
#[allow(clippy::too_many_arguments)]
fn close_joint(sk: &Skeleton, s: &mut State, j: usize, chain: &[usize], axis: V3, limit: f64, ents: &[JsVal], weight: f64, air: bool) -> bool {
	let pts: Vec<V3> = chain.iter().map(|&i| s.p[i]).collect();
	let turn = touch_turn(&pts, s.p[j], axis, limit, ents, phalanx(sk));
	let deg = turn.unwrap_or(if air { limit } else { 0.0 });
	if deg > 0.0 {
		let pj = s.p[j];
		rotate_subtree(sk, s, j, pj, &axis_rot(axis, deg * weight));
	}
	turn.is_some()
}

/// closeOnShape: the hand on pose s closes on the grasped entries; answers the fingers that reached them.
pub fn close_on_shape(sk: &Skeleton, s: &mut State, side: &str, g: &Grasped) -> Vec<&'static str> {
	let held = &g.entries;
	let weight = g.weight;
	if held.is_empty() || !(weight > 0.0) {
		return Vec::new();
	}
	let preset = g.preset.as_ref();
	// a finger stops on what it holds or on what that rests against (a table under a ball)
	let mut ents: Vec<JsVal> = held.clone();
	ents.extend(g.stops.iter().cloned());
	let sign = if side == "Left" { -1.0 } else { 1.0 };
	let jn = |name: String| sk.idx(&format!("{side}Hand{name}"));
	let mut touched: Vec<&'static str> = Vec::new();
	let close = |s: &mut State, f: &str, joints: &[usize]| -> bool {
		let mut tip = false;
		let pts: Vec<V3> = joints.iter().map(|&i| s.p[i]).collect();
		let l0 = scale(palm_axes(sk, s, side).l, sign);
		let mut straight = pts.clone();
		for k in 0..3 {
			let r = axis_rot(l0, -finger_curl(preset, f, k));
			let pk = straight[k];
			straight = straight.iter().enumerate().map(|(i, q)| if i > k { add(pk, apply(&r, sub(*q, pk))) } else { *q }).collect();
		}
		let r = phalanx(sk);
		let opens = chain_depth(&pts, held, r) >= -TOUCH && chain_depth(&straight, held, r) < chain_depth(&pts, held, r);
		for k in 0..3 {
			let axis = scale(palm_axes(sk, s, side).l, sign);
			let curl = finger_curl(preset, f, k);
			let open = if opens { curl } else { 0.0 };
			if open > 0.0 {
				let pj = s.p[joints[k]];
				rotate_subtree(sk, s, joints[k], pj, &axis_rot(axis, -open * weight));
			}
			tip = close_joint(sk, s, joints[k], &joints[k..], axis, jm::max(0.0, fist_curl(f, k) - curl + open), &ents, weight, false);
		}
		tip
	};
	for f in FINGERS {
		let joints: Vec<Option<usize>> = (1..=4).map(|i| jn(format!("{f}{i}"))).collect();
		if joints.iter().any(|j| j.is_none()) {
			continue;
		}
		let joints: Vec<usize> = joints.into_iter().map(Option::unwrap).collect();
		let before = save_chain(sk, s, joints[0]);
		let mut tip = close(s, f, &joints);
		// a finger whose curl passes beside what it holds turns toward it at the knuckle, SPREAD_STEP at a time up to
		// SPREAD_MAX, and closes again; kept when it touches without lying in a neighbour
		if !tip && f != "Middle" {
			let after = save_chain(sk, s, joints[0]);
			let ax = palm_axes(sk, s, side);
			let knuckle0 = before.iter().find(|(i, _, _)| *i == joints[0]).map(|(_, p, _)| *p).unwrap();
			let toward = jm::sign(dot(sub(v3_of(held[0].get("pos")).unwrap_or([f64::NAN; 3]), knuckle0), ax.l)) * sign;
			let mut deg = SPREAD_STEP;
			while deg <= SPREAD_MAX && !tip {
				restore_chain(s, &before);
				let pj = s.p[joints[0]];
				rotate_subtree(sk, s, joints[0], pj, &axis_rot(ax.n, toward * sign * deg * weight));
				tip = close(s, f, &joints) && clear_of_neighbours(sk, s, side, f);
				deg += SPREAD_STEP;
			}
			if !tip {
				restore_chain(s, &after);
			}
		}
		// a finger that still cannot reach it curls with the finger next in toward the middle, joint by joint as far as
		// that finger's flexion, stopping where it touches
		let inner = match f {
			"Ring" => Some("Middle"),
			"Pinky" => Some("Ring"),
			_ => None,
		};
		if let (false, Some(inner)) = (tip, inner) {
			let axis = scale(palm_axes(sk, s, side).l, sign);
			for k in 0..3 {
				let more = flexion(sk, s, side, inner)[k] - flexion(sk, s, side, f)[k];
				if more > 1.0 {
					tip = close_joint(sk, s, joints[k], &joints[k..], axis, more, &ents, weight, true);
				}
			}
		}
		if tip {
			touched.push(f);
		}
	}
	let thumb: Vec<Option<usize>> = (1..=4).map(|i| jn(format!("Thumb{i}"))).collect();
	if thumb.iter().all(|j| j.is_some()) {
		let thumb: Vec<usize> = thumb.into_iter().map(Option::unwrap).collect();
		// the thumb keeps the preset's turn at its base; its two outer joints back out of the body when the preset
		// wrapped them into it, then flex until the thumb touches
		let n = palm_axes(sk, s, side).n;
		let mut reached = false;
		for k in [1usize, 2] {
			let axis = scale(norm(cross(norm(sub(s.p[thumb[k + 1]], s.p[thumb[k]])), n)), sign);
			let pts: Vec<V3> = thumb[k..].iter().map(|&i| s.p[i]).collect();
			let out = clear_turn(&pts, s.p[thumb[k]], axis, THUMB_FLEX, &ents, phalanx(sk));
			if out > 0.0 {
				let pj = s.p[thumb[k]];
				rotate_subtree(sk, s, thumb[k], pj, &axis_rot(axis, -out * weight));
			}
			reached = close_joint(sk, s, thumb[k], &thumb[k..], axis, THUMB_FLEX, &ents, weight, false);
		}
		if reached {
			touched.push("Thumb");
		}
	}
	touched
}

/// The finger weights a channel holds ({ preset: w }), None when it holds none.
fn weights_of(c: &Chans, k: &str) -> Option<Weights> {
	c.weights(&format!("fingers_{k}"))
}

/// What hand k closes on at frame f with channels c: the object of its heaviest fit on an object anchor with grasp,
/// while that object is not in its hand yet; else a seated carry (carriedFor); None when it reaches for nothing.
pub fn held_for(out: &Out, c: &Chans, f: f64, k: &str, s: Option<&State>) -> Res<Option<Grasped>> {
	let ctx = &out.ctx;
	let env = seam::env();
	let mut best: Option<Grasped> = None;
	for fit in ctx.spec.get("fits").arr().unwrap_or(&[]) {
		let anchor = prop_key(fit.get("anchor"));
		let a = ctx.spec.get("anchors").get(&anchor);
		let w = c.or(&format!("w_{anchor}_{k}"), 0.0);
		if fit.get("side").str() != Some(k) || a.get("kind").str() != Some("object") || !truthy(a.get("grasp")) || !(w > 1e-4) || best.as_ref().is_some_and(|b| b.weight >= w) {
			continue;
		}
		let object = prop_key(a.get("object"));
		if out.object_hand(&object, f)?.as_deref() == Some(k) {
			continue;
		}
		// a disc's rim socket (a steering wheel) is a ring the scene draws as a solid disc: the hand keeps its rim grip
		if ctx.sockets.borrow().get(&anchor).cloned().flatten().is_some_and(|sk| truthy(sk.get("rim"))) {
			continue;
		}
		let at = out.objects_at(f)?.map(|x| (*x).clone()).unwrap_or(JsVal::Undef);
		let ents: Vec<JsVal> = env.parts_of(&ctx.scene, &object).iter().map(|p| at.get(p).clone()).filter(truthy).collect();
		// as far as the skill has the hand closing (reachGrip keys its grip late in the reach)
		let own = weights_of(c, k).unwrap_or_default();
		let grip = jm::min(1.0, own.iter().fold(0.0, |acc, (p, v)| acc + if p == "relaxed" { 0.0 } else if v.is_nan() { 0.0 } else { *v }));
		if !ents.is_empty() {
			best = Some(Grasped { entries: ents, stops: Vec::new(), weight: closing(w) * grip, preset: weights_of(c, k) });
		}
	}
	match best {
		Some(b) => Ok(Some(b)),
		None => carried_for(out, c, f, k, s),
	}
}

const SETTLE: f64 = 4.0;
fn grasp_of(o: &JsVal, scene: &JsVal, id: &str) -> String {
	if !o.get("grasp").is_nullish() {
		return prop_key(o.get("grasp"));
	}
	let env = seam::env();
	let parts = env.parts_of(scene, id);
	let kind = if parts.len() == 1 { env.shape_kind(scene.get("objects").get(&parts[0])) } else { "box".to_string() };
	match kind.as_str() {
		"sphere" => "spherical".into(),
		"cylinder" => "power".into(),
		_ => "palm".into(),
	}
}

/// The finger preset weights of hand k at frame f with channels c: the channel's, with a seated carry's grasp preset
/// held on (eased in over SETTLE frames from the grab and out over SETTLE before a release).
pub fn carry_fingers(out: &Out, c: &Chans, f: f64, k: &str) -> Res<Option<Weights>> {
	let ctx = &out.ctx;
	let env = seam::env();
	let own = weights_of(c, k);
	for (id, o) in entries(ctx.spec.get("objects")) {
		if !env.seats_in_hand(&ctx.spec, &o, &ctx.scene, &id) || ctx.spec.get("props").get(&prop_key(o.get("prop"))).get("hand").str() != Some(k) {
			continue;
		}
		let (grab, release) = out.carry_span(&o);
		let on = jm::min_of(&[1.0, (f - grab) / SETTLE, if matches!(o.get("release"), JsVal::Undef) { 1.0 } else { (release - f) / SETTLE }]);
		if !(on > 0.0) {
			continue;
		}
		let preset = grasp_fingers(&grasp_of(&o, &ctx.scene, &id)).unwrap_or("undefined");
		if preset == "relaxed" {
			return Ok(own);
		}
		let mut w = own.clone().unwrap_or_default();
		let was = w.iter().find(|(p, _)| p == preset).map(|(_, v)| *v).unwrap_or(0.0);
		let v = jm::max(was, on);
		match w.iter_mut().find(|(p, _)| p == preset) {
			Some(slot) => slot.1 = v,
			None => w.push((preset.to_string(), v)),
		}
		return Ok(Some(w));
	}
	Ok(own)
}

/// A carry on the grasp path hand k holds at frame f, at its seat on pose s.
fn carried_for(out: &Out, c: &Chans, f: f64, k: &str, s: Option<&State>) -> Res<Option<Grasped>> {
	let ctx = &out.ctx;
	let env = seam::env();
	let scene = &ctx.scene;
	for (id, o) in entries(ctx.spec.get("objects")) {
		if !env.seats_in_hand(&ctx.spec, &o, scene, &id) || ctx.spec.get("props").get(&prop_key(o.get("prop"))).get("hand").str() != Some(k) {
			continue;
		}
		let Some(s) = s else { continue };
		// the hand holds it from the grab on
		let (grab, release) = out.carry_span(&o);
		let attaching = ctx.hold.borrow().clone().is_some_and(|h| h.attaching(&id));
		if f < grab || f > release || attaching {
			continue;
		}
		let parts = env.parts_of(scene, &id);
		let mut ents = Vec::new();
		for p in &parts {
			let pose = out.object_pose(p, f, Some(&Now { s, diag: None, c: None }))?;
			ents.push(spread(scene.get("objects").get(p), &pose));
		}
		let bodies = out.objects_at(f)?.map(|x| (*x).clone()).unwrap_or(JsVal::Undef);
		let near: Vec<JsVal> = entries(&bodies)
			.into_iter()
			.filter(|(key, e)| {
				if parts.contains(key) || !truthy(e.get("half")) || truthy(e.get("carried")) {
					return false;
				}
				let epos = v3_of(e.get("pos")).unwrap_or([f64::NAN; 3]);
				let eh = v3_of(e.get("half")).unwrap_or([f64::NAN; 3]);
				ents.iter().any(|h| {
					let hp = v3_of(h.get("pos")).unwrap_or([f64::NAN; 3]);
					jm::hypot3(hp[0] - epos[0], hp[1] - epos[1], hp[2] - epos[2]) < 0.25 + jm::hypot3(eh[0], eh[1], eh[2])
				})
			})
			.map(|(_, e)| e)
			.collect();
		if !ents.is_empty() {
			return Ok(Some(Grasped { entries: ents, stops: near, weight: 1.0, preset: carry_fingers(out, c, f, k)? }));
		}
	}
	Ok(None)
}
