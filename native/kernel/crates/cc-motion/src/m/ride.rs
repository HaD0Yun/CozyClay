//! engine-simple/ride.js (130 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion ride` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

use super::prop_frame::{js_n, js_q, js_str, js_v3, json_str, obj, obj_mut, obj_set, truthy};

/// Two keys of one prop the same key (the JS compares the key objects; the port, holding copies, their words).
pub fn key_same(a: &PropKey, b: &PropKey) -> bool {
	let n = |x: Option<f64>, y: Option<f64>| match (x, y) {
		(Some(x), Some(y)) => x == y || (x.is_nan() && y.is_nan()),
		(None, None) => true,
		_ => false,
	};
	n(a.f, b.f) && a.verb == b.verb && a.on == b.on && a.joint == b.joint && a.of == b.of && a.at == b.at && a.axis == b.axis && n(a.deg, b.deg) && n(a.over, b.over) && a.ease == b.ease && a.to == b.to
}
/// The key a JS value names (p.ride, p.rel.k), as an index of p.keys.
fn key_index(p: &Prop, k: &JsVal) -> Option<usize> {
	if k.is_nullish() {
		return None;
	}
	let k = PropKey::from_js(k);
	p.keys.as_ref()?.iter().position(|x| key_same(x, &k))
}
/// Changes key n of p as the JS changes the one key object: in p.keys, and in p.ride and p.rel.k where they name it.
fn with_key(p: &mut Prop, n: usize, change: impl Fn(&mut PropKey)) {
	let Some(keys) = p.keys.as_mut() else { return };
	let before = keys[n].clone();
	change(&mut keys[n]);
	let after = keys[n].clone();
	if let Some(r) = p.ride.as_mut() {
		if !r.is_nullish() && key_same(&PropKey::from_js(r), &before) {
			*r = after.to_js();
		}
	}
	if let Some(rel) = p.rel.as_mut() {
		let k = rel.get("k").clone();
		if !k.is_nullish() && key_same(&PropKey::from_js(&k), &before) {
			obj_set(rel, "k", after.to_js());
		}
	}
}
fn holder_on(p: &Prop) -> bool {
	matches!(&p.holder, Some(Some(h)) if !h.is_empty())
}
fn joint_index(name: &str) -> Option<usize> {
	crate::rig::rig().index(name)
}

/// `propKey(p, f)`: the index of the key that drives free prop p on frame f (None while a hand holds it, while it
/// rides, for a key a hand took it off), and its ride in p.ride.
pub fn prop_key(p: &mut Prop, f: f64) -> Res<Option<usize>> {
	prop_key_in(p, f).map(|(k, _)| k)
}
/// propKey with whether the JS gives null (true) rather than the key found or undefined.
fn prop_key_in(p: &mut Prop, f: f64) -> Res<(Option<usize>, bool)> {
	let keys = p.keys.clone().unwrap_or_default();
	let ki = keys.iter().rposition(|k| k.f.is_some_and(|x| x <= f));
	let k = ki.map(|i| keys[i].clone());
	let riding = k.as_ref().is_some_and(|k| k.verb.as_deref() == Some("ride"));
	let ride_prev = p.ride_at.is_some_and(|r| r == f - 1.0);
	let took_i = if holder_on(p) && ride_prev { p.rel.as_ref().and_then(|r| key_index(p, r.get("k"))) } else { None };
	if let Some(t) = took_i {
		with_key(p, t, |k| {
			let off = *k.off.get_or_insert(f);
			let mut e = k.entry.clone().unwrap_or(JsVal::object(Vec::new()));
			obj_set(&mut e, "off", JsVal::Num(off));
			k.entry = Some(e);
		});
	}
	let rel_k = p.rel.as_ref().map(|r| PropKey::from_js(r.get("k")));
	let into_i = if !holder_on(p) && !riding && k.as_ref().is_some_and(|k| k.f == Some(f) && k.verb.as_deref() != Some("launch") && k.over.unwrap_or(12.0) > 0.0) && ride_prev && rel_k.as_ref().is_some_and(|rk| rk.off.is_none()) {
		p.rel.as_ref().and_then(|r| key_index(p, r.get("k")))
	} else {
		None
	};
	let keys_now = p.keys.clone().unwrap_or_default();
	let took_off_now = took_i.is_some_and(|t| keys_now[t].off == Some(f));
	let ride = if took_off_now {
		took_i
	} else if into_i.is_some() {
		into_i
	} else if riding && !holder_on(p) && keys_now[ki.unwrap()].off.is_none() {
		ki
	} else {
		None
	};
	p.ride = Some(ride.map(|i| keys_now[i].to_js()).unwrap_or(JsVal::Null));
	let left = k.as_ref().is_some_and(|k| k.c0.is_some()) && p.drove_at != Some(f - 1.0);
	Ok(if holder_on(p) || riding || into_i.is_some() || left { (None, true) } else { (ki, false) })
}

/// `jointFrame(o, j, f, final)`: a joint's place and turn as the current pass reads body o.
pub fn joint_frame(o: &Char, j: usize, f: f64, final_: bool) -> Res<(V3, Q)> {
	let pq = |pose: &JsVal| -> (V3, Q) { (js_v3(pose.get("pos").get(&j.to_string())), js_q(pose.get("quat").get(&j.to_string()))) };
	let pose_js = |p: &Pose| obj(vec![("pos", p.pos.clone().unwrap_or(JsVal::Undef)), ("quat", p.quat.clone().unwrap_or(JsVal::Undef))]);
	if final_ {
		let pn = o.pose_now.as_ref().ok_or_else(|| Thrown::Other("Cannot read properties of undefined (reading 'pos')".into()))?;
		return Ok(pq(&pose_js(pn)));
	}
	if o.snap_f.is_some_and(|s| s == f) {
		return Ok(pq(o.snap.as_ref().unwrap_or(&JsVal::Undef)));
	}
	let fi = f as usize;
	let body = o.body.as_ref().and_then(|b| b.get(fi)).cloned().unwrap_or_default();
	match (&o.world, &o.prev_b) {
		(Some(w), Some(pb)) => {
			let turn = q_y(body.yaw.unwrap_or(f64::NAN) - pb.yaw.unwrap_or(f64::NAN));
			let (wc, wq) = pq(&pose_js(w));
			let bp = body.p.as_ref().map(js_v3).unwrap_or([f64::NAN; 3]);
			let pbp = pb.p.as_ref().map(js_v3).unwrap_or([f64::NAN; 3]);
			Ok((add(bp, q_rotate(turn, sub(wc, pbp))), q_mul(turn, wq)))
		}
		_ => {
			let pose = super::size::solve_sized(&body, &mut Upper::default(), o.s.unwrap_or(f64::NAN))?;
			Ok(pq(&pose))
		}
	}
}
fn frame_js(c: V3, q: Q) -> JsVal {
	obj(vec![("c", JsVal::from_v3(c)), ("q", JsVal::from_q4(q))])
}

fn vec_ok(v: &Option<V3>) -> bool {
	v.is_some_and(|a| a.iter().all(|x| x.is_finite()))
}
fn opt_json<T: ToJs>(v: &Option<T>) -> String {
	match v {
		Some(x) => json_str(&x.to_js()),
		None => "undefined".into(),
	}
}
/// Throws on a ride key of prop p that cannot be read. byId: the characters by id.
fn check_rides(p: &Prop, by_id: &Obj<Char>) -> Res<()> {
	let id = p.id.clone().map(JsVal::Str).unwrap_or(JsVal::Undef);
	for k in p.keys.iter().flatten().filter(|k| k.verb.as_deref() == Some("ride")) {
		let bad = |t: String| Thrown::Refusal(format!("engine-simple: {} ride at frame {}: {t}", js_str(&id), k.f.map(num_str).unwrap_or("undefined".into())));
		if k.joint.is_some() || k.of.is_some() {
			if k.on.is_some() {
				return Err(bad("give {on: propId} or {joint, of: characterId}, not both".into()));
			}
			if joint_index(k.joint.as_deref().unwrap_or("")).is_none() {
				return Err(bad(format!("unknown joint {}; want one of {}", opt_json(&k.joint), crate::rig::rig().joints.join(", "))));
			}
			if !by_id.has(k.of.as_deref().unwrap_or("")) {
				return Err(bad(format!("{{joint, of}} wants a character id, got {}; characters: {}", opt_json(&k.of), by_id.keys().collect::<Vec<_>>().join(", "))));
			}
		}
		if k.at.is_some() && !vec_ok(&k.at) {
			return Err(bad(format!("at wants [x, y, z], got {}", opt_json(&k.at))));
		}
		if (k.deg.is_some() || k.axis.is_some()) && !(k.deg.is_some_and(|d| d.is_finite()) && vec_ok(&k.axis) && len(k.axis.unwrap()) > 1e-9) {
			return Err(bad(format!("deg wants a number and axis: [x, y, z], got deg {}, axis {}", opt_json(&k.deg), opt_json(&k.axis))));
		}
		if k.deg.is_some() && k.at.is_none() {
			return Err(bad("axis and deg turn the prop on its at; without at it keeps the turn it has when the ride begins: give at, or leave axis and deg out".into()));
		}
		if k.over.is_some() && !k.over.is_some_and(|o| o.is_finite() && o >= 0.0) {
			return Err(bad(format!("over wants a count of frames, 0 or more, got {}", opt_json(&k.over))));
		}
		if let Some(e) = &k.ease {
			if Ease::by_name(e).is_none() {
				return Err(bad(format!("ease wants one of {}, got {}", Ease::NAMES.join(", "), opt_json(&k.ease))));
			}
		}
	}
	Ok(())
}

/// `moveRiders(props, f, byId, final)`: moves every riding prop onto its carrier for frame f.
pub fn move_riders(props: &mut Obj<Prop>, f: f64, by_id: &Obj<Char>, final_: bool) -> Res<()> {
	let mut done: Vec<String> = Vec::new();
	let ids: Vec<String> = props.keys().map(|k| k.to_string()).collect();
	for id in &ids {
		if props.get(id).is_some_and(|p| p.ride.as_ref().is_some_and(truthy)) {
			move_one(props, id, f, by_id, final_, &mut done)?;
		}
	}
	for (_, p) in props.0.iter_mut() {
		if holder_on(p) {
			p.ride = Some(JsVal::Null);
		}
	}
	if final_ {
		for (_, p) in props.0.iter_mut() {
			p.end = Some(frame_js(p.c.unwrap_or([f64::NAN; 3]), p.q.unwrap_or([f64::NAN; 4])));
		}
	}
	Ok(())
}
fn move_one(props: &mut Obj<Prop>, key: &str, f: f64, by_id: &Obj<Char>, final_: bool, done: &mut Vec<String>) -> Res<()> {
	let pid = props.get(key).and_then(|p| p.id.clone()).unwrap_or_else(|| key.to_string());
	if done.contains(&pid) {
		return Ok(());
	}
	done.push(pid.clone());
	let p = props.get(key).unwrap().clone();
	let kv = p.ride.clone().unwrap_or(JsVal::Null);
	let k = PropKey::from_js(&kv);
	let ki = key_index(&p, &kv);
	let body = k.joint.is_some();
	let car_frame: Option<(V3, Q)>;
	let mut car_key: Option<String> = None;
	if body {
		let o = by_id.get(k.of.as_deref().unwrap_or("")).ok_or_else(|| Thrown::Other("Cannot read properties of undefined".into()))?;
		let j = joint_index(k.joint.as_deref().unwrap_or("")).ok_or_else(|| Thrown::Other("no joint".into()))?;
		car_frame = Some(joint_frame(o, j, f, final_)?);
	} else {
		car_frame = None;
		let on = k.on.clone().unwrap_or_default();
		if k.on.is_some() && props.has(&on) && on != key {
			car_key = Some(on);
		}
	}
	if car_frame.is_none() && car_key.is_none() {
		return Err(Thrown::Refusal(format!("engine-simple: {} ride wants {{on: <another prop id>}}, got {}", pid, opt_json(&k.on))));
	}
	if p.moves != Some(true) {
		let what = if body { format!("{}'s {}", k.of.clone().unwrap_or("undefined".into()), k.joint.clone().unwrap_or_default()) } else { props.get(car_key.as_deref().unwrap()).and_then(|c| c.id.clone()).unwrap_or("undefined".into()) };
		return Err(Thrown::Refusal(format!("engine-simple: {pid} rides on {what} but has no moves: true in the scene")));
	}
	if let Some(ck) = &car_key {
		if props.get(ck).is_some_and(|c| c.ride.as_ref().is_some_and(truthy)) {
			move_one(props, ck, f, by_id, final_, done)?;
		}
	}
	// the carrier as it is now (a prop moved by its own ride first)
	let (car_c, car_q) = match car_frame {
		Some(x) => x,
		None => {
			let c = props.get(car_key.as_deref().unwrap()).unwrap();
			(c.c.unwrap_or([f64::NAN; 3]), c.q.unwrap_or([f64::NAN; 4]))
		}
	};
	let car_end = car_key.as_ref().and_then(|ck| props.get(ck)).and_then(|c| c.end.clone()).unwrap_or(JsVal::Undef);
	let p = props.get_mut(key).unwrap();
	let rel_k = p.rel.as_ref().map(|r| r.get("k").clone()).unwrap_or(JsVal::Undef);
	let same_k = !rel_k.is_nullish() && key_same(&PropKey::from_js(&rel_k), &k);
	if !p.ride_at.is_some_and(|r| r >= f - 1.0) || !same_k {
		let before = if f > 0.0 {
			if body {
				let o = by_id.get(k.of.as_deref().unwrap_or("")).unwrap();
				let j = joint_index(k.joint.as_deref().unwrap_or("")).unwrap();
				match &o.world {
					Some(w) => frame_js(js_v3(w.pos.as_ref().unwrap_or(&JsVal::Undef).get(&j.to_string())), js_q(w.quat.as_ref().unwrap_or(&JsVal::Undef).get(&j.to_string()))),
					None => JsVal::Undef,
				}
			} else {
				car_end
			}
		} else {
			JsVal::Bool(false)
		};
		let pc = p.c.unwrap_or([f64::NAN; 3]);
		let pq = p.q.unwrap_or([f64::NAN; 4]);
		let kj = p.keys.as_ref().and_then(|ks| ki.map(|i| ks[i].to_js())).unwrap_or(kv.clone());
		p.rel = Some(obj(vec![("k", kj), ("f", JsVal::Num(f)), ("from", frame_js(pc, pq)), ("before", before)]));
		if let Some(i) = ki {
			with_key(p, i, |k| {
				let mut e = k.entry.clone().unwrap_or(JsVal::object(Vec::new()));
				if e.get("began").is_nullish() {
					obj_set(&mut e, "began", JsVal::Num(f));
				}
				k.entry = Some(e);
			});
		}
	}
	let k = ki.and_then(|i| p.keys.as_ref().map(|ks| ks[i].clone())).unwrap_or(k);
	let rel = p.rel.clone().unwrap_or(JsVal::Undef);
	if !truthy(rel.get("firm")) {
		let before = rel.get("before");
		let (ac, aq) = if truthy(before) { (js_v3(before.get("c")), js_q(before.get("q"))) } else { (car_c, car_q) };
		let from = rel.get("from");
		let was_c = q_rotate(q_conj(aq), sub(js_v3(from.get("c")), ac));
		let was_q = q_mul(q_conj(aq), js_q(from.get("q")));
		let rc = k.at.unwrap_or(was_c);
		let rq = if k.at.is_some() { if let Some(ax) = k.axis { q_axis_angle(norm(ax), rad(k.deg.unwrap_or(f64::NAN))) } else { [0.0, 0.0, 0.0, 1.0] } } else { was_q };
		let entry = k.entry.clone().unwrap_or(JsVal::Undef);
		let next = if entry.get("next").is_nullish() { f64::INFINITY } else { js_n(entry.get("next")) };
		let prev = if entry.get("prev").is_nullish() { f64::NEG_INFINITY } else { js_n(entry.get("prev")) };
		let near = if next - f <= f - prev { next } else { prev };
		let gap = (near - f).abs();
		let was = if k.at.is_some() && truthy(before) { frame_js(was_c, was_q) } else { JsVal::Null };
		let over = k.over.unwrap_or_else(|| min(12.0, gap));
		let firm = !body || k.at.is_some() || truthy(before) || final_;
		let r = p.rel.as_mut().unwrap();
		obj_set(r, "c", JsVal::from_v3(rc));
		obj_set(r, "q", JsVal::from_q4(rq));
		obj_set(r, "was", was.clone());
		obj_set(r, "over", JsVal::Num(over));
		obj_set(r, "firm", JsVal::Bool(firm));
		let has_was = truthy(&was);
		let cut = if has_was && k.over.is_none() && gap < 12.0 { JsVal::Num(near) } else { JsVal::Null };
		if let Some(i) = ki {
			with_key(p, i, |k| {
				let mut e = k.entry.clone().unwrap_or(JsVal::object(Vec::new()));
				obj_set(&mut e, "rel", frame_js(rc, rq));
				obj_set(&mut e, "over", JsVal::Num(if has_was { over } else { 0.0 }));
				obj_set(&mut e, "cut", cut.clone());
				k.entry = Some(e);
			});
		}
	}
	p.ride_at = Some(f);
	let rel = p.rel.clone().unwrap_or(JsVal::Undef);
	let was = rel.get("was");
	let u = if truthy(was) {
		let ek = PropKey { over: Some(js_n(rel.get("over"))), ease: k.ease.clone(), ..Default::default() };
		super::prop_keys::eased(&ek, f, js_n(rel.get("f")) - 1.0)?
	} else {
		1.0
	};
	let (rc, rq) = (js_v3(rel.get("c")), js_q(rel.get("q")));
	let c = if u == 1.0 { rc } else { mix_v(js_v3(was.get("c")), rc, u) };
	let q = if u == 1.0 { rq } else { q_slerp(js_q(was.get("q")), rq, u) };
	p.c = Some(add(car_c, q_rotate(car_q, c)));
	let pq = q_mul(car_q, q);
	p.q = Some(pq);
	let z = q_rotate(pq, [0.0, 0.0, 1.0]);
	p.yaw = Some(atan2(z[0], z[2]));
	Ok(())
}

/// `carriersOf(p)`: what carries prop p as the frame ended, as ids.
pub fn carriers_of(p: &Prop) -> Res<Vec<String>> {
	if let Some(JsVal::Arr(g)) = &p.grips {
		if !g.is_empty() {
			let mut out: Vec<String> = Vec::new();
			for x in g.iter() {
				let id = js_str(x.get("c").get("id"));
				if !out.contains(&id) {
					out.push(id);
				}
			}
			return Ok(out);
		}
	}
	if let Some(Some(h)) = &p.holder {
		if !h.is_empty() {
			return Ok(vec![h.clone()]);
		}
	}
	match &p.ride {
		Some(r) if truthy(r) => Ok(vec![js_str(if *r.get("joint") == JsVal::Undef { r.get("on") } else { r.get("of") })]),
		_ => Ok(vec![]),
	}
}

/// `ridesOf(props, byId)`: the ride keys of the props, checked, as { rides } for the aux, or {} when there is none.
pub fn rides_of(props: &mut Obj<Prop>, by_id: &Obj<Char>) -> Res<JsVal> {
	let mut rides = Vec::new();
	for (_, p) in props.0.iter_mut() {
		check_rides(p, by_id)?;
		let id = p.id.clone().map(JsVal::Str).unwrap_or(JsVal::Undef);
		let keys = p.keys.clone().unwrap_or_default();
		for (n, k) in keys.iter().enumerate() {
			if k.verb.as_deref() != Some("ride") {
				continue;
			}
			let kf = k.f.unwrap_or(f64::NAN);
			let mut e = obj(vec![("prop", id.clone()), ("f", k.f.map(JsVal::Num).unwrap_or(JsVal::Undef))]);
			if k.joint.is_none() {
				obj_set(&mut e, "on", k.on.clone().map(JsVal::Str).unwrap_or(JsVal::Undef));
			} else {
				obj_set(&mut e, "joint", k.joint.clone().map(JsVal::Str).unwrap_or(JsVal::Undef));
				obj_set(&mut e, "of", k.of.clone().map(JsVal::Str).unwrap_or(JsVal::Undef));
			}
			obj_set(&mut e, "at", JsVal::Bool(k.at.is_some()));
			obj_set(&mut e, "over", JsVal::Null);
			obj_set(&mut e, "cut", JsVal::Null);
			let next = keys.iter().find(|x| x.f.is_some_and(|y| y > kf)).and_then(|x| x.f);
			let prev = keys.iter().rev().find(|x| x.f.is_some_and(|y| y < kf)).and_then(|x| x.f);
			obj_set(&mut e, "next", next.map(JsVal::Num).unwrap_or(JsVal::Null));
			obj_set(&mut e, "prev", prev.map(JsVal::Num).unwrap_or(JsVal::Null));
			obj_set(&mut e, "began", JsVal::Null);
			obj_set(&mut e, "off", JsVal::Null);
			obj_set(&mut e, "rel", JsVal::Null);
			let last = keys.iter().rposition(|x| x.f == k.f).unwrap();
			obj_set(&mut e, "hidden", if last == n { JsVal::Null } else { keys[last].verb.clone().map(JsVal::Str).unwrap_or(JsVal::Undef) });
			p.keys.as_mut().unwrap()[n].entry = Some(e.clone());
			rides.push(e);
		}
	}
	Ok(if rides.is_empty() { JsVal::object(Vec::new()) } else { obj(vec![("rides", JsVal::array(rides))]) })
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("carriersOf", |call: &mut Call| {
	let p: Prop = call.arg(0);
	call.done(carriers_of(&p))
	}),
	("jointFrame", |call: &mut Call| {
	let o: Char = call.arg(0);
	let j: f64 = call.arg(1);
	let f: f64 = call.arg(2);
	let final_: bool = call.arg(3);
	call.done(joint_frame(&o, j as usize, f, final_).map(|(c, q)| frame_js(c, q)))
	}),
	("moveRiders", |call: &mut Call| {
	let mut props = super::line_point::props_in(&call.args[0]);
	let f: f64 = call.arg(1);
	let by_id: Obj<Char> = call.arg(2);
	let final_: bool = call.arg(3);
	let result_ = move_riders(&mut props, f, &by_id, final_);
	call.put(0, &props);
	call.done(result_)
	}),
	("propKey", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let f: f64 = call.arg(1);
	let result_ = prop_key_in(&mut p, f);
	call.put(0, &p);
	let keys = p.keys.clone().unwrap_or_default();
	call.done(result_.map(|(i, nulled)| match i {
		Some(i) => keys[i].to_js(),
		None if nulled => JsVal::Null,
		None => JsVal::Undef,
	}))
	}),
	("ridesOf", |call: &mut Call| {
	let mut props = super::line_point::props_in(&call.args[0]);
	let by_id: Obj<Char> = call.arg(1);
	let result_ = rides_of(&mut props, &by_id);
	call.put(0, &props);
	call.done(result_)
	}),
	]
}
