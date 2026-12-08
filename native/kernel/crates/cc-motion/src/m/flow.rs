//! engine-simple/flow.js (131 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion flow` against the module's traces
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

// ---- numbers or same-length arrays, as flow.js's helpers take them ----
fn map2(a: &JsVal, b: &JsVal, f: impl Fn(f64, f64) -> f64) -> JsVal {
	if jsv::is_num(a) {
		jsv::n(f(jsv::num(a), jsv::num(b)))
	} else {
		jsv::arr(jsv::items(a).iter().enumerate().map(|(k, v)| jsv::n(f(jsv::num(v), jsv::num(&jsv::at(b, k))))).collect())
	}
}
fn minus(a: &JsVal, b: &JsVal) -> JsVal {
	map2(a, b, |x, y| x - y)
}
fn plus(a: &JsVal, b: &JsVal) -> JsVal {
	map2(a, b, |x, y| x + y)
}
/// Math.hypot(...v) of a number or an array.
fn hyp(v: &JsVal) -> f64 {
	if jsv::is_num(v) {
		hypot(&[jsv::num(v)])
	} else {
		hypot(&jsv::f64s(v))
	}
}

/// `flowAdd(m0, m1, u, T, mj = 0)` with m0 a number (NaN: none).
pub fn flow_add(m0: f64, m1: &JsVal, u: f64, t: f64, mj: f64) -> Res<JsVal> {
	flow_add_js(&if m0.is_nan() { JsVal::Undef } else { jsv::n(m0) }, m1, u, t, mj)
}

/// `flowAdd(m0, m1, u, T, mj = 0)`: the part of a blend at u over T frames that the start and end speeds add (null: none).
pub fn flow_add_js(m0: &JsVal, m1: &JsVal, u: f64, t: f64, mj: f64) -> Res<JsVal> {
	if !jsv::truthy(m0) && !jsv::truthy(m1) {
		return Ok(JsVal::Null);
	}
	let u = clamp01(u);
	let u3 = pow(u, 3.0);
	let c0 = u3 - 2.0 * u * u + u;
	let c1 = u3 - u * u;
	let a = t * (c0 + mj * (u - u3 * (6.0 - u * (8.0 - 3.0 * u)) - c0));
	let b = t * (c1 + mj * (-u3 * (4.0 - u * (7.0 - 3.0 * u)) - c1));
	let at0 = |m: &JsVal, k: i64| if k < 0 { jsv::num(m) } else { jsv::num(&jsv::get(m, &k.to_string())) };
	let at = |k: i64| a * (if jsv::truthy(m0) { at0(m0, k) } else { 0.0 }) + b * (if jsv::truthy(m1) { at0(m1, k) } else { 0.0 });
	let first = jsv::or(m0, m1);
	if jsv::is_num(first) {
		return Ok(jsv::n(at(-1)));
	}
	Ok(jsv::arr((0..jsv::len(first)).map(|k| jsv::n(at(k as i64))).collect()))
}

const MOST: f64 = 15.0 / 7.0;
fn most_of(mj: f64) -> f64 {
	if mj > 0.0 {
		MOST
	} else {
		3.0
	}
}
fn pass_speed(a: &JsVal, b: &JsVal, c: &JsVal, t0: f64, t1: f64, most: f64) -> JsVal {
	let one = |x: f64, y: f64, z: f64| {
		let d0 = (y - x) / t0;
		let d1 = (z - y) / t1;
		if d0 * d1 <= 0.0 {
			return 0.0;
		}
		let m = (t1 * d0 + t0 * d1) / (t0 + t1);
		sign(m) * min_of(&[m.abs(), most * d0.abs(), most * d1.abs()])
	};
	if jsv::is_num(b) {
		jsv::n(one(jsv::num(a), jsv::num(b), jsv::num(c)))
	} else {
		jsv::arr(jsv::items(b).iter().enumerate().map(|(k, v)| jsv::n(one(jsv::num(&jsv::at(a, k)), jsv::num(v), jsv::num(&jsv::at(c, k))))).collect())
	}
}

const JOIN: f64 = 3.0;
const JOINED: [&str; 8] = ["L", "R", "lean", "twist", "hipTurn", "bow", "hip", "tilt"];
const ALONG: [&str; 2] = ["look", "aim"];
fn joins(list: &[JsVal], i: i64) -> bool {
	if i < 0 {
		return false;
	}
	let Some(k) = list.get(i as usize) else { return false };
	let n = list.get(i as usize + 1).cloned().unwrap_or(JsVal::Undef);
	let to = k.get("to");
	jsv::truthy(k)
		&& !jsv::truthy(k.get("eased"))
		&& jsv::num(k.get("over")) > 0.0
		&& !jsv::truthy(k.get("fast"))
		&& !jsv::truthy(k.get("auto"))
		&& !jsv::truthy(k.get("pair"))
		&& (jsv::is_num(to) || jsv::is_arr(to))
		&& !(jsv::truthy(n.get("auto")) && jsv::num(n.get("f")) == jsv::num(k.get("f")) + jsv::num(k.get("over")))
}

/// `joinKeys(keys, marks = [])`: short gaps between the keys of a field closed (keys changed in place) -> the joins.
pub fn join_keys(keys: &mut JsVal, marks: &Vec<f64>) -> Res<JsVal> {
	struct Entry {
		field: String,
		i: usize,
		end: f64,
		g: f64,
	}
	struct Act {
		act: JsVal,
		flow: Vec<Entry>,
		along: Vec<Entry>,
		no: bool,
	}
	let mut acts: Vec<Act> = Vec::new();
	let fields: Vec<&str> = JOINED.iter().chain(ALONG.iter()).copied().chain(["elbowL", "elbowR", "footL", "footR"]).collect();
	for field in fields {
		let list = jsv::items(&keys.get(field).clone());
		for (i, b) in list.iter().enumerate() {
			let act = b.get("act");
			if act.is_nullish() {
				continue;
			}
			let a = if i > 0 { list.get(i - 1) } else { None };
			let end = a.map(|a| jsv::num(a.get("f")) + jsv::num(a.get("over"))).unwrap_or(f64::NEG_INFINITY);
			let flow = JOINED.contains(&field);
			let g = jsv::num(b.get("f")) - end;
			let ok = if flow { a.is_some_and(|a| jsv::truthy(a)) && g > 0.0 && g <= min(JOIN, jsv::num(b.get("over")) / 3.0) && joins(&list, i as i64 - 1) && joins(&list, i as i64) } else { ALONG.contains(&field) && jsv::num(b.get("over")) > 0.0 };
			let idx = match acts.iter().position(|e| jsv::same(&e.act, act) || (jsv::num(&e.act).is_nan() && jsv::num(act).is_nan() && jsv::is_num(act))) {
				Some(x) => x,
				None => {
					acts.push(Act { act: act.clone(), flow: vec![], along: vec![], no: false });
					acts.len() - 1
				}
			};
			let e = &mut acts[idx];
			if !ok {
				e.no = true;
			} else {
				let entry = Entry { field: field.to_string(), i, end, g };
				if flow {
					e.flow.push(entry)
				} else {
					e.along.push(entry)
				}
			}
		}
	}
	let mut out = Vec::new();
	let key_f = |keys: &JsVal, e: &Entry| jsv::num(&jsv::at(keys.get(&e.field), e.i).get("f").clone());
	for e in &acts {
		if e.no || e.flow.is_empty() {
			continue;
		}
		let g = e.flow[0].g;
		if !e.flow.iter().all(|x| x.g == g) || !e.along.iter().all(|x| x.end <= key_f(keys, x) - g) {
			continue;
		}
		let (end0, f0) = (e.flow[0].end, key_f(keys, &e.flow[0]));
		if marks.iter().any(|m| *m > end0 && *m <= f0) {
			continue;
		}
		for (x, to) in e.flow.iter().map(|x| (x, x.end)).chain(e.along.iter().map(|x| (x, end0))) {
			let b = jsv::item(jsv::field(keys, &x.field), x.i);
			let f = b.get("f").clone();
			let over = jsv::num(b.get("over"));
			jsv::set(b, "said", f);
			jsv::set(b, "f", jsv::n(to));
			jsv::set(b, "over", jsv::n(over + g));
		}
		let said = jsv::at(keys.get(&e.flow[0].field), e.flow[0].i).get("said").clone();
		let names: Vec<JsVal> = e.flow.iter().chain(e.along.iter()).map(|x| jsv::s(&x.field)).collect();
		out.push(jsv::obj(vec![("f", said), ("gap", jsv::n(g)), ("fields", jsv::arr(names))]));
	}
	Ok(jsv::arr(out))
}

fn flows(a: &JsVal, b: &JsVal) -> bool {
	jsv::truthy(a)
		&& jsv::truthy(b)
		&& a.get("ease").str() == Some("inout")
		&& b.get("ease").str() == Some("inout")
		&& jsv::num(a.get("over")) > 0.0
		&& jsv::num(b.get("over")) > 0.0
		&& jsv::num(b.get("f")) == jsv::num(a.get("f")) + jsv::num(a.get("over"))
}
fn toward(m: &JsVal, a: &JsVal, b: &JsVal, t: f64, most: f64) -> JsVal {
	let one = |v: f64, x: f64, y: f64| if v * (y - x) > 0.0 { sign(v) * min(v.abs(), most * (y - x).abs() / t) } else { 0.0 };
	if jsv::is_num(m) {
		jsv::n(one(jsv::num(m), jsv::num(a), jsv::num(b)))
	} else {
		jsv::arr(jsv::items(m).iter().enumerate().map(|(k, v)| jsv::n(one(jsv::num(v), jsv::num(&jsv::at(a, k)), jsv::num(&jsv::at(b, k))))).collect())
	}
}
fn index_of(list: &JsVal, k: &JsVal) -> Option<usize> {
	jsv::items(list).iter().position(|x| x == k)
}

/// `startScalar(list, k, f, last, before, zero, mj = 1)` with k one of list's keys (changed in the list).
pub fn start_scalar(list: &mut JsVal, k: &Key, f: f64, last: f64, before: f64, zero: &JsVal, mj: f64) -> Res<()> {
	let i = index_of(list, &k.to_js()).unwrap_or(usize::MAX);
	let opt = |x: f64| if x.is_nan() { JsVal::Undef } else { jsv::n(x) };
	start_scalar_js(list, i, f, &opt(last), &opt(before), zero, mj)
}

/// startScalar on key i of list: k.from, and its start and end speeds k.m0, k.m1.
pub fn start_scalar_js(list: &mut JsVal, i: usize, f: f64, last: &JsVal, before: &JsVal, zero: &JsVal, mj: f64) -> Res<()> {
	let items = jsv::items(list);
	let k = items.get(i).cloned().unwrap_or(JsVal::Undef);
	let prev = if i > 0 && i != usize::MAX { items.get(i - 1).cloned().unwrap_or(JsVal::Undef) } else { JsVal::Undef };
	let next = items.get(i.wrapping_add(1)).cloned().unwrap_or(JsVal::Undef);
	let done = jsv::truthy(&prev) && f - jsv::num(prev.get("f")) >= jsv::num(prev.get("over"));
	let most = most_of(mj);
	let mut k = k;
	let from = if done { prev.get("to").clone() } else { jsv::or(last, zero).clone() };
	jsv::set(&mut k, "from", from);
	if done && flows(&prev, &k) {
		jsv::set(&mut k, "m0", prev.get("m1").clone());
	} else if jsv::truthy(&prev) && !done && k.get("ease").str() == Some("inout") && jsv::num(k.get("over")) > 0.0 && *last != JsVal::Undef && *before != JsVal::Undef {
		let d = minus(last, before);
		let from = plus(last, &d);
		jsv::set(&mut k, "from", from.clone());
		let m0 = toward(&d, &from, k.get("to"), jsv::num(k.get("over")), most);
		jsv::set(&mut k, "m0", m0);
	}
	if flows(&k, &next) {
		let m1 = pass_speed(k.get("from"), k.get("to"), next.get("to"), jsv::num(k.get("over")), jsv::num(next.get("over")), most);
		jsv::set(&mut k, "m1", m1);
	}
	if i < items.len() {
		jsv::set_at(list, i, k);
	}
	Ok(())
}

fn at_most(m: &JsVal, most: f64) -> JsVal {
	let l = hyp(m);
	let top = max(0.0, most);
	if l > top {
		jsv::arr(jsv::items(m).iter().map(|v| jsv::n(jsv::num(v) * top / l)).collect())
	} else {
		m.clone()
	}
}
fn room(cap: f64, x: &JsVal, y: &JsVal, t: f64) -> f64 {
	cap - 1.5 * hyp(&minus(y, x)) / t
}

/// `startHand(list, k, prev, vel, cap, at, here, rest)` with k one of list's keys (changed in the list).
pub fn start_hand(list: &mut JsVal, k: &Key, prev: &JsVal, vel: V3, cap: f64, at: &mut Callback, here: &mut V3, rest: V3) -> Res<()> {
	let i = index_of(list, &k.to_js()).unwrap_or(usize::MAX);
	start_hand_js(list, i, prev, &jsv::v3(vel), cap, at, &jsv::v3(*here), rest)
}

/// startHand on key i of list: the speeds of a hand key as it starts (k.m0, k.m1), its start k.from and k.mj.
pub fn start_hand_js(list: &mut JsVal, i: usize, prev: &JsVal, vel: &JsVal, cap: f64, at: &mut Callback, here: &JsVal, rest: V3) -> Res<()> {
	let items = jsv::items(list);
	let mut k = items.get(i).cloned().unwrap_or(JsVal::Undef);
	let next = items.get(i.wrapping_add(1)).cloned().unwrap_or(JsVal::Undef);
	let pinned = |q: &JsVal| !jsv::truthy(q) || jsv::truthy(q.get("pair")) || q.get("to").str() == Some("keep") || q.get("to").str() == Some("rest");
	let to = if k.get("to").str() == Some("rest") { jsv::v3(rest) } else { at(&[k.clone()]) };
	let start = jsv::or(k.get("from"), here).clone();
	let go = if jsv::truthy(&to) && jsv::truthy(&start) { hyp(&minus(&to, &start)) } else { 0.0 };
	let over = jsv::num(k.get("over"));
	let mj = if jsv::truthy(k.get("fast")) { 1.0 } else { to_jerk(go / max(1.0, over), cap) };
	jsv::set(&mut k, "mj", jsv::n(mj));
	let put = |list: &mut JsVal, k: JsVal| {
		if i < items.len() {
			jsv::set_at(list, i, k);
		}
	};
	if pinned(&k) || !jsv::truthy(&start) {
		put(list, k);
		return Ok(());
	}
	if jsv::truthy(k.get("from")) && jsv::truthy(prev) && flows(prev, &k) {
		jsv::set(&mut k, "m0", prev.get("m1").clone());
	}
	let b = at(&[k.clone()]);
	if jsv::truthy(k.get("from")) && !jsv::truthy(prev) && i > 0 && jsv::truthy(vel) && k.get("ease").str() == Some("inout") && over > 0.0 && jsv::truthy(&b) {
		let m = if jsv::truthy(k.get("fast")) { vel.clone() } else { at_most(vel, cap) };
		let from = plus(k.get("from"), &m);
		jsv::set(&mut k, "from", from.clone());
		jsv::set(&mut k, "m0", toward(&m, &from, &b, over, MOST));
	}
	let c = if !pinned(&next) && flows(&k, &next) { at(&[next.clone()]) } else { JsVal::Null };
	let a = jsv::or(k.get("from"), here).clone();
	if jsv::truthy(&b) && jsv::truthy(&c) {
		let n_over = jsv::num(next.get("over"));
		let most = if jsv::truthy(next.get("fast")) { f64::INFINITY } else { min(room(cap, &a, &b, over), room(cap, &b, &c, n_over)) };
		jsv::set(&mut k, "m1", at_most(&pass_speed(&a, &b, &c, over, n_over, MOST), most));
	}
	put(list, k);
	Ok(())
}

/// `handsMoved(c)`: where c's hands are in its body frame (c.handAt) and how far they moved since the frame before (c.handVel).
pub fn hands_moved(c: &mut Char) -> Res<()> {
	let (Some(pb), Some(pose)) = (c.prev_b.as_ref(), c.pose.as_ref()) else { return jsv::fail("c.prevB or c.pose is undefined") };
	let yaw = pb.yaw.unwrap_or(f64::NAN);
	let p = jsv::vec3(pb.p.as_ref().unwrap_or(&JsVal::Undef));
	let pos = pose.pos.clone().unwrap_or(JsVal::Undef);
	let at: Vec<V3> = [J::LEFT_HAND, J::RIGHT_HAND].iter().map(|j| q_rotate(q_y(-yaw), sub(jsv::vec3(&jsv::at(&pos, *j)), p))).collect();
	c.hand_vel = Some(c.hand_at.as_ref().map(|was| at.iter().enumerate().map(|(i, x)| sub(*x, was.get(i).copied().unwrap_or([f64::NAN; 3]))).collect()));
	c.hand_at = Some(at);
	Ok(())
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("flowAdd", |call: &mut Call| {
	let m0 = call.args.first().cloned().unwrap_or_default();
	let mut m1: JsVal = call.arg(1);
	let mut u: f64 = call.arg(2);
	let mut t: f64 = call.arg(3);
	let mj: f64 = if call.args.get(4).is_none_or(|v| *v == JsVal::Undef) { 0.0 } else { call.arg(4) };
	let result_ = flow_add_js(&m0, &m1, u, t, mj);
	call.done(result_)
	}),
	("handsMoved", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let result_ = hands_moved(&mut c);
	call.put(0, &c);
	call.done(result_)
	}),
	("joinKeys", |call: &mut Call| {
	let mut keys: JsVal = call.arg(0);
	let mut marks: Vec<f64> = call.arg(1);
	let result_ = join_keys(&mut keys, &marks);
	call.put(0, &keys);
	call.done(result_)
	}),
	("startHand", |call: &mut Call| {
	let mut list: JsVal = call.arg(0);
	let k: JsVal = call.arg(1);
	let i = jsv::items(&list).iter().position(|x| *x == k).unwrap_or(usize::MAX);
	let mut prev: JsVal = call.arg(2);
	let vel: JsVal = call.arg(3);
	let mut cap: f64 = call.arg(4);
	let mut at = call.callback(5);
	let here: JsVal = call.arg(6);
	let mut rest: V3 = call.arg(7);
	let result_ = start_hand_js(&mut list, i, &prev, &vel, cap, &mut at, &here, rest);
	call.put(0, &list);
	call.done(result_)
	}),
	("startScalar", |call: &mut Call| {
	let mut list: JsVal = call.arg(0);
	let k: JsVal = call.arg(1);
	let i = jsv::items(&list).iter().position(|x| *x == k).unwrap_or(usize::MAX);
	let mut f: f64 = call.arg(2);
	let last: JsVal = call.arg(3);
	let before: JsVal = call.arg(4);
	let mut zero: JsVal = call.arg(5);
	let mj: f64 = if call.args.get(6).is_none_or(|v| *v == JsVal::Undef) { 1.0 } else { call.arg(6) };
	let result_ = start_scalar_js(&mut list, i, f, &last, &before, &zero, mj);
	call.put(0, &list);
	call.done(result_)
	}),
	]
}
