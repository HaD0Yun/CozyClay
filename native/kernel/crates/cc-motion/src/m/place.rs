//! engine-simple/place.js (118 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion place` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

use super::prop_frame::{js_at, js_n, js_q, js_str, js_v3, obj, obj_set, truthy};
use super::take::{pose_pos, pose_quat};
use crate::rig::j;

const HAND: [usize; 2] = [j::LEFT_HAND, j::RIGHT_HAND];
const ARM: [usize; 2] = [j::LEFT_ARM, j::RIGHT_ARM];
const ROUNDS: usize = 6;
const FAR: f64 = 4.0;
const FINE: f64 = 0.002;

fn step_by(s: &[V3; 3], r: V3) -> V3 {
	let n = [cross(s[1], s[2]), cross(s[2], s[0]), cross(s[0], s[1])];
	let det = dot(s[0], n[0]);
	let x = [-dot(r, n[0]) / det, -dot(r, n[1]) / det, -dot(r, n[2]) / det];
	let most = FAR * len(r);
	if !(det.abs() > 1e-9) || !x.iter().all(|v| v.is_finite()) {
		r
	} else if len(x) > most {
		mul(x, most / len(x))
	} else {
		x
	}
}
fn slope_with(s: [V3; 3], d: V3, dr: V3) -> [V3; 3] {
	let off = sub(dr, add(add(mul(s[0], d[0]), mul(s[1], d[1])), mul(s[2], d[2])));
	let dd = dot(d, d);
	if dd > 1e-18 { [add(s[0], mul(off, d[0] / dd)), add(s[1], mul(off, d[1] / dd)), add(s[2], mul(off, d[2] / dd))] } else { s }
}

/// A grip of a prop's `grips` (share.js) as the port holds it: its character by id.
fn grips_of(p: &Prop) -> Option<Vec<JsVal>> {
	match &p.grips {
		Some(JsVal::Arr(a)) => Some(a.to_vec()),
		_ => None,
	}
}
/// `g.c === c`: a grip's character is c (the port compares ids).
pub fn grip_is(g: &JsVal, c: &Char) -> bool {
	let gid = g.get("c").get("id");
	match (gid, &c.id) {
		(JsVal::Str(a), Some(b)) => a == b,
		(JsVal::Undef, None) => true,
		_ => false,
	}
}
fn holder_is(p: &Prop, c: &Char) -> bool {
	matches!((&p.holder, &c.id), (Some(Some(h)), Some(id)) if h == id)
}

/// How a prop fixed in hand i alone gives its centre from the wrist as a function of the hand's turn.
enum Fixed {
	Grip { point: String, turn: Q, g: V3 },
	Held { grip: V3 },
}
fn fixed_in(p: &Prop, c: &Char, i: usize) -> Option<Fixed> {
	if let Some(gs) = grips_of(p) {
		if gs.len() == 1 && grip_is(&gs[0], c) && js_n(gs[0].get("i")) == i as f64 && truthy(gs[0].get("g")) {
			if let Some(t) = p.grip_turn {
				let point = if gs[0].get("point").is_nullish() { "wrist".to_string() } else { js_str(gs[0].get("point")) };
				return Some(Fixed::Grip { point, turn: t, g: js_v3(gs[0].get("g")) });
			}
		}
	}
	if !p.grips.as_ref().is_some_and(truthy) && holder_is(p, c) && p.hand.flatten() == Some(i as f64) {
		if let Some(g) = p.grip {
			return Some(Fixed::Held { grip: g });
		}
	}
	None
}
fn fixed_at(fx: &Fixed, hq: Q, s: f64, i: usize) -> Res<V3> {
	Ok(match fx {
		Fixed::Grip { point, turn, g } => {
			let off = js_v3(super::touch::point_of(HAND[i] as f64, point)?.get("off"));
			add(q_rotate(hq, mul(off, s)), q_rotate(q_mul(hq, *turn), [-g[0], -g[1], -g[2]]))
		}
		Fixed::Held { grip } => q_rotate(hq, *grip),
	})
}

/// What placeHand gives: a point, the midpoint function of a carry, or nothing.
enum Placed {
	Point(V3),
	Mid { at: V3, yaw_off: f64, off: V3 },
	Nothing,
}
fn mid_at(at: V3, yaw_off: f64, off: V3, line: f64) -> V3 {
	add(at, q_rotate(q_y(line + yaw_off), off))
}

/// placeHand(p, c, i, at, { s, pose, turn, start, mem }).
fn place_hand(p: &Prop, c: &Char, i: usize, at: V3, s_frame: Option<(V3, Q)>, pose: Option<&Pose>, turn: Option<&mut dyn FnMut(V3) -> Res<Q>>, start: Option<V3>, mem: Option<&mut JsVal>) -> Res<Placed> {
	let cs = c.s.unwrap_or(f64::NAN);
	let fx = fixed_in(p, c, i);
	let pose = pose.cloned().or_else(|| c.world.clone()).or_else(|| c.pose_now.clone());
	if let (Some(fx), Some(pose)) = (&fx, &pose) {
		let t0 = sub(at, fixed_at(fx, pose_quat(pose, HAND[i]), cs, i)?);
		let Some(turn) = turn else { return Ok(Placed::Point(t0)) };
		let mut left = |w: V3| -> Res<V3> {
			let q = turn(w)?;
			Ok(sub(sub(at, fixed_at(fx, q, cs, i)?), w))
		};
		let mut t = start.unwrap_or(t0);
		let mut r = left(t)?;
		let mut rl = len(r);
		let mut by = 1.0;
		let mut sl: Option<[V3; 3]> = mem.as_ref().and_then(|m| {
			let v = m.get("slope");
			v.arr().filter(|a| a.len() == 3).map(|a| [js_v3(&a[0]), js_v3(&a[1]), js_v3(&a[2])])
		});
		let mut fresh = false;
		let mut n = 0usize;
		while n < ROUNDS && rl > 1e-4 {
			let d = mul(match &sl { Some(sv) => step_by(sv, r), None => r }, by);
			let next = add(t, d);
			let rn = left(next)?;
			let nl = len(rn);
			let nearer = nl < rl;
			let well = if sl.is_some() { nearer } else { nl <= rl / 2.0 };
			if let Some(sv) = sl {
				sl = Some(slope_with(sv, d, sub(rn, r)));
			}
			if nearer {
				t = next;
				r = rn;
				rl = nl;
				by = min(1.0, by * 2.0);
				fresh = false;
			}
			if well {
				n += 1;
				continue;
			}
			if !fresh && n + 3 < ROUNDS {
				let mut cols = [[0.0; 3]; 3];
				for (k, a) in [X, Y, Z].iter().enumerate() {
					cols[k] = mul(sub(left(add(t, mul(*a, FINE)))?, r), 1.0 / FINE);
				}
				sl = Some(cols);
				n += 3;
				by = 1.0;
				fresh = true;
			} else if !nearer {
				by /= 2.0;
			}
			n += 1;
		}
		if let (Some(m), Some(sv)) = (mem, sl) {
			obj_set(m, "slope", JsVal::array(sv.iter().map(|v| JsVal::from_v3(*v)).collect()));
		}
		return Ok(Placed::Point(t));
	}
	if let Some(gs) = grips_of(p) {
		if let Some(g) = gs.iter().find(|g| grip_is(g, c) && js_n(g.get("i")) == i as f64 && truthy(g.get("g"))) {
			let sq = match s_frame {
				Some((_, q)) => q,
				None => frame_now(p).1,
			};
			return Ok(Placed::Point(add(at, q_rotate(sq, js_v3(g.get("g"))))));
		}
	}
	if !p.grips.as_ref().is_some_and(truthy) && holder_is(p, c) && p.hand.flatten().is_none() && p.slide != Some(true) {
		if let Some(off) = p.off {
			return Ok(Placed::Mid { at, yaw_off: p.yaw_off.unwrap_or(f64::NAN), off });
		}
	}
	Ok(Placed::Nothing)
}
/// p.at1 ?? p.at0 ?? p: the prop's place and turn as the current pass reads it.
fn frame_now(p: &Prop) -> (V3, Q) {
	for s in [&p.at1, &p.at0] {
		if let Some(s) = s {
			if !s.is_nullish() {
				return (js_v3(s.get("c")), js_q(s.get("q")));
			}
		}
	}
	(p.c.unwrap_or([f64::NAN; 3]), p.q.unwrap_or([f64::NAN; 4]))
}

/// The point of hand i of c that the point placeHand gives is for.
fn point_for(p: &Prop, c: &Char, i: usize) -> String {
	if fixed_in(p, c, i).is_some() {
		return "wrist".into();
	}
	grips_of(p).and_then(|gs| gs.into_iter().find(|g| grip_is(g, c) && js_n(g.get("i")) == i as f64)).map(|g| g.get("point").clone()).filter(|x| !x.is_nullish()).map(|x| js_str(&x)).unwrap_or("wrist".into())
}

/// `placeWhy(p, c, at)`: why a place that let go of prop p off its target `at` did so, per hand of c that holds p.
pub fn place_why(p: &Prop, c: &Char, at: V3) -> Res<JsVal> {
	let Some(pose) = c.world.clone() else { return Ok(JsVal::array(vec![])) };
	let cs = c.s.unwrap_or(f64::NAN);
	let mut out = Vec::new();
	for i in 0..2 {
		let t = match place_hand(p, c, i, at, Some((p.c.unwrap_or([f64::NAN; 3]), p.q.unwrap_or([f64::NAN; 4]))), Some(&pose), None, None, None)? {
			Placed::Point(t) => t,
			_ => continue,
		};
		let m = super::touch::meet_point(&pose, i as f64, &point_for(p, c, i), cs)?;
		out.push(obj(vec![("i", JsVal::Num(i as f64)), ("d", JsVal::Num(len(sub(m, t)))), ("beyond", JsVal::Num(max(0.0, len(sub(t, pose_pos(&pose, ARM[i]))) - super::solve::ARM_LEN * cs)))]));
	}
	Ok(JsVal::array(out))
}

/// `placeTarget(p, c, i, to, B, k, f)`: the target of hand i of c for a place key's target `to` on prop p: true with
/// to.sent the point, when the hand holds p or held it earlier in this key; false: engine.js keeps its own target.
pub fn place_target(p: &Prop, c: &mut Char, i: f64, to: &mut JsVal, b: &Body, k: f64, f: f64) -> Res<bool> {
	let iu = if i == 0.0 { 0 } else { 1 };
	let end = js_n(to.get("end"));
	let then = c.body.as_ref().and_then(|bs| {
		let n = max(f, end - 1.0);
		if n >= 0.0 && n.fract() == 0.0 { bs.get(n as usize).cloned() } else { None }
	});
	let then = match then {
		Some(x) if x != Body::default() => x,
		_ => b.clone(),
	};
	let use_turn = !c.tilt.as_ref().is_some_and(truthy) && c.u.is_some();
	let cc = c.clone();
	// the JS's turn solves with c.U's hands, whose palms hold the holds' slots (the same objects as c.palms): what such a
	// solve writes on a slot (palmTurn's C, holdTurn's samples) stays there; the port keeps the latest U and gives its
	// slots back to c after (hand_hold::keep_slot)
	let cur = std::cell::RefCell::new(cc.u.clone().unwrap_or_default());
	let mut turn_fn = |w: V3| -> Res<Q> {
		let mut u = cur.borrow().clone();
		u.assist = Some(cc.pose.as_ref().and_then(|p| p.assist.clone()).unwrap_or(JsVal::Undef));
		u.frames = Some(max(1.0, end - f));
		if let Some(hs) = u.hands.as_mut() {
			if let Some(h) = hs.get_mut(iu) {
				h.from = Some(None);
				h.to = Some(Some(w));
				h.w = Some(1.0);
				h.line = Some(false);
				h.prev = None;
				h.flow = None;
				h.touch = None;
				h.more.retain(|(k, _)| !matches!(k.as_str(), "offset" | "swing" | "lead" | "led"));
			}
		}
		let pose = super::size::solve_sized(&then, &mut u, k)?;
		{
			let mut c2 = cur.borrow_mut();
			if let (Some(hs), Some(back)) = (c2.hands.as_mut(), u.hands.as_ref()) {
				for (h, b) in hs.iter_mut().zip(back.iter()) {
					if h.palm.is_some() {
						h.palm = b.palm.clone();
					}
				}
			}
		}
		Ok(js_q(pose.get("quat").get(&HAND[iu].to_string())))
	};
	let start = to.get("found").arr().map(|_| js_v3(to.get("found")));
	let at = js_v3(to.get("at"));
	let mut mem = to.clone();
	let t = place_hand(p, &cc, iu, at, None, None, if use_turn { Some(&mut turn_fn) } else { None }, start, Some(&mut mem))?;
	if use_turn {
		let u = cur.into_inner();
		for h in 0..2 {
			super::hand_hold::keep_slot(c, &u, h);
		}
		if let (Some(hs), Some(back)) = (c.u.as_mut().and_then(|x| x.hands.as_mut()), u.hands.as_ref()) {
			for (h, b) in hs.iter_mut().zip(back.iter()) {
				if h.palm.is_some() {
					h.palm = b.palm.clone();
				}
			}
		}
	}
	if let Some(sl) = mem.get("slope").arr() {
		obj_set(to, "slope", JsVal::array(sl.to_vec()));
	}
	match t {
		Placed::Mid { at, yaw_off, off } => {
			let mut m = mid_at(at, yaw_off, off, 0.0);
			let bp = b.p.as_ref().map(js_v3).unwrap_or([f64::NAN; 3]);
			for _ in 0..3 {
				let l = super::prop_frame::grab_at(m, p, bp, 1.0, k, 0.0);
				let r = super::prop_frame::grab_at(m, p, bp, -1.0, k, 0.0);
				m = mid_at(at, yaw_off, off, atan2(l[0] - r[0], l[2] - r[2]));
			}
			obj_set(to, "sent", JsVal::from_v3(super::prop_frame::grab_at(m, p, bp, if iu == 1 { -1.0 } else { 1.0 }, k, 0.0)));
		}
		Placed::Point(t) => {
			obj_set(to, "sent", JsVal::from_v3(t));
			obj_set(to, "found", JsVal::from_v3(t));
			obj_set(to, "kind", JsVal::Str(point_for(p, &cc, iu)));
		}
		Placed::Nothing => {}
	}
	let _ = js_at;
	Ok(truthy(to.get("sent")))
}

/// Puts a changed key target back where the trace's call had it (the `to` of one of c's hand keys).
fn put_to(c: &mut JsVal, was: &JsVal, now: &JsVal) {
	let Some(keys) = (match c {
		JsVal::Obj(f) => f.iter_mut().find(|(k, _)| k == "keys").map(|(_, v)| v),
		_ => None,
	}) else { return };
	if let JsVal::Obj(lists) = keys {
		for (_, list) in lists.iter_mut() {
			if let JsVal::Arr(items) = list {
				for k in items.iter_mut() {
					if let JsVal::Obj(fields) = k {
						if let Some(slot) = fields.iter_mut().find(|(n, _)| n == "to") {
							if slot.1 == *was {
								slot.1 = now.clone();
								return;
							}
						}
					}
				}
			}
		}
	}
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("placeTarget", |call: &mut Call| {
	let p: Prop = call.arg(0);
	let mut c: Char = call.arg(1);
	let i: f64 = call.arg(2);
	let was: JsVal = call.arg(3);
	let mut to = was.clone();
	let b: Body = call.arg(4);
	let k: f64 = call.arg(5);
	let f: f64 = call.arg(6);
	let result_ = place_target(&p, &mut c, i, &mut to, &b, k, f);
	put_to(&mut call.args[1], &was, &to);
	call.args[3] = to;
	call.done(result_)
	}),
	("placeWhy", |call: &mut Call| {
	let p: Prop = call.arg(0);
	let c: Char = call.arg(1);
	let at: V3 = call.arg(2);
	call.done(place_why(&p, &c, at))
	}),
	]
}
