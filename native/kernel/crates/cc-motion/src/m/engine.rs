//! engine-simple/engine.js (437 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. buildClip is checked by the whole-engine oracle (tools/oracle), not by traces.
//!
//! The JS shares objects between its modules (a character in `chars` and `byId`, a key in its list and in a hand's
//! `tk`, a place key's target that place.js keeps its memo on). The port has no shared objects: the frame loop takes a
//! character out of `by_id` while it works on it (leaving a copy there for the functions that read the others), and
//! writes a changed key back into its list.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use std::cell::RefCell;

use crate::js::JsVal;
use crate::js::{FromJs, ToJs};
use crate::m::hand_touch::{Caller, TouchWorld};
use crate::m::line_point::Lines;
use crate::m::spec_layers::jsv;
use crate::m::spec_layers::jsv::Fns;
use crate::math::*;
use crate::rig::{j as J, rig};
use crate::state::*;
use crate::trace::{Adapter, Callback};
use crate::types::*;

const HAND: [usize; 2] = [J::LEFT_HAND, J::RIGHT_HAND];
const UPLEG: [usize; 2] = [J::LEFT_UP_LEG, J::RIGHT_UP_LEG];
const CLIP_SCHEMA: &str = "lowvis.clip.v1";
const CLIP_FPS: f64 = 24.0;

/// `buildClip(written, def)`: the whole build, { clip, aux } (carry.js carriedBuild, hand-hold.js planHolds and
/// line-memo.js keepSteps around buildOnce, as the JS nests them). The balance assist is on when the environment has
/// LOWVIS_BALANCE_ASSIST=1, as balance.js reads it.
pub fn build_clip(written: &Spec, def: &Def) -> Res<Built> {
	let def = crate::m::line::split_lines(def)?;
	crate::m::line_memo::keep_steps(|| {
		let ids: Vec<String> = jsv::items(&crate::m::spec_layers::body_carriers(written, &def)?).iter().filter_map(|x| x.str().map(|s| s.to_string())).collect();
		crate::m::carry::carried_build(&def, &mut |car| crate::m::hand_hold::plan_holds(&mut || build_once(written, &def, car)), &ids)
	})
}

// ---- small helpers ----

fn v3(v: &JsVal) -> V3 {
	jsv::vec3(v)
}
fn jv3(v: V3) -> JsVal {
	JsVal::from_v3(v)
}
fn num_or_nan(x: Option<f64>) -> f64 {
	x.unwrap_or(f64::NAN)
}
fn is_arr(v: &JsVal) -> bool {
	matches!(v, JsVal::Arr(_) | JsVal::Typed(..))
}
fn truthy(v: &JsVal) -> bool {
	jsv::truthy(v)
}
/// `a.map((x, i) => x + (b[i] - x) * t)` (mixV of any length; a typed array keeps its type).
fn mix_any(a: &JsVal, b: &JsVal, t: f64) -> JsVal {
	match a {
		JsVal::Typed(kind, x) => JsVal::Typed(kind.clone(), x.iter().enumerate().map(|(i, v)| v + (jsv::num(&jsv::at(b, i)) - v) * t).collect()),
		_ => jsv::arr(jsv::items(a).iter().enumerate().map(|(i, v)| {
			let x = jsv::num(v);
			jsv::n(x + (jsv::num(&jsv::at(b, i)) - x) * t)
		}).collect()),
	}
}
/// poseEase(name, a)(t): a name that names no curve is a TypeError in the JS (EASE[name] is not a function).
fn ease(name: Option<&str>, a: f64, t: f64) -> Res<f64> {
	match name.and_then(Ease::by_name) {
		Some(e) => Ok(pose_ease(e, a, t)),
		None => Err(Thrown::Other("poseEase(...) is not a function".into())),
	}
}
fn pos_of(pose: &Pose, j: usize) -> V3 {
	v3(&jsv::at(pose.pos.as_ref().unwrap_or(&JsVal::Undef), j))
}
fn quat_of(pose: &Pose, j: usize) -> Q {
	jsv::quat(&jsv::at(pose.quat.as_ref().unwrap_or(&JsVal::Undef), j))
}
fn bp(b: &Body) -> V3 {
	v3(b.p.as_ref().unwrap_or(&JsVal::Undef))
}
fn byaw(b: &Body) -> f64 {
	num_or_nan(b.yaw)
}
fn key_list<'a>(c: &'a Char, name: &str) -> &'a [Key] {
	c.keys.as_ref().and_then(|k| k.get(name)).map(|v| v.as_slice()).unwrap_or(&[])
}
fn key_list_mut<'a>(c: &'a mut Char, name: &str) -> &'a mut Vec<Key> {
	let keys = c.keys.get_or_insert_with(Obj::new);
	if !keys.has(name) {
		keys.set(name, Vec::new());
	}
	keys.get_mut(name).unwrap()
}
/// `list.findLast(k => k.f <= f)`: its index.
fn active(list: &[Key], f: f64) -> Option<usize> {
	list.iter().rposition(|k| k.f.is_some_and(|x| x <= f))
}
fn active_js(list: &JsVal, f: f64) -> Option<usize> {
	jsv::items(list).iter().rposition(|k| jsv::num(k.get("f")) <= f)
}
/// `k.over > 0 ? (f - k.f) / k.over : 1`.
fn prog(k: &Key, f: f64) -> f64 {
	let over = num_or_nan(k.over);
	if over > 0.0 {
		(f - num_or_nan(k.f)) / over
	} else {
		1.0
	}
}
fn prog_js(k: &JsVal, f: f64) -> f64 {
	let over = jsv::num(k.get("over"));
	if over > 0.0 {
		(f - jsv::num(k.get("f"))) / over
	} else {
		1.0
	}
}
/// The key before index i, if its blend has ended by frame f.
fn ended(list: &[Key], i: usize, f: f64) -> Option<usize> {
	if i == 0 {
		return None;
	}
	let prev = &list[i - 1];
	(f - num_or_nan(prev.f) >= num_or_nan(prev.over)).then_some(i - 1)
}
fn ended_js(list: &JsVal, k: &JsVal, f: f64) -> JsVal {
	let items = jsv::items(list);
	let i = items.iter().position(|x| x == k).map(|i| i as i64).unwrap_or(-1);
	if i < 1 {
		return JsVal::Null;
	}
	let prev = &items[(i - 1) as usize];
	if f - jsv::num(prev.get("f")) >= jsv::num(prev.get("over")) {
		prev.clone()
	} else {
		JsVal::Null
	}
}
fn kmore<'a>(k: &'a Key, name: &str) -> &'a JsVal {
	crate::m::line_point::more_get(&k.more, name)
}
fn hmore<'a>(h: &'a HandU, name: &str) -> &'a JsVal {
	crate::m::line_point::more_get(&h.more, name)
}
fn hset(h: &mut HandU, name: &str, v: JsVal) {
	crate::m::line_point::more_set(&mut h.more, name, v)
}
fn pmore<'a>(p: &'a Prop, name: &str) -> &'a JsVal {
	crate::m::line_point::more_get(&p.more, name)
}
fn pset(p: &mut Prop, name: &str, v: JsVal) {
	crate::m::line_point::more_set(&mut p.more, name, v)
}
fn cmore<'a>(c: &'a Char, name: &str) -> &'a JsVal {
	crate::m::line_point::more_get(&c.more, name)
}
fn cset(c: &mut Char, name: &str, v: JsVal) {
	crate::m::line_point::more_set(&mut c.more, name, v)
}
/// A JS key's `from` as the struct holds it: None = undefined.
fn from_undefined(k: &Key) -> bool {
	matches!(k.from, None | Some(JsVal::Undef))
}
fn s_of(c: &Char) -> f64 {
	num_or_nan(c.s)
}
fn tilt(c: &Char) -> JsVal {
	c.tilt.clone().unwrap_or(JsVal::Null)
}

/// The world of one build: what engine.js's closures read.
struct W<'d> {
	def: &'d Def,
	spec: JsVal,
	ff: f64,
	props: Obj<Prop>,
	lines: Option<Lines>,
	by_id: Obj<Char>,
	aux: Aux,
	hollow: Vec<String>,
	/// per prop (by its index in props): the static props over 0.3 m (fly's walls)
	walls: Vec<usize>,
	/// place.js keeps its memo (found, slope, kind, sent) on a place key's target object, which every caller of
	/// handTarget shares in the JS; the port's callers hold copies, so the memo is kept here by character, hand and target
	place_mem: RefCell<std::collections::HashMap<String, Vec<(String, JsVal)>>>,
}

/// `inside(p, x, z)`: the floor point is within the prop's box seen from above.
fn inside(p: &Prop, x: f64, z: f64) -> bool {
	let c = num3(p.c);
	let l = crate::m::prop_frame::to_own(p, x - c[0], z - c[2]).unwrap_or_default();
	let size = v3(p.size.as_ref().unwrap_or(&JsVal::Undef));
	l.len() == 2 && l[0].abs() <= size[0] / 2.0 && l[1].abs() <= size[2] / 2.0
}
fn num3(v: Option<V3>) -> V3 {
	v.unwrap_or([f64::NAN; 3])
}
fn size_of(p: &Prop) -> V3 {
	v3(p.size.as_ref().unwrap_or(&JsVal::Undef))
}
/// `ground(x, z, step = 0.3)`: the highest top under the point of a static prop no higher than step, else 0.
fn ground(props: &Obj<Prop>, x: f64, z: f64, step: f64) -> f64 {
	let mut tops = vec![0.0];
	for p in props.values() {
		if p.moves == Some(true) {
			continue;
		}
		let c = num3(p.c);
		let top = c[1] + size_of(p)[1] / 2.0;
		if top <= step && inside(p, x, z) {
			tops.push(top);
		}
	}
	max_of(&tops)
}

/// `handLine(pose)`: the middle of the hands and the heading of the line between them.
fn hand_line(pose: &JsVal) -> (V3, f64) {
	let pos = pose.get("pos");
	let l = v3(&jsv::at(pos, HAND[0]));
	let r = v3(&jsv::at(pos, HAND[1]));
	(mix_v(l, r, 0.5), atan2(l[0] - r[0], l[2] - r[2]))
}

/// `handTarget(c, i, to, f)`: the world point of a hand target (a place key's target keeps place.js's memo on `to`).
fn hand_target(w: &W, c: &mut Char, i: usize, to: &mut JsVal, f: f64) -> Res<V3> {
	let fi = f as usize;
	let b = c.body.as_ref().and_then(|b| b.get(fi)).cloned().unwrap_or_default();
	let s = if i != 0 { -1.0 } else { 1.0 };
	let k = s_of(c);
	if truthy(to.get("joint")) {
		return if truthy(to.get("of")) { crate::m::share::other_point(&w.by_id, to, f, false) } else { crate::m::own_body::own_point(c, to, f) };
	}
	if truthy(to.get("on")) {
		return crate::m::share::on_point(&w.props, w.lines.as_ref(), to, false);
	}
	if is_arr(to) {
		return Ok(add(bp(&b), q_rotate(q_y(byaw(&b)), v3(to))));
	}
	if truthy(to.get("world")) {
		return Ok(v3(to.get("world")));
	}
	let prop_of = |id: &JsVal| -> Res<&Prop> { id.str().and_then(|x| w.props.get(x)).ok_or_else(|| Thrown::Other("Cannot read properties of undefined (reading 'c')".into())) };
	if truthy(to.get("face")) {
		let p = prop_of(to.get("prop"))?;
		let pc = num3(p.c);
		let bpp = bp(&b);
		let d = crate::m::prop_frame::to_own(p, bpp[0] - pc[0], bpp[2] - pc[2])?;
		let along_x = d[0].abs() > d[1].abs();
		let dx = if along_x { sign(d[0]) } else { 0.0 };
		let dz = if along_x { 0.0 } else { sign(d[1]) };
		let size = size_of(p);
		let out = (if along_x { size[0] } else { size[2] }) / 2.0 + crate::m::prop_frame::PAD * k;
		let ww = to.get("w").num().unwrap_or(0.2 * k);
		let wv = crate::m::prop_frame::to_world(p, dx * out - dz * s * ww, dz * out + dx * s * ww)?;
		let y = if to.get("y").is_nullish() { pc[1] } else { jsv::num(to.get("y")) };
		return Ok([pc[0] + wv[0], y, pc[2] + wv[1]]);
	}
	if truthy(to.get("placing")) {
		let pid = to.get("prop").clone();
		let p = prop_of(&pid)?.clone();
		const MEMO: [&str; 4] = ["found", "slope", "kind", "sent"];
		let key = format!("{}/{}/{}", c.id.as_deref().unwrap_or(""), i, crate::js::to_json(&jsv::obj(vec![("at", to.get("at").clone()), ("prop", pid.clone()), ("end", to.get("end").clone())])).to_json());
		if let Some(m) = w.place_mem.borrow().get(&key) {
			for (k, v) in m {
				jsv::set(to, k, v.clone());
			}
		}
		let r = crate::m::place::place_target(&p, c, i as f64, to, &b, k, f)?;
		let kept: Vec<(String, JsVal)> = MEMO.iter().filter(|k| !matches!(to.get(k), JsVal::Undef)).map(|k| (k.to_string(), to.get(k).clone())).collect();
		w.place_mem.borrow_mut().insert(key, kept);
		if r {
			return Ok(v3(to.get("sent")));
		}
	}
	if truthy(to.get("at")) {
		let p = prop_of(to.get("prop"))?;
		return crate::m::prop_frame::grab(v3(to.get("at")), p, &b, s, k, &JsVal::Undef);
	}
	if truthy(to.get("prop")) {
		let p = prop_of(to.get("prop"))?;
		return crate::m::prop_frame::grab(num3(p.c), p, &b, s, k, &JsVal::Undef);
	}
	let oid = if to.get("meet").is_nullish() { to.get("chest") } else { to.get("meet") };
	let o = oid.str().and_then(|x| w.by_id.get(x)).ok_or_else(|| Thrown::Other("Cannot read properties of undefined (reading 'body')".into()))?;
	let ob = o.body.as_ref().and_then(|b| b.get(fi)).cloned().unwrap_or_default();
	let (bpp, obp) = (bp(&b), bp(&ob));
	let d = [obp[0] - bpp[0], obp[2] - bpp[2]];
	let l0 = hypot2(d[0], d[1]);
	let l = if l0 == 0.0 || l0.is_nan() { 1.0 } else { l0 };
	let (dx, dz) = (d[0] / l, d[1] / l);
	let os = s_of(o);
	if truthy(to.get("meet")) {
		let y = if to.get("y").is_nullish() { 1.1 * (k + os) / 2.0 } else { jsv::num(to.get("y")) };
		return Ok([(bpp[0] + obp[0]) / 2.0 - dx * 0.06 * k, y, (bpp[2] + obp[2]) / 2.0 - dz * 0.06 * k]);
	}
	let ch = match &o.pose_now {
		Some(p) => pos_of(p, J::SPINE2),
		None => {
			let r = crate::m::size::solve_sized(&ob, &mut Upper::default(), os)?;
			v3(&jsv::at(r.get("pos"), J::SPINE2))
		}
	};
	Ok([ch[0] - dx * 0.15 * os + dz * s * 0.1 * os, ch[1] + 0.03 * os, ch[2] - dz * 0.15 * os - dx * s * 0.1 * os])
}

/// `target(c, i, to, f)`: a hand target in the space the pose is solved in.
fn target(w: &W, c: &mut Char, i: usize, to: &mut JsVal, f: f64) -> Res<V3> {
	let own = is_arr(to) || (truthy(to.get("joint")) && !truthy(to.get("of")));
	let p = hand_target(w, c, i, to, f)?;
	if own {
		Ok(p)
	} else {
		crate::m::hand_touch::to_body(&tilt(c), p)
	}
}

/// `rawOf(c, i, to, f, final)`: a target's point; final: as its thing ended the frame.
fn raw_of(w: &W, c: &mut Char, i: usize, to: &JsVal, f: f64, final_: bool) -> Res<V3> {
	if final_ && !is_arr(to) && to.get("on").str().is_some_and(|x| w.props.has(x)) {
		return crate::m::share::on_point(&w.props, w.lines.as_ref(), to, true);
	}
	if final_ && !is_arr(to) && truthy(to.get("of")) {
		return crate::m::share::other_point(&w.by_id, to, f, true);
	}
	let mut t = to.clone();
	hand_target(w, c, i, &mut t, f)
}

/// A rawOf callback over a copy of c: args (c id, i, to, f, final) -> the point.
fn raw_cb<'a>(w: &'a W, cs: &'a RefCell<Char>) -> impl FnMut(&[JsVal]) -> JsVal + 'a {
	move |a: &[JsVal]| {
		let g = |i: usize| a.get(i).cloned().unwrap_or(JsVal::Undef);
		let i = if jsv::num(&g(1)) == 0.0 { 0 } else { 1 };
		match raw_of(w, &mut cs.borrow_mut(), i, &g(2), jsv::num(&g(3)), truthy(&g(4))) {
			Ok(p) => jv3(p),
			Err(_) => jv3([f64::NAN; 3]),
		}
	}
}

/// The functions a touch's env carries (toBody, inv) and a touch's shapes, as hand-touch.js calls them.
fn touch_caller<'a>(w: &'a W, cs: &'a Char) -> impl FnMut(&JsVal, &[JsVal]) -> Res<JsVal> + 'a {
	move |fv: &JsVal, args: &[JsVal]| -> Res<JsVal> {
		match fv {
			JsVal::Fn(name, _) if name == "toBody" => Ok(jv3(crate::m::hand_touch::to_body(&tilt(cs), v3(&args.first().cloned().unwrap_or(JsVal::Undef)))?)),
			JsVal::Fn(name, _) if name == "inv" => Ok(tilt(cs).get("inv").clone()),
			JsVal::Fn(name, _) if name.starts_with(crate::m::hand_touch::SHAPES) => {
				let desc = crate::js::parse(&name[crate::m::hand_touch::SHAPES.len()..]).map_err(Thrown::Other)?;
				let fin = args.first().map(truthy).unwrap_or(false);
				let fr = args.get(1).and_then(|x| x.num()).unwrap_or(f64::NAN);
				let fig = w.def.figure.as_ref().map(|x| JsVal::Str(x.clone())).unwrap_or(JsVal::Undef);
				let tw = TouchWorld { props: &w.props, by_id: &w.by_id, figure: &fig };
				let env = touch_env();
				let mut inner = touch_caller(w, cs);
				crate::m::hand_touch::eval_shapes(&desc, cs, &tw, &env, fin, fr, &mut inner)
			}
			_ => Ok(JsVal::Undef),
		}
	}
}
fn touch_env() -> JsVal {
	jsv::obj(vec![("toBody", JsVal::Fn("toBody".into(), None)), ("inv", JsVal::Fn("inv".into(), None))])
}

/// `scalar(c, name, f, zero)`: a blended field of the upper layer on frame f (c.cur[name] set).
fn scalar(c: &mut Char, name: &str, f: f64, zero: &JsVal) -> Res<JsVal> {
	let list = key_list(c, name);
	let Some(ki) = active(list, f) else { return Ok(zero.clone()) };
	let mj = if name == "tilt" { 0.0 } else { 1.0 };
	if from_undefined(&list[ki]) {
		let mut lj = key_list(c, name).to_vec().to_js();
		let last = c.last.as_ref().map(|l| l.get(name).clone()).unwrap_or(JsVal::Undef);
		let before = c.last2.as_ref().map(|l| l.get(name).clone()).unwrap_or(JsVal::Undef);
		crate::m::flow::start_scalar_js(&mut lj, ki, f, &last, &before, zero, mj)?;
		*key_list_mut(c, name) = FromJs::from_js(&lj);
	}
	let k = key_list(c, name)[ki].clone();
	let p = prog(&k, f);
	let w = ease(k.ease.as_deref(), mj, p)?;
	let on = if num_or_nan(k.over) > 0.0 { crate::m::flow::flow_add_js(&k.m0.to_js(), &k.m1.to_js(), p, num_or_nan(k.over), mj)? } else { JsVal::Bool(false) };
	let from = k.from.clone().unwrap_or(JsVal::Undef);
	let to = k.to.clone().unwrap_or(JsVal::Undef);
	let arr = is_arr(zero);
	let v = if arr { mix_any(&from, &to, w) } else { jsv::n(mix(jsv::num(&from), jsv::num(&to), w)) };
	let r = if !truthy(&on) {
		v
	} else if arr {
		jsv::arr(jsv::items(&v).iter().enumerate().map(|(n, x)| jsv::n(jsv::num(x) + jsv::num(&jsv::at(&on, n)))).collect())
	} else {
		jsv::n(jsv::num(&v) + jsv::num(&on))
	};
	let cur = c.cur.get_or_insert_with(|| jsv::obj(vec![]));
	jsv::set(cur, name, r.clone());
	Ok(r)
}

/// `tiltOf(c, f)`: null for an upright figure, else { q, inv, pivot, shift }.
fn tilt_of(c: &mut Char, f: f64) -> Res<JsVal> {
	let list = key_list(c, "tilt");
	let Some(ki) = active(list, f) else { return Ok(JsVal::Null) };
	let about = list[ki].about.clone().unwrap_or(JsVal::Undef);
	let t = jsv::f64s(&scalar(c, "tilt", f, &jsv::nums(&[0.0; 5]))?);
	if t.iter().all(|v| v.abs() < 1e-9) {
		return Ok(JsVal::Null);
	}
	let b = c.body.as_ref().and_then(|b| b.get(f as usize)).cloned().unwrap_or_default();
	let yaw_q = q_y(byaw(&b));
	let ft = b.feet.clone().unwrap_or_default();
	let pivot = if is_arr(&about) {
		v3(&about)
	} else if about.str() == Some("feet") {
		let a0 = v3(ft[0].a.as_ref().unwrap_or(&JsVal::Undef));
		let a1 = v3(ft[1].a.as_ref().unwrap_or(&JsVal::Undef));
		[(a0[0] + a1[0]) / 2.0, min(ft[0].floor.unwrap_or(0.0), ft[1].floor.unwrap_or(0.0)), (a0[2] + a1[2]) / 2.0]
	} else {
		add(bp(&b), q_rotate(yaw_q, v3(&scalar(c, "hip", f, &jsv::nums(&[0.0; 3]))?)))
	};
	let g = |i: usize| t.get(i).copied().unwrap_or(f64::NAN);
	let q = q_mul(q_mul(yaw_q, q_mul(q_x(g(0)), q_axis_angle([0.0, 0.0, 1.0], -g(1)))), q_conj(yaw_q));
	Ok(jsv::obj(vec![("q", JsVal::from_q4(q)), ("inv", JsVal::from_q4(q_conj(q))), ("pivot", jv3(pivot)), ("shift", jsv::nums(&[g(2), g(3), g(4)]))]))
}

/// `tilted(T, pose)`: the solved pose turned about T's pivot and moved.
fn tilted(t: &JsVal, pose: &Pose) -> Pose {
	if !truthy(t) {
		return pose.clone();
	}
	let q = jsv::quat(t.get("q"));
	let pivot = v3(t.get("pivot"));
	let shift = v3(t.get("shift"));
	let mut out = pose.clone();
	out.pos = Some(jsv::arr(jsv::items(pose.pos.as_ref().unwrap_or(&JsVal::Undef)).iter().map(|p| jv3(add(add(pivot, q_rotate(q, sub(v3(p), pivot))), shift))).collect()));
	out.quat = Some(jsv::arr(jsv::items(pose.quat.as_ref().unwrap_or(&JsVal::Undef)).iter().map(|x| JsVal::from_q4(q_mul(q, jsv::quat(x)))).collect()));
	out
}

/// The frame loop's helpers for own-body.js (active, ended, prog, target) over a copy of c.
fn helper_fns<'a>(w: &'a W, cs: &'a RefCell<Char>, f: f64) -> Fns<'a> {
	Fns::new()
		.with("active", Box::new(|a: &[JsVal]| {
			let list = a.first().cloned().unwrap_or(JsVal::Undef);
			let f = jsv::num(&a.get(1).cloned().unwrap_or(JsVal::Undef));
			active_js(&list, f).map(|i| jsv::at(&list, i)).unwrap_or(JsVal::Undef)
		}))
		.with("ended", Box::new(|a: &[JsVal]| {
			let g = |i: usize| a.get(i).cloned().unwrap_or(JsVal::Undef);
			ended_js(&g(0), &g(1), jsv::num(&g(2)))
		}))
		.with("prog", Box::new(|a: &[JsVal]| jsv::n(prog_js(&a.first().cloned().unwrap_or(JsVal::Undef), jsv::num(&a.get(1).cloned().unwrap_or(JsVal::Undef))))))
		.with("target", Box::new(move |a: &[JsVal]| {
			let g = |i: usize| a.get(i).cloned().unwrap_or(JsVal::Undef);
			let i = if jsv::num(&g(1)) == 0.0 { 0 } else { 1 };
			let mut to = g(2);
			match target(w, &mut cs.borrow_mut(), i, &mut to, jsv::num(&g(3))) {
				Ok(p) => jv3(p),
				Err(_) => jv3([f64::NAN; 3]),
			}
		}))
}

/// `upper(c, f, first)`: the upper layer's overrides of c on frame f.
fn upper(w: &mut W, c: &mut Char, f: f64, first: bool) -> Res<Upper> {
	let fi = f as usize;
	let b = c.body.as_ref().and_then(|b| b.get(fi)).cloned().unwrap_or_default();
	let mut u = Upper::default();
	u.lean = Some(jsv::num(&scalar(c, "lean", f, &jsv::n(0.0))?));
	u.twist = Some(jsv::num(&scalar(c, "twist", f, &jsv::n(0.0))?));
	u.hip_turn = Some(jsv::num(&scalar(c, "hipTurn", f, &jsv::n(0.0))?));
	u.bow = Some(jsv::num(&scalar(c, "bow", f, &jsv::n(0.0))?));
	u.hip = Some(v3(&scalar(c, "hip", f, &jsv::nums(&[0.0; 3]))?));
	u.hands = Some(Vec::new());
	u.assist = c.pose.as_ref().and_then(|p| p.assist.clone());
	u.knee = c.pose.as_ref().and_then(|p| p.knee.clone());
	u.no_assist = Some(w.def.assist == Some(false));
	let s = s_of(c);
	let byaw_ = byaw(&b);
	let bpp = bp(&b);
	let to_local = |p: V3, bb: &Body| q_rotate(q_y(-byaw(bb)), sub(p, bp(bb)));
	for (i, name) in ["L", "R"].iter().enumerate() {
		let ki = active(key_list(c, name), f);
		let mut h = HandU { from: Some(None), to: Some(None), w: Some(1.0), ..Default::default() };
		let mut up_to = 0.0;
		if let Some(ki) = ki {
			if from_undefined(&key_list(c, name)[ki]) {
				let list = key_list(c, name).to_vec();
				let prev_i = ended(&list, ki, f);
				let prev = prev_i.map(|j| list[j].clone());
				let here: Option<V3> = match (&c.pose, &c.prev_b) {
					(Some(p), Some(pb)) => Some(to_local(pos_of(p, HAND[i]), pb)),
					(Some(p), None) => Some(to_local(pos_of(p, HAND[i]), &Body::default())),
					_ => None,
				};
				let bh = b.hands.clone().unwrap_or_default();
				let hang = q_rotate(q_y(-byaw_), q_rotate(b.q.unwrap_or([f64::NAN; 4]), bh.get(i).copied().unwrap_or([f64::NAN; 3])));
				// at(q): a key's target in the body frame (null for rest)
				let at = |w: &W, c: &mut Char, q: &Key| -> Res<Option<V3>> {
					let to = q.to.clone().unwrap_or(JsVal::Undef);
					if to.str() == Some("rest") {
						return Ok(None);
					}
					if to.str() == Some("keep") {
						let place = q.place.clone().unwrap_or(JsVal::Undef);
						return if truthy(&place) {
							let mut pl = place;
							Ok(Some(to_local(target(w, c, i, &mut pl, f)?, &b)))
						} else {
							Ok(here)
						};
					}
					let mut t = to;
					Ok(Some(to_local(target(w, c, i, &mut t, f)?, &b)))
				};
				let spot_i = cmore(c, "spot").clone();
				let spot_i = c.spot.clone().unwrap_or(spot_i);
				let has_spot = truthy(&jsv::at(&spot_i, i));
				let local: Option<V3> = match &prev {
					Some(pk) => {
						if (truthy(kmore(pk, "moved")) || pk.touch.as_ref().is_some_and(truthy) || has_spot) && here.is_some() {
							here
						} else {
							at(w, c, pk)?
						}
					}
					None => here,
				};
				let mut k = list[ki].clone();
				let prev_js = prev.as_ref().map(|p| p.to_js()).unwrap_or(JsVal::Null);
				crate::m::load::lift_key(c, &mut k, &prev_js, &w.props, &mut w.aux)?;
				let rest_i = c.rest.as_ref().and_then(|r| r.get(i).copied()).unwrap_or(false);
				k.from = Some(if prev.is_none() && rest_i { JsVal::Null } else { local.map(jv3).unwrap_or(JsVal::Null) });
				if prev.is_some() && here.is_some() && has_spot {
					let pb = c.prev_b.clone().unwrap_or_default();
					k.from_at = Some(to_local(v3(&jsv::at(&spot_i, i)), &pb));
				}
				let td = c.touch_d.clone().unwrap_or(JsVal::Undef);
				let fd = jsv::at(&td, i);
				k.from_d = Some(if fd.is_nullish() { None } else { Some(jsv::quat(&fd)) });
				let keep = k.to.as_ref().and_then(|t| t.str()) == Some("keep");
				let tt = if keep { k.place.clone().unwrap_or(JsVal::Undef) } else { k.to.clone().unwrap_or(JsVal::Undef) };
				{
					let cs = RefCell::new(c.clone());
					let snap = c.clone();
					let tw_fig = w.def.figure.as_ref().map(|x| JsVal::Str(x.clone())).unwrap_or(JsVal::Undef);
					let tw = TouchWorld { props: &w.props, by_id: &w.by_id, figure: &tw_fig };
					let env = touch_env();
					let mut raw = |a: &[JsVal]| -> JsVal {
						let mut to = a.first().cloned().unwrap_or(JsVal::Undef);
						match hand_target(w, &mut cs.borrow_mut(), i, &mut to, f) {
							Ok(p) => jv3(p),
							Err(_) => jv3([f64::NAN; 3]),
						}
					};
					let mut call = touch_caller(w, &snap);
					k.touch = Some(crate::m::hand_touch::key_touch(c, i as f64, &k, &tt, f, &tw, &env, &mut raw, keep, &mut call)?);
				}
				if keep {
					let place = k.place.clone().unwrap_or(JsVal::Undef);
					let to: JsVal = if truthy(&place) {
						if k.touch.as_ref().is_some_and(truthy) {
							let mut pl = place.clone();
							let x = hand_target(w, c, i, &mut pl, f)?;
							let snap = c.clone();
							let mut call = touch_caller(w, &snap);
							let kp = crate::m::hand_touch::keep_place(c, i as f64, k.touch.as_ref().unwrap(), x, c.world.as_ref(), &mut call)?;
							jv3(to_local(crate::m::hand_touch::to_body(&tilt(c), kp)?, &b))
						} else {
							at(w, c, &k)?.map(jv3).unwrap_or(JsVal::Null)
						}
					} else {
						let v = if crate::m::held_swing::swung_before(c, i as f64, f)? > 0.0 { here } else { local };
						v.map(jv3).unwrap_or(JsVal::Null)
					};
					k.to = Some(if to.is_nullish() { jsv::s("rest") } else { to });
					k.kept_up = Some(c.up.as_ref().and_then(|u| u.get(i).copied()).unwrap_or(f64::NAN) > 0.5);
				}
				// startHand(list, k, prev, c.handVel?.[i], 0.12 * c.s, at, here ?? hang, add(U.hip, hang))
				let mut lj = {
					let l = key_list_mut(c, name);
					l[ki] = k.clone();
					l.to_vec().to_js()
				};
				let vel = match &c.hand_vel {
					Some(Some(v)) => v.get(i).map(|x| jv3(*x)).unwrap_or(JsVal::Undef),
					_ => JsVal::Undef,
				};
				{
					let cs = RefCell::new(c.clone());
					let mut at_cb = |a: &[JsVal]| -> JsVal {
						let q = Key::from_js(&a.first().cloned().unwrap_or(JsVal::Undef));
						match at(w, &mut cs.borrow_mut(), &q) {
							Ok(Some(p)) => jv3(p),
							Ok(None) => JsVal::Null,
							Err(_) => jv3([f64::NAN; 3]),
						}
					};
					let here_js = here.map(jv3).unwrap_or(jv3(hang));
					crate::m::flow::start_hand_js(&mut lj, ki, &prev_js, &vel, 0.12 * s, &mut at_cb, &here_js, add(u.hip.unwrap_or([f64::NAN; 3]), hang))?;
				}
				*key_list_mut(c, name) = FromJs::from_js(&lj);
			}
			let mut k = key_list(c, name)[ki].clone();
			let uu = {
				let mut pg = |a: &[JsVal]| jsv::n(prog_js(&a.first().cloned().unwrap_or(JsVal::Undef), jsv::num(&a.get(1).cloned().unwrap_or(JsVal::Undef))));
				crate::m::load::lift_u(&k, f, &mut pg)?
			};
			let mj = k.mj.unwrap_or(1.0);
			let wgt = ease(k.ease.as_deref(), mj, uu)?;
			let over = num_or_nan(k.over);
			let on = if over > 0.0 && uu < 1.0 { crate::m::flow::flow_add_js(&k.m0.to_js(), &k.m1.to_js(), uu, over, mj)? } else { JsVal::Bool(false) };
			let from = k.from.clone().unwrap_or(JsVal::Undef);
			h.from = Some(if truthy(&from) { Some(add(bpp, q_rotate(q_y(byaw_), v3(&from)))) } else { None });
			if !truthy(&from) && !from.is_nullish() {
				// a from that is a falsy non-null value (none in practice): kept as the JS would
				h.from = Some(None);
			}
			let rest_to = k.to.as_ref().and_then(|t| t.str()) == Some("rest");
			h.to = Some(if rest_to {
				None
			} else {
				let mut to = k.to.clone().unwrap_or(JsVal::Undef);
				let p = target(w, c, i, &mut to, f)?;
				if to != k.to.clone().unwrap_or(JsVal::Undef) {
					k.to = Some(to);
					key_list_mut(c, name)[ki] = k.clone();
				}
				Some(p)
			});
			h.w = Some(wgt);
			h.key = Some(k.said.unwrap_or(num_or_nan(k.f)));
			h.by = Some(k.by.or(k.said).unwrap_or(num_or_nan(k.f)));
			h.done = Some(uu >= 1.0);
			if k.said.is_some() && f < num_or_nan(k.f) + 1.0 && h.from.flatten().is_some() {
				let list = key_list(c, name);
				let e = ended(list, ki, f);
				let passed = e.map(|j| list[j].said.unwrap_or(num_or_nan(list[j].f)));
				hset(&mut h, "passed", passed.map(JsVal::Num).unwrap_or(JsVal::Undef));
			}
			if let Some(fa) = k.from_at {
				h.from_at = Some(add(bpp, q_rotate(q_y(byaw_), fa)));
			}
			h.tk = Some(k.to_js());
			{
				let cs = RefCell::new(c.clone());
				let snap = c.clone();
				let mut raw = raw_cb(w, &cs);
				let mut call = touch_caller(w, &snap);
				crate::m::hand_touch::hand_touch(c, i as f64, &k, &mut h, f, &mut raw, &mut call)?;
			}
			if k.auto == Some(true) && k.prop.as_ref().is_some_and(|p| !p.is_empty()) {
				let at0 = h.to.flatten();
				let pb = c.prev_b.clone();
				let pose_hands: Option<Vec<V3>> = c.pose.as_ref().map(|p| (0..2).map(|j| pos_of(p, HAND[j])).collect());
				let snap = RefCell::new(c.clone());
				let hto = h.to.flatten();
				let mut keep_of = |a: &[JsVal]| -> JsVal {
					let q = Key::from_js(&a.first().cloned().unwrap_or(JsVal::Undef));
					let j = if jsv::num(&a.get(1).cloned().unwrap_or(JsVal::Undef)) == 0.0 { 0 } else { 1 };
					let yawed = |p: V3, bb: &Body| q_rotate(q_y(-byaw(bb)), sub(p, bp(bb)));
					let to = q.to.clone().unwrap_or(JsVal::Undef);
					if is_arr(&to) {
						return to;
					}
					if q.place.as_ref().is_some_and(truthy) {
						let mut pl = q.place.clone().unwrap();
						return match target(w, &mut snap.borrow_mut(), j, &mut pl, f) {
							Ok(p) => jv3(yawed(p, &b)),
							Err(_) => jv3([f64::NAN; 3]),
						};
					}
					let p = pose_hands.as_ref().map(|h| h[j]).or(hto).unwrap_or([f64::NAN; 3]);
					jv3(yawed(p, pb.as_ref().unwrap_or(&b)))
				};
				crate::m::load::carry_near(c, i as f64, &mut k, f, &b, &mut h, &w.props, &mut keep_of, &u)?;
				let extra = match (h.to.flatten(), at0) {
					(Some(a), Some(z)) => Some(sub(a, z)),
					_ => None,
				};
				crate::m::load::lift_off(c, &mut k, f, &mut h, &u, extra, &w.props)?;
				key_list_mut(c, name)[ki] = k.clone();
			}
			if k.pair == Some(true) {
				h.line = Some(true);
			}
			let kto = k.to.clone().unwrap_or(JsVal::Undef);
			if truthy(kto.get("joint")) || truthy(kto.get("on")) {
				h.self_ = Some(kto.clone());
			}
			let shake = kmore(&k, "shake").clone();
			if truthy(&shake) {
				hset(&mut h, "offset", jv3([0.0, 0.035 * sin(2.0 * PI * jsv::num(&shake) * uu) * s, 0.0]));
			}
			let sw = crate::m::held_swing::held_swing(c, i as f64, &mut k, wgt, f, &b, &w.props)?;
			key_list_mut(c, name)[ki] = k.clone();
			if truthy(&sw) {
				hset(&mut h, "swing", sw.clone());
				let off = hmore(&h, "offset").clone();
				let nv = if truthy(&off) { jv3(add(v3(&off), v3(&sw))) } else { sw.clone() };
				hset(&mut h, "offset", nv);
			}
			if truthy(&on) {
				h.flow = Some(q_rotate(q_y(byaw_), v3(&on)));
			}
			if truthy(kto.get("chest")) || truthy(kto.get("face")) {
				up_to = wgt;
			}
			if k.kept_up == Some(true) {
				up_to = 1.0;
			}
			c.rest_next.get_or_insert_with(|| vec![true, true])[i] = rest_to && wgt >= 1.0;
			h.tk = Some(k.to_js());
		} else {
			c.rest_next.get_or_insert_with(|| vec![true, true])[i] = true;
		}
		let upv = c.up.get_or_insert_with(|| vec![0.0, 0.0]);
		if first {
			upv[i] += (up_to - upv[i]) * 0.3;
		}
		h.up = Some(upv[i]);
		let fast = ki.map(|j| key_list(c, name)[j].fast == Some(true)).unwrap_or(false);
		if let Some(pose) = c.pose.clone() {
			let swing = hmore(&h, "swing").clone();
			if !fast || (truthy(&swing) && h.done == Some(true)) {
				let pb = c.prev_b.clone().unwrap_or_default();
				let on = |p: V3| add(bpp, q_rotate(q_y(byaw_), q_rotate(q_y(-byaw(&pb)), sub(p, bp(&pb)))));
				h.prev = Some(on(pos_of(&pose, HAND[i])));
				if truthy(&swing) {
					let lead = pose.lead.clone().unwrap_or_default();
					hset(&mut h, "led", jv3(on(lead.get(i).copied().unwrap_or([f64::NAN; 3]))));
				}
			}
		}
		u.hands.as_mut().unwrap().push(h);
	}
	// Feet: a foot key replaces the body layer's foot until a "plant" key has blended back
	let mut feet: Vec<Option<FootU>> = Vec::new();
	for (i, name) in ["footL", "footR"].iter().enumerate() {
		let Some(ki) = active(key_list(c, name), f) else {
			feet.push(None);
			continue;
		};
		let bf = b.feet.as_ref().and_then(|x| x.get(i)).cloned().unwrap_or_default();
		let mut k = key_list(c, name)[ki].clone();
		let wgt = ease(k.ease.as_deref(), 1.0, prog(&k, f))?;
		let kto = k.to.clone().unwrap_or(JsVal::Undef);
		if kto.str() == Some("plant") && wgt >= 1.0 {
			feet.push(None);
			continue;
		}
		if from_undefined(&k) {
			let list = key_list(c, name);
			k.from = Some(if ki == 0 {
				jsv::s("plant")
			} else {
				match ended(list, ki, f).map(|j| list[j].to.clone().unwrap_or(JsVal::Undef)) {
					Some(t) if !t.is_nullish() => t,
					_ => {
						let fp = c.feet_prev.as_ref().and_then(|x| x.get(i)).cloned().unwrap_or_default();
						jsv::obj(vec![("a", fp.a.clone().unwrap_or(JsVal::Undef)), ("q", fp.q.map(JsVal::from_q4).unwrap_or(JsVal::Undef))])
					}
				}
			});
			key_list_mut(c, name)[ki] = k.clone();
		}
		let air_dy = match &b.air {
			Some(a) if truthy(a) => {
				let f0 = jsv::num(a.get("f0"));
				let pb = c.body.as_ref().and_then(|x| x.get((f0 - 1.0) as usize)).map(bp).unwrap_or([f64::NAN; 3]);
				bpp[1] - pb[1]
			}
			_ => 0.0,
		};
		let mut foot_at = |c: &mut Char, t: &JsVal| -> Res<(V3, Q)> {
			if t.str() == Some("plant") {
				return Ok((v3(bf.a.as_ref().unwrap_or(&JsVal::Undef)), bf.q.unwrap_or([f64::NAN; 4])));
			}
			if truthy(t.get("q")) {
				return Ok((v3(t.get("a")), jsv::quat(t.get("q"))));
			}
			let a = if truthy(t.get("place")) {
				let mut pl = t.get("place").clone();
				target(w, c, i, &mut pl, f)?
			} else if truthy(t.get("world")) {
				crate::m::hand_touch::to_body(&tilt(c), v3(t.get("world")))?
			} else {
				add([bpp[0], air_dy, bpp[2]], q_rotate(q_y(byaw_), v3(t.get("at"))))
			};
			Ok((a, q_mul(q_y(byaw_), q_x(jsv::num(t.get("pitch"))))))
		};
		let from = k.from.clone().unwrap_or(JsVal::Undef);
		let (aa, aq) = foot_at(c, &from)?;
		let (ba, bq) = foot_at(c, &kto)?;
		let hip = add(bpp, q_rotate(b.q.unwrap_or([f64::NAN; 4]), mul(rig().offset[UPLEG[i]], s)));
		let mut fu = FootU {
			a: Some(crate::m::size::arc_sized(aa, ba, wgt, hip, s)?),
			q: Some(q_slerp(aq, bq, wgt)),
			planted: Some(false),
			to: if kto.str() == Some("plant") { None } else { Some(ba) },
			w: Some(wgt),
			key: k.f,
			done: Some(prog(&k, f) >= 1.0),
			self_: Some(kto.get("place").clone()).filter(|x| *x != JsVal::Undef),
			..Default::default()
		};
		if truthy(&tilt(c)) {
			fu.floor = Some(-1e9);
		}
		feet.push(Some(fu));
	}
	u.feet = Some(feet);
	crate::m::load::balance(c, f, &b, &mut u, &w.props, &mut w.aux)?;
	let held = c.held.clone().unwrap_or(JsVal::Undef);
	if truthy(&held) && jsv::num(held.get("f")) == f {
		u.load = Some(jsv::obj(vec![("kg", held.get("all").clone()), ("at", held.get("at").clone())]));
	}
	{
		let cs = RefCell::new(c.clone());
		let mut uj = u.to_js();
		{
			let mut fns = helper_fns(w, &cs, f);
			crate::m::own_body::aim_of(c, f, &mut uj, &mut fns)?;
		}
		*cs.borrow_mut() = c.clone();
		{
			let mut fns = helper_fns(w, &cs, f);
			crate::m::own_body::elbows_of(c, f, &mut uj, &mut fns)?;
		}
		u = Upper::from_js(&uj);
	}
	// Head: angles relative to the chest, measured from the neck
	let now = c.solved.clone().or_else(|| c.pose.clone());
	let chest_q = now.as_ref().map(|p| quat_of(p, J::SPINE2)).unwrap_or(b.q.unwrap_or([f64::NAN; 4]));
	let neck = now.as_ref().map(|p| pos_of(p, J::NECK)).unwrap_or(add(bpp, [0.0, 0.46 * s, 0.0]));
	let angles = |d: V3| -> [f64; 2] {
		let l = q_rotate(q_conj(chest_q), d);
		let yaw = atan2(l[0], l[2]);
		let fade = clamp01((PI - yaw.abs()) / (PI - 1.9));
		[clamp(yaw * fade, -1.2, 1.2), clamp(-atan2(l[1], hypot2(l[0], l[2])), -0.7, 0.7) * fade]
	};
	let level = [0.0, angles([sin(byaw_), -0.08, cos(byaw_)])[1] * clamp01(2.0 * q_rotate(chest_q, [0.0, 1.0, 0.0])[1] - 0.3)];
	let mut look: Vec<f64> = level.to_vec();
	if let Some(ki) = active(key_list(c, "look"), f) {
		let mut k = key_list(c, "look")[ki].clone();
		if k.from.as_ref().is_none_or(|x| x.is_nullish()) {
			let last = c.last.as_ref().map(|l| l.get("look").clone()).unwrap_or(JsVal::Undef);
			k.from = Some(if last.is_nullish() { jsv::nums(&level) } else { last });
			key_list_mut(c, "look")[ki] = k.clone();
		}
		let mut t = level.to_vec();
		let kto = k.to.clone().unwrap_or(JsVal::Undef);
		if kto.str() != Some("fwd") {
			let id = kto.str().unwrap_or("");
			let point = if let Some(o) = kto.str().and_then(|x| w.by_id.get(x)) {
				match &o.pose_now {
					Some(p) => pos_of(p, J::HEAD),
					None => add(o.body.as_ref().and_then(|x| x.get(fi)).map(bp).unwrap_or([f64::NAN; 3]), [0.0, 0.56 * s_of(o), 0.0]),
				}
			} else if let Some(pr) = kto.str().and_then(|x| w.props.get(x)) {
				add(num3(pr.c), [0.0, size_of(pr)[1] / 2.0, 0.0])
			} else {
				match crate::m::line_point::line_middle(w.lines.as_ref(), &kto)? {
					Some(p) => p,
					None => v3(&kto),
				}
			};
			t = angles(sub(crate::m::hand_touch::to_body(&tilt(c), point)?, neck)).to_vec();
		}
		let u_ = clamp01(prog(&k, f));
		let from = jsv::f64s(k.from.as_ref().unwrap());
		let most = max_of(&t.iter().enumerate().map(|(n, v)| (v - from.get(n).copied().unwrap_or(f64::NAN)).abs()).collect::<Vec<_>>());
		let e = ease(k.ease.as_deref(), to_jerk(most / max(1.0, num_or_nan(k.over)), 0.3), u_)?;
		look = (0..from.len()).map(|n| from[n] + (t.get(n).copied().unwrap_or(f64::NAN) - from[n]) * e).collect();
		if let Some(nod) = k.nod.filter(|x| *x != 0.0 && !x.is_nan()) {
			look = vec![look.first().copied().unwrap_or(f64::NAN), look.get(1).copied().unwrap_or(f64::NAN) + 0.2 * sin(2.0 * PI * nod * u_)];
		}
		let cur = c.cur.get_or_insert_with(|| jsv::obj(vec![]));
		// c.cur.look is the blend before the nod (as the JS assigns it)
		let before_nod: Vec<f64> = (0..from.len()).map(|n| from[n] + (t.get(n).copied().unwrap_or(f64::NAN) - from[n]) * e).collect();
		jsv::set(cur, "look", jsv::nums(&before_nod));
	} else {
		let cur = c.cur.get_or_insert_with(|| jsv::obj(vec![]));
		jsv::set(cur, "look", jsv::nums(&level));
	}
	let last_head = c.last.as_ref().map(|l| l.get("head").clone()).unwrap_or(JsVal::Undef);
	if truthy(&last_head) {
		let lh = jsv::f64s(&last_head);
		look = look.iter().enumerate().map(|(n, v)| lh.get(n).copied().unwrap_or(f64::NAN) + clamp(v - lh.get(n).copied().unwrap_or(f64::NAN), -0.3, 0.3)).collect();
	}
	let cur = c.cur.get_or_insert_with(|| jsv::obj(vec![]));
	jsv::set(cur, "head", jsv::nums(&look));
	u.look = Some(look);
	Ok(u)
}

/// One frame of a launched prop: a ball of radius size[1] / 2 in small sub-steps, so it cannot pass through a wall.
fn fly(w: &mut W, pi: usize) {
	let walls: Vec<Prop> = w.walls.iter().map(|&k| w.props.0[k].1.clone()).collect();
	let ground_at = |props: &Obj<Prop>, x: f64, z: f64| ground(props, x, z, 0.3);
	let p = &w.props.0[pi].1;
	let r = size_of(p)[1] / 2.0;
	let flyv = pmore(p, "fly").clone();
	let bnc = jsv::num(flyv.get("bounce"));
	let friction = jsv::num(flyv.get("friction"));
	let mut vel = v3(p.vel.as_ref().unwrap_or(&JsVal::Undef));
	let mut c = num3(p.c);
	let mut q = p.q.unwrap_or([f64::NAN; 4]);
	let n = max(1.0, ceil(len(vel) / 0.03)) as usize;
	let sp = hypot2(vel[0], vel[2]);
	let mut floor = 0.0;
	for _ in 0..n {
		c = add(c, mul(vel, 1.0 / n as f64));
		floor = ground_at(&w.props, c[0], c[2]) + r;
		if c[1] <= floor {
			c[1] = floor;
			if vel[1] < 0.0 {
				vel[1] = if -vel[1] * bnc > 0.02 { -vel[1] * bnc } else { 0.0 };
			}
		}
		for o in &walls {
			let d = crate::m::prop_frame::off_box(&o.to_js(), c).unwrap_or([f64::NAN; 3]);
			let l = len(d);
			if l >= r || l < 1e-9 {
				continue;
			}
			let nrm = mul(d, 1.0 / l);
			let vn = dot(vel, nrm);
			c = add(c, mul(nrm, r - l));
			if vn < 0.0 {
				vel = sub(vel, mul(nrm, (1.0 + bnc) * vn));
			}
		}
	}
	if sp > 1e-6 {
		q = q_mul(q_axis_angle([vel[2] / sp, 0.0, -vel[0] / sp], sp / r), q);
	}
	let p = &mut w.props.0[pi].1;
	p.c = Some(c);
	p.q = Some(q);
	if c[1] > floor || vel[1] > 0.0 {
		vel[1] -= 0.017;
		p.vel = Some(jv3(vel));
		return;
	}
	let left = hypot2(vel[0], vel[2]) - friction;
	p.vel = Some(if left > 0.0 { jv3([vel[0] * left / (left + friction), 0.0, vel[2] * left / (left + friction)]) } else { JsVal::Null });
}

/// `follow(p, c, f)`: a held prop after its holder's pose of this pass.
fn follow(p: &mut Prop, c: &mut Char, f: f64) -> Res<()> {
	if p.hand.flatten().is_some() {
		return crate::m::take::in_hand(p, c, f);
	}
	let (mid, yaw) = hand_line(&c.pose_now.as_ref().map(|x| x.to_js()).unwrap_or(JsVal::Undef));
	let off = p.off.unwrap_or([f64::NAN; 3]);
	if p.slide == Some(true) {
		let pc = num3(p.c);
		p.c = Some([mid[0] - off[0], pc[1], mid[2] - off[2]]);
		return Ok(());
	}
	p.yaw = Some(yaw + num_or_nan(p.yaw_off));
	let q = q_y(num_or_nan(p.yaw));
	p.q = Some(q);
	p.c = Some(sub(mid, q_rotate(q, off)));
	Ok(())
}

fn build_once(written: &Spec, def: &Def, carrier: Option<&crate::m::carry::CarrierOf>) -> Res<Built> {
	let repeat = crate::m::spec_layers::expand_repeats(written, def.frames)?;
	let spec = crate::m::floor_place::resolve_floor_js(&crate::m::parts::resolve_parts_js(repeat.get("spec"), def)?, def)?;
	let ff = def.frames;
	let fcount = if ff > 0.0 { ff as usize } else { 0 };
	let joints = rig().joints.clone();
	let mut clip = Clip {
		schema: CLIP_SCHEMA.into(),
		demo: spec.get("demo").str().unwrap_or("").to_string(),
		engine: "simple".into(),
		fps: CLIP_FPS,
		frame_count: fcount,
		joints,
		characters: vec![],
		props: vec![],
		lines: None,
		stats: jsv::obj(vec![]),
		notes: vec![],
	};
	// props
	let mut props: Obj<Prop> = Obj::new();
	for dp in &def.props {
		let pj = dp.to_js();
		let scene = Prop::from_js(&pj);
		let turn = rad(dp.turn.unwrap_or(0.0));
		let kk = crate::m::prop_keys::prop_keys(&spec.get(&dp.id).clone().pipe_or(jsv::arr(vec![])))?;
		let mut p = Prop {
			id: Some(dp.id.clone()),
			size: dp.size.map(jv3),
			parts: Some(crate::m::parts::part_boxes(&scene)?),
			ball: Some(dp.shape.as_deref() == Some("sphere")),
			c: Some(dp.at),
			turn: Some(turn),
			yaw: Some(turn),
			q: Some(if dp.turn.is_some_and(|t| t != 0.0 && !t.is_nan()) { q_y(rad(dp.turn.unwrap())) } else { [0.0, 0.0, 0.0, 1.0] }),
			holder: Some(None),
			hand: Some(None),
			moves: Some(dp.moves == Some(true)),
			hollow: Some(dp.hollow == Some(true)),
			h1: Some(dp.at),
			h2: Some(dp.at),
			mass: Some(crate::m::load::mass_of(&scene)?),
			keys: Some(FromJs::from_js(kk.get("keys"))),
			shown_keys: Some(FromJs::from_js(kk.get("shownKeys"))),
			..Default::default()
		};
		if p.size.is_none() {
			p.size = Some(JsVal::Undef);
		}
		props.set(&dp.id, p);
	}
	let hollow: Vec<String> = def.props.iter().filter(|p| p.hollow == Some(true)).map(|p| p.id.clone()).collect();
	let lines: Option<Lines> = match &def.lines {
		Some(l) if !l.is_empty() => Some(crate::m::line::make_lines(&l.to_js(), &Spec::from_js(&spec))?),
		_ => None,
	};
	let seats = RefCell::new(Vec::<JsVal>::new());
	let walks = RefCell::new(Vec::<JsVal>::new());
	let legs = RefCell::new(Vec::<JsVal>::new());
	let raised = RefCell::new(Vec::<JsVal>::new());
	let lines_js = lines.as_ref().map(crate::m::line_point::lines_js).unwrap_or(JsVal::map(vec![]));
	let props_js = props.to_js();
	let mut by_id: Obj<Char> = Obj::new();
	let mut clip_chars: Vec<ClipCharacter> = Vec::new();
	for dc in &def.characters {
		let mut acts: Vec<JsVal> = jsv::items(spec.get(&dc.id));
		acts.sort_by(|a, b| {
			let d = jsv::num(&jsv::at(a, 0)) - jsv::num(&jsv::at(b, 0));
			if d < 0.0 {
				std::cmp::Ordering::Less
			} else if d > 0.0 {
				std::cmp::Ordering::Greater
			} else {
				std::cmp::Ordering::Equal
			}
		});
		let acts = jsv::arr(acts);
		let s = dc.scale.unwrap_or(1.0);
		clip_chars.push(ClipCharacter {
			id: dc.id.clone(),
			scale: if s == 1.0 { None } else { Some(s) },
			tint: dc.tint.clone().filter(|t| !t.is_empty()),
			pos: vec![0.0; fcount * 17 * 3],
			quat: (0..fcount * 17 * 4).map(|i| if i % 4 == 3 { 1.0 } else { 0.0 }).collect(),
			..Default::default()
		});
		let up = crate::m::spec_layers::build_upper_with(&dc.id, &acts, &props, &lines_js, s)?;
		let ukeys = up.get("keys").clone();
		let ctx = jsv::obj(vec![("props", props_js.clone()), ("carrier", carrier.map(|c| c.to_js()).unwrap_or(JsVal::Undef))]);
		let who = dc.id.clone();
		let props_r = &props;
		let mut fns = Fns::new()
			.with("ground", Box::new(move |a: &[JsVal]| jsv::n(ground(props_r, jsv::num(&a.first().cloned().unwrap_or(JsVal::Undef)), jsv::num(&a.get(1).cloned().unwrap_or(JsVal::Undef)), 0.3 * s))))
			.with("note", Box::new(|a: &[JsVal]| {
				seats.borrow_mut().push(jsv::merge(&jsv::obj(vec![("who", jsv::s(&who))]), &a.first().cloned().unwrap_or(JsVal::Undef)));
				JsVal::Undef
			}))
			.with("walked", Box::new(|a: &[JsVal]| {
				walks.borrow_mut().push(jsv::merge(&jsv::obj(vec![("who", jsv::s(&who))]), &a.first().cloned().unwrap_or(JsVal::Undef)));
				JsVal::Undef
			}))
			.with("raised", Box::new(|a: &[JsVal]| {
				raised.borrow_mut().push(jsv::merge(&jsv::obj(vec![("who", jsv::s(&who))]), &a.first().cloned().unwrap_or(JsVal::Undef)));
				JsVal::Undef
			}))
			.with("legs", Box::new(|a: &[JsVal]| {
				legs.borrow_mut().push(jsv::merge(&jsv::obj(vec![("who", jsv::s(&who))]), &a.first().cloned().unwrap_or(JsVal::Undef)));
				JsVal::Undef
			}));
		if let Some(car) = carrier {
			for (name, cb) in car.fns("carrier.").0 {
				fns.0.push((name, cb));
			}
		}
		if let Some(cb) = crate::m::air::shift_fn(ukeys.get("tilt")) {
			fns.0.push(("lift".into(), cb));
		}
		if let Some(cb) = crate::m::air::lower_fn(ukeys.get("hip")) {
			fns.0.push(("lower".into(), cb));
		}
		let def_c = Char::from_js(&dc.to_js());
		let body = crate::m::size::build_body_sized_with(&def_c, &acts, ff, &ctx, &mut fns, s)?;
		drop(fns);
		let mut c = Char {
			id: Some(dc.id.clone()),
			s: Some(s),
			travels: Some(crate::m::held_swing::travel_spans(&acts, ff)?),
			body: Some(FromJs::from_js(&body)),
			keys: Some(FromJs::from_js(&ukeys)),
			events: Some(up.get("events").clone()),
			rest: Some(vec![true, true]),
			up: Some(vec![0.0, 0.0]),
			last: Some(jsv::obj(vec![])),
			cur: Some(jsv::obj(vec![])),
			..Default::default()
		};
		if !up.get("lineEvents").is_nullish() {
			c.line_events = Some(up.get("lineEvents").clone());
		}
		if !up.get("joined").is_nullish() {
			c.joined = Some(up.get("joined").clone());
		}
		by_id.set(&dc.id, c);
	}
	let joined: Vec<JsVal> = by_id.0.iter().flat_map(|(id, c)| jsv::items(c.joined.as_ref().unwrap_or(&JsVal::Undef)).into_iter().map(move |j| jsv::merge(&jsv::obj(vec![("who", jsv::s(id))]), &j))).collect();
	if !joined.is_empty() {
		jsv::set(&mut clip.stats, "joined", jsv::arr(joined));
	}
	let mut lines = lines;
	if let Some(ls) = lines.as_mut() {
		for (_, c) in by_id.0.iter() {
			for e in jsv::items(c.line_events.as_ref().unwrap_or(&JsVal::Undef)) {
				let pid = jsv::text(e.get("prop"));
				if let Some((_, l)) = ls.iter_mut().find(|(k, _)| *k == pid) {
					let mut ev = crate::m::line_point::more_get(&l.more, "events").clone();
					if !matches!(ev, JsVal::Arr(_)) {
						ev = jsv::arr(vec![]);
					}
					jsv::push(&mut ev, e.clone());
					crate::m::line_point::more_set(&mut l.more, "events", ev);
				} else {
					return Err(Thrown::Other("Cannot read properties of undefined (reading 'events')".into()));
				}
			}
		}
	}
	let mut holds = JsVal::map(vec![]);
	let shapes = jsv::obj(def.props.iter().map(|p| (p.id.as_str(), p.shape.clone().map(JsVal::Str).unwrap_or(JsVal::Undef))).collect());
	// the clip's props
	let mut out_props: Vec<ClipProp> = Vec::new();
	for dp in &def.props {
		let p = props.get(&dp.id).unwrap();
		let n = if dp.moves == Some(true) { fcount } else { 1 };
		out_props.push(ClipProp {
			id: dp.id.clone(),
			size: dp.size.unwrap_or([f64::NAN; 3]),
			shape: dp.shape.clone().filter(|s| !s.is_empty()),
			pos: vec![0.0; n * 3],
			quat: (0..n * 4).map(|i| if i % 4 == 3 { 1.0 } else { 0.0 }).collect(),
			by: if dp.moves == Some(true) { Some(vec![]) } else { None },
			shown: if p.shown_keys.as_ref().is_some_and(|k| !k.is_empty()) { Some(vec![]) } else { None },
		});
	}
	let ids: Vec<String> = by_id.0.iter().map(|(k, _)| k.clone()).collect();
	let pids: Vec<String> = def.props.iter().map(|p| p.id.clone()).collect();
	let mut aux = Aux::default();
	for id in &ids {
		aux.contacts.set(id, vec![]);
	}
	for id in &pids {
		aux.holders.set(id, vec![]);
		aux.grips.set(id, vec![]);
		aux.keyed.set(id, vec![]);
		aux.rolling.set(id, vec![]);
	}
	aux.key_starts = def.props.iter().filter_map(|p| props.get(&p.id).and_then(|x| x.keys.as_ref()).filter(|k| !k.is_empty()).map(|k| jsv::obj(vec![("prop", jsv::s(&p.id)), ("f", k[0].f.map(JsVal::Num).unwrap_or(JsVal::Undef))]))).collect();
	for id in &ids {
		aux.reach.set(id, vec![]);
		aux.assist.set(id, vec![]);
		aux.aimed.set(id, vec![]);
	}
	aux.repeat = jsv::obj(vec![("added", repeat.get("added").clone()), ("dropped", repeat.get("dropped").clone())]);
	aux.seats = seats.into_inner();
	aux.walks = walks.into_inner();
	let rides = crate::m::ride::rides_of(&mut props, &by_id)?;
	if !rides.get("rides").is_nullish() {
		aux.rides = Some(jsv::items(rides.get("rides")));
	}
	let masses: Vec<(String, f64)> = def.props.iter().filter_map(|p| props.get(&p.id).and_then(|x| x.mass).filter(|m| *m != 0.0 && !m.is_nan()).map(|m| (p.id.clone(), m))).collect();
	if !masses.is_empty() {
		aux.mass = Some(Obj(masses));
		aux.load = Some(jsv::obj(vec![]));
	}
	// flights (each once, in the order the frames first show it), posture changes, raised feet
	let mut flights: Vec<JsVal> = Vec::new();
	for (id, c) in by_id.0.iter() {
		let mut seen: Vec<JsVal> = Vec::new();
		for b in c.body.as_ref().unwrap() {
			if let Some(a) = &b.air {
				if truthy(a) && !seen.contains(a) {
					seen.push(a.clone());
				}
			}
		}
		for fl in seen {
			flights.push(jsv::merge(&jsv::obj(vec![("who", jsv::s(id))]), &fl));
		}
	}
	if !flights.is_empty() {
		aux.flights = Some(flights);
	}
	let legs = legs.into_inner();
	if !legs.is_empty() {
		aux.legs = Some(legs);
	}
	let raised = raised.into_inner();
	if !raised.is_empty() {
		aux.raised = Some(raised);
	}
	let walls: Vec<usize> = props.0.iter().enumerate().filter(|(_, (_, o))| o.moves != Some(true) && num3(o.c)[1] + size_of(o)[1] / 2.0 > 0.3).map(|(k, _)| k).collect();
	let mut w = W { def, spec: spec.clone(), ff, props, lines, by_id, aux, hollow, walls, place_mem: RefCell::new(Default::default()) };
	let nchar = ids.len();

	for fi in 0..fcount {
		let f = fi as f64;
		// prop events of this frame, lets-go first
		let mut evs: Vec<(usize, usize, bool)> = Vec::new();
		for (ci, (_, c)) in w.by_id.0.iter().enumerate() {
			for (ei, e) in jsv::items(c.events.as_ref().unwrap_or(&JsVal::Undef)).iter().enumerate() {
				if jsv::num(e.get("f")) == f {
					evs.push((ci, ei, !e.get("holder").is_nullish()));
				}
			}
		}
		evs.sort_by_key(|x| x.2);
		for (ci, ei, _) in evs {
			let mut c = w.by_id.0[ci].1.clone();
			let mut e = jsv::at(c.events.as_ref().unwrap(), ei);
			let pid = jsv::text(e.get("prop"));
			let Some(pk) = w.props.0.iter().position(|(k, _)| *k == pid) else {
				if truthy(e.get("wait")) {
					crate::m::take::settle_hold(&mut e, &mut c, f, None)?; // take.js refuses a hold of no prop
				}
				return Err(Thrown::Other("Cannot read properties of undefined (reading 'holder')".into()));
			};
			let mut p = w.props.0[pk].1.clone();
			let put_e = |c: &mut Char, e: &JsVal| {
				if let Some(JsVal::Arr(a)) = c.events.as_mut() {
					a[ei] = e.clone();
				}
			};
			if truthy(e.get("wait")) && !crate::m::take::settle_hold(&mut e, &mut c, f, Some(&p))? {
				put_e(&mut c, &e);
				w.by_id.0[ci].1 = c;
				continue;
			}
			if truthy(e.get("at")) && e.get("holder").is_nullish() {
				let why = crate::m::place::place_why(&p, &c, v3(e.get("at")))?;
				let mut list = w.aux.placed.to_js();
				crate::m::share::placed(&mut list, &p, &c, &e, f, &why)?;
				w.aux.placed = FromJs::from_js(&list);
			}
			w.by_id.0[ci].1 = c.clone();
			if crate::m::share::share_event(&mut p, &mut c, &mut e, f, &mut w.by_id)? {
				put_e(&mut c, &e);
				w.by_id.0[ci].1 = c;
				w.props.0[pk].1 = p;
				continue;
			}
			let holder = e.get("holder").clone();
			p.holder = Some(holder.str().map(|x| x.to_string()));
			let hand = e.get("hand").clone();
			p.hand = Some(hand.num());
			p.slide = Some(truthy(e.get("slide")));
			if truthy(&holder) {
				p.taken_at = Some(f);
			}
			p.point = Some(if !hand.is_nullish() {
				let pt = e.get("point").get(&jsv::text(&hand)).clone();
				if pt.is_nullish() { "palm".into() } else { jsv::text(&pt) }
			} else {
				"wrist".into()
			});
			if !hand.is_nullish() {
				p.gq = Some(None);
				c.grip_hand = hand.num();
			}
			if truthy(e.get("roll")) {
				p.vel = Some(jv3(sub(num3(p.h1), num3(p.h2))));
				pset(&mut p, "fly", JsVal::Null);
				w.aux.releases.push(jsv::obj(vec![("prop", e.get("prop").clone()), ("f", jsv::n(f))]));
			} else if truthy(&holder) {
				let hid = jsv::text(&holder);
				let world = if hid == jsv::text(&jsv::s(c.id.as_deref().unwrap_or(""))) { c.world.clone() } else { w.by_id.get(&hid).and_then(|o| o.world.clone()) };
				let pose = match world {
					Some(p) => p.to_js(),
					None => {
						let b = c.body.as_ref().and_then(|b| b.get(fi)).cloned().unwrap_or_default();
						crate::m::size::solve_sized(&b, &mut Upper::default(), s_of(&c))?
					}
				};
				let (mid, yaw) = hand_line(&pose);
				if truthy(e.get("slide")) {
					p.off = Some(sub(mid, num3(p.c)));
					w.aux.slid.set(&pid, true);
				} else {
					p.yaw_off = Some(num_or_nan(p.yaw) - yaw);
					p.off = Some(q_rotate(q_y(-num_or_nan(p.yaw)), sub(mid, num3(p.c))));
				}
			}
			put_e(&mut c, &e);
			w.by_id.0[ci].1 = c;
			w.props.0[pk].1 = p;
		}
		// a free prop follows its own keys
		for pk in 0..w.props.0.len() {
			let mut p = w.props.0[pk].1.clone();
			let mut k = crate::m::ride::prop_key(&mut p, f)?;
			let pid = p.id.clone().unwrap_or_default();
			if let Some(ki) = k {
				let key = p.keys.as_ref().unwrap()[ki].clone();
				if key.verb.as_deref() == Some("launch") {
					if key.f == Some(f) {
						p.vel = Some(jv3(mul(key.vel.unwrap_or([f64::NAN; 3]), 1.0 / 24.0)));
						let bounce = key.bounce.unwrap_or(0.5);
						let friction = key.friction.unwrap_or(1.5) / 576.0;
						pset(&mut p, "fly", jsv::obj(vec![("bounce", jsv::n(bounce)), ("friction", jsv::n(friction)), ("wait", JsVal::Bool(true))]));
						w.aux.launches.push(jsv::obj(vec![("prop", jsv::s(&pid)), ("f", jsv::n(f))]));
					}
					k = None;
				} else {
					p.vel = Some(JsVal::Null);
				}
			} else if p.holder.clone().flatten().is_some() || p.ride.as_ref().is_some_and(truthy) {
				p.vel = Some(JsVal::Null);
			}
			let has_vel = p.vel.as_ref().is_some_and(truthy);
			let riding = p.ride.as_ref().is_some_and(truthy) && p.holder.clone().flatten().is_none();
			if let Some(v) = w.aux.keyed.get_mut(&pid) {
				v.push(k.is_some() || has_vel || riding);
			}
			if let Some(v) = w.aux.rolling.get_mut(&pid) {
				v.push(has_vel);
			}
			let flyv = pmore(&p, "fly").clone();
			if let Some(ki) = k {
				let mut key = p.keys.as_ref().unwrap()[ki].clone();
				let pose = crate::m::prop_keys::key_pose(&mut p, &mut key, f)?;
				p.keys.as_mut().unwrap()[ki] = key;
				for (name, v) in jsv::entries(&pose) {
					match name.as_str() {
						"c" => p.c = Some(v3(&v)),
						"q" => p.q = Some(jsv::quat(&v)),
						other => pset(&mut p, other, v),
					}
				}
				w.props.0[pk].1 = p;
			} else if has_vel && truthy(&flyv) && truthy(flyv.get("wait")) {
				let mut fl = flyv.clone();
				jsv::set(&mut fl, "wait", JsVal::Bool(false));
				pset(&mut p, "fly", fl);
				w.props.0[pk].1 = p;
			} else if has_vel && truthy(&flyv) {
				w.props.0[pk].1 = p;
				fly(&mut w, pk);
			} else if has_vel {
				let size = size_of(&p);
				let pc = num3(p.c);
				let floor = ground(&w.props, pc[0], pc[2], 0.3) + size[1] / 2.0;
				let mut vel = v3(p.vel.as_ref().unwrap());
				let sp = hypot2(vel[0], vel[2]);
				let mut c = add(pc, vel);
				vel[1] -= 0.017;
				if c[1] <= floor {
					c[1] = floor;
					vel[1] = 0.0;
				}
				p.c = Some(c);
				p.vel = Some(jv3(vel));
				if sp > 1e-6 {
					p.q = Some(q_mul(q_axis_angle([vel[2] / sp, 0.0, -vel[0] / sp], sp / (size[1] / 2.0)), p.q.unwrap_or([f64::NAN; 4])));
				}
				w.props.0[pk].1 = p;
			} else {
				w.props.0[pk].1 = p;
			}
		}
		crate::m::share::start_frame(&mut w.props, f, &w.by_id)?;
		for pass in 0..2 {
			for ci in 0..nchar {
				if pass == 1 && ci == 0 {
					let mut chars: Vec<Char> = w.by_id.0.iter_mut().map(|(_, c)| std::mem::take(c)).collect();
					let r = crate::m::share::after_first_pass(&mut w.props, &mut chars, f);
					for (k, c) in chars.into_iter().enumerate() {
						w.by_id.0[k].1 = c;
					}
					r?;
				}
				let mut c = w.by_id.0[ci].1.clone();
				c.rest_next = Some(vec![true, true]);
				c.tilt = Some(tilt_of(&mut c, f)?);
				w.by_id.0[ci].1 = c.clone();
				let mut u = upper(&mut w, &mut c, f, pass == 0)?;
				if pass == 1 && c.solved_f == Some(f) {
					if let Some(asked) = c.solved.as_ref().and_then(|s| s.asked.clone()).filter(truthy) {
						u.asked = Some(asked);
					}
				}
				c.u = Some(u.clone());
				{
					let snap = c.clone();
					let mut last = |_: &[JsVal]| -> JsVal {
						match &snap.world {
							Some(p) => p.to_js(),
							None => {
								let b = snap.body.as_ref().and_then(|b| b.get(fi)).cloned().unwrap_or_default();
								crate::m::size::solve_sized(&b, &mut Upper::default(), s_of(&snap)).unwrap_or(JsVal::Undef)
							}
						}
					};
					let t = tilt(&c);
					crate::m::hand_hold::hold_palms(&mut c, &mut u, &w.props, &shapes, f, &mut last, &t)?;
				}
				c.u = Some(u.clone());
				if pass == 1 {
					let t = tilt(&c);
					let mut tb = |a: &[JsVal]| jv3(crate::m::hand_touch::to_body(&t, v3(&a.first().cloned().unwrap_or(JsVal::Undef))).unwrap_or([f64::NAN; 3]));
					crate::m::share::on_places(&w.props, &c, &mut u, f, &mut tb)?;
					c.u = Some(u.clone());
				}
				let body_f = c.body.as_ref().and_then(|b| b.get(fi)).cloned().unwrap_or_default();
				let feet_u = u.feet.clone().unwrap_or_default();
				let mut body_now = if feet_u.iter().any(|x| x.is_some()) {
					let mut bn = body_f.clone();
					bn.feet = Some(body_f.feet.clone().unwrap_or_default().iter().enumerate().map(|(i, ft)| match feet_u.get(i).cloned().flatten() {
						Some(fu) => Foot::from_js(&fu.to_js()),
						None => ft.clone(),
					}).collect());
					bn
				} else {
					body_f.clone()
				};
				if let Some(r) = u.roll.filter(|r| *r != 0.0 && !r.is_nan()) {
					body_now.roll_chest = Some(body_now.roll_chest.unwrap_or(0.0) + r);
				}
				c.body_now = Some(body_now);
				debug_dump(&c, f, pass, &u);
				let ctx = jsv::obj(vec![("spec", w.spec.clone()), ("props", w.props.to_js()), ("F", jsv::n(ff)), ("pass", jsv::n(pass as f64))]);
				let solved = crate::m::balance::balance_solve(&mut c, f, &mut u, &ctx)?;
				c.solved = Some(Pose::from_js(&solved));
				c.solved_f = Some(f);
				// load.js's c.held.row is aux.load[c.id][f] itself, which balance.js adds to
				if let Some(held) = c.held.as_ref().filter(|h| jsv::num(h.get("f")) == f && matches!(h.get("row"), JsVal::Arr(_))) {
					let row = held.get("row").clone();
					let cid = c.id.clone().unwrap_or_default();
					if let Some(load) = w.aux.load.as_mut() {
						let mut rows = load.get(&cid).clone();
						if matches!(rows, JsVal::Arr(_)) && fi < jsv::len(&rows) {
							jsv::set_at(&mut rows, fi, row);
							jsv::set(load, &cid, rows);
						}
					}
				}
				c.u = Some(u.clone());
				for i in 0..2 {
					crate::m::hand_hold::keep_slot(&mut c, &u, i);
				}
				if std::env::var("CC_DBG85").is_ok() && f == 85.0 { eprintln!("DBG85 pass {pass} u.s15 {} palms {}", crate::js::to_json(&u.hands.as_ref().unwrap()[1].palm.clone().unwrap_or_default().get("slot").get("samples").get("15").clone()).to_json(), crate::js::to_json(&jsv::at(c.palms.as_ref().unwrap_or(&JsVal::Undef), 1).get("samples").get("15").clone()).to_json()); }
				crate::m::hand_touch::meet_points(&mut c, &u)?;
				c.pose_now = Some(tilted(&tilt(&c), c.solved.as_ref().unwrap()));
				let cid = c.id.clone().unwrap_or_default();
				for pk in 0..w.props.0.len() {
					if w.props.0[pk].1.holder.clone().flatten().as_deref() == Some(cid.as_str()) {
						let mut p = std::mem::take(&mut w.props.0[pk].1);
						let r = follow(&mut p, &mut c, f);
						w.props.0[pk].1 = p;
						r?;
					}
				}
				if let Some(cu) = c.u.clone() {
					u = cu; // take.js inHand writes c.U, the same object as U
				}
				w.by_id.0[ci].1 = c.clone();
				if pass == 1 {
					let solved = c.solved.clone().unwrap();
					let slow = solved.slow.clone().unwrap_or(JsVal::Undef);
					let lead = solved.lead.clone().unwrap_or_default();
					let lift = solved.lift.clone().unwrap_or_default();
					let mut row: Vec<JsVal> = Vec::new();
					for (i, h) in u.hands.clone().unwrap_or_default().iter().enumerate() {
						let swing = truthy(hmore(h, "swing"));
						let more = jsv::obj(vec![("slow", jsv::at(&slow, i))]);
						let e = if h.to.flatten().is_some() && h.done == Some(true) && !swing {
							let t = if h.lift.as_ref().is_some_and(truthy) {
								lead.get(i).copied().unwrap_or([f64::NAN; 3])
							} else if truthy(hmore(h, "offset")) {
								add(h.to.flatten().unwrap(), v3(hmore(h, "offset")))
							} else {
								h.to.flatten().unwrap()
							};
							crate::m::reach::reach_entry_js(&c, i as f64, &jsv::n(h.key.unwrap_or(f64::NAN)), &jv3(t), &more)?
						} else if !hmore(h, "passed").is_nullish() && !swing {
							crate::m::reach::reach_entry_js(&c, i as f64, hmore(h, "passed"), &h.from.flatten().map(jv3).unwrap_or(JsVal::Null), &more)?
						} else {
							JsVal::Null
						};
						row.push(e);
					}
					for (i, ft) in feet_u.iter().enumerate() {
						let e = match ft {
							Some(ft) if ft.to.is_some() && ft.done == Some(true) => {
								let l = lift.get(i).copied().unwrap_or(f64::NAN);
								let floor = if l > 0.001 { jsv::n(l) } else { JsVal::Bool(false) };
								crate::m::reach::reach_entry_js(&c, (2 + i) as f64, &ft.key.map(JsVal::Num).unwrap_or(JsVal::Undef), &jv3(ft.to.unwrap()), &jsv::obj(vec![("floor", floor)]))?
							}
							_ => JsVal::Null,
						};
						row.push(e);
					}
					let mut row = jsv::arr(row);
					let cs = RefCell::new(c.clone());
					let r = {
						let mut fns = helper_fns(&w, &cs, f);
						crate::m::own_body::own_reach(&c, f, &u.to_js(), &mut row, &mut fns)?
					};
					w.aux.reach.get_mut(&cid).unwrap().push(r);
				}
			}
		}
		crate::m::ride::move_riders(&mut w.props, f, &w.by_id, true)?;
		for ci in 0..nchar {
			let c = &w.by_id.0[ci].1;
			let cid = c.id.clone().unwrap_or_default();
			let solved = c.solved.clone().unwrap_or_default();
			let a = solved.assist.clone().unwrap_or(JsVal::Undef);
			let sunk = a.get("sunk");
			let down = jsv::num(a.get("drop")) + if sunk.is_nullish() { 0.0 } else { jsv::num(sunk) };
			let low = solved.low.clone().unwrap_or(JsVal::Undef);
			let back = a.get("back").clone();
			let entry = if truthy(&low) || truthy(&back) {
				jsv::arr(vec![a.get("bend").clone(), jsv::n(down), if back.is_nullish() { jsv::n(0.0) } else { back }, if low.is_nullish() { JsVal::Null } else { low }])
			} else {
				jsv::arr(vec![a.get("bend").clone(), jsv::n(down)])
			};
			w.aux.assist.get_mut(&cid).unwrap().push(entry);
			let hands = c.u.as_ref().and_then(|u| u.hands.clone()).unwrap_or_default();
			let aw = |i: usize| hands.get(i).and_then(|h| h.aim_w).unwrap_or(0.0);
			w.aux.aimed.get_mut(&cid).unwrap().push([aw(0), aw(1)]);
		}
		for ci in 0..nchar {
			let c = w.by_id.0[ci].1.clone();
			let cid = c.id.clone().unwrap_or_default();
			let mut row = w.aux.reach.get(&cid).and_then(|r| r.last().cloned()).unwrap_or(JsVal::Undef);
			{
				let t = tilt(&c);
				let mut tb = |a: &[JsVal]| jv3(crate::m::hand_touch::to_body(&t, v3(&a.first().cloned().unwrap_or(JsVal::Undef))).unwrap_or([f64::NAN; 3]));
				let snap = c.clone();
				let mut entry = |a: &[JsVal]| -> JsVal {
					let g = |i: usize| a.get(i).cloned().unwrap_or(JsVal::Undef);
					crate::m::reach::reach_entry_js(&snap, jsv::num(&g(1)), &g(2), &g(3), &g(4)).unwrap_or(JsVal::Null)
				};
				crate::m::share::other_reach(&c, &mut row, &w.by_id, &w.props, w.lines.as_ref(), f, &mut tb, Some(&mut entry))?;
			}
			{
				let cs = RefCell::new(c.clone());
				let snap = c.clone();
				let mut raw = raw_cb(&w, &cs);
				let mut entry = |a: &[JsVal]| -> JsVal {
					let g = |i: usize| a.get(i).cloned().unwrap_or(JsVal::Undef);
					crate::m::reach::reach_entry_js(&snap, jsv::num(&g(1)), &g(2), &g(3), &g(4)).unwrap_or(JsVal::Null)
				};
				let mut call = touch_caller(&w, &snap);
				crate::m::hand_touch::touch_reach(&c, &mut row, f, &mut raw, &mut entry, &mut call)?;
			}
			if let Some(r) = w.aux.reach.get_mut(&cid).and_then(|r| r.last_mut()) {
				*r = row;
			}
		}
		for ci in 0..nchar {
			let mut c = w.by_id.0[ci].1.clone();
			let solved = c.solved.clone().unwrap_or_default();
			let mut palmed = c.palmed.clone().filter(|x| matches!(x, JsVal::Arr(_))).unwrap_or(jsv::arr(vec![]));
			jsv::push(&mut palmed, solved.palmed.as_ref().map(|x| x.to_js()).unwrap_or(JsVal::Undef));
			c.palmed = Some(palmed);
			c.touch_d = Some(solved.touch_d.clone().unwrap_or(JsVal::Null));
			let hands = c.u.as_ref().and_then(|u| u.hands.clone()).unwrap_or_default();
			let touched = |h: &HandU| h.touch.as_ref().is_some_and(|t| truthy(t.get("off"))) && h.to.flatten().is_some();
			c.spot = Some(if hands.iter().any(touched) { jsv::arr(hands.iter().map(|h| if touched(h) { jv3(h.to.flatten().unwrap()) } else { JsVal::Null }).collect()) } else { JsVal::Null });
			if solved.touched.as_ref().is_some_and(truthy) {
				crate::m::hand_touch::touch_log(&mut c, f, &mut w.aux)?;
			}
			c.pose = c.solved.clone();
			c.world = c.pose_now.clone();
			c.prev_b = c.body.as_ref().and_then(|b| b.get(fi)).cloned();
			c.feet_prev = c.body_now.as_ref().and_then(|b| b.feet.clone());
			c.rest = c.rest_next.clone();
			c.last2 = c.last.clone();
			let mut last = c.last.clone().unwrap_or(jsv::obj(vec![]));
			for (k, v) in jsv::entries(c.cur.as_ref().unwrap_or(&JsVal::Undef)) {
				jsv::set(&mut last, &k, v);
			}
			c.last = Some(last);
			crate::m::flow::hands_moved(&mut c)?;
			let pose = c.world.clone().unwrap_or_default();
			let cc = &mut clip_chars[ci];
			for j in 0..17 {
				let p = pos_of(&pose, j);
				let q = quat_of(&pose, j);
				for d in 0..3 {
					cc.pos[(fi * 17 + j) * 3 + d] = p[d] as f32;
				}
				for d in 0..4 {
					cc.quat[(fi * 17 + j) * 4 + d] = q[d] as f32;
				}
			}
			let bn = c.body_now.clone().unwrap_or_default();
			let tilted_c = truthy(&tilt(&c));
			let on_moving = !crate::m::line_point::more_get(&bn.more, "on").is_nullish();
			let ft = bn.feet.clone().unwrap_or_default();
			let pl = |i: usize| ft.get(i).and_then(|x| x.planted).unwrap_or(false) && !tilted_c && !on_moving;
			let cid = c.id.clone().unwrap_or_default();
			w.aux.contacts.get_mut(&cid).unwrap().push([pl(0), pl(1)]);
			w.by_id.0[ci].1 = c;
		}
		{
			let pj = jsv::arr(w.props.values().map(|p| p.to_js()).collect());
			let lj = jsv::arr(w.lines.as_ref().map(|l| l.iter().map(|(_, x)| x.to_js()).collect()).unwrap_or_default());
			crate::m::hand_hold::mark_holds(&mut holds, &pj, &lj, f, ff)?;
		}
		if let Some(ls) = w.lines.as_mut() {
			let ctx = crate::m::line::LineCtx { by_id: &w.by_id, frames: ff, hollow: &w.hollow };
			crate::m::line::solve_lines(&w.props, ls, f, &ctx)?;
		}
		for (k, dp) in def.props.iter().enumerate() {
			let p = w.props.get_mut(&dp.id).unwrap();
			p.h2 = p.h1;
			p.h1 = p.c;
			let carriers = crate::m::ride::carriers_of(p)?;
			let shown = crate::m::prop_keys::shown_at(p, f)?;
			let holder = p.holder.clone().flatten();
			let hand = p.hand.flatten();
			let taken = p.taken_at;
			let (pc, pq) = (num3(p.c), p.q.unwrap_or([f64::NAN; 4]));
			let out = &mut out_props[k];
			if let Some(by) = out.by.as_mut() {
				by.push(carriers);
			}
			if let Some(s) = out.shown.as_mut() {
				s.push(if shown != 0.0 && !shown.is_nan() { 1 } else { 0 });
			}
			w.aux.holders.get_mut(&dp.id).unwrap().push(holder.clone().map(JsVal::Str).unwrap_or(JsVal::Null));
			w.aux.grips.get_mut(&dp.id).unwrap().push(match (&holder, hand) {
				(Some(h), Some(i)) => jsv::obj(vec![("c", jsv::s(h)), ("hand", jsv::n(i)), ("from", taken.map(JsVal::Num).unwrap_or(JsVal::Undef))]),
				_ => JsVal::Null,
			});
			if out.pos.len() == 3 && fi > 0 {
				continue;
			}
			let at = if out.pos.len() == 3 { 0 } else { fi };
			for d in 0..3 {
				out.pos[at * 3 + d] = pc[d] as f32;
			}
			for d in 0..4 {
				out.quat[at * 4 + d] = pq[d] as f32;
			}
		}
	}
	// after the frames
	let holds_of = |id: &str| -> Option<Vec<f64>> {
		match &holds {
			JsVal::Map(items) => items.iter().find(|(k, _)| k.str() == Some(id)).and_then(|(_, v)| match v {
				JsVal::Typed(_, x) => Some(x.clone()),
				_ => None,
			}),
			_ => None,
		}
	};
	for ci in 0..nchar {
		let c = w.by_id.0[ci].1.clone();
		let cid = c.id.clone().unwrap_or_default();
		if let Some(h) = holds_of(&cid).filter(|h| h.iter().any(|x| *x != 0.0)) {
			clip_chars[ci].holds = Some(h.iter().map(|x| *x as u8).collect());
			let mut c = c;
			c.out = Some(clip_chars[ci].to_js());
			crate::m::hand_hold::hold_ramps(&c)?;
			if c.palm_log.as_ref().is_some_and(truthy) {
				clip_chars[ci].turns = Some(crate::m::hand_hold::turns_of(&c)?);
			}
		}
	}
	for ci in 0..nchar {
		let c = &w.by_id.0[ci].1;
		if let Some(JsVal::Map(t)) = &c.touches {
			if !t.is_empty() {
				clip_chars[ci].touches = Some(jsv::arr(t.iter().map(|(_, e)| {
					let off = round(jsv::num(e.get("off")));
					jsv::spread(e, vec![("off", jsv::n(off))])
				}).collect()));
			}
		}
	}
	if w.lines.is_some() {
		let ln = crate::m::line::lines_out(&w.props, w.lines.as_ref(), &w.hollow)?;
		let cl: Vec<ClipLine> = jsv::items(ln.get("clip")).iter().map(clip_line).collect();
		clip.lines = Some(cl);
		for (k, v) in jsv::entries(ln.get("aux")) {
			match k.as_str() {
				"lines" => w.aux.lines = Some(v),
				"lineSolids" => w.aux.line_solids = Some(v),
				_ => w.aux.more.push((k, v)),
			}
		}
	}
	// aux.rides: the JS's entries are the objects on the ride keys (ride.js writes over, began, off, rel on them as the
	// frames go); the port's keys hold them, so the aux's list is read from the keys in the order ridesOf made it
	if w.aux.rides.is_some() {
		let mut rides = Vec::new();
		for (_, p) in w.props.0.iter() {
			for k in p.keys.as_deref().unwrap_or(&[]) {
				if k.verb.as_deref() == Some("ride") {
					rides.push(k.entry.clone().unwrap_or(JsVal::Undef));
				}
			}
		}
		w.aux.rides = Some(rides);
	}
	let notes = crate::m::notes::NOTES.iter().map(|s| s.to_string()).collect::<Vec<String>>();
	let notes = if w.aux.mass.is_some() { crate::m::load::mass_notes(&notes)? } else { notes };
	clip.notes.extend(crate::m::hand_touch::touch_notes(&notes, &w.aux)?);
	clip.characters = clip_chars;
	clip.props = out_props;
	Ok(Built { clip, aux: w.aux })
}

fn clip_line(v: &JsVal) -> ClipLine {
	ClipLine {
		id: jsv::text(v.get("id")),
		length: jsv::num(v.get("length")),
		thick: jsv::num(v.get("thick")),
		segments: jsv::num(v.get("segments")) as usize,
		points: match v.get("points") {
			JsVal::Typed(_, x) => x.iter().map(|y| *y as f32).collect(),
			other => jsv::f64s(other).iter().map(|y| *y as f32).collect(),
		},
		by: jsv::items(v.get("by")).iter().map(|x| jsv::items(x).iter().map(jsv::text).collect()).collect(),
		shown: match v.get("shown") {
			JsVal::Undef | JsVal::Null => None,
			other => Some(match other {
				JsVal::Typed(_, x) => x.iter().map(|y| *y as u8).collect(),
				o => jsv::f64s(o).iter().map(|y| *y as u8).collect(),
			}),
		},
	}
}

trait PipeOr {
	fn pipe_or(self, d: JsVal) -> JsVal;
}
impl PipeOr for JsVal {
	fn pipe_or(self, d: JsVal) -> JsVal {
		if self.is_nullish() {
			d
		} else {
			self
		}
	}
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![]
}

/// DEBUG (join): with CC_MOTION_DUMP=<file>, each U before the solve as a JSON line.
fn debug_dump(c: &Char, f: f64, pass: usize, u: &Upper) {
	let Ok(path) = std::env::var("CC_MOTION_DUMP") else { return };
	fn r(v: &JsVal, key: &str) -> JsVal {
		match v {
			JsVal::Num(x) => JsVal::Num(if std::env::var("CC_MOTION_DUMP_EXACT").is_ok() { *x } else { (x * 1e6).round() / 1e6 }),
			JsVal::Arr(a) => JsVal::array(a.iter().map(|x| r(x, "")).collect()),
			JsVal::Typed(_, a) => JsVal::array(a.iter().map(|x| JsVal::Num((x * 1e6).round() / 1e6)).collect()),
			JsVal::Obj(o) => JsVal::object(o.iter().filter(|(k, x)| k != "tk" && k != "reach" && !matches!(x, JsVal::Undef)).map(|(k, x)| (k.clone(), r(x, k))).collect()),
			o => o.clone(),
		}
	}
	let bj = c.body_now.clone().unwrap_or_default().to_js();
	let pj = c.pose.as_ref().map(|p| jsv::obj(vec![("lead", p.lead.to_js()), ("assist", p.assist.clone().unwrap_or(JsVal::Undef))])).unwrap_or(JsVal::Undef);
	let line = r(&jsv::obj(vec![("c", jsv::s(c.id.as_deref().unwrap_or(""))), ("f", jsv::n(f)), ("pass", jsv::n(pass as f64)), ("U", u.to_js()), ("B", bj), ("pose", pj), ("lbal", cmore(c, "lbal").clone()), ("held", c.held.clone().unwrap_or(JsVal::Null))]), "");
	use std::io::Write;
	if let Ok(mut fh) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
		let _ = writeln!(fh, "{}", crate::js::to_json(&line).to_json());
	}
}
