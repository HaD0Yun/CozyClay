//! engine-simple/hand-touch.js (149 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion hand_touch` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

use super::prop_frame::{arr_mut, is_fin, js_n, js_q, js_str, js_v3, json_str, obj, obj_mut, obj_set, or_else, strict_eq, truthy};
use super::take::{nearest_shape, pose_pos, pose_quat};
use crate::rig::j;
use std::collections::HashMap;

const HAND: [usize; 2] = [j::LEFT_HAND, j::RIGHT_HAND];
const ARM: [usize; 2] = [j::LEFT_ARM, j::RIGHT_ARM];
const OWN: [[&str; 3]; 2] = [["LeftHand", "LeftForeArm", "LeftArm"], ["RightHand", "RightForeArm", "RightArm"]];

/// Calls a function value the engine keeps in its data (a key touch's `shapes`, env.toBody, env.inv): fn value, args.
pub type Caller<'a> = dyn FnMut(&JsVal, &[JsVal]) -> Res<JsVal> + 'a;

/// The name of a touch's shapes function as the port writes it: what it reads, as words (`shapes:<json>`).
pub const SHAPES: &str = "shapes:";

fn vec3_ok(v: &JsVal) -> bool {
	v.arr().is_some_and(|a| a.len() == 3 && a.iter().all(is_fin))
}
fn same(a: &JsVal, b: &JsVal) -> bool {
	strict_eq(a.get("prop"), b.get("prop")) && strict_eq(a.get("part"), b.get("part")) && strict_eq(a.get("joint"), b.get("joint")) && strict_eq(a.get("of"), b.get("of"))
}
fn index_of_joint(name: &str) -> Option<usize> {
	crate::rig::rig().index(name)
}
fn is_c(o: &Char, c: &Char) -> bool {
	o.id.is_some() && o.id == c.id
}
fn grip_is(g: &JsVal, c: &Char) -> bool {
	super::place::grip_is(g, c)
}
fn body_at(c: &Char, f: f64) -> Body {
	c.body.as_ref().and_then(|b| b.get(f as usize)).cloned().unwrap_or_default()
}

/// An own joint's frame as the current pass reads it.
fn own_frame(c: &Char, j: usize, f: f64, final_: bool) -> Res<(V3, Q)> {
	let b = body_at(c, f);
	let pose = match &c.solved {
		Some(p) => p.clone(),
		None => Pose::from_js(&super::size::solve_sized(&b, &mut Upper::default(), c.s.unwrap_or(f64::NAN))?),
	};
	let (pc, pq) = (pose_pos(&pose, j), pose_quat(&pose, j));
	let Some(pb) = c.prev_b.as_ref().filter(|_| !(final_ || c.solved_f == Some(f))) else { return Ok((pc, pq)) };
	let turn = q_y(b.yaw.unwrap_or(f64::NAN) - pb.yaw.unwrap_or(f64::NAN));
	let bp = b.p.as_ref().map(js_v3).unwrap_or([f64::NAN; 3]);
	let pbp = pb.p.as_ref().map(js_v3).unwrap_or([f64::NAN; 3]);
	Ok((add(bp, q_rotate(turn, sub(pc, pbp))), q_mul(turn, pq)))
}

/// What the shapes of a touch are read from (sourcesOf's shapes function, as words): the free props of a point
/// ({ free: [ids], body }), a prop ({ prop }), a body's drawn part ({ joint, of: id | null for the own body }).
fn shapes_fn(desc: JsVal) -> JsVal {
	JsVal::Fn(format!("{SHAPES}{}", json_str(&desc)), None)
}

/// The state a touch's shapes are read against.
pub struct TouchWorld<'a> {
	pub props: &'a Obj<Prop>,
	pub by_id: &'a Obj<Char>,
	pub figure: &'a JsVal,
}

/// Evaluates a shapes description of c's key (final: as they ended the frame; fr: the frame). env: the function values
/// env.toBody and env.inv, called through `call`.
pub fn eval_shapes(desc: &JsVal, c: &Char, w: &TouchWorld, env: &JsVal, final_: bool, fr: f64, call: &mut Caller) -> Res<JsVal> {
	let cs = c.s.unwrap_or(f64::NAN);
	if let Some(ids) = desc.get("free").arr() {
		let body = truthy(desc.get("body"));
		let mut out = Vec::new();
		for id in ids {
			let Some(p) = id.str().and_then(|k| w.props.get(k)) else { continue };
			for x in super::touch::prop_shapes(p, cs, final_)?.arr().unwrap_or(&[]) {
				if body {
					let sh = x.get("S");
					let mut s2 = sh.clone();
					let tc = call(env.get("toBody"), &[sh.get("c").clone()])?;
					obj_set(&mut s2, "c", tc);
					let inv = call(env.get("inv"), &[])?;
					let q = if truthy(&inv) { JsVal::from_q4(q_mul(js_q(&inv), js_q(sh.get("q")))) } else { sh.get("q").clone() };
					obj_set(&mut s2, "q", q);
					out.push(obj(vec![("S", s2), ("src", x.get("src").clone())]));
				} else {
					out.push(x.clone());
				}
			}
		}
		return Ok(JsVal::array(out));
	}
	if let Some(id) = desc.get("prop").str() {
		let p = w.props.get(id).ok_or_else(|| Thrown::Other("no prop".into()))?;
		return super::touch::prop_shapes(p, cs, final_);
	}
	let jn = js_n(desc.get("joint"));
	let own = desc.get("of").is_nullish();
	let o = if own { c.clone() } else { w.by_id.get(&js_str(desc.get("of"))).cloned().ok_or_else(|| Thrown::Other("no character".into()))? };
	let (fc, fq) = if own { own_frame(c, jn as usize, fr, final_)? } else { super::ride::joint_frame(&o, jn as usize, fr, final_)? };
	let look = if w.figure.is_nullish() { String::new() } else { js_str(w.figure) };
	let s = super::touch::part_shape(&look, jn, &obj(vec![("c", JsVal::from_v3(fc)), ("q", JsVal::from_q4(fq))]), o.s.unwrap_or(f64::NAN), cs)?;
	if !truthy(&s) {
		return Ok(JsVal::array(vec![]));
	}
	let mut src = s.get("src").clone();
	obj_set(&mut src, "of", if own { JsVal::Undef } else { o.id.clone().map(JsVal::Str).unwrap_or(JsVal::Undef) });
	Ok(JsVal::array(vec![obj(vec![("S", s.get("S").clone()), ("src", src)])]))
}

/// The sources a target can lie on (sourcesOf): { holding } | { own, on?, desc } | None.
enum Src {
	Holding(String),
	Shapes { own: bool, on: bool, desc: JsVal },
}
fn sources_of(c: &Char, i: usize, to: &JsVal, f: f64, w: &TouchWorld, keep: bool) -> Res<Option<Src>> {
	if !keep {
		let held = w.props.values().find(|p| {
			p.size.as_ref().is_some_and(truthy)
				&& match &p.grips {
					Some(g) if truthy(g) => g.arr().unwrap_or(&[]).iter().any(|g| grip_is(g, c) && js_n(g.get("i")) == i as f64),
					_ => matches!((&p.holder, &c.id), (Some(Some(h)), Some(id)) if h == id) && (p.hand.flatten().is_none() || p.hand.flatten() == Some(i as f64)),
				}
		});
		if let Some(held) = held {
			let gp = held.grips.as_ref().and_then(|g| g.arr()).and_then(|a| a.iter().find(|g| grip_is(g, c) && js_n(g.get("i")) == i as f64)).map(|g| g.get("point").clone()).filter(|x| !x.is_nullish());
			let point = match gp {
				Some(x) => js_str(&x),
				None => held.point.clone().unwrap_or("wrist".into()),
			};
			return Ok(Some(Src::Holding(point)));
		}
	}
	let is_arr = matches!(to, JsVal::Arr(_));
	if is_arr || vec3_ok(to.get("world")) {
		let cid = c.id.clone().unwrap_or("undefined".into());
		let mut free = Vec::new();
		for p in w.props.values() {
			if !(p.size.as_ref().is_some_and(truthy) && p.shown_keys.is_some()) {
				continue;
			}
			if !truthy(&JsVal::Num(super::prop_keys::shown_at(p, f)?)) {
				continue;
			}
			let same_holder = match (&p.holder, &c.id) {
				(None, None) => true,
				(Some(Some(h)), Some(id)) => h == id,
				_ => false,
			};
			let h = p.holder.clone().flatten();
			let mine = same_holder || h.unwrap_or_default().split('+').any(|x| x.starts_with(&format!("{cid}:")));
			if !mine {
				free.push(p.id.clone().map(JsVal::Str).unwrap_or(JsVal::Undef));
			}
		}
		return Ok(Some(Src::Shapes { own: is_arr, on: false, desc: obj(vec![("free", JsVal::array(free)), ("body", JsVal::Bool(is_arr))]) }));
	}
	let on_p = to.get("on").str().and_then(|k| w.props.get(k)).filter(|p| p.size.as_ref().is_some_and(truthy));
	let prop = match on_p {
		Some(p) => Some(p),
		None => to.get("prop").str().and_then(|k| w.props.get(k)).filter(|p| p.size.as_ref().is_some_and(truthy) && truthy(to.get("face"))),
	};
	if let Some(p) = prop {
		let key = w.props.0.iter().find(|(_, x)| std::ptr::eq(x, p)).map(|(k, _)| k.clone()).unwrap_or_default();
		return Ok(Some(Src::Shapes { own: false, on: truthy(to.get("face")), desc: obj(vec![("prop", JsVal::Str(key))]) }));
	}
	let joint = match to.get("joint") {
		JsVal::Str(n) => index_of_joint(n),
		_ if truthy(to.get("chest")) => Some(j::SPINE2),
		_ => None,
	};
	let o: Option<Char> = if truthy(to.get("joint")) {
		if truthy(to.get("of")) { w.by_id.get(&js_str(to.get("of"))).cloned() } else { Some(c.clone()) }
	} else if truthy(to.get("chest")) {
		w.by_id.get(&js_str(to.get("chest"))).cloned()
	} else {
		None
	};
	let Some(joint) = joint else { return Ok(None) };
	let Some(o) = o else { return Ok(None) };
	let own = is_c(&o, c) || (!truthy(to.get("of")) && truthy(to.get("joint")));
	if own && to.get("joint").str().is_some_and(|n| OWN[i].contains(&n)) {
		return Ok(None);
	}
	Ok(Some(Src::Shapes { own, on: truthy(to.get("chest")), desc: obj(vec![("joint", JsVal::Num(joint as f64)), ("of", if own { JsVal::Null } else { o.id.clone().map(JsVal::Str).unwrap_or(JsVal::Undef) })]) }))
}

/// `keyTouch(c, i, k, to, f, env, raw, keep)`: k.touch for hand i of c whose key k has target `to`, at the key's start.
/// env: { props, byId, figure, toBody, inv } (the last two function values, called through `call`).
pub fn key_touch(c: &Char, i: f64, k: &Key, to: &JsVal, f: f64, w: &TouchWorld, env: &JsVal, raw: &mut Callback, keep: bool, call: &mut Caller) -> Res<JsVal> {
	let iu = if i == 0.0 { 0 } else { 1 };
	if !truthy(to) || !matches!(to, JsVal::Obj(_) | JsVal::Arr(_)) || truthy(to.get("placing")) {
		return Ok(JsVal::Null);
	}
	let is_arr = matches!(to, JsVal::Arr(_));
	let points = super::touch::POINTS;
	let cid = c.id.clone().unwrap_or("undefined".into());
	let at_f = k.by.or(k.f).map(num_str).unwrap_or("undefined".into());
	let with = to.get("with");
	let with_ok = with.str().is_some_and(|w| points.contains(&w));
	if !is_arr && *with != JsVal::Undef && !with_ok {
		return Err(Thrown::Refusal(format!("engine-simple: {cid} pose at frame {at_f}: with wants {}, got {}", points.iter().map(|p| format!("\"{p}\"")).collect::<Vec<_>>().join(", "), json_str(with))));
	}
	let fg = to.get("fingers");
	let fg_ok = vec3_ok(fg) && len(js_v3(fg)) > 1e-9;
	if !is_arr && *fg != JsVal::Undef && !fg_ok {
		return Err(Thrown::Refusal(format!("engine-simple: {cid} pose at frame {at_f}: fingers wants [x, y, z], a direction in the body frame, got {}", json_str(fg))));
	}
	let word: Option<String> = if !is_arr && with_ok { with.str().map(|s| s.to_string()) } else { None };
	let fingers: Option<V3> = if !is_arr && fg_ok { Some(norm(js_v3(fg))) } else { None };
	let fingers_js = fingers.map(JsVal::from_v3).unwrap_or(JsVal::Null);
	if word.as_deref() == Some("wrist") && fingers.is_none() {
		return Ok(JsVal::Null);
	}
	let src = sources_of(c, iu, to, f, w, keep)?;
	let kind = word.clone().unwrap_or("palm".into());
	let plain = |word: &Option<String>| -> JsVal {
		if word.is_some() || fingers.is_some() {
			obj(vec![("kind", JsVal::Str(word.clone().unwrap_or("wrist".into()))), ("pick", JsVal::Null), ("fingers", fingers_js.clone())])
		} else {
			JsVal::Null
		}
	};
	let (own, on, desc) = match src {
		Some(Src::Holding(h)) => {
			let kk = word.clone().unwrap_or(h);
			return Ok(if kk == "wrist" && fingers.is_none() { JsVal::Null } else { obj(vec![("kind", JsVal::Str(kk)), ("pick", JsVal::Null), ("fingers", fingers_js.clone())]) });
		}
		None => return Ok(plain(&word)),
		Some(Src::Shapes { own, on, desc }) => (own, on, desc),
	};
	let x = js_v3(&raw(&[to.clone()]));
	let shapes = eval_shapes(&desc, c, w, env, false, f, call)?;
	if keep {
		let near = nearest_shape(&shapes, x)?;
		if !truthy(&near) {
			return Ok(near);
		}
		return Ok(obj(vec![("kind", JsVal::Str(kind)), ("pick", JsVal::Null), ("src", near.get("src").clone()), ("own", JsVal::Bool(own)), ("keep", JsVal::Bool(true)), ("shapes", shapes_fn(desc))]));
	}
	let cs = c.s.unwrap_or(f64::NAN);
	let b = body_at(c, f);
	let pose = match &c.pose {
		Some(p) => p.clone(),
		None => Pose::from_js(&super::size::solve_sized(&b, &mut Upper::default(), cs)?),
	};
	let xs = if own { x } else { js_v3(&call(env.get("toBody"), &[JsVal::from_v3(x)])?) };
	let fw = match fingers {
		Some(fv) => JsVal::from_v3(q_rotate(q_y(b.yaw.unwrap_or(f64::NAN)), fv)),
		None => JsVal::Null,
	};
	let tilt = c.tilt.clone().filter(truthy);
	let in_solve = match (&tilt, own) {
		(Some(t), false) => {
			let mut out = Vec::new();
			for x in shapes.arr().unwrap_or(&[]) {
				let sh = x.get("S");
				let mut s2 = sh.clone();
				obj_set(&mut s2, "c", call(env.get("toBody"), &[sh.get("c").clone()])?);
				obj_set(&mut s2, "q", JsVal::from_q4(q_mul(js_q(t.get("inv")), js_q(sh.get("q")))));
				out.push(obj(vec![("S", s2), ("src", x.get("src").clone())]));
			}
			JsVal::array(out)
		}
		_ => shapes.clone(),
	};
	let sh = pose_pos(&pose, ARM[iu]);
	let fore = super::solve::fore_at(i, sh, pose_quat(&pose, j::SPINE2), xs, cs)?;
	let near = if on { JsVal::Num(f64::INFINITY) } else { JsVal::Undef };
	let pick = super::touch::pick_touch(&in_solve, xs, HAND[iu] as f64, &kind, cs, sh, fore, &fw, &near)?;
	if !truthy(&pick) {
		return Ok(plain(&word));
	}
	Ok(obj(vec![
		("kind", JsVal::Str(kind)),
		("pick", pick.clone()),
		("src", pick.get("src").clone()),
		("own", JsVal::Bool(own)),
		("fingers", fingers_js),
		("shapes", shapes_fn(desc)),
		("near", JsVal::Num(if on { f64::INFINITY } else { super::touch::MARGIN })),
		("s", JsVal::Num(cs)),
	]))
}

/// `keepPlace(c, i, t, x, pose)`: a hold's keep place: the point of the held prop where `x` meets it from the hand's
/// meeting point now (the place itself where the prop's shape is not known).
pub fn keep_place(c: &Char, i: f64, t: &JsVal, x: V3, pose: Option<&Pose>, call: &mut Caller) -> Res<V3> {
	let shapes = call(t.get("shapes"), &[JsVal::Bool(false)])?;
	let s = shapes.arr().unwrap_or(&[]).iter().find(|s| same(s.get("src"), t.get("src"))).map(|s| s.get("S").clone());
	match (s, pose) {
		(Some(s), Some(pose)) if truthy(&s) => {
			let m = super::touch::meet_point(pose, i, &js_str(t.get("kind")), c.s.unwrap_or(f64::NAN))?;
			super::touch::toward_on(&s, x, m)
		}
		_ => Ok(x),
	}
}

fn fade_of(t: &JsVal, s: &JsVal, x: V3, sc: f64) -> Res<f64> {
	let d = super::touch::dist_to(s, x)?;
	let near = js_n(t.get("near")) * sc;
	Ok(if d <= near { 1.0 } else if d >= 2.0 * near { 0.0 } else { (2.0 * near - d) / near })
}
fn dir_body(c: &Char, v: V3) -> V3 {
	match c.tilt.as_ref().filter(|t| truthy(t)) {
		Some(t) => q_rotate(js_q(t.get("inv")), v),
		None => v,
	}
}
fn tilt_of(c: &Char) -> JsVal {
	c.tilt.clone().unwrap_or(JsVal::Undef)
}

/// frameTouch: U.hands[i].touch of frame f for a key k with k.touch t.
fn frame_touch(c: &Char, i: usize, k: &Key, t: &JsVal, h: &mut HandU, f: f64, raw: &mut dyn FnMut(bool) -> Res<V3>, call: &mut Caller) -> Res<()> {
	let kind = js_str(t.get("kind"));
	let po = super::touch::point_of(HAND[i] as f64, &kind)?;
	let b = body_at(c, f);
	let l0 = if truthy(t.get("fingers")) { JsVal::from_v3(dir_body(c, q_rotate(q_y(b.yaw.unwrap_or(f64::NAN)), js_v3(t.get("fingers"))))) } else { t.get("fingers").clone() };
	let from_d = match &k.from_d {
		Some(Some(q)) => JsVal::from_q4(*q),
		_ => JsVal::Null,
	};
	let w = h.w.unwrap_or(1.0);
	h.touch = Some(obj(vec![("kind", JsVal::Str(kind.clone())), ("off", if kind == "wrist" { JsVal::Null } else { po.get("off").clone() }), ("F", po.get("F").clone()), ("m", JsVal::Null), ("L", l0.clone()), ("w", JsVal::Num(w)), ("fromD", from_d)]));
	if !truthy(t.get("pick")) || !matches!(h.to, Some(Some(_))) {
		return Ok(());
	}
	let shapes = call(t.get("shapes"), &[JsVal::Bool(false), JsVal::Num(f)])?;
	let Some(s) = shapes.arr().unwrap_or(&[]).iter().find(|s| same(s.get("src"), t.get("src"))).map(|s| s.get("S").clone()) else { return Ok(()) };
	if !truthy(&s) {
		return Ok(());
	}
	let x = raw(false)?;
	let now = super::touch::touch_now(t.get("pick"), &s, x)?;
	let own = truthy(t.get("own"));
	let tilt = tilt_of(c);
	let into = |p: V3| if own { p } else { to_body_at(&tilt, p) };
	let fade = fade_of(t, &s, x, c.s.unwrap_or(f64::NAN))?;
	let np = into(js_v3(now.get("p")));
	let hto = h.to.clone().flatten().unwrap();
	h.to = Some(Some(if fade >= 1.0 { np } else { mix_v(hto, np, fade) }));
	let dir = |v: V3| if own { v } else { dir_body(c, v) };
	let m = JsVal::from_v3(dir(js_v3(now.get("m"))));
	let l = if !l0.is_nullish() { l0 } else if truthy(now.get("L")) { JsVal::from_v3(dir(js_v3(now.get("L")))) } else { now.get("L").clone() };
	let tch = h.touch.as_mut().unwrap();
	obj_set(tch, "m", m);
	obj_set(tch, "L", l);
	obj_set(tch, "fade", JsVal::Num(fade));
	obj_set(tch, "pull", JsVal::Num(w * fade));
	Ok(())
}

/// The place of a touch key's meeting point as the target and its thing ended frame f, in the solved space.
fn final_touch(t: &JsVal, raw: &mut dyn FnMut(bool) -> Res<V3>, tilt: &JsVal, f: f64, call: &mut Caller) -> Res<Option<V3>> {
	if !truthy(t.get("pick")) {
		return Ok(None);
	}
	let shapes = call(t.get("shapes"), &[JsVal::Bool(true), JsVal::Num(f)])?;
	let Some(s) = shapes.arr().unwrap_or(&[]).iter().find(|s| same(s.get("src"), t.get("src"))).map(|s| s.get("S").clone()) else { return Ok(None) };
	if !truthy(&s) {
		return Ok(None);
	}
	let x = raw(true)?;
	let now = super::touch::touch_now(t.get("pick"), &s, x)?;
	let p = mix_v(x, js_v3(now.get("p")), fade_of(t, &s, x, js_n(t.get("s")))?);
	Ok(Some(if truthy(t.get("own")) { p } else { to_body_at(tilt, p) }))
}

/// `toBody(T, p)`: a world point into the space the pose of a body tilted T is solved in.
pub fn to_body(t: &JsVal, p: V3) -> Res<V3> {
	Ok(to_body_at(t, p))
}
fn to_body_at(t: &JsVal, p: V3) -> V3 {
	if !truthy(t) {
		return p;
	}
	let pivot = js_v3(t.get("pivot"));
	add(pivot, q_rotate(js_q(t.get("inv")), sub(sub(p, js_v3(t.get("shift"))), pivot)))
}

fn raw_args(c: &Char, i: usize, to: &JsVal, f: f64, final_: bool) -> Vec<JsVal> {
	vec![c.id.clone().map(JsVal::Str).unwrap_or(JsVal::Undef), JsVal::Num(i as f64), to.clone(), JsVal::Num(f), JsVal::Bool(final_)]
}

/// `handTouch(c, i, k, h, f, rawOf)`: U.hands[i].touch of c's key k on frame f. rawOf(c id, i, to, f, final): the
/// target's point (engine.js).
pub fn hand_touch(c: &Char, i: f64, k: &Key, h: &mut HandU, f: f64, raw_of: &mut Callback, call: &mut Caller) -> Res<()> {
	let iu = if i == 0.0 { 0 } else { 1 };
	if let Some(t) = k.touch.as_ref().filter(|t| truthy(t)) {
		let to = k.to.clone().unwrap_or(JsVal::Undef);
		let mut raw = |final_: bool| -> Res<V3> { Ok(js_v3(&raw_of(&raw_args(c, iu, &to, f, final_)))) };
		return frame_touch(c, iu, k, t, h, f, &mut raw, call);
	}
	if let Some(Some(fd)) = &k.from_d {
		h.touch = Some(obj(vec![("kind", JsVal::Str("wrist".into())), ("off", JsVal::Null), ("F", JsVal::Null), ("m", JsVal::Null), ("L", JsVal::Null), ("w", h.w.map(JsVal::Num).unwrap_or(JsVal::Undef)), ("fromD", JsVal::from_q4(*fd))]));
		return Ok(());
	}
	let to = k.to.clone().unwrap_or(JsVal::Undef);
	if truthy(to.get("placing")) && truthy(to.get("kind")) && to.get("kind").str() != Some("wrist") {
		let kind = js_str(to.get("kind"));
		let off = super::touch::point_of(HAND[iu] as f64, &kind)?.get("off").clone();
		h.touch = Some(obj(vec![("kind", JsVal::Str(kind)), ("off", off), ("F", JsVal::Null), ("m", JsVal::Null), ("L", JsVal::Null), ("w", h.w.map(JsVal::Num).unwrap_or(JsVal::Undef)), ("fromD", JsVal::Null)]));
	}
	Ok(())
}

/// `meetPoints(c, U)`: after c's solve on a frame, the point of each hand that meets its target (c.solved.points).
pub fn meet_points(c: &mut Char, u: &Upper) -> Res<()> {
	let hands = u.hands.clone().unwrap_or_default();
	let off = |h: &HandU| h.touch.as_ref().is_some_and(|t| truthy(t.get("off")));
	if !hands.iter().any(off) {
		return Ok(());
	}
	let solved = c.solved.clone().unwrap_or_default();
	let cs = c.s.unwrap_or(f64::NAN);
	let mut pts = Vec::new();
	for (i, h) in hands.iter().enumerate() {
		if off(h) {
			let t = h.touch.as_ref().unwrap();
			let m = super::touch::meet_point(&solved, i as f64, &js_str(t.get("kind")), cs)?;
			let w = if t.get("pull").is_nullish() { js_n(t.get("w")) } else { js_n(t.get("pull")) };
			pts.push(JsVal::from_v3(mix_v(pose_pos(&solved, HAND[i]), m, w)));
		} else {
			pts.push(JsVal::Null);
		}
	}
	c.solved.get_or_insert_with(Pose::default).points = Some(JsVal::array(pts));
	Ok(())
}

/// `touchReach(c, row, f, rawOf, entry)`: c's reach row of frame f with each hand whose target follows its thing
/// measured at its place on that thing's surface as it ended the frame.
pub fn touch_reach(c: &Char, row: &mut JsVal, f: f64, raw_of: &mut Callback, entry: &mut Callback, call: &mut Caller) -> Res<()> {
	let hands = c.u.as_ref().and_then(|u| u.hands.clone()).unwrap_or_default();
	let tilt = tilt_of(c);
	for (i, h) in hands.iter().enumerate() {
		let ri = row.get(&i.to_string()).clone();
		let tk = h.tk.clone().unwrap_or(JsVal::Undef);
		if !(truthy(&ri) && h.self_.as_ref().is_some_and(truthy) && truthy(tk.get("touch").get("pick"))) {
			continue;
		}
		let to = tk.get("to").clone();
		let mut raw = |final_: bool| -> Res<V3> { Ok(js_v3(&raw_of(&raw_args(c, i, &to, f, final_)))) };
		let Some(t) = final_touch(tk.get("touch"), &mut raw, &tilt, f, call)? else { continue };
		let e = entry(&[c.id.clone().map(JsVal::Str).unwrap_or(JsVal::Undef), JsVal::Num(i as f64), ri.get("key").clone(), JsVal::from_v3(t)]);
		let mut n = ri.clone();
		if let JsVal::Obj(fields) = &e {
			for (k, v) in fields.iter() {
				obj_set(&mut n, k, v.clone());
			}
		}
		arr_mut(row)[i] = n;
	}
	Ok(())
}

/// The label of what a touch is on: a prop id (with its part), or a body's joint.
fn touch_on(t: &JsVal) -> JsVal {
	let src = t.get("src");
	if !truthy(src) {
		return JsVal::Null;
	}
	if truthy(src.get("prop")) {
		let part = if truthy(src.get("part")) { format!(".{}", js_str(src.get("part"))) } else { String::new() };
		return JsVal::Str(format!("{}{part}", js_str(src.get("prop"))));
	}
	JsVal::Str(format!("{}.{}", js_str(&or_else(src.get("of"), JsVal::Str("self".into()))), js_str(src.get("joint"))))
}

/// `touchLog(c, f, aux)`: after frame f of c, what is left on each surface a hand meets once its key's blend has
/// ended (aux.touch[who][f]), and per key the most left (c.touches).
pub fn touch_log(c: &mut Char, f: f64, aux: &mut Aux) -> Res<()> {
	let hands = c.u.as_ref().and_then(|u| u.hands.clone()).unwrap_or_default();
	let touched = c.solved.as_ref().and_then(|s| s.touched.clone()).unwrap_or(JsVal::Undef);
	let row: Vec<JsVal> = hands.iter().enumerate().map(|(i, h)| {
		let t = touched.get(&i.to_string());
		if truthy(t) && h.done == Some(true) {
			let mut e = t.clone();
			obj_set(&mut e, "on", touch_on(h.tk.as_ref().map(|x| x.get("touch")).unwrap_or(&JsVal::Undef)));
			obj_set(&mut e, "with", h.touch.as_ref().map(|x| x.get("kind").clone()).unwrap_or(JsVal::Undef));
			obj_set(&mut e, "key", h.key.map(JsVal::Num).unwrap_or(JsVal::Undef));
			e
		} else {
			JsVal::Null
		}
	}).collect();
	if !row.iter().any(truthy) {
		return Ok(());
	}
	let id = c.id.clone().unwrap_or("undefined".into());
	let touch = aux.touch.get_or_insert_with(|| JsVal::object(Vec::new()));
	let list = arr_mut(obj_mut(touch, &id));
	let fi = f as usize;
	while list.len() <= fi {
		list.push(JsVal::Null);
	}
	list[fi] = JsVal::array(row.clone());
	for (i, e) in row.iter().enumerate() {
		if !truthy(e) || e.get("off").is_nullish() {
			continue;
		}
		let k = format!("{i}/{}", js_str(e.get("key")));
		let map = c.touches.get_or_insert_with(|| JsVal::map(Vec::new()));
		if !matches!(map, JsVal::Map(_)) {
			*map = JsVal::map(Vec::new());
		}
		let JsVal::Map(items) = map else { unreachable!() };
		match items.iter_mut().find(|(x, _)| x.str() == Some(k.as_str())) {
			Some((_, was)) => {
				let o = max(js_n(was.get("off")), js_n(e.get("off")));
				obj_set(was, "off", JsVal::Num(o));
			}
			None => items.push((JsVal::Str(k), obj(vec![("hand", JsVal::Num(i as f64)), ("from", e.get("key").clone()), ("on", e.get("on").clone()), ("with", e.get("with").clone()), ("off", e.get("off").clone())]))),
		}
	}
	Ok(())
}

/// `touchNotes(notes, aux)`: the engine's notes with the hand's line made true where a hand met a surface.
pub fn touch_notes(notes: &Vec<String>, aux: &Aux) -> Res<Vec<String>> {
	if !aux.touch.as_ref().is_some_and(truthy) {
		return Ok(notes.clone());
	}
	Ok(notes.iter().map(|n| if n.starts_with("no fingers:") { "no fingers: a hand is one box, along the forearm except where it meets a surface or holds".to_string() } else { n.clone() }).collect())
}

/// The function values of a trace sample, answered from their recorded calls (one counter per slot).
pub fn slots_caller(call: &Call) -> impl FnMut(&JsVal, &[JsVal]) -> Res<JsVal> {
	let mut slots: HashMap<usize, Box<Callback<'static>>> = HashMap::new();
	for k in 0..64 {
		slots.insert(k, call.recorded(k));
	}
	move |fv: &JsVal, args: &[JsVal]| -> Res<JsVal> {
		match fv {
			JsVal::Fn(_, Some(slot)) => Ok(slots.get_mut(slot).map(|cb| cb(args)).unwrap_or(JsVal::Undef)),
			_ => Ok(JsVal::Undef),
		}
	}
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("handTouch", |call: &mut Call| {
	let c: Char = call.arg(0);
	let i: f64 = call.arg(1);
	let k: Key = call.arg(2);
	let mut h: HandU = call.arg(3);
	let f: f64 = call.arg(4);
	let mut raw_of = call.callback(5);
	let mut caller = slots_caller(call);
	let result_ = hand_touch(&c, i, &k, &mut h, f, &mut raw_of, &mut caller);
	call.put(3, &h);
	call.done(result_)
	}),
	("keepPlace", |call: &mut Call| {
	let c: Char = call.arg(0);
	let i: f64 = call.arg(1);
	let t: JsVal = call.arg(2);
	let x: V3 = call.arg(3);
	let pose: Option<Pose> = call.arg(4);
	let mut caller = slots_caller(call);
	call.done(keep_place(&c, i, &t, x, pose.as_ref(), &mut caller))
	}),
	("keyTouch", |call: &mut Call| {
	let c: Char = call.arg(0);
	let i: f64 = call.arg(1);
	let k: Key = call.arg(2);
	let to: JsVal = call.arg(3);
	let f: f64 = call.arg(4);
	let env: JsVal = call.arg(5);
	let mut raw = call.callback(6);
	let keep: bool = call.arg(7);
	let props = super::line_point::props_in(env.get("props"));
	let by_id: Obj<Char> = FromJs::from_js(env.get("byId"));
	let figure = env.get("figure").clone();
	let w = TouchWorld { props: &props, by_id: &by_id, figure: &figure };
	let mut caller = slots_caller(call);
	let result_ = key_touch(&c, i, &k, &to, f, &w, &env, &mut raw, keep, &mut caller);
	// An unposed hand solves the plain body. The JS leaves its reach cache on the shared input;
	// the solver uses a local copy. Reconstruct those observable writes with the same calculation.
	if result_.is_ok() && !keep && c.pose.is_none() {
		if let Some(mark) = call.args[0].at_mut(&format!("/body/{}/reach", f as usize)) {
			if truthy(mark.get("set")) {
				if let Err(err) = super::solve::travel_lower(mark, body_at(&c, f).yaw.unwrap_or_default(), [0.0; 3], 0.0, 0.0) {
					call.done::<JsVal>(Err(err));
					return;
				}
			}
		}
	}
	call.done(result_)
	}),
	("meetPoints", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let u: Upper = call.arg(1);
	let result_ = meet_points(&mut c, &u);
	call.put(0, &c);
	call.done(result_)
	}),
	("toBody", |call: &mut Call| {
	let t: JsVal = call.arg(0);
	let p: V3 = call.arg(1);
	call.done(to_body(&t, p))
	}),
	("touchLog", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let f: f64 = call.arg(1);
	let mut aux: Aux = call.arg(2);
	let result_ = touch_log(&mut c, f, &mut aux);
	call.put(0, &c);
	if let Some(t) = &aux.touch {
		let mut a = call.args[2].clone();
		obj_set(&mut a, "touch", t.clone());
		call.args[2] = a;
	}
	call.done(result_)
	}),
	("touchNotes", |call: &mut Call| {
	let notes: Vec<String> = call.arg(0);
	let aux: Aux = call.arg(1);
	call.done(touch_notes(&notes, &aux))
	}),
	("touchReach", |call: &mut Call| {
	let c: Char = call.arg(0);
	let mut row: JsVal = call.arg(1);
	let f: f64 = call.arg(2);
	let mut raw_of = call.callback(3);
	let mut entry = call.callback(4);
	let mut caller = slots_caller(call);
	let result_ = touch_reach(&c, &mut row, f, &mut raw_of, &mut entry, &mut caller);
	call.args[1] = row;
	call.done(result_)
	}),
	]
}
