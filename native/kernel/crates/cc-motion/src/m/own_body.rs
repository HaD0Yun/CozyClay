//! engine-simple/own-body.js (79 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion own_body` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;
use crate::m::spec_layers::jsv;

use crate::m::spec_layers::jsv::Fns;
use crate::rig::{j as J, rig};

/// `ownPoint(c, to, f)`: a place on the own body in the space the pose is solved in.
pub fn own_point(c: &Char, to: &JsVal, f: f64) -> Res<V3> {
	let joint = to.get("joint");
	let j = joint.str().and_then(|n| rig().index(n));
	let at = to.get("at");
	let at = if at.is_nullish() { [0.0, 0.0, 0.0] } else { jsv::vec3(at) };
	let Some(j) = j else {
		return jsv::refuse(format!("engine-simple: unknown joint \"{}\"; want one of {}", jsv::text(joint), rig().joints.join(", ")));
	};
	let body = c.body.as_ref().ok_or(Thrown::Other("c.body is undefined".into()))?;
	let b = body.get(f as usize).cloned().unwrap_or_default();
	let (pos, quat) = match &c.solved {
		Some(p) => (p.pos.clone().unwrap_or(JsVal::Undef), p.quat.clone().unwrap_or(JsVal::Undef)),
		None => {
			let mut u = Upper::default();
			let p = crate::m::size::solve_sized(&b, &mut u, c.s.unwrap_or(f64::NAN))?;
			(p.get("pos").clone(), p.get("quat").clone())
		}
	};
	let (pj, qj) = (jsv::vec3(&jsv::at(&pos, j)), jsv::quat(&jsv::at(&quat, j)));
	let Some(pb) = c.prev_b.as_ref().filter(|_| c.solved_f != Some(f)) else {
		return Ok(add(pj, q_rotate(qj, at)));
	};
	let turn = q_y(b.yaw.unwrap_or(f64::NAN) - pb.yaw.unwrap_or(f64::NAN));
	let bp = jsv::vec3(b.p.as_ref().unwrap_or(&JsVal::Undef));
	let pp = jsv::vec3(pb.p.as_ref().unwrap_or(&JsVal::Undef));
	Ok(add(add(bp, q_rotate(turn, sub(pj, pp))), q_rotate(q_mul(turn, qj), at)))
}

const AXES: [(&str, V3); 3] = [("x", X), ("y", Y), ("z", Z)];
/// An aim as [axis of the hand, solve-space direction] pairs, one per axis of the prop held in it.
fn aim_axes(aim: &JsVal, b: &Body, tilt: &JsVal, grip: &JsVal) -> Res<JsVal> {
	let own = |a: V3| if jsv::truthy(grip) { q_rotate(jsv::quat(grip), a) } else { a };
	let yaw = b.yaw.unwrap_or(f64::NAN);
	if jsv::is_arr(aim) {
		return Ok(jsv::arr(vec![jsv::arr(vec![jsv::v3(own(Z)), jsv::v3(q_rotate(q_y(yaw), norm(jsv::vec3(aim))))])]));
	}
	let turn = if jsv::truthy(aim.get("world")) {
		let inv = tilt.get("inv");
		if inv.is_nullish() {
			Q_IDENTITY
		} else {
			jsv::quat(inv)
		}
	} else {
		q_y(yaw)
	};
	let list: Vec<JsVal> = AXES.iter().filter(|(a, _)| jsv::is_arr(aim.get(a))).map(|(a, ax)| jsv::arr(vec![jsv::v3(own(*ax)), jsv::v3(q_rotate(turn, norm(jsv::vec3(aim.get(a)))))])).collect();
	if list.is_empty() {
		return jsv::refuse(format!("engine-simple: aim wants [x,y,z], \"off\" or {{x?, y?, z?: [x,y,z], world?: true}} with at least one axis, got {}", jsv::stringify(aim)));
	}
	Ok(jsv::arr(list))
}
fn ease_at(name: &JsVal, x: f64) -> Res<f64> {
	match name.str().and_then(Ease::by_name) {
		Some(e) => Ok(e.at(x)),
		None => jsv::fail("EASE[k.ease] is not a function"),
	}
}
/// mixV: a plain 3-vector written out, any other array by map.
fn mix_any(a: &JsVal, b: &JsVal, w: f64) -> JsVal {
	jsv::arr(jsv::items(a).iter().enumerate().map(|(i, v)| {
		let x = jsv::num(v);
		jsv::n(x + (jsv::num(&jsv::at(b, i)) - x) * w)
	}).collect())
}

/// `aimOf(c, f, U, t)`: the aim of frame f on the hand that last took a prop in one hand. U: c's upper layer (a JS
/// value; in the engine the U being built for this frame, not c.U); t: the frame loop's helpers (fns "active", "ended", "prog").
pub fn aim_of(c: &mut Char, f: f64, u: &mut JsVal, t: &mut Fns) -> Res<()> {
	let body = c.body.clone().unwrap_or_default();
	let b = body.get(f as usize).cloned().unwrap_or_default();
	let list = c.keys.as_ref().and_then(|k| k.get("aim")).cloned().unwrap_or_default();
	let list_js = list.to_js();
	let ka_js = t.call("active", &[list_js.clone(), jsv::n(f)])?;
	if !jsv::truthy(&ka_js) {
		return Ok(());
	}
	let at = list.iter().position(|k| k.to_js() == ka_js);
	let mut ka = Key::from_js(&ka_js);
	let to = ka.to.clone().unwrap_or(JsVal::Undef);
	let off = to.str() == Some("off");
	let last = c.last.clone().unwrap_or(JsVal::Undef);
	if ka.from.is_none() {
		let prev = t.call("ended", &[list_js.clone(), ka_js.clone(), jsv::n(f)])?;
		let on = jsv::truthy(&prev) && prev.get("to").str() != Some("off");
		let first = if on { prev.get("to").clone() } else { last.get("aim").clone() };
		ka.from = Some(if first.is_nullish() { if off { jsv::v3([0.0, 0.0, 1.0]) } else { to.clone() } } else { first });
		let aw = last.get("aimW");
		ka.from_w = Some(if jsv::truthy(&prev) { if on { 1.0 } else { 0.0 } } else if aw.is_nullish() { 0.0 } else { jsv::num(aw) });
	}
	let from = ka.from.clone().unwrap_or(JsVal::Undef);
	let w = ease_at(&ka.ease.clone().map(|e| jsv::s(&e)).unwrap_or(JsVal::Undef), jsv::num(&t.call("prog", &[ka.to_js(), jsv::n(f)])?))?;
	let gh = c.grip_hand.unwrap_or(1.0) as usize;
	let grip = c.grip_turn.as_ref().map(|g| jsv::at(g, gh)).unwrap_or(JsVal::Undef);
	let mut cur = c.cur.clone().unwrap_or_else(|| JsVal::object(vec![]));
	let aim_w = mix(ka.from_w.unwrap_or(f64::NAN), if off { 0.0 } else { 1.0 }, w);
	jsv::set(&mut cur, "aimW", jsv::n(aim_w));
	let mut h = jsv::at(u.get("hands"), gh);
	if !jsv::truthy(&grip) && jsv::is_arr(&from) && (off || jsv::is_arr(&to)) {
		let aim = if off { from.clone() } else { mix_any(&from, &to, w) };
		jsv::set(&mut cur, "aim", aim.clone());
		jsv::set(&mut h, "aim", jsv::v3(q_rotate(q_y(b.yaw.unwrap_or(f64::NAN)), norm(jsv::vec3(&aim)))));
	} else {
		jsv::set(&mut cur, "aim", if off || w < 0.5 { from.clone() } else { to.clone() });
		let tilt = c.tilt.clone().unwrap_or(JsVal::Undef);
		let a = aim_axes(&from, &b, &tilt, &grip)?;
		let bb = aim_axes(if off { &from } else { &to }, &b, &tilt, &grip)?;
		jsv::set(&mut h, "axes", jsv::obj(vec![("a", a), ("b", bb), ("w", jsv::n(if off { 1.0 } else { w }))]));
	}
	jsv::set(&mut h, "aimW", jsv::n(aim_w));
	jsv::set_at(jsv::field(u, "hands"), gh, h);
	c.cur = Some(cur);
	if let (Some(i), Some(keys)) = (at, c.keys.as_mut()) {
		if let Some(l) = keys.get_mut("aim") {
			l[i] = ka;
		}
	}
	Ok(())
}

/// `elbowsOf(c, f, U, t)`: the elbow targets of frame f on U's hands (t: fns "active", "prog", "target").
pub fn elbows_of(c: &Char, f: f64, u: &mut JsVal, t: &mut Fns) -> Res<()> {
	let cj = jsv::obj(vec![("id", c.id.clone().map(JsVal::Str).unwrap_or(JsVal::Undef))]); // the character, as the target function is handed it (the engine's closure holds it)
	for (i, name) in ["elbowL", "elbowR"].iter().enumerate() {
		let list = c.keys.as_ref().and_then(|k| k.get(name)).cloned().unwrap_or_default();
		let list_js = list.to_js();
		let k = t.call("active", &[list_js.clone(), jsv::n(f)])?;
		if !jsv::truthy(&k) {
			continue;
		}
		let mut at = |t: &mut Fns, to: &JsVal| -> Res<JsVal> {
			if jsv::truthy(to) && to.str() != Some("rest") {
				t.call("target", &[cj.clone(), jsv::n(i as f64), to.clone(), jsv::n(f)])
			} else {
				Ok(JsVal::Null)
			}
		};
		let me = jsv::items(&list_js).iter().position(|x| *x == k);
		let prev = match me {
			Some(n) if n > 0 => jsv::at(&list_js, n - 1),
			_ => JsVal::Undef,
		};
		let from = at(t, prev.get("to"))?;
		let kto = k.get("to").clone();
		let to = at(t, &kto)?;
		let w = ease_at(k.get("ease"), jsv::num(&t.call("prog", &[k.clone(), jsv::n(f)])?))?;
		let done = jsv::num(&t.call("prog", &[k.clone(), jsv::n(f)])?) >= 1.0;
		let self_ = if jsv::truthy(kto.get("joint")) || jsv::truthy(kto.get("on")) { kto.clone() } else { JsVal::Null };
		let elbow = jsv::obj(vec![("from", from), ("to", to), ("w", jsv::n(w)), ("key", k.get("f").clone()), ("fast", k.get("fast").clone()), ("done", JsVal::Bool(done)), ("self", self_)]);
		let mut h = jsv::at(u.get("hands"), i);
		if !jsv::is_obj(&h) {
			return jsv::fail("U.hands[i] is undefined");
		}
		jsv::set(&mut h, "elbow", elbow);
		jsv::set_at(jsv::field(u, "hands"), i, h);
	}
	Ok(())
}

/// `ownReach(c, f, U, row, t)`: a frame's reach row with the own words measured (t: fns "target").
pub fn own_reach(c: &Char, f: f64, u: &JsVal, row: &mut JsVal, t: &mut Fns) -> Res<JsVal> {
	let cj = jsv::obj(vec![("id", c.id.clone().map(JsVal::Str).unwrap_or(JsVal::Undef))]); // the character, as the target function is handed it (the engine's closure holds it)
	let mut target = |t: &mut Fns, i: usize, to: &JsVal| t.call("target", &[cj.clone(), jsv::n(i as f64), to.clone(), jsv::n(f)]);
	let hands = jsv::items(u.get("hands"));
	for (i, h) in hands.iter().enumerate() {
		let r = jsv::at(row, i);
		if jsv::truthy(&r) && jsv::truthy(h.get("self")) {
			let s = target(t, i, h.get("self"))?;
			let tv = if jsv::truthy(h.get("offset")) { jsv::v3(add(jsv::vec3(&s), jsv::vec3(h.get("offset")))) } else { s };
			let more = jsv::obj(vec![("slow", r.get("slow").clone()), ("drift", jsv::n(len(sub(jsv::vec3(r.get("t")), jsv::vec3(&tv)))))]);
			let e = crate::m::reach::reach_entry_js(c, i as f64, r.get("key"), &tv, &more)?;
			jsv::set_at(row, i, e);
		}
	}
	for (i, h) in hands.iter().enumerate() {
		let mut r = jsv::at(row, i);
		if jsv::truthy(&r) && jsv::truthy(h.get("took")) {
			jsv::set(&mut r, "took", h.get("took").clone());
			jsv::set(&mut r, "tookWhy", h.get("tookWhy").clone());
			jsv::set(&mut r, "prop", h.get("prop").clone());
			jsv::set_at(row, i, r);
		}
	}
	let solved = c.solved.clone().unwrap_or_default();
	let (pos, quat) = (solved.pos.clone().unwrap_or(JsVal::Undef), solved.quat.clone().unwrap_or(JsVal::Undef));
	let s = c.s.unwrap_or(f64::NAN);
	for (i, h) in hands.iter().enumerate() {
		let own = if h.get("own").str() == Some("rest") {
			let b = c.body.as_ref().and_then(|b| b.get(f as usize)).cloned().unwrap_or_default();
			let bh = b.hands.clone().unwrap_or_default().get(i).copied().unwrap_or([f64::NAN; 3]);
			jsv::v3(add(jsv::vec3(&jsv::at(&pos, J::HIPS)), q_rotate(b.q.unwrap_or([f64::NAN; 4]), bh)))
		} else {
			h.get("own").clone()
		};
		let mut r = jsv::at(row, i);
		if jsv::truthy(&r) && jsv::truthy(&own) {
			let kind = h.get("ownPoint");
			let kind = if kind.is_nullish() { "wrist".to_string() } else { jsv::text(kind) };
			let m = crate::m::touch::meet_point_of(&pos, &quat, i as f64, &kind, s)?;
			jsv::set(&mut r, "held", jsv::n(len(sub(m, jsv::vec3(&own)))));
			jsv::set(&mut r, "heldKey", h.get("ownKey").clone());
			jsv::set(&mut r, "prop", h.get("prop").clone());
			jsv::set_at(row, i, r);
		}
	}
	let keys = c.keys.clone().unwrap_or_default();
	let n = |k: &str| keys.get(k).map(|l| l.len());
	let Some(nl) = n("elbowL") else { return jsv::fail("c.keys.elbowL is undefined") };
	if nl == 0 {
		let Some(nr) = n("elbowR") else { return jsv::fail("c.keys.elbowR is undefined") };
		if nr == 0 {
			return Ok(row.clone());
		}
	}
	let late = solved.late.clone().unwrap_or_default();
	let mut out = jsv::items(row);
	for (i, h) in hands.iter().enumerate() {
		let e = h.get("elbow");
		if jsv::truthy(e.get("to")) && jsv::truthy(e.get("done")) {
			let tgt = if jsv::truthy(e.get("self")) { target(t, i, e.get("self"))? } else { e.get("to").clone() };
			let wrist = jsv::truthy(h.get("to")) || (jsv::truthy(h.get("from")) && jsv::num(h.get("w")) < 1.0);
			let drift = if jsv::truthy(e.get("self")) { jsv::n(len(sub(jsv::vec3(e.get("to")), jsv::vec3(&target(t, i, e.get("self"))?)))) } else { e.get("self").clone() };
			let more = jsv::obj(vec![("wrist", JsVal::Bool(wrist)), ("slow", late.get(i).map(|x| jsv::n(*x)).unwrap_or(JsVal::Undef)), ("drift", drift)]);
			out.push(crate::m::reach::reach_entry_js(c, 4.0 + i as f64, e.get("key"), &tgt, &more)?);
		} else {
			out.push(JsVal::Null);
		}
	}
	Ok(jsv::arr(out))
}

/// The trace adapters of this module: (exported JS name, run on a sample). U (argument 2) is c.U in the JS: where it is,
/// its changes are c's too.
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("aimOf", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let f: f64 = call.arg(1);
	let mut u: JsVal = call.arg(2);
	let alias = call.args.first().map(|a| a.get("U") == &u).unwrap_or(false);
	let mut t = jsv::Fns::recorded(call, &call.args.get(3).cloned().unwrap_or_default(), "");
	let result_ = aim_of(&mut c, f, &mut u, &mut t);
	if alias {
		c.u = Some(Upper::from_js(&u));
	}
	call.put(0, &c);
	call.put(2, &u);
	call.done(result_)
	}),
	("elbowsOf", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let f: f64 = call.arg(1);
	let mut u: JsVal = call.arg(2);
	let alias = call.args.first().map(|a| a.get("U") == &u).unwrap_or(false);
	let mut t = jsv::Fns::recorded(call, &call.args.get(3).cloned().unwrap_or_default(), "");
	let result_ = elbows_of(&c, f, &mut u, &mut t);
	if alias {
		c.u = Some(Upper::from_js(&u));
		call.put(0, &c);
	}
	call.put(2, &u);
	call.done(result_)
	}),
	("ownPoint", |call: &mut Call| {
	let c: Char = call.arg(0);
	let to: JsVal = call.arg(1);
	let f: f64 = call.arg(2);
	let result_ = own_point(&c, &to, f);
	call.done(result_)
	}),
	("ownReach", |call: &mut Call| {
	let c: Char = call.arg(0);
	let f: f64 = call.arg(1);
	let u: JsVal = call.arg(2);
	let mut row: JsVal = call.arg(3);
	let mut t = jsv::Fns::recorded(call, &call.args.get(4).cloned().unwrap_or_default(), "");
	let result_ = own_reach(&c, f, &u, &mut row, &mut t);
	call.put(3, &row);
	call.done(result_)
	}),
	]
}
