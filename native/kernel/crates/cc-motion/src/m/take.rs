//! engine-simple/take.js (71 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion take` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

use super::prop_frame::{js_at, js_n, js_q, js_str, js_v3, obj, obj_mut, obj_set, truthy, PAD};
use crate::rig::j;

const HAND: [usize; 2] = [j::LEFT_HAND, j::RIGHT_HAND];
const ARM: [usize; 2] = [j::LEFT_ARM, j::RIGHT_ARM];

/// Joint j's place of a pose's JS value (`pose.pos[j]`).
pub fn pos_of(pose: &JsVal, j: usize) -> V3 {
	js_v3(pose.get(&j.to_string()))
}
/// A pose's joint place.
pub fn pose_pos(pose: &Pose, j: usize) -> V3 {
	pose.pos.as_ref().map(|p| js_v3(p.get(&j.to_string()))).unwrap_or([f64::NAN; 3])
}
/// A pose's joint turn.
pub fn pose_quat(pose: &Pose, j: usize) -> Q {
	pose.quat.as_ref().map(|p| js_q(p.get(&j.to_string()))).unwrap_or([f64::NAN; 4])
}
fn size_of(p: &Prop, n: usize) -> f64 {
	p.size.as_ref().map(|s| js_at(s, n)).unwrap_or(f64::NAN)
}

/// A point l in prop p's own frame brought to within pad of its box.
pub fn on_box(p: &Prop, l: V3, pad: f64) -> V3 {
	let q = [clamp(l[0], -size_of(p, 0) / 2.0, size_of(p, 0) / 2.0), clamp(l[1], -size_of(p, 1) / 2.0, size_of(p, 1) / 2.0), clamp(l[2], -size_of(p, 2) / 2.0, size_of(p, 2) / 2.0)];
	let d = len(sub(l, q));
	if d > pad { add(q, mul(sub(l, q), pad / d)) } else { l }
}

/// The nearest of a list of shapes ({ S, src }) to point y (touch.js distTo), as the JS's reduce asks it.
pub fn nearest_shape(shapes: &JsVal, y: V3) -> Res<JsVal> {
	let mut a: Option<JsVal> = None;
	for b in shapes.arr().unwrap_or(&[]) {
		a = Some(match a {
			None => b.clone(),
			Some(a) => {
				if super::touch::dist_to(b.get("S"), y)? < super::touch::dist_to(a.get("S"), y)? { b.clone() } else { a }
			}
		});
	}
	Ok(a.unwrap_or(JsVal::Null))
}

/// The point of prop p's surface (its nearest drawn part) where world point y meets it from x, in p's own frame.
pub fn on_surface(p: &Prop, s: f64, y: V3, x: V3) -> Res<V3> {
	let shapes = super::touch::prop_shapes(p, s, true)?;
	let near = nearest_shape(&shapes, y)?;
	let sh = near.get("S");
	let pc = p.c.unwrap_or([f64::NAN; 3]);
	Ok(q_rotate(q_conj(p.q.unwrap_or([f64::NAN; 4])), sub(super::touch::toward_on(sh, y, x)?, pc)))
}

fn key_order(a: &Key, b: &Key) -> std::cmp::Ordering {
	let d = a.f.unwrap_or(f64::NAN) - b.f.unwrap_or(f64::NAN);
	let d = if d != 0.0 && !d.is_nan() { d } else { (if a.auto == Some(true) { 0.0 } else { 1.0 }) - (if b.auto == Some(true) { 0.0 } else { 1.0 }) };
	if d < 0.0 { std::cmp::Ordering::Less } else if d > 0.0 { std::cmp::Ordering::Greater } else { std::cmp::Ordering::Equal }
}

/// `settleHold(e, c, f, p)`: a hold event e of character c on its own frame f settles each hand's place and when the
/// hands take hold; true when they take hold on frame f. The hands' key lists are c.keys.L / R (the JS's h.list): the
/// keep and blend keys found there by their words, changed there.
pub fn settle_hold(e: &mut JsVal, c: &mut Char, f: f64, p: Option<&Prop>) -> Res<bool> {
	let Some(p) = p else {
		return Err(Thrown::Refusal(format!("engine-simple: {} hold at frame {}: no prop \"{}\" in the scene", c.id.clone().unwrap_or("undefined".into()), num_str(f), js_str(e.get("prop")))));
	};
	let wait = e.get("wait").clone();
	let over = js_n(wait.get("over"));
	let s = c.s.unwrap_or(f64::NAN);
	let pose = match &c.world {
		Some(w) => w.clone(),
		None => {
			let b = c.body.as_ref().and_then(|b| b.get(f as usize)).cloned().unwrap_or_default();
			Pose::from_js(&super::size::solve_sized(&b, &mut Upper::default(), s)?)
		}
	};
	let pad = PAD * s;
	let (pc, pq) = (p.c.unwrap_or([f64::NAN; 3]), p.q.unwrap_or([f64::NAN; 4]));
	let mut off = 0.0;
	let mut hands: Vec<JsVal> = wait.get("hands").arr().map(|a| a.to_vec()).unwrap_or_default();
	for h in hands.iter_mut() {
		let place = h.get("place").clone();
		let kind = if place.get("with").is_nullish() { "wrist".to_string() } else { js_str(place.get("with")) };
		let i = js_n(h.get("i"));
		let x = super::touch::meet_point(&pose, i, &kind, s)?;
		let hand = q_rotate(q_conj(pq), sub(x, pc));
		obj_set(h, "near", JsVal::Bool(*place.get("at") == JsVal::Undef));
		let surface: Option<V3> = if kind != "wrist" {
			let y = if truthy(place.get("at")) { add(pc, q_rotate(pq, js_v3(place.get("at")))) } else { x };
			Some(on_surface(p, s, y, x)?)
		} else {
			None
		};
		// surface is `false` for a wrist (kind !== "wrist" && ...): `false ?? onBox(...)` keeps false
		if place.get("at").is_nullish() {
			let at = match surface {
				Some(v) => JsVal::from_v3(v),
				None if kind != "wrist" => JsVal::from_v3(on_box(p, hand, pad)),
				None => JsVal::Bool(false),
			};
			obj_set(obj_mut(h, "place"), "at", at);
		}
		let target = match surface {
			Some(v) => v,
			None => {
				let a = h.get("place").get("at");
				if kind == "wrist" { [js_at(a, 0), js_at(a, 1), js_at(a, 2)] } else { js_v3(a) }
			}
		};
		let hoff = len(sub(hand, target));
		obj_set(h, "off", JsVal::Num(hoff));
		off = max(off, hoff);
	}
	if let JsVal::Obj(fields) = e {
		fields.retain(|(k, _)| k != "wait");
	}
	if over > 0.0 && off > pad {
		obj_set(e, "f", JsVal::Num(f + over));
		apply_places(c, &hands, None);
		return Ok(false);
	}
	apply_places(c, &hands, Some((f, pad)));
	obj_set(e, "f", JsVal::Num(f));
	Ok(true)
}
/// The changes settleHold makes through h.place, h.keep, h.blend and h.list: on c's hand key lists.
fn apply_places(c: &mut Char, hands: &[JsVal], now: Option<(f64, f64)>) {
	let Some(keys) = c.keys.as_mut() else { return };
	for h in hands {
		let name = if js_n(h.get("i")) == 0.0 { "L" } else { "R" };
		let Some(list) = keys.get_mut(name) else { continue };
		let keep = Key::from_js(h.get("keep"));
		let blend = h.get("blend");
		let place = h.get("place");
		let ki = (*h.get("keep") != JsVal::Undef).then(|| list.iter().position(|k| *k == keep)).flatten();
		let bi = (!blend.is_nullish()).then(|| list.iter().position(|k| *k == Key::from_js(blend))).flatten();
		// the place is one object: the keep key's place and the blend key's to
		if let Some(i) = ki {
			list[i].place = Some(place.clone());
		}
		if let Some(i) = bi {
			list[i].to = Some(place.clone());
		}
		let Some((f, pad)) = now else { continue };
		let mut ki = ki;
		if !blend.is_nullish() {
			let at = bi.unwrap_or(list.len().wrapping_sub(1));
			if at < list.len() {
				list.remove(at);
				if let Some(k) = ki {
					if k > at {
						ki = Some(k - 1);
					} else if k == at {
						ki = None;
					}
				}
			}
		}
		if let Some(i) = ki {
			list[i].f = Some(f);
			let with = if place.get("with").is_nullish() { "wrist".to_string() } else { js_str(place.get("with")) };
			if truthy(h.get("near")) && (with == "wrist" || js_n(h.get("off")) > pad) {
				list[i].place = None;
			}
		}
		list.sort_by(key_order);
	}
}

/// `inHand(p, c, f)`: prop p held in one hand alone by character c, after c's pose of this pass on frame f.
pub fn in_hand(p: &mut Prop, c: &mut Char, f: f64) -> Res<()> {
	let pose = c.pose_now.clone().unwrap_or_default();
	let i = p.hand.flatten().unwrap_or(f64::NAN);
	let iu = if i == 0.0 { 0 } else { 1 };
	let hp = pose_pos(&pose, HAND[iu]);
	let hq = pose_quat(&pose, HAND[iu]);
	let s = c.s.unwrap_or(f64::NAN);
	if p.gq.clone().flatten().is_none() {
		let kind = p.point.clone().unwrap_or("wrist".into());
		let x = super::touch::meet_point(&pose, i, &kind, s)?;
		let (pc, pq) = (p.c.unwrap_or([f64::NAN; 3]), p.q.unwrap_or([f64::NAN; 4]));
		let l = q_rotate(q_conj(pq), sub(x, pc));
		let g = if kind == "wrist" { on_box(p, l, PAD * s) } else { on_surface(p, s, x, x)? };
		let gq = q_mul(q_conj(hq), pq);
		p.gq = Some(Some(gq));
		let off = js_v3(super::touch::point_of(HAND[iu] as f64, &kind)?.get("off"));
		p.grip = Some(sub(mul(off, s), q_rotate(gq, g)));
		let beyond = len(sub(add(pc, q_rotate(pq, g)), pose_pos(&pose, ARM[iu]))) - super::solve::ARM_LEN * s;
		let slow = c.solved.as_ref().and_then(|x| x.slow.clone()).unwrap_or(JsVal::Undef).get(&iu.to_string()).clone();
		p.took = Some(obj(vec![("f", JsVal::Num(f)), ("d", JsVal::Num(len(sub(l, g)))), ("why", obj(vec![("slow", slow), ("beyond", JsVal::Num(beyond)), ("near", JsVal::Bool(true)), ("point", JsVal::Str(kind))]))]));
	}
	let took = p.took.clone().unwrap_or(JsVal::Undef);
	if matches!(took.get("f"), JsVal::Num(x) if *x == f) {
		let id = p.id.clone();
		if let Some(h) = c.u.as_mut().and_then(|u| u.hands.as_mut()).and_then(|h| h.get_mut(iu)) {
			h.took = Some(js_n(took.get("d")));
			h.took_why = Some(took.get("why").clone());
			h.prop = id;
			h.key = h.by.or(h.key);
		}
	}
	let gq = p.gq.clone().flatten().unwrap_or([f64::NAN; 4]);
	p.q = Some(q_mul(hq, gq));
	p.c = Some(add(hp, q_rotate(hq, p.grip.unwrap_or([f64::NAN; 3]))));
	Ok(())
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("inHand", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let mut c: Char = call.arg(1);
	let f: f64 = call.arg(2);
	let result_ = in_hand(&mut p, &mut c, f);
	call.put(0, &p);
	call.put(1, &c);
	call.done(result_)
	}),
	("settleHold", |call: &mut Call| {
	let mut e: JsVal = call.arg(0);
	let mut c: Char = call.arg(1);
	let f: f64 = call.arg(2);
	let p: Option<Prop> = call.arg(3);
	let result_ = settle_hold(&mut e, &mut c, f, p.as_ref());
	call.args[0] = e;
	call.done(result_)
	}),
	]
}
