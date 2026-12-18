//! engine-simple/held-swing.js (76 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion held_swing` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;
use crate::m::spec_layers::jsv;

const MOVING: [&str; 3] = ["walk", "run", "push"];
const REACH: f64 = 0.15;

/// Whether hand i of character c holds a prop: alone, in a carry, or as one of the hands that share one.
fn holds(c: &Char, i: f64, props: &Obj<Prop>) -> bool {
	props.values().any(|p| {
		let alone = p.holder.as_ref().and_then(|h| h.clone()).is_some_and(|h| Some(&h) == c.id.as_ref()) && p.hand.as_ref().is_none_or(|h| h.is_none_or(|h| h == i));
		alone || p.grips.as_ref().is_some_and(|g| jsv::items(g).iter().any(|g| g.get("c").get("id").str() == c.id.as_deref() && jsv::num(g.get("i")) == i))
	})
}
/// The part (0..1) of an arm that an elbow target has on frame f.
fn elbowed(list: &[Key], f: f64) -> Res<f64> {
	let Some(n) = list.iter().rposition(|q| q.f.unwrap_or(f64::NAN) <= f) else { return Ok(0.0) };
	let e = &list[n];
	let on = |q: Option<&Key>| if q.is_some_and(|q| q.to.as_ref().and_then(|t| t.str()) != Some("rest")) { 1.0 } else { 0.0 };
	let over = e.over.unwrap_or(f64::NAN);
	let w = if over > 0.0 {
		let Some(ease) = e.ease.as_deref().and_then(Ease::by_name) else { return jsv::fail("EASE[e.ease] is not a function") };
		ease.at(clamp01((f - e.f.unwrap_or(f64::NAN)) / over))
	} else {
		1.0
	};
	Ok((1.0 - w) * on(if n > 0 { list.get(n - 1) } else { None }) + w * on(Some(e)))
}
fn to_segment(t: V3, a: V3, b: V3) -> f64 {
	let d = sub(b, a);
	let l2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
	let u = if l2 > 0.0 { clamp01(((t[0] - a[0]) * d[0] + (t[1] - a[1]) * d[1] + (t[2] - a[2]) * d[2]) / l2) } else { 0.0 };
	len(sub(t, add(a, mul(d, u))))
}

/// `heldSwing(c, i, k, w, f, B, props)`: the world offset hand i of c gets on frame f from the gait's arm (null: none).
/// k is one of c.keys' hand keys: its changes (swung, gripped) are made in c.keys too.
pub fn held_swing(c: &mut Char, i: f64, k: &mut Key, w: f64, f: f64, b: &Body, props: &Obj<Prop>) -> Res<JsVal> {
	let travels = c.travels.clone().unwrap_or(JsVal::Undef);
	if !jsv::is_arr(&travels) {
		return jsv::fail("c.travels.find is not a function");
	}
	let span = jsv::items(&travels).into_iter().find(|s| f >= jsv::num(&jsv::at(s, 0)) && f < jsv::num(&jsv::at(s, 1)));
	if c.swung.as_ref().is_none_or(|s| s.is_nullish()) {
		c.swung = Some(jsv::arr(vec![JsVal::object(vec![]), JsVal::object(vec![])]));
	}
	let ii = i as usize;
	let mut mem = jsv::at(c.swung.as_ref().unwrap(), ii);
	let s = c.s.unwrap_or(f64::NAN);
	let rest = crate::m::gait::hang(if i != 0.0 { -1.0 } else { 1.0 })?;
	if !jsv::same(mem.get("f"), &jsv::n(f)) {
		let was = if jsv::same(mem.get("f"), &jsv::n(f - 1.0)) { jsv::obj(vec![("g", mem.get("g").clone()), ("free", mem.get("free").clone()), ("back", mem.get("back").clone())]) } else { JsVal::object(vec![]) };
		jsv::set(&mut mem, "was", was);
		jsv::set(&mut mem, "f", jsv::n(f));
	}
	let side = if i != 0.0 { "R" } else { "L" };
	let Some(keys) = c.keys.as_ref() else { return jsv::fail("c.keys is undefined") };
	let list = keys.get(side).cloned().unwrap_or_default();
	let me = list.iter().position(|x| x == &*k);
	let before = match me {
		Some(n) if n > 0 => list.get(n - 1).cloned(),
		_ => None, // list[-1] and list[-2] (k not in the list) are undefined
	};
	let prev = match (&k.from, &before) {
		(Some(from), Some(bf)) if jsv::truthy(from) && k.f.unwrap_or(f64::NAN) - bf.f.unwrap_or(f64::NAN) >= bf.over.unwrap_or(f64::NAN) => Some(bf.clone()),
		_ => None,
	};
	if k.swung.is_none() {
		let g = if prev.is_some() { mem.get("was").get("g").clone() } else { JsVal::Bool(false) };
		k.swung = Some(if jsv::truthy(&g) { jsv::num(&g) } else { 0.0 });
	}
	let mut g = 0.0;
	if let Some(sp) = &span {
		if holds(c, i, props) {
			k.gripped = Some(jsv::num(&jsv::at(sp, 0)));
		}
	}
	let swing_z = b.swing_z.clone();
	if let (Some(sp), Some(sz)) = (&span, &swing_z) {
		let s0 = jsv::num(&jsv::at(sp, 0));
		if k.f.unwrap_or(f64::NAN) >= s0 {
			g = (1.0 - w) * k.swung.unwrap_or(f64::NAN);
		} else if k.gripped != Some(s0) {
			let za = sz.first().copied().unwrap_or(f64::NAN);
			let zb = sz.get(1).copied().unwrap_or(f64::NAN);
			let a = mul(add(rest, [0.0, 0.0, za]), s);
			let bb = mul(add(rest, [0.0, 0.0, zb]), s);
			let share = |q: Option<&Key>| -> f64 {
				let Some(q) = q else { return 0.0 };
				let to = q.to.clone().unwrap_or(JsVal::Undef);
				if q.f.unwrap_or(f64::NAN) < s0 && jsv::is_arr(&to) && !q.pair.unwrap_or(false) && !q.place.as_ref().is_some_and(jsv::truthy) && !q.auto.unwrap_or(false) {
					clamp01(1.0 - to_segment(jsv::vec3(&to), a, bb) / (REACH * s))
				} else {
					0.0
				}
			};
			g = (1.0 - w) * share(prev.as_ref()) + w * share(Some(k));
		}
	}
	let free = if g > 0.0 { g * (1.0 - elbowed(keys.get(if i != 0.0 { "elbowR" } else { "elbowL" }).map(|v| v.as_slice()).unwrap_or(&[]), f)?) } else { 0.0 };
	let was = mem.get("was").clone();
	let slow = c.pose.as_ref().and_then(|p| p.slow.clone()).map(|s| jsv::num(&jsv::at(&s, ii))).unwrap_or(f64::NAN);
	let back = !(free > 0.0) && (jsv::num(was.get("free")) > 0.0 || (jsv::truthy(was.get("back")) && slow > 0.0));
	jsv::set(&mut mem, "g", jsv::n(g));
	jsv::set(&mut mem, "free", jsv::n(free));
	jsv::set(&mut mem, "back", JsVal::Bool(back));
	jsv::set_at(c.swung.as_mut().unwrap(), ii, mem);
	if let (Some(n), Some(keys)) = (me, c.keys.as_mut()) {
		if let Some(l) = keys.get_mut(side) {
			l[n] = k.clone();
		}
	}
	if free > 0.0 {
		let hands = b.hands.clone().unwrap_or_default();
		let h = hands.get(ii).copied().unwrap_or([f64::NAN; 3]);
		return Ok(jsv::v3(q_rotate(b.q.unwrap_or([f64::NAN; 4]), mul(sub(h, mul(rest, s)), free))));
	}
	Ok(if back { jsv::v3([0.0, 0.0, 0.0]) } else { JsVal::Null })
}

/// `swungBefore(c, i, f)`: the share of the gait's arm that hand i of c had on the frame before f (0: none).
pub fn swung_before(c: &Char, i: f64, f: f64) -> Res<f64> {
	let m = c.swung.as_ref().map(|s| jsv::at(s, i as usize)).unwrap_or(JsVal::Undef);
	let mf = m.get("f");
	let v = if jsv::same(mf, &jsv::n(f)) {
		if m.get("was").is_nullish() {
			return jsv::fail("m.was is undefined");
		}
		m.get("was").get("free").clone()
	} else if jsv::same(mf, &jsv::n(f - 1.0)) {
		m.get("free").clone()
	} else {
		jsv::n(0.0)
	};
	Ok(if v.is_nullish() { 0.0 } else { jsv::num(&v) })
}

/// `travelSpans(acts, F)`: the spans [first frame, frame after the last) of every travel, in order.
pub fn travel_spans(acts: &JsVal, f: f64) -> Res<JsVal> {
	let mut out: Vec<(JsVal, JsVal)> = Vec::new();
	for a in jsv::items(acts) {
		let (fr, verb) = (jsv::at(&a, 0), jsv::at(&a, 1));
		let v = verb.str().unwrap_or("");
		if verb.str().is_none() || !crate::m::spec_layers::BODY.contains(&v) {
			continue;
		}
		let m = MOVING.contains(&v);
		let open = out.last().is_some_and(|l| jsv::same(&l.1, &jsv::n(f64::INFINITY)));
		if m && !open {
			out.push((fr, jsv::n(f64::INFINITY)));
		} else if !m && open {
			out.last_mut().unwrap().1 = fr;
		}
	}
	if out.last().is_some_and(|l| jsv::same(&l.1, &jsv::n(f64::INFINITY))) {
		out.last_mut().unwrap().1 = jsv::n(f);
	}
	Ok(jsv::arr(out.into_iter().map(|(a, b)| jsv::arr(vec![a, b])).collect()))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("heldSwing", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut i: f64 = call.arg(1);
	let mut k: Key = call.arg(2);
	let mut w: f64 = call.arg(3);
	let mut f: f64 = call.arg(4);
	let mut b: Body = call.arg(5);
	let mut props: Obj<Prop> = call.arg(6);
	let result_ = held_swing(&mut c, i, &mut k, w, f, &b, &props);
	call.put(0, &c);
	call.put(2, &k);
	call.done(result_)
	}),
	("swungBefore", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut i: f64 = call.arg(1);
	let mut f: f64 = call.arg(2);
	let result_ = swung_before(&c, i, f);
	call.done(result_)
	}),
	("travelSpans", |call: &mut Call| {
	let mut acts: JsVal = call.arg(0);
	let mut f: f64 = call.arg(1);
	let result_ = travel_spans(&acts, f);
	call.done(result_)
	}),
	]
}
