//! engine-simple/hand-hold.js (132 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion hand_hold` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;
use crate::m::spec_layers::jsv;

use crate::rig::j as J;
use std::cell::RefCell;

const HAND: [usize; 2] = [J::LEFT_HAND, J::RIGHT_HAND];
const DEG: f64 = 180.0 / PI;

/// RUN: the build under way of planHolds. log: the holds of the build (key -> { slot, j }), plan: the turns chosen for
/// them (key -> planTurn's), made: the ramps this build gives, ramps: the ones it turns the hands by (character id ->
/// rampPlan's list of Maps). Each a JS Map or null, as hand-hold.js keeps it.
#[derive(Clone, Debug, Default)]
pub struct Run {
	pub log: JsVal,
	pub plan: JsVal,
	pub made: JsVal,
	pub ramps: JsVal,
}
thread_local! {
	static RUN: RefCell<Run> = RefCell::new(Run { log: JsVal::Null, plan: JsVal::Null, made: JsVal::Null, ramps: JsVal::Null });
}
/// The module state as a trace carries it (in.state: { log, plan, made, ramps }).
pub fn set_run(state: &JsVal) {
	let f = |k: &str| {
		let v = state.get(k);
		if v.is_nullish() {
			JsVal::Null
		} else {
			v.clone()
		}
	};
	RUN.with(|r| *r.borrow_mut() = Run { log: f("log"), plan: f("plan"), made: f("made"), ramps: f("ramps") });
}
/// The module state now.
pub fn run_state() -> Run {
	RUN.with(|r| r.borrow().clone())
}
fn map_get(m: &JsVal, k: &JsVal) -> Option<JsVal> {
	match m {
		JsVal::Map(items) => items.iter().find(|(x, _)| jsv::same(x, k)).map(|(_, v)| v.clone()),
		_ => None,
	}
}
fn map_set(m: &mut JsVal, k: JsVal, v: JsVal) {
	if let JsVal::Map(items) = m {
		match items.iter_mut().find(|(x, _)| jsv::same(x, &k)) {
			Some(slot) => slot.1 = v,
			None => items.push((k, v)),
		}
	}
}
fn map_size(m: &JsVal) -> usize {
	match m {
		JsVal::Map(items) => items.len(),
		_ => 0,
	}
}

/// `planHolds(build)`: builds with build() and, where a hand holds a prop, twice again (each hold's own turn chosen for
/// all its frames, then the hands turned toward and from each hold on the frames next to it). The last build is returned.
/// The holds' slots must be the same objects in c.palms, U.hands[i].palm.slot and RUN.log as in the JS: the build
/// gives them back to RUN.log through `log_slot` (the port has no shared objects).
pub fn plan_holds(build: &mut dyn FnMut() -> Res<Built>) -> Res<Built> {
	let out = (|| {
		RUN.with(|r| *r.borrow_mut() = Run { log: JsVal::map(vec![]), plan: JsVal::Null, made: JsVal::Null, ramps: JsVal::Null });
		let first = build()?;
		let log = RUN.with(|r| std::mem::replace(&mut r.borrow_mut().log, JsVal::Null));
		let mut plan = JsVal::map(vec![]);
		if let JsVal::Map(items) = &log {
			for (key, e) in items.iter() {
				let slot = e.get("slot");
				let x: Vec<JsVal> = jsv::items(slot.get("samples")).into_iter().filter(jsv::truthy).collect();
				if !x.is_empty() {
					let m = q_rotate(q_conj(jsv::quat(x[0].get("q"))), jsv::vec3(x[0].get("n")));
					let turn = crate::m::arm_turn::plan_turn(&jsv::arr(x.clone()), m, jsv::num(e.get("j")), slot.get("F"))?;
					map_set(&mut plan, key.clone(), turn);
				}
			}
		}
		if map_size(&plan) == 0 {
			return Ok(first);
		}
		RUN.with(|r| {
			let mut r = r.borrow_mut();
			r.plan = plan;
			r.made = JsVal::map(vec![]);
		});
		let second = build()?;
		if RUN.with(|r| map_size(&r.borrow().made)) == 0 {
			return Ok(second);
		}
		RUN.with(|r| {
			let mut r = r.borrow_mut();
			r.ramps = std::mem::replace(&mut r.made, JsVal::Null);
		});
		build()
	})();
	RUN.with(|r| *r.borrow_mut() = Run { log: JsVal::Null, plan: JsVal::Null, made: JsVal::Null, ramps: JsVal::Null });
	out
}

/// A hold's slot as it now is, given back to RUN.log under its key (the JS's slot is one object: see planHolds).
pub fn log_slot(key: &str, slot: &JsVal) {
	RUN.with(|r| {
		let mut r = r.borrow_mut();
		if let Some(e) = map_get(&r.log, &jsv::s(key)) {
			let e = jsv::spread(&e, vec![("slot", slot.clone())]);
			map_set(&mut r.log, jsv::s(key), e);
		}
	})
}

/// After the solve of a frame has turned hand i (`palm_turn` writes the slot's C and left, `hold_turn` its samples on
/// `U.hands[i].palm.slot`): the slot given back to every place the JS shares it, c.palms[i], its c.palmLog entry and
/// RUN.log under its key (`{c.id}/{i}/{f0}`, as holdPalms made it). Without this the next frame's holdPalms starts
/// from a slot with no C (the hand's own turn is worked out again) and planHolds finds no samples.
pub fn keep_slot(c: &mut Char, u: &Upper, i: usize) {
	let Some(slot) = u.hands.as_ref().and_then(|h| h.get(i)).and_then(|h| h.palm.as_ref()).map(|p| p.get("slot").clone()) else {
		return;
	};
	if !jsv::truthy(&slot) {
		return;
	}
	let (f0, prop) = (slot.get("f0").clone(), slot.get("prop").clone());
	if let Some(palms) = c.palms.as_mut() {
		let was = jsv::at(palms, i);
		if jsv::truthy(&was) && jsv::same(was.get("f0"), &f0) && jsv::same(was.get("prop"), &prop) {
			jsv::set_at(palms, i, slot.clone());
		}
	}
	if let Some(JsVal::Arr(log)) = c.palm_log.as_mut() {
		if let Some(e) = log.iter_mut().rev().find(|e| jsv::num(e.get("hand")) == i as f64 && jsv::same(e.get("slot").get("f0"), &f0) && jsv::same(e.get("prop"), &prop)) {
			jsv::set(e, "slot", slot.clone());
		}
	}
	let key = format!("{}/{i}/{}", c.id.clone().unwrap_or_default(), num_str(jsv::num(&f0)));
	log_slot(&key, &slot);
}

/// `holdRamps(c)`: after the frames of c, the build that has the holds' chosen turns keeps the ramps they need.
pub fn hold_ramps(c: &Char) -> Res<()> {
	if !RUN.with(|r| jsv::truthy(&r.borrow().made)) {
		return Ok(());
	}
	let ramps = crate::m::hand_ramp::ramp_plan(c.out.as_ref().unwrap_or(&JsVal::Undef), c.palmed.as_ref().unwrap_or(&JsVal::Undef), c.s.unwrap_or(f64::NAN))?;
	if jsv::items(&ramps).iter().any(|r| map_size(r) > 0) {
		let id = c.id.as_ref().map(|i| jsv::s(i)).unwrap_or(JsVal::Undef);
		RUN.with(|r| map_set(&mut r.borrow_mut().made, id, ramps));
	}
	Ok(())
}

/// `markHolds(holds, props, lines, f, F)`: adds the hands that hold on this frame to holds (Map id -> Uint8Array).
pub fn mark_holds(holds: &mut JsVal, props: &JsVal, lines: &JsVal, f: f64, f_: f64) -> Res<()> {
	let fi = f as usize;
	let mut mark = |id: &JsVal, i: &JsVal| {
		if map_get(holds, id).is_none() {
			map_set(holds, id.clone(), JsVal::Typed("u8".into(), vec![0.0; f_ as usize]));
		}
		if let JsVal::Map(items) = holds {
			if let Some((_, JsVal::Typed(_, bits))) = items.iter_mut().find(|(x, _)| jsv::same(x, id)) {
				if fi < bits.len() {
					let bit = if jsv::same(i, &jsv::n(0.0)) { 1 } else { 2 };
					bits[fi] = ((bits[fi] as u8) | bit) as f64;
				}
			}
		}
	};
	for p in jsv::items(props) {
		let grips = p.get("grips");
		if jsv::len(grips) > 0 {
			for g in jsv::items(grips) {
				mark(g.get("c").get("id"), g.get("i"));
			}
		} else if !p.get("holder").is_nullish() && !p.get("hand").is_nullish() {
			mark(p.get("holder"), p.get("hand"));
		} else if !p.get("holder").is_nullish() {
			mark(p.get("holder"), &jsv::n(0.0));
			mark(p.get("holder"), &jsv::n(1.0));
		}
	}
	for l in jsv::items(if lines.is_nullish() { &JsVal::Undef } else { lines }) {
		for a in jsv::items(l.get("anchors")) {
			let h = a.get("hand");
			if a.get("kind").str() == Some("hold") && (jsv::same(h, &jsv::n(0.0)) || jsv::same(h, &jsv::n(1.0))) {
				mark(a.get("who"), h);
			}
		}
	}
	Ok(())
}

/// faceOf: the surface of prop p that world point x meets, as an inward unit normal in the world.
fn face_of(p: &Prop, x: V3, s: f64) -> Res<V3> {
	let shapes = crate::m::touch::prop_shapes(p, s, true)?;
	let mut best: Option<JsVal> = None;
	for b in jsv::items(&shapes) {
		let better = match &best {
			None => true,
			Some(a) => crate::m::touch::dist_to(b.get("S"), x)? < crate::m::touch::dist_to(a.get("S"), x)?,
		};
		if better {
			best = Some(b);
		}
	}
	let Some(b) = best else { return jsv::fail("reduce of empty array") };
	crate::m::touch::inward_at(b.get("S"), x)
}

/// `holdPalms(c, U, props, shapes, f, last, tilt)`: sets U.hands[i].palm for each hand of c that holds a prop on frame f,
/// and U.ramp. In the engine U is c.U: the caller keeps c.u = U after it (the port has no shared objects). shapes: prop id -> its scene shape; last(): the pose c ended the
/// frame before.
pub fn hold_palms(c: &mut Char, u: &mut Upper, props: &Obj<Prop>, shapes: &JsVal, f: f64, last: &mut Callback, tilt: &JsVal) -> Res<()> {
	if c.palms.as_ref().is_none_or(|p| p.is_nullish()) {
		c.palms = Some(jsv::arr(vec![JsVal::Null, JsVal::Null]));
	}
	let mut held: [Option<Prop>; 2] = [None, None];
	let mut point = [JsVal::Null, JsVal::Null];
	let id = c.id.clone().unwrap_or_default();
	let ramps = RUN.with(|r| map_get(&r.borrow().ramps, &jsv::s(&id)));
	for p in props.values() {
		if !p.size.as_ref().is_some_and(jsv::truthy) {
			continue;
		}
		let grips = p.grips.clone().unwrap_or(JsVal::Undef);
		if jsv::len(&grips) > 0 {
			for g in jsv::items(&grips) {
				if g.get("c").get("id").str() == Some(id.as_str()) {
					let i = jsv::num(g.get("i")) as usize;
					if i < 2 {
						held[i] = Some(p.clone());
						point[i] = g.get("point").clone();
					}
				}
			}
		} else if p.holder.as_ref().and_then(|h| h.as_ref()) == Some(&id) {
			let hands: Vec<usize> = match p.hand.flatten() {
				Some(h) => vec![h as usize],
				None => vec![0, 1],
			};
			for i in hands.into_iter().filter(|i| *i < 2) {
				held[i] = Some(p.clone());
				point[i] = p.point.as_ref().map(|x| jsv::s(x)).unwrap_or(jsv::s("wrist"));
			}
		}
	}
	let s = c.s.unwrap_or(f64::NAN);
	for i in 0..2 {
		let was = jsv::at(c.palms.as_ref().unwrap(), i);
		let Some(p) = &held[i] else {
			if jsv::truthy(&was) && jsv::num(was.get("last")) < f {
				jsv::set_at(c.palms.as_mut().unwrap(), i, JsVal::Null);
			}
			continue;
		};
		let pid = p.id.clone().map(|x| jsv::s(&x)).unwrap_or(JsVal::Undef);
		if !jsv::truthy(&was) || !jsv::same(was.get("prop"), &pid) || jsv::num(was.get("last")) < f - 1.0 {
			let key = format!("{id}/{i}/{}", num_str(f));
			let plan = RUN.with(|r| map_get(&r.borrow().plan, &jsv::s(&key)));
			let kind = point[i].str().unwrap_or("").to_string();
			let face = if kind == "back" || kind == "edge" { crate::m::touch::point_at(J::LEFT_HAND, &kind).1.map(jsv::v3).unwrap_or(JsVal::Null) } else { JsVal::Undef };
			let pose = last(&[]);
			let meet_kind = if point[i].is_nullish() { "wrist".to_string() } else { jsv::text(&point[i]) };
			let x = crate::m::touch::meet_point_of(pose.get("pos"), pose.get("quat"), i as f64, &meet_kind, s)?;
			let mut pb = p.clone();
			pb.ball = Some(shapes.get(p.id.as_deref().unwrap_or("")).str() == Some("sphere"));
			let n = face_of(&pb, x, s)?;
			let c_turn = plan.as_ref().map(|p| p.get("C").clone()).filter(|v| !v.is_nullish()).unwrap_or(JsVal::Null);
			let left = plan.as_ref().map(|p| p.get("left").clone()).unwrap_or(JsVal::Undef);
			let mut slot = jsv::obj(vec![("prop", pid.clone()), ("n", jsv::v3(n)), ("F", face), ("C", c_turn), ("left", left), ("f0", jsv::n(f)), ("last", jsv::n(f))]);
			if RUN.with(|r| jsv::truthy(&r.borrow().log)) {
				jsv::set(&mut slot, "samples", jsv::arr(vec![]));
				let e = jsv::obj(vec![("slot", slot.clone()), ("j", jsv::n(HAND[i] as f64))]);
				RUN.with(|r| map_set(&mut r.borrow_mut().log, jsv::s(&key), e));
			}
			jsv::set_at(c.palms.as_mut().unwrap(), i, slot.clone());
			let log = c.palm_log.get_or_insert_with(|| jsv::arr(vec![]));
			if log.is_nullish() {
				*log = jsv::arr(vec![]);
			}
			jsv::push(log, jsv::obj(vec![("hand", jsv::n(i as f64)), ("from", jsv::n(f)), ("prop", pid.clone()), ("slot", slot)]));
		}
		let mut s_slot = jsv::at(c.palms.as_ref().unwrap(), i);
		jsv::set(&mut s_slot, "last", jsv::n(f));
		jsv::set_at(c.palms.as_mut().unwrap(), i, s_slot.clone());
		// the same object in palmLog: its last entry of this hand and prop
		if let Some(JsVal::Arr(log)) = c.palm_log.as_mut() {
			if let Some(e) = log.iter_mut().rev().find(|e| jsv::num(e.get("hand")) == i as f64 && jsv::same(e.get("slot").get("f0"), s_slot.get("f0")) && jsv::same(e.get("prop"), &pid)) {
				jsv::set(e, "slot", s_slot.clone());
			}
		}
		if let Some(hands) = u.hands.as_mut() {
			if let Some(h) = hands.get_mut(i) {
				let sn = jsv::vec3(s_slot.get("n"));
				let n = if jsv::truthy(tilt) { jsv::v3(q_rotate(jsv::quat(tilt.get("inv")), sn)) } else { s_slot.get("n").clone() };
				h.palm = Some(jsv::obj(vec![("n", n), ("f", jsv::n(f)), ("slot", s_slot.clone())]));
			}
		}
	}
	if let Some(r) = ramps {
		let fk = jsv::n(f);
		u.ramp = Some(jsv::arr(jsv::items(&r).iter().map(|m| map_get(m, &fk).filter(|v| !v.is_nullish()).unwrap_or(JsVal::Null)).collect()));
	}
	Ok(())
}

/// `turnsOf(c)`: the clip's record of c's holds of a prop: { hand, from, prop, off }.
pub fn turns_of(c: &Char) -> Res<JsVal> {
	let log = c.palm_log.clone().unwrap_or(JsVal::Undef);
	Ok(jsv::arr(
		jsv::items(if log.is_nullish() { &JsVal::Undef } else { &log })
			.iter()
			.map(|e| {
				let left = e.get("slot").get("left");
				jsv::obj(vec![("hand", e.get("hand").clone()), ("from", e.get("from").clone()), ("prop", e.get("prop").clone()), ("off", jsv::n(round(if left.is_nullish() { 0.0 } else { jsv::num(left) })))])
			})
			.collect(),
	))
}

/// `palmTurn(q, palm, j, fore)`: the hand turn of hand joint j holding with palm (palm.slot gets C and left the first time).
pub fn palm_turn(q: Q, palm: &mut JsVal, j: f64, fore: Q) -> Res<Q> {
	let mut s = palm.get("slot").clone();
	if !jsv::truthy(s.get("C")) {
		let r = crate::m::arm_turn::palm_for(q_rotate(q_conj(fore), jsv::vec3(palm.get("n"))), j, s.get("F"))?;
		let c = q_mul(q_conj(q), q_mul(fore, jsv::quat(r.get("D"))));
		jsv::set(&mut s, "C", jsv::q4(c));
		jsv::set(&mut s, "left", jsv::n(jsv::num(r.get("left")) * DEG));
		jsv::set(palm, "slot", s.clone());
	}
	Ok(q_mul(q, jsv::quat(s.get("C"))))
}

/// `holdTurn(hand, fore, palm)`: a holding hand as solve.js ends it, kept for planHolds (palm.slot.samples) -> true.
pub fn hold_turn(hand: Q, fore: Q, palm: &mut JsVal) -> Res<bool> {
	let mut s = palm.get("slot").clone();
	if jsv::truthy(s.get("samples")) {
		let at = jsv::num(palm.get("f")) - jsv::num(s.get("f0"));
		let e = jsv::obj(vec![("q", jsv::q4(q_mul(hand, q_conj(jsv::quat(s.get("C")))))), ("fore", jsv::q4(fore)), ("n", palm.get("n").clone())]);
		let samples = jsv::field(&mut s, "samples");
		if at >= 0.0 && at.fract() == 0.0 {
			let k = at as usize;
			while jsv::len(samples) < k {
				jsv::push(samples, JsVal::Null);
			}
			jsv::set_at(samples, k, e);
		}
		jsv::set(palm, "slot", s);
	}
	Ok(true)
}

/// `rampHand(hand, fore, ramp)`: a hand next to a hold of its own: the part w of the way to D against its forearm.
pub fn ramp_hand(hand: Q, fore: Q, ramp: &JsVal) -> Res<Q> {
	Ok(q_mul(fore, q_slerp(q_mul(q_conj(fore), hand), jsv::quat(ramp.get("D")), jsv::num(ramp.get("w")))))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("holdPalms", |call: &mut Call| {
	set_run(&call.state);
	let mut c: Char = call.arg(0);
	let mut u: Upper = call.arg(1);
	let mut props: Obj<Prop> = call.arg(2);
	let mut shapes: JsVal = call.arg(3);
	let mut f: f64 = call.arg(4);
	let mut last = call.callback(5);
	let mut tilt: JsVal = call.arg(6);
	let alias = call.args.first().map(|a| a.get("U") == &call.args.get(1).cloned().unwrap_or_default()).unwrap_or(false);
	let result_ = hold_palms(&mut c, &mut u, &props, &shapes, f, &mut last, &tilt);
	if alias {
		c.u = Some(u.clone());
	}
	call.put(0, &c);
	call.put(1, &u);
	call.done(result_)
	}),
	("holdRamps", |call: &mut Call| {
	set_run(&call.state);
	let mut c: Char = call.arg(0);
	let result_ = hold_ramps(&c);
	call.done(result_)
	}),
	("holdTurn", |call: &mut Call| {
	let mut hand: Q = call.arg(0);
	let mut fore: Q = call.arg(1);
	let mut palm: JsVal = call.arg(2);
	let result_ = hold_turn(hand, fore, &mut palm);
	call.put(2, &palm);
	call.done(result_)
	}),
	("markHolds", |call: &mut Call| {
	let mut holds: JsVal = call.arg(0);
	let mut props: JsVal = call.arg(1);
	let mut lines: JsVal = call.arg(2);
	let mut f: f64 = call.arg(3);
	let mut f_: f64 = call.arg(4);
	let result_ = mark_holds(&mut holds, &props, &lines, f, f_);
	call.put(0, &holds);
	call.done(result_)
	}),
	("palmTurn", |call: &mut Call| {
	let mut q: Q = call.arg(0);
	let mut palm: JsVal = call.arg(1);
	let mut j: f64 = call.arg(2);
	let mut fore: Q = call.arg(3);
	let result_ = palm_turn(q, &mut palm, j, fore);
	call.put(1, &palm);
	call.done(result_)
	}),
	("rampHand", |call: &mut Call| {
	let mut hand: Q = call.arg(0);
	let mut fore: Q = call.arg(1);
	let mut ramp: JsVal = call.arg(2);
	let result_ = ramp_hand(hand, fore, &ramp);
	call.done(result_)
	}),
	("turnsOf", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let result_ = turns_of(&c);
	call.done(result_)
	}),
	]
}

#[cfg(test)]
mod keep_slot_test {
	use super::*;

	/// A slot the solve turned (C, left, a sample) reaches c.palms, c.palmLog and RUN.log, as the one JS object does.
	#[test]
	fn keep_slot_shares_the_slot() {
		let old = jsv::obj(vec![("prop", jsv::s("p")), ("n", jsv::v3([0.0, 1.0, 0.0])), ("C", JsVal::Null), ("f0", jsv::n(3.0)), ("last", jsv::n(4.0)), ("samples", jsv::arr(vec![]))]);
		let mut c = Char { id: Some("a".into()), palms: Some(jsv::arr(vec![old.clone(), JsVal::Null])), palm_log: Some(jsv::arr(vec![jsv::obj(vec![("hand", jsv::n(0.0)), ("from", jsv::n(3.0)), ("prop", jsv::s("p")), ("slot", old.clone())])])), ..Default::default() };
		set_run(&jsv::obj(vec![("log", JsVal::map(vec![(jsv::s("a/0/3"), jsv::obj(vec![("slot", old.clone()), ("j", jsv::n(HAND[0] as f64))]))]))]));
		// palm_turn's write of C and left (its palmFor is another lane's), then hold_turn's sample
		let turned = jsv::spread(&old, vec![("C", jsv::q4([0.0, 0.0, 0.6, 0.8])), ("left", jsv::n(12.0))]);
		let mut palm = jsv::obj(vec![("n", jsv::v3([0.0, 1.0, 0.0])), ("f", jsv::n(4.0)), ("slot", turned)]);
		hold_turn([0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 1.0], &mut palm).unwrap();
		let slot = palm.get("slot").clone();
		assert_ne!(slot, old);
		let u = Upper { hands: Some(vec![HandU { palm: Some(palm.clone()), ..Default::default() }]), ..Default::default() };
		keep_slot(&mut c, &u, 0);
		assert_eq!(jsv::at(c.palms.as_ref().unwrap(), 0), slot);
		assert_eq!(jsv::at(c.palm_log.as_ref().unwrap(), 0).get("slot").clone(), slot);
		assert_eq!(map_get(&run_state().log, &jsv::s("a/0/3")).unwrap().get("slot").clone(), slot);
	}
}
