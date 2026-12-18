//! engine-simple/share.js (239 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion share` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

use super::prop_frame::{arr_mut, js_n, js_q, js_str, js_v3, obj, obj_set, or_else, strict_eq, truthy, PAD};
use super::take::{nearest_shape, pose_pos, pose_quat};
use crate::rig::j;

const HAND: [usize; 2] = [j::LEFT_HAND, j::RIGHT_HAND];
const ARM: [usize; 2] = [j::LEFT_ARM, j::RIGHT_ARM];
const SIDE: [&str; 2] = ["L", "R"];
const END: [usize; 6] = [j::LEFT_HAND, j::RIGHT_HAND, j::LEFT_FOOT, j::RIGHT_FOOT, j::LEFT_FORE_ARM, j::RIGHT_FORE_ARM];
const STIFF: f64 = 0.005;

/// A grip's character id (the port keeps a grip's `c` as { id }; the JS, the character itself).
fn gid(g: &JsVal) -> String {
	js_str(g.get("c").get("id"))
}
fn gi(g: &JsVal) -> usize {
	if js_n(g.get("i")) == 0.0 { 0 } else { 1 }
}
fn grips(p: &Prop) -> Vec<JsVal> {
	match &p.grips {
		Some(JsVal::Arr(a)) => a.to_vec(),
		_ => Vec::new(),
	}
}
fn has_grips(p: &Prop) -> bool {
	p.grips.as_ref().is_some_and(truthy)
}
fn char_ref(c: &Char) -> JsVal {
	obj(vec![("id", c.id.clone().map(JsVal::Str).unwrap_or(JsVal::Undef))])
}
fn holder_of(p: &Prop) -> Option<String> {
	p.holder.clone().flatten()
}

/// `startFrame(props, f, byId)`: each prop's place and turn at the start of the frame, after its keys and with its
/// riders on their carriers.
pub fn start_frame(props: &mut Obj<Prop>, f: f64, by_id: &Obj<Char>) -> Res<()> {
	super::ride::move_riders(props, f, by_id, false)?;
	for (_, p) in props.0.iter_mut() {
		let c = p.c.ok_or_else(|| Thrown::Other("Cannot read properties of undefined (reading 'slice')".into()))?;
		let q = p.q.ok_or_else(|| Thrown::Other("Cannot read properties of undefined (reading 'slice')".into()))?;
		p.at0 = Some(obj(vec![("c", JsVal::from_v3(c)), ("q", JsVal::from_q4(q))]));
		p.at1 = Some(JsVal::Null);
	}
	Ok(())
}

/// `onPoint(props, to, final)`: a world point on prop `to.on` ({on, at}) as the current pass reads the prop (a line:
/// at = metres along it); final: as it ended this frame.
pub fn on_point(props: &Obj<Prop>, lines: Option<&super::line_point::Lines>, to: &JsVal, final_: bool) -> Res<V3> {
	use super::prop_frame::{js_str, js_n, js_q, js_v3, json_str};
	let on = to.get("on");
	let key = match on {
		JsVal::Str(s) => Some(s.clone()),
		JsVal::Num(n) => Some(num_str(*n)),
		_ => None,
	};
	let p = key.as_ref().and_then(|k| props.get(k));
	if p.is_none() {
		if let (Some(k), Some(lines)) = (key.as_ref(), lines) {
			if let Some((_, l)) = lines.iter().find(|(x, _)| x == k) {
				return super::line_point::line_point(l, js_n(to.get("at")));
			}
		}
	}
	let Some(p) = p else {
		return Err(Thrown::Refusal(format!("engine-simple: {{on: {}}} wants a prop id; props: {}", json_str(on), props.keys().collect::<Vec<_>>().join(", "))));
	};
	let (c, q) = if final_ {
		(p.c.unwrap_or([f64::NAN; 3]), p.q.unwrap_or([f64::NAN; 4]))
	} else {
		match (&p.at1, &p.at0) {
			(Some(s), _) if !s.is_nullish() => (js_v3(s.get("c")), js_q(s.get("q"))),
			(_, Some(s)) if !s.is_nullish() => (js_v3(s.get("c")), js_q(s.get("q"))),
			_ => (p.c.unwrap_or([f64::NAN; 3]), p.q.unwrap_or([f64::NAN; 4])),
		}
	};
	let _ = js_str;
	let at = if to.get("at").is_nullish() { [0.0; 3] } else { js_v3(to.get("at")) };
	Ok(add(c, q_rotate(q, at)))
}

/// The joint index of a name, or the engine's refusal.
fn joint_of(name: &JsVal) -> Res<usize> {
	let n = name.str().and_then(|s| crate::rig::rig().index(s));
	n.ok_or_else(|| Thrown::Refusal(format!("engine-simple: unknown joint \"{}\"; want one of {}", super::prop_frame::js_str(name), crate::rig::rig().joints.join(", "))))
}

/// `otherPoint(byId, to, f, final)`: a world point on another character's joint ({joint, at, of}).
pub fn other_point(by_id: &Obj<Char>, to: &JsVal, f: f64, final_: bool) -> Res<V3> {
	use super::prop_frame::{js_v3, json_str};
	let o = to.get("of").str().and_then(|k| by_id.get(k));
	let j = joint_of(to.get("joint"))?;
	let Some(o) = o else {
		return Err(Thrown::Refusal(format!("engine-simple: {{joint, of: {}}} wants a character id; characters: {}", json_str(to.get("of")), by_id.keys().collect::<Vec<_>>().join(", "))));
	};
	let (c, q) = super::ride::joint_frame(o, j, f, final_)?;
	let at = if to.get("at").is_nullish() { [0.0; 3] } else { js_v3(to.get("at")) };
	Ok(add(c, q_rotate(q, at)))
}

/// `otherReach(c, row, byId, props, f, toBody, entry)`: c's reach row made again where a limb's target is on another
/// body or on a prop, against that body or prop as it ended this frame. entry: None for the plain entry.
pub fn other_reach(c: &Char, row: &mut JsVal, by_id: &Obj<Char>, props: &Obj<Prop>, lines: Option<&super::line_point::Lines>, f: f64, to_body: &mut Callback, entry: Option<&mut Callback>) -> Res<()> {
	let cid = c.id.clone().map(JsVal::Str).unwrap_or(JsVal::Undef);
	let aims = |o: Option<&Char>| -> bool {
		let Some(o) = o else { return false };
		let Some(u) = &o.u else { return false };
		let mut ts: Vec<JsVal> = Vec::new();
		for h in u.hands.iter().flatten() {
			ts.push(h.self_.clone().unwrap_or(JsVal::Undef));
			ts.push(h.elbow.as_ref().map(|e| e.get("self").clone()).unwrap_or(JsVal::Undef));
		}
		for ft in u.feet.iter().flatten() {
			ts.push(ft.as_ref().and_then(|x| x.self_.clone()).unwrap_or(JsVal::Undef));
		}
		ts.iter().any(|t| strict_eq(t.get("of"), &cid))
	};
	let mut entry = entry;
	let hands = c.u.as_ref().and_then(|u| u.hands.clone()).unwrap_or_default();
	let feet = c.u.as_ref().and_then(|u| u.feet.clone()).unwrap_or_default();
	let mut at = |k: usize, to: &JsVal, offset: &JsVal, row: &mut JsVal| -> Res<()> {
		let rk = row.get(&k.to_string()).clone();
		if !truthy(&rk) || !(truthy(to.get("of")) || truthy(to.get("on"))) {
			return Ok(());
		}
		let end = if truthy(to.get("of")) { other_point(by_id, to, f, true)? } else { on_point(props, lines, to, true)? };
		let key = rk.get("key").clone();
		let p = if truthy(offset) { add(end, js_v3(offset)) } else { end };
		let t = js_v3(&to_body(&[JsVal::from_v3(p)]));
		let wrist = k >= 4 && hands.get(k - 4).is_some_and(|h| matches!(h.to, Some(Some(_))));
		let drift = if truthy(rk.get("t")) { JsVal::Num(len(sub(js_v3(rk.get("t")), t))) } else { rk.get("t").clone() };
		let on = or_else(to.get("of"), to.get("on").clone());
		let back = truthy(to.get("of")) && aims(to.get("of").str().and_then(|k| by_id.get(k)));
		let facts = obj(vec![("slow", rk.get("slow").clone()), ("floor", rk.get("floor").clone()), ("wrist", JsVal::Bool(wrist)), ("drift", drift), ("on", on), ("back", JsVal::Bool(back))]);
		let e = match entry.as_mut() {
			Some(cb) => cb(&[cid.clone(), JsVal::Num(k as f64), key, JsVal::from_v3(t), facts]),
			None => {
				let solved = c.solved.clone().unwrap_or_default();
				obj(vec![("key", key), ("d", JsVal::Num(len(sub(pose_pos(&solved, END[k]), t))))])
			}
		};
		arr_mut(row)[k] = e;
		Ok(())
	};
	for (i, h) in hands.iter().enumerate() {
		let offset = super::line_point::more_get(&h.more, "offset").clone();
		at(i, h.self_.as_ref().unwrap_or(&JsVal::Undef), &offset, row)?;
		let es = h.elbow.as_ref().map(|e| e.get("self").clone()).unwrap_or(JsVal::Undef);
		at(4 + i, &es, &JsVal::Undef, row)?;
	}
	for (i, ft) in feet.iter().enumerate() {
		let s = ft.as_ref().and_then(|x| x.self_.clone()).unwrap_or(JsVal::Undef);
		at(2 + i, &s, &JsVal::Undef, row)?;
	}
	Ok(())
}

/// A new grip g's place for a point of the hand other than the wrist (prop frame).
fn surface_of(p: &Prop, g: &JsVal, cs: f64, x: V3) -> Res<V3> {
	let shapes = super::touch::prop_shapes(p, cs, true)?;
	let (pc, pq) = (p.c.unwrap_or([f64::NAN; 3]), p.q.unwrap_or([f64::NAN; 4]));
	let ask = if truthy(g.get("ask")) { Some(add(pc, q_rotate(pq, js_v3(g.get("ask"))))) } else { None };
	let y = ask.unwrap_or(x);
	let s = nearest_shape(&shapes, y)?;
	let sh = s.get("S");
	let w = match ask {
		Some(a) => super::touch::toward_on(sh, a, x)?,
		None => super::touch::nearest_on(sh, x)?,
	};
	Ok(q_rotate(q_conj(pq), sub(w, pc)))
}
fn mean(list: &[V3]) -> V3 {
	let mut s = [0.0; 3];
	for v in list {
		s = add(s, *v);
	}
	mul(s, 1.0 / list.len() as f64)
}
fn held_turn(q0: Q, g: &[V3], p: &[V3], spun: f64) -> Q {
	let q1 = fit_turn(q_mul(q_y(spun), q0), g, p);
	if g.is_empty() {
		return q1;
	}
	let (mut a, mut b) = (g[0], g[0]);
	for x in g {
		for y in g {
			if len(sub(*x, *y)) > len(sub(a, b)) {
				a = *x;
				b = *y;
			}
		}
	}
	if len(sub(a, b)) < 1e-6 {
		return q1;
	}
	let l = norm(sub(b, a));
	let level = |q: Q| min(1.0, max(0.0, (0.97 - q_rotate(q, l)[1].abs()) / 0.07));
	let k = level(q0) * level(q1);
	if k > 0.0 { fit_turn(q_mul(q_axis_angle(q_rotate(q1, l), k * wrap(roll_of(q0, l) - roll_of(q1, l))), q1), g, p) } else { q1 }
}
fn roll_of(q: Q, l: V3) -> f64 {
	let ll = q_rotate(q, l);
	let u = q_rotate(q, cross(l, if l[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }));
	let up = [-ll[0] * ll[1], 1.0 - ll[1] * ll[1], -ll[2] * ll[1]];
	let w = sub(u, mul(ll, dot(ll, u)));
	atan2(dot(cross(up, w), ll), dot(up, w))
}
fn fit_turn(q0: Q, g: &[V3], p: &[V3]) -> Q {
	let rf = q0;
	let gc = mean(g);
	let pc = mean(p);
	let mut q = q0;
	for _ in 0..12 {
		let mut a = [[0.0; 3]; 3];
		let mut b = [0.0; 3];
		for (n, gi) in g.iter().enumerate() {
			let r = q_rotate(q, sub(*gi, gc));
			let t = sub(p[n], pc);
			let rr = dot(r, r);
			let rt = cross(r, t);
			for x in 0..3 {
				b[x] += rt[x];
				for y in 0..3 {
					a[x][y] += (if x == y { rr } else { 0.0 }) - r[x] * r[y];
				}
			}
		}
		let lambda = 1e-9 + STIFF * (a[0][0] + a[1][1] + a[2][2]);
		let off = turn_of(q_mul(q, q_conj(rf)));
		for x in 0..3 {
			a[x][x] += lambda;
			b[x] -= lambda * off[x];
		}
		let w = solve3(&a, &b);
		let an = len(w);
		if an < 1e-10 {
			break;
		}
		q = q_mul(q_axis_angle(mul(w, 1.0 / an), min(an, 1.0)), q);
	}
	q
}
fn turn_of(q: Q) -> V3 {
	let s = if q[3] < 0.0 { -1.0 } else { 1.0 };
	let v = [q[0] * s, q[1] * s, q[2] * s];
	let l = len(v);
	if l < 1e-12 { [0.0; 3] } else { mul(v, 2.0 * atan2(l, q[3] * s) / l) }
}
fn det3(m: &[[f64; 3]; 3]) -> f64 {
	m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}
fn solve3(a: &[[f64; 3]; 3], b: &[f64; 3]) -> V3 {
	let d = det3(a);
	if d.abs() < 1e-18 {
		return [0.0; 3];
	}
	let mut out = [0.0; 3];
	for k in 0..3 {
		let mut m = *a;
		for x in 0..3 {
			m[x][k] = b[x];
		}
		out[k] = det3(&m) / d;
	}
	out
}

/// The grips of a trace's props with each grip's `c` the character it names, as the JS holds it (the chars given:
/// the port's characters as they ended the call).
fn grips_out(props: &mut JsVal, chars: &[JsVal]) {
	if let JsVal::Obj(fields) = props {
		for (k, p) in fields.iter_mut() {
			if k == super::line_point::LINES_KEY {
				continue;
			}
			if let JsVal::Obj(pf) = p {
				if let Some((_, JsVal::Arr(gs))) = pf.iter_mut().find(|(n, _)| n == "grips") {
					for g in gs.iter_mut() {
						let id = g.get("c").get("id").clone();
						if let Some(c) = chars.iter().find(|c| strict_eq(c.get("id"), &id)) {
							obj_set(g, "c", c.clone());
						}
					}
				}
			}
		}
	}
}

/// `shareEvent(p, c, e, f, byId)`: the shared side of a prop event of character c at frame f; true when it is handled
/// here, false lets engine.js run it as a single holder's.
pub fn share_event(p: &mut Prop, c: &mut Char, e: &mut JsVal, f: f64, by_id: &mut Obj<Char>) -> Res<bool> {
	let cid = c.id.clone();
	let alone = |p: &Prop, own: bool| -> Res<Vec<JsVal>> {
		let Some(o) = holder_of(p).and_then(|h| by_id.get(&h).cloned()) else { return Ok(vec![]) };
		if o.id == cid && p.hand.flatten().is_none() && !own {
			return Ok(vec![]);
		}
		let point = p.point.clone().unwrap_or("wrist".into());
		let hands: Vec<usize> = match p.hand.flatten() {
			Some(h) => vec![if h == 0.0 { 0 } else { 1 }],
			None => vec![0, 1],
		};
		let mut out = Vec::new();
		for i in hands {
			let (g, hq) = match &o.world {
				Some(w) => {
					let m = super::touch::meet_point(w, i as f64, &point, o.s.unwrap_or(f64::NAN))?;
					(JsVal::from_v3(q_rotate(q_conj(p.q.unwrap_or([f64::NAN; 4])), sub(m, p.c.unwrap_or([f64::NAN; 3])))), JsVal::from_q4(pose_quat(w, HAND[i])))
				}
				None => (JsVal::Undef, JsVal::Undef),
			};
			out.push(obj(vec![("c", char_ref(&o)), ("i", JsVal::Num(i as f64)), ("key", JsVal::Num(p.taken_at.unwrap_or(f))), ("ask", JsVal::Null), ("here", JsVal::Bool(true)), ("g", g), ("hq", hq), ("took", obj(vec![("f", JsVal::Num(-1.0)), ("d", JsVal::Num(0.0))])), ("point", JsVal::Str(point.clone()))]));
		}
		Ok(out)
	};
	let is_c = |g: &JsVal| cid.as_deref() == Some(gid(g).as_str());
	if e.get("holder").is_nullish() {
		let lets = e.get("lets").clone();
		if !has_grips(p) && !lets.is_nullish() && holder_of(p).is_some() && holder_of(p) == cid {
			if let Some(h) = p.hand.flatten() {
				if !strict_eq(&JsVal::Num(h), &lets) {
					return Ok(true);
				}
			}
			if p.hand.flatten().is_none() {
				p.grips = Some(JsVal::array(alone(p, true)?));
			}
		}
		if !has_grips(p) {
			return Ok(false);
		}
		let push = p.slide;
		let kept: Vec<JsVal> = grips(p).into_iter().filter(|g| !is_c(g) || (!lets.is_nullish() && !strict_eq(g.get("i"), &lets))).collect();
		p.grips = Some(JsVal::array(kept.clone()));
		if !kept.is_empty() {
			held(p);
			p.slide = push;
			return Ok(true);
		}
		free(p);
		return Ok(false);
	}
	let share = truthy(e.get("share"));
	if *e.get("hand") == JsVal::Undef && !share {
		free(p);
		return Ok(false);
	}
	let hands: Vec<JsVal> = match e.get("hands") {
		JsVal::Arr(a) => a.to_vec(),
		x if !x.is_nullish() => vec![],
		_ => vec![e.get("hand").clone()],
	};
	let hold_other = match holder_of(p) {
		Some(h) if !h.is_empty() => Some(h) != cid || p.hand.flatten().is_some_and(|x| !strict_eq(&JsVal::Num(x), e.get("hand"))),
		_ => false,
	};
	if !share && !has_grips(p) && !hold_other {
		free(p);
		return Ok(false);
	}
	let base = if p.grips.as_ref().is_some_and(|g| !g.is_nullish()) { grips(p) } else { alone(p, false)? };
	let mut list: Vec<JsVal> = base.into_iter().filter(|g| !is_c(g) || !hands.iter().any(|h| strict_eq(h, g.get("i")))).collect();
	for i in &hands {
		let key = or_else(e.get("key"), JsVal::Num(f));
		let ik = js_str(i);
		let ask = or_else(e.get("at").get(&ik), JsVal::Null);
		let point = or_else(e.get("point").get(&ik), JsVal::Str("palm".into()));
		let ask = if e.get("at").is_nullish() { JsVal::Null } else { ask };
		let point = if e.get("point").is_nullish() { JsVal::Str("palm".into()) } else { point };
		list.push(obj(vec![("c", char_ref(c)), ("i", i.clone()), ("key", key), ("since", JsVal::Num(f)), ("ask", ask), ("g", JsVal::Null), ("point", point)]));
	}
	p.grips = Some(JsVal::array(list));
	p.taken_at = Some(f);
	Ok(held(p))
}

/// `placed(list, p, c, e, f, why)`: a place's entry of aux.placed, one per prop and frame its hands let go on.
pub fn placed(list: &mut JsVal, p: &Prop, c: &Char, e: &JsVal, f: f64, why: &JsVal) -> Res<()> {
	let cid = c.id.clone().map(JsVal::Str).unwrap_or(JsVal::Undef);
	let holds = (holder_of(p).is_some() && holder_of(p) == c.id) || grips(p).iter().any(|g| c.id.as_deref() == Some(gid(g).as_str()));
	let items = arr_mut(list);
	let at = items.iter().position(|r| strict_eq(r.get("prop"), e.get("prop")) && matches!(r.get("f"), JsVal::Num(x) if *x == f));
	let at = match at {
		Some(n) => n,
		None => {
			items.push(obj(vec![("prop", e.get("prop").clone()), ("f", JsVal::Num(f)), ("miss", JsVal::Num(0.0)), ("who", JsVal::array(vec![])), ("held", JsVal::Bool(false))]));
			items.len() - 1
		}
	};
	let row = &mut items[at];
	let miss = max(js_n(row.get("miss")), len(sub(p.c.unwrap_or([f64::NAN; 3]), js_v3(e.get("at")))));
	let mut who = row.get("who").arr().map(|a| a.to_vec()).unwrap_or_default();
	who.push(cid.clone());
	let was_held = truthy(row.get("held"));
	obj_set(row, "miss", JsVal::Num(miss));
	obj_set(row, "who", JsVal::array(who));
	obj_set(row, "held", if was_held { row.get("held").clone() } else { JsVal::Bool(holds) });
	let why = why.arr().map(|a| a.to_vec()).unwrap_or_default();
	if !why.is_empty() {
		let mut hands = row.get("hands").arr().map(|a| a.to_vec()).unwrap_or_default();
		for h in why {
			let mut e = obj(vec![("who", cid.clone())]);
			if let JsVal::Obj(fs) = &h {
				for (k, v) in fs.iter() {
					obj_set(&mut e, k, v.clone());
				}
			}
			hands.push(e);
		}
		obj_set(row, "hands", JsVal::array(hands));
	}
	Ok(())
}
fn label(p: &Prop) -> String {
	grips(p).iter().map(|g| format!("{}:{}", gid(g), if js_n(g.get("i")) == 0.0 { SIDE[0] } else if js_n(g.get("i")) == 1.0 { SIDE[1] } else { "undefined" })).collect::<Vec<_>>().join("+")
}
fn held(p: &mut Prop) -> bool {
	p.holder = Some(Some(label(p)));
	p.hand = Some(None);
	p.slide = Some(false);
	true
}
fn free(p: &mut Prop) {
	p.grips = Some(JsVal::Null);
	p.set = Some(None);
}

fn char_of<'a>(chars: &'a [Char], id: &str) -> Res<&'a Char> {
	chars.iter().find(|c| c.id.as_deref() == Some(id)).ok_or_else(|| Thrown::Other(format!("Cannot read properties of undefined (character {id})")))
}
fn hand_point(chars: &[Char], g: &JsVal) -> Res<V3> {
	let c = char_of(chars, &gid(g))?;
	let pose = c.pose_now.clone().unwrap_or_default();
	super::touch::meet_point(&pose, js_n(g.get("i")), &js_str(g.get("point")), c.s.unwrap_or(f64::NAN))
}

/// `afterFirstPass(props, chars, f)`: between the two passes: every body's pose of this frame kept for the second pass,
/// a hand that took hold this frame given its place, every shared prop fitted to its holding hands.
pub fn after_first_pass(props: &mut Obj<Prop>, chars: &mut Vec<Char>, f: f64) -> Res<()> {
	for c in chars.iter_mut() {
		let facing = c.body.as_ref().and_then(|b| b.get(f as usize)).and_then(|b| b.yaw).unwrap_or(f64::NAN);
		c.snap = Some(c.pose_now.as_ref().map(|p| p.to_js()).unwrap_or(JsVal::Undef));
		c.snap_f = Some(f);
		c.grip_turn = Some(JsVal::array(vec![JsVal::Null, JsVal::Null]));
		c.spun = Some(match c.facing {
			None => 0.0,
			Some(x) => wrap(facing - x),
		});
		c.facing = Some(facing);
	}
	for (_, p) in props.0.iter_mut() {
		if let (Some(h), Some(Some(gq))) = (p.hand.flatten(), p.gq.clone()) {
			let holder = holder_of(p);
			let c = chars.iter_mut().find(|c| c.id == holder).ok_or_else(|| Thrown::Other("Cannot read properties of undefined (reading 'gripTurn')".into()))?;
			let gt = c.grip_turn.get_or_insert_with(|| JsVal::array(vec![]));
			let items = arr_mut(gt);
			let hi = h as usize;
			while items.len() <= hi {
				items.push(JsVal::Undef);
			}
			items[hi] = JsVal::from_q4(gq);
		}
		if !has_grips(p) {
			continue;
		}
		let mut gs = grips(p);
		let (pc, pq) = (p.c.unwrap_or([f64::NAN; 3]), p.q.unwrap_or([f64::NAN; 4]));
		for g in gs.iter_mut() {
			if truthy(g.get("g")) {
				continue;
			}
			let c = char_of(chars, &gid(g))?.clone();
			let cs = c.s.unwrap_or(f64::NAN);
			let now = q_rotate(q_conj(pq), sub(hand_point(chars, g)?, pc));
			let pad = PAD * cs;
			let point = js_str(g.get("point"));
			let here = truthy(g.get("here"));
			let gg = if point != "wrist" && !here {
				let x = hand_point(chars, g)?;
				surface_of(p, g, cs, x)?
			} else if !g.get("ask").is_nullish() {
				js_v3(g.get("ask"))
			} else if here {
				now
			} else {
				let size = p.size.clone().unwrap_or(JsVal::Undef);
				let lim = |k: usize| super::prop_frame::js_at(&size, k) / 2.0;
				[max(-lim(0) - pad, min(lim(0) + pad, now[0])), max(-lim(1) - pad, min(lim(1) + pad, now[1])), max(-lim(2) - pad, min(lim(2) + pad, now[2]))]
			};
			obj_set(g, "g", JsVal::from_v3(gg));
			let i = gi(g);
			let slow = c.solved.as_ref().and_then(|s| s.slow.clone()).unwrap_or(JsVal::Undef).get(&js_str(g.get("i"))).clone();
			let pn = c.pose_now.clone().unwrap_or_default();
			let beyond = len(sub(add(pc, q_rotate(pq, gg)), pose_pos(&pn, ARM[i]))) - super::solve::ARM_LEN * cs;
			let why = obj(vec![("slow", slow), ("beyond", JsVal::Num(beyond)), ("near", JsVal::Bool(!truthy(g.get("ask")) && !here)), ("point", g.get("point").clone())]);
			obj_set(g, "took", obj(vec![("f", JsVal::Num(f)), ("d", JsVal::Num(len(sub(gg, now)))), ("why", why)]));
		}
		p.grips = Some(JsVal::array(gs.clone()));
		let set = label(p);
		let fresh = p.set.clone().flatten() != Some(set.clone());
		let y = pc[1];
		let slide = p.slide == Some(true);
		if slide {
		} else if gs.len() == 1 {
			let g = &gs[0];
			let i = gi(g);
			let c = char_of(chars, &gid(g))?;
			let hq = pose_quat(&c.pose_now.clone().unwrap_or_default(), HAND[i]);
			if fresh {
				let ghq = if g.get("hq").is_nullish() { hq } else { js_q(g.get("hq")) };
				p.grip_turn = Some(q_mul(q_conj(ghq), p.q.unwrap_or([f64::NAN; 4])));
				let cid = gid(g);
				if let Some(cm) = chars.iter_mut().find(|c| c.id.as_deref() == Some(cid.as_str())) {
					cm.grip_hand = Some(js_n(g.get("i")));
				}
			}
			let gt = p.grip_turn.unwrap_or([f64::NAN; 4]);
			p.q = Some(q_mul(hq, gt));
			let cid = gid(g);
			if let Some(cm) = chars.iter_mut().find(|c| c.id.as_deref() == Some(cid.as_str())) {
				let items = arr_mut(cm.grip_turn.get_or_insert_with(|| JsVal::array(vec![])));
				while items.len() <= i {
					items.push(JsVal::Undef);
				}
				items[i] = JsVal::from_q4(gt);
			}
		} else {
			let gl: Vec<V3> = gs.iter().map(|g| js_v3(g.get("g"))).collect();
			let mut pl = Vec::new();
			for g in &gs {
				pl.push(hand_point(chars, g)?);
			}
			let mut sp = 0.0;
			for g in &gs {
				sp += char_of(chars, &gid(g))?.spun.unwrap_or(f64::NAN);
			}
			p.q = Some(held_turn(p.q.unwrap_or([f64::NAN; 4]), &gl, &pl, sp / gs.len() as f64));
		}
		for g in gs.iter_mut() {
			obj_set(g, "hq", JsVal::Null);
		}
		let gc = mean(&gs.iter().map(|g| js_v3(g.get("g"))).collect::<Vec<_>>());
		let mut hs = Vec::new();
		for g in &gs {
			hs.push(hand_point(chars, g)?);
		}
		let hc = mean(&hs);
		let q = p.q.unwrap_or([f64::NAN; 4]);
		let mut c = sub(hc, q_rotate(q, gc));
		if slide {
			c[1] = y;
		}
		p.c = Some(c);
		for g in gs.iter_mut() {
			let k = len(sub(add(c, q_rotate(q, js_v3(g.get("g")))), hand_point(chars, g)?));
			obj_set(g, "kept", JsVal::Num(k));
		}
		p.grips = Some(JsVal::array(gs));
		let z = q_rotate(q, [0.0, 0.0, 1.0]);
		p.yaw = Some(atan2(z[0], z[2]));
		p.set = Some(Some(set.clone()));
		p.holder = Some(Some(set));
	}
	let by_id = Obj(chars.iter().map(|c| (c.id.clone().unwrap_or("undefined".into()), c.clone())).collect());
	super::ride::move_riders(props, f, &by_id, false)?;
	for (_, p) in props.0.iter_mut() {
		p.at1 = Some(obj(vec![("c", JsVal::from_v3(p.c.unwrap_or([f64::NAN; 3]))), ("q", JsVal::from_q4(p.q.unwrap_or([f64::NAN; 4])))]));
	}
	Ok(())
}

/// `onPlaces(props, c, U, f, toBody)`: second pass: each hand of c that holds a shared prop goes to its place on it.
/// h.own holds "rest", which state.rs's HandU.own (a point) cannot: the port keeps own in h.more.
pub fn on_places(props: &Obj<Prop>, c: &Char, u: &mut Upper, f: f64, to_body: &mut Callback) -> Res<Vec<usize>> {
	let mut touched = Vec::new();
	let cs = c.s.unwrap_or(f64::NAN);
	for (_, p) in &props.0 {
		for g in grips(p) {
			if c.id.as_deref() != Some(gid(&g).as_str()) {
				continue;
			}
			let i = gi(&g);
			let Some(h) = u.hands.as_mut().and_then(|hs| hs.get_mut(i)) else { return Err(Thrown::Other("Cannot read properties of undefined (hand)".into())) };
			let to = js_v3(&to_body(&[JsVal::from_v3(add(p.c.unwrap_or([f64::NAN; 3]), q_rotate(p.q.unwrap_or([f64::NAN; 4]), js_v3(g.get("g")))))]));
			let took = g.get("took");
			let took_now = matches!(took.get("f"), JsVal::Num(x) if *x == f);
			let since = or_else(g.get("since"), g.get("key").clone());
			let lead = |h: &HandU| -> JsVal { c.solved.as_ref().and_then(|s| s.lead.clone()).and_then(|l| l.get(i).copied()).map(JsVal::from_v3).unwrap_or(JsVal::Undef) };
			let own = if js_n(g.get("kept")) > PAD * cs && !took_now && h.done == Some(true) && h.key.unwrap_or(f64::NAN) >= js_n(&since) {
				let v = if h.lift.as_ref().is_some_and(truthy) && c.solved_f == Some(f) { lead(h) } else { match &h.to { Some(Some(t)) => JsVal::from_v3(*t), Some(None) => JsVal::Null, None => JsVal::Undef } };
				or_else(&v, JsVal::Str("rest".into()))
			} else {
				JsVal::Null
			};
			let new_lead = if h.flow.is_some() && c.solved_f == Some(f) { lead(h) } else { JsVal::Undef };
			let own_key = h.by.or(h.key);
			let own_point = if truthy(&own) && own.str() != Some("rest") { h.touch.as_ref().map(|t| t.get("kind").clone()).filter(|x| !x.is_nullish()).map(|x| js_str(&x)).unwrap_or("wrist".into()) } else { "wrist".into() };
			let point = js_str(g.get("point"));
			let touch = if point == "wrist" { JsVal::Undef } else {
				let off = super::touch::point_of(HAND[i] as f64, &point)?.get("off").clone();
				obj(vec![("kind", JsVal::Str(point.clone())), ("off", off), ("F", JsVal::Null), ("m", JsVal::Null), ("L", JsVal::Null), ("w", JsVal::Num(1.0)), ("fromD", JsVal::Null)])
			};
			h.from = Some(Some(to));
			h.to = Some(Some(to));
			h.w = Some(1.0);
			h.done = Some(true);
			h.line = Some(true);
			h.key = Some(js_n(g.get("key")));
			h.flow = None;
			h.self_ = Some(JsVal::Undef);
			h.took = Some(if took_now { js_n(took.get("d")) } else { 0.0 });
			h.took_why = Some(if took_now { took.get("why").clone() } else { JsVal::Null });
			h.prop = p.id.clone();
			h.own = None;
			h.own_key = own_key;
			h.own_point = Some(own_point);
			h.touch = Some(touch);
			h.more.retain(|(k, _)| !matches!(k.as_str(), "offset" | "swing" | "lead" | "own"));
			h.more.push(("offset".into(), JsVal::Undef));
			h.more.push(("swing".into(), JsVal::Undef));
			h.more.push(("lead".into(), new_lead));
			h.more.push(("own".into(), own));
			touched.push(i);
		}
	}
	Ok(touched)
}

/// Writes the port's props over a trace's props argument and gives each grip its character.
fn props_back(call: &mut Call, i: usize, props: &Obj<Prop>, chars: &[JsVal]) {
	call.put(i, props);
	// a grip list the port wrote is the whole list (merge would keep the old items' extra fields)
	for (k, p) in &props.0 {
		if let Some(g) = &p.grips {
			if let JsVal::Obj(fields) = &mut call.args[i] {
				if let Some((_, pj)) = fields.iter_mut().find(|(n, _)| n == k) {
					obj_set(pj, "grips", g.clone());
				}
			}
		}
	}
	let mut a = call.args[i].clone();
	grips_out(&mut a, chars);
	call.args[i] = a;
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("afterFirstPass", |call: &mut Call| {
	let mut props = super::line_point::props_in(&call.args[0]);
	let mut chars: Vec<Char> = call.arg(1);
	let f: f64 = call.arg(2);
	let result_ = after_first_pass(&mut props, &mut chars, f);
	call.put(1, &chars);
	let cj: Vec<JsVal> = call.args[1].arr().map(|a| a.to_vec()).unwrap_or_default();
	props_back(call, 0, &props, &cj);
	call.done(result_)
	}),
	("onPlaces", |call: &mut Call| {
	let props = super::line_point::props_in(&call.args[0]);
	let c: Char = call.arg(1);
	let mut u: Upper = call.arg(2);
	let f: f64 = call.arg(3);
	let mut to_body = call.callback(4);
	let result_ = on_places(&props, &c, &mut u, f, &mut to_body);
	call.put(2, &u);
	// U is c.U: the same object wherever the call's arguments reach c
	let uj = call.args[2].clone();
	let mut c1 = call.args[1].clone();
	obj_set(&mut c1, "U", uj.clone());
	call.args[1] = c1;
	if let JsVal::Obj(fields) = &mut call.args[0] {
		for (_, p) in fields.iter_mut() {
			if let JsVal::Obj(pf) = p {
				if let Some((_, JsVal::Arr(gs))) = pf.iter_mut().find(|(n, _)| n == "grips") {
					for g in gs.iter_mut() {
						if c.id.as_deref() == Some(gid(g).as_str()) {
							let mut gc = g.get("c").clone();
							obj_set(&mut gc, "U", uj.clone());
							obj_set(g, "c", gc);
						}
					}
				}
			}
		}
	}
	call.done(result_.map(|_| JsVal::Undef))
	}),
	("onPoint", |call: &mut Call| {
	let props = super::line_point::props_in(&call.args[0]);
	let lines = super::line_point::lines_in(&call.args[0]);
	let to: JsVal = call.arg(1);
	let final_: bool = call.arg(2);
	call.done(on_point(&props, lines.as_ref(), &to, final_))
	}),
	("otherPoint", |call: &mut Call| {
	let by_id: Obj<Char> = call.arg(0);
	let to: JsVal = call.arg(1);
	let f: f64 = call.arg(2);
	let final_: bool = call.arg(3);
	call.done(other_point(&by_id, &to, f, final_))
	}),
	("otherReach", |call: &mut Call| {
	let c: Char = call.arg(0);
	let mut row: JsVal = call.arg(1);
	let by_id: Obj<Char> = call.arg(2);
	let props = super::line_point::props_in(&call.args[3]);
	let lines = super::line_point::lines_in(&call.args[3]);
	let f: f64 = call.arg(4);
	let mut to_body = call.callback(5);
	let given = matches!(call.args.get(6), Some(JsVal::Fn(..)));
	let mut entry = call.callback(6);
	let result_ = other_reach(&c, &mut row, &by_id, &props, lines.as_ref(), f, &mut to_body, if given { Some(&mut entry) } else { None });
	call.args[1] = row;
	call.done(result_)
	}),
	("placed", |call: &mut Call| {
	let mut list: JsVal = call.arg(0);
	let p: Prop = call.arg(1);
	let c: Char = call.arg(2);
	let e: JsVal = call.arg(3);
	let f: f64 = call.arg(4);
	let why: JsVal = call.arg(5);
	let result_ = placed(&mut list, &p, &c, &e, f, &why);
	call.args[0] = list;
	call.done(result_)
	}),
	("shareEvent", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let mut c: Char = call.arg(1);
	let mut e: JsVal = call.arg(2);
	let f: f64 = call.arg(3);
	let mut by_id: Obj<Char> = call.arg(4);
	let result_ = share_event(&mut p, &mut c, &mut e, f, &mut by_id);
	call.put(0, &p);
	if let Some(g) = &p.grips {
		let mut a = call.args[0].clone();
		obj_set(&mut a, "grips", g.clone());
		call.args[0] = a;
	}
	// c: the call changes nothing of it (put back as decoded: a rewrite would cut its self-references elsewhere)
	call.args[2] = e;
	let mut cj: Vec<JsVal> = vec![call.args[1].clone()];
	if let JsVal::Obj(f) = &call.args[4] {
		cj.extend(f.iter().map(|(_, v)| v.clone()));
	}
	let mut wrap = obj(vec![("p", call.args[0].clone())]);
	grips_out(&mut wrap, &cj);
	call.args[0] = wrap.get("p").clone();
	call.done(result_)
	}),
	("startFrame", |call: &mut Call| {
	let mut props = super::line_point::props_in(&call.args[0]);
	let f: f64 = call.arg(1);
	let by_id: Obj<Char> = call.arg(2);
	let result_ = start_frame(&mut props, f, &by_id);
	call.put(0, &props);
	call.done(result_)
	}),
	]
}
