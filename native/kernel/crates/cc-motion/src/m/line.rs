//! engine-simple/line.js (231 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion line` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

use super::line_memo::{kept_step, pins_set, Pins};
use super::line_point::{line_from_js, lines_in, lines_js, more_get, more_mut, point3 as _point3, props_in, vs_mut, xs, xs_mut, Lines};
use super::line_push::{hyp3, near_into, push_into, Near, Solid};
use super::prop_frame::{arr_mut, arr_push, is_fin, js_at, js_n, js_str, js_v3, json_str, obj, obj_set, or_else, strict_eq, truthy};

const SEG: f64 = 0.1;
const MAX_SEGMENTS: f64 = 64.0;
const SUB: usize = 8;
const IT: usize = 24;
const G: f64 = 9.8;
const DAMP: f64 = 0.01;
const SETTLE: usize = 48;
const PAY: usize = 32;
const BOW: f64 = 0.001;
const SETTLE_DAMP: f64 = 0.05;
const FRICTION: f64 = 0.3;
const HAND: [usize; 2] = [crate::rig::j::LEFT_HAND, crate::rig::j::RIGHT_HAND];
const HANDS: [&str; 2] = ["L", "R"];
const LINE_VERBS: [&str; 5] = ["tie", "over", "untie", "hide", "show"];
const LIMIT_LENGTH: [f64; 2] = [0.05, 50.0];
const LIMIT_THICK: [f64; 2] = [0.002, 0.3];

/// What solveLines reads besides the props: the characters by id, the clip's frame count, the hollow props' ids.
pub struct LineCtx<'a> {
	pub by_id: &'a Obj<Char>,
	pub frames: f64,
	pub hollow: &'a [String],
}

/// `isLine(p)`: a scene prop with a line.
pub fn is_line(p: &DefProp) -> bool {
	matches!(&p.line, Some(v) if !v.is_nullish())
}
fn is_line_js(p: &JsVal) -> bool {
	matches!(p, JsVal::Obj(_)) && !p.get("line").is_nullish()
}
fn segments_of(l: f64) -> f64 {
	max(4.0, min(MAX_SEGMENTS, ceil(l / SEG - 1e-9)))
}

/// `lineProblems(p, where)`: reasons a scene line cannot be built, in plain words.
pub fn line_problems(p: &JsVal, where_: &str) -> Vec<String> {
	let mut out = Vec::new();
	let l = p.get("line");
	let ok = |v: &JsVal, r: [f64; 2]| matches!(v, JsVal::Num(n) if n.is_finite() && *n >= r[0] && *n <= r[1]);
	if !matches!(l, JsVal::Obj(_)) {
		return vec![format!("{where_}.line: want {{ length, thick }} in metres, got {}", json_str(l))];
	}
	if !ok(l.get("length"), LIMIT_LENGTH) {
		out.push(format!("{where_}.line.length: want metres from {} to {}, got {}", num_str(LIMIT_LENGTH[0]), num_str(LIMIT_LENGTH[1]), json_str(l.get("length"))));
	}
	if !ok(l.get("thick"), LIMIT_THICK) {
		out.push(format!("{where_}.line.thick: want metres from {} to {}, got {}", num_str(LIMIT_THICK[0]), num_str(LIMIT_THICK[1]), json_str(l.get("thick"))));
	}
	let at = p.get("at");
	if !(at.arr().is_some_and(|a| a.len() == 3 && a.iter().all(is_fin))) {
		out.push(format!("{where_}.at: want the middle of the line [x, y, z] as it lies straight before the clip, got {}", json_str(at)));
	}
	if *p.get("turn") != JsVal::Undef && !is_fin(p.get("turn")) {
		out.push(format!("{where_}.turn: want degrees about Y, got {}", json_str(p.get("turn"))));
	}
	out
}

/// `splitLines(def)`: the scene with its lines apart (a def already split is kept).
pub fn split_lines(def: &Def) -> Res<Def> {
	if !def.props.iter().any(is_line) {
		return Ok(def.clone());
	}
	let mut d = def.clone();
	let mut lines = def.lines.clone().unwrap_or_default();
	lines.extend(def.props.iter().filter(|p| is_line(p)).cloned());
	d.props = def.props.iter().filter(|p| !is_line(p)).cloned().collect();
	d.lines = Some(lines);
	Ok(d)
}
/// splitLines on the JS value of a scene (the traces' form).
fn split_lines_js(def: &JsVal) -> JsVal {
	let props = def.get("props").arr().unwrap_or(&[]);
	if !props.iter().any(is_line_js) {
		return def.clone();
	}
	let mut d = def.clone();
	let mut lines: Vec<JsVal> = def.get("lines").arr().map(|a| a.to_vec()).unwrap_or_default();
	lines.extend(props.iter().filter(|p| is_line_js(p)).cloned());
	obj_set(&mut d, "props", JsVal::array(props.iter().filter(|p| !is_line_js(p)).cloned().collect()));
	obj_set(&mut d, "lines", JsVal::array(lines));
	d
}

fn bad(id: &str, text: String) -> Thrown {
	Thrown::Refusal(format!("engine-simple: {id} {text}"))
}

/// `makeLines(lines, spec)`: the lines of a scene, each ready to solve, by id.
pub fn make_lines(lines: &JsVal, spec: &Spec) -> Res<Lines> {
	let mut out: Lines = Vec::new();
	for d in lines.arr().unwrap_or(&[]) {
		let id = js_str(d.get("id"));
		let line = d.get("line");
		let l_len = js_n(line.get("length"));
		let n = segments_of(l_len);
		let seg = l_len / n;
		let nn = n as usize;
		let mut x = vec![0.0; (nn + 1) * 3];
		let turn = d.get("turn");
		let yaw = (if turn.is_nullish() { 0.0 } else { js_n(turn) }) * PI / 180.0;
		let at = d.get("at");
		let thick = js_n(line.get("thick"));
		for i in 0..=nn {
			let s = i as f64 * seg - l_len / 2.0;
			x[i * 3] = js_at(at, 0) + cos(yaw) * s;
			x[i * 3 + 1] = max(thick / 2.0, js_at(at, 1));
			x[i * 3 + 2] = js_at(at, 2) - sin(yaw) * s;
		}
		let mut acts: Vec<Action> = spec.tracks.get(&id).cloned().unwrap_or_default();
		acts.sort_by(|a, b| {
			let d = js_n(&a.f) - js_n(&b.f);
			if d < 0.0 { std::cmp::Ordering::Less } else if d > 0.0 { std::cmp::Ordering::Greater } else { std::cmp::Ordering::Equal }
		});
		let empty = JsVal::object(Vec::new());
		for a in &acts {
			let (f, verb) = (&a.f, &a.verb);
			let o = if a.o == JsVal::Undef { &empty } else { &a.o };
			let vs = verb.str().unwrap_or("");
			if !(verb.str().is_some_and(|v| LINE_VERBS.contains(&v))) {
				return Err(bad(&id, format!("{} at frame {}: a line takes {} (its points are fastened, not keyed)", js_str(verb), js_str(f), LINE_VERBS.join(", "))));
			}
			if o.is_nullish() {
				return Err(Thrown::Other(format!("Cannot read properties of {} (reading 'at')", js_str(o))));
			}
			let o_at = o.get("at");
			if vs == "tie" && !(matches!(o_at, JsVal::Num(v) if v.is_finite() && *v >= 0.0 && *v <= l_len)) {
				return Err(bad(&id, format!("tie at frame {}: at wants metres along the line from 0 to its length {}, got {}", js_str(f), num_str(l_len), json_str(o_at))));
			}
			let to = o.get("to");
			if (vs == "tie" || vs == "over") && !(truthy(to) && matches!(to, JsVal::Obj(_) | JsVal::Arr(_) | JsVal::Map(_) | JsVal::Set(_) | JsVal::Typed(..))) {
				return Err(bad(&id, format!("{vs} at frame {}: to wants {{on: propId, part?, at?}}, {{joint, of: characterId, at?}} or {{world: [x, y, z]}}, got {}", js_str(f), json_str(to))));
			}
			let ov = o.get("over");
			if *ov != JsVal::Undef && !(matches!(ov, JsVal::Num(v) if v.is_finite() && *v >= 0.0)) {
				return Err(bad(&id, format!("{vs} at frame {}: over wants frames, 0 or more", js_str(f))));
			}
		}
		let keys: Vec<JsVal> = acts.iter().filter(|a| !matches!(a.verb.str(), Some("hide") | Some("show"))).map(|a| {
			let mut k = obj(vec![("f", a.f.clone()), ("verb", a.verb.clone())]);
			let o = if a.o == JsVal::Undef { &empty } else { &a.o };
			if let JsVal::Obj(fields) = o {
				for (kk, v) in fields.iter() {
					obj_set(&mut k, kk, v.clone());
				}
			}
			k
		}).collect();
		let shown: Vec<JsVal> = acts.iter().filter(|a| matches!(a.verb.str(), Some("hide") | Some("show"))).map(|a| obj(vec![("f", a.f.clone()), ("verb", a.verb.clone())])).collect();
		let len_x = x.len();
		let mut l = Line {
			id: Some(id.clone()),
			l: Some(l_len),
			n: Some(n),
			seg: Some(seg),
			r: Some(thick / 2.0),
			along: Some(vec![cos(yaw), -sin(yaw)]),
			x: Some(JsVal::Typed("f64".into(), x)),
			v: Some(JsVal::Typed("f64".into(), vec![0.0; len_x])),
			keys: Some(JsVal::array(keys)),
			out: Some(JsVal::Null),
			told: Some(obj(vec![("spans", JsVal::array(vec![])), ("jumps", JsVal::array(vec![])), ("floor", JsVal::array(vec![]))])),
			..Default::default()
		};
		l.more.push(("shownKeys".into(), JsVal::array(shown)));
		l.more.push(("anchors".into(), JsVal::array(vec![])));
		l.more.push(("events".into(), JsVal::array(vec![])));
		match out.iter_mut().find(|(k, _)| *k == id) {
			Some(slot) => slot.1 = l,
			None => out.push((id, l)),
		}
	}
	Ok(out)
}

fn nn(l: &Line) -> usize {
	l.n.unwrap_or(0.0) as usize
}
fn p3(x: &[f64], i: usize) -> V3 {
	[x[i * 3], x[i * 3 + 1], x[i * 3 + 2]]
}

/// The metres along line l of its point nearest world point p.
fn nearest(l: &Line, p: V3) -> f64 {
	let x = xs(l);
	let (mut best, mut d) = (0usize, f64::INFINITY);
	for i in 0..=nn(l) {
		let e = hypot3(x[i * 3] - p[0], x[i * 3 + 1] - p[1], x[i * 3 + 2] - p[2]);
		if e < d {
			d = e;
			best = i;
		}
	}
	best as f64 * l.seg.unwrap_or(f64::NAN)
}

/// The boxes of a prop as a line meets them: its drawn parts, else its box.
fn boxes_of(p: &Prop) -> Vec<JsVal> {
	match &p.parts {
		Some(JsVal::Arr(a)) => a.to_vec(),
		Some(v) if !v.is_nullish() => v.arr().map(|a| a.to_vec()).unwrap_or_default(),
		_ => {
			let size = p.size.clone().unwrap_or(JsVal::Undef);
			let h: Vec<JsVal> = size.arr().unwrap_or(&[]).iter().map(|v| JsVal::Num(js_n(v) / 2.0)).collect();
			vec![obj(vec![("c", JsVal::from_v3([0.0; 3])), ("q", JsVal::from_q4([0.0, 0.0, 0.0, 1.0])), ("h", JsVal::array(h))])]
		}
	}
}

/// The solids a line meets on a frame: each solid prop's boxes in the world. hollow: ids left out.
pub fn solids_at(props: &Obj<Prop>, hollow: &[String]) -> Vec<Solid> {
	let mut out = Vec::new();
	for (_, p) in &props.0 {
		if p.id.as_ref().is_some_and(|id| hollow.contains(id)) {
			continue;
		}
		let (pc, pq) = (p.c.unwrap_or([f64::NAN; 3]), p.q.unwrap_or([f64::NAN; 4]));
		for b in boxes_of(p) {
			let c = add(pc, q_rotate(pq, js_v3(b.get("c"))));
			let q = q_mul(pq, super::prop_frame::js_q(b.get("q")));
			let hv: Vec<f64> = b.get("h").arr().unwrap_or(&[]).iter().map(js_n).collect();
			out.push(Solid { c, q, iq: q_conj(q), h: js_v3(b.get("h")), r: hypot(&hv) });
		}
	}
	out
}

/// Line l before frame 0, laid from what frame 0 fastens; each segment's length as laid, or None with nothing fastened.
fn lay_out(l: &mut Line, pins: &Pins) -> Option<Vec<f64>> {
	let mut ids: Vec<usize> = pins.iter().map(|(i, _)| *i).collect();
	ids.sort();
	let n = nn(l);
	let seg = l.seg.unwrap_or(f64::NAN);
	let x0 = xs(l).to_vec();
	let mut len = vec![seg; n];
	if ids.is_empty() {
		return None;
	}
	let pin = |i: usize| pins.iter().find(|(k, _)| *k == i).map(|(_, p)| *p).unwrap();
	for k in 0..ids.len().saturating_sub(1) {
		let (a, b) = (pin(ids[k]), pin(ids[k + 1]));
		let v = min(seg, hypot3(b[0] - a[0], b[1] - a[1], b[2] - a[2]) / (ids[k + 1] as f64 - ids[k] as f64));
		for j in ids[k]..ids[k + 1].min(n) {
			len[j] = v;
		}
	}
	let along = l.along.clone().unwrap_or_default();
	let al = |k: usize| along.get(k).copied().unwrap_or(f64::NAN);
	for i in 0..=n {
		let hi = ids.iter().copied().find(|&k| k >= i).unwrap_or(*ids.last().unwrap());
		let lo = ids.iter().copied().rev().find(|&k| k <= i).unwrap_or(ids[0]);
		let (a, b) = (pin(lo), pin(hi));
		let span = hi as f64 - lo as f64;
		let u = (i as f64 - lo as f64) / (if span == 0.0 { 1.0 } else { span });
		let bow = if lo < hi && len[lo] < seg { BOW * sin(PI * u) } else { 0.0 };
		let v = if lo < hi { add(mix_v(a, b, u), [al(0) * bow, 0.0, al(1) * bow]) } else { [a[0] + x0[i * 3] - x0[lo * 3], a[1] + x0[i * 3 + 1] - x0[lo * 3 + 1], a[2] + x0[i * 3 + 2] - x0[lo * 3 + 2]] };
		let x = xs_mut(l);
		x[i * 3] = v[0];
		x[i * 3 + 1] = v[1];
		x[i * 3 + 2] = v[2];
	}
	Some(len)
}

/// One frame of line l (line.js step): SUB substeps of gravity and the length rule, the pins moved along a straight line.
pub fn step(l: &mut Line, pins: &Pins, solids: &[Solid], damp: f64, len: Option<&[f64]>) {
	let n = nn(l);
	let seg = l.seg.unwrap_or(f64::NAN);
	let r = l.r.unwrap_or(f64::NAN);
	let dt = 1.0 / (24.0 * SUB as f64);
	let mut x = std::mem::take(xs_mut(l));
	let mut v = std::mem::take(vs_mut(l));
	let from: Vec<(usize, V3)> = pins.iter().map(|(i, _)| (*i, [x.get(i * 3).copied().unwrap_or(f64::NAN), x.get(i * 3 + 1).copied().unwrap_or(f64::NAN), x.get(i * 3 + 2).copied().unwrap_or(f64::NAN)])).collect();
	let mut prev = vec![0.0; x.len()];
	let mut pinned = vec![0u8; n + 1];
	let rr: Vec<f64> = solids.iter().map(|s| (s.r + r) * (s.r + r)).collect();
	let lim: Vec<f64> = solids.iter().map(|s| {
		let a = (s.r + r) * (1.0 + 1e-9) + 1e-9;
		a * a
	}).collect();
	let mut near = Near::default();
	let mut near_made = false;
	for (i, _) in pins {
		if *i <= n {
			pinned[*i] = 1;
		}
	}
	for s_i in 1..=SUB {
		prev.copy_from_slice(&x);
		for i in 0..=n {
			let o = i * 3;
			if pinned[i] == 1 {
				let fr = from.iter().find(|(k, _)| *k == i).unwrap().1;
				let to = pins.iter().find(|(k, _)| *k == i).unwrap().1;
				let p = mix_v(fr, to, s_i as f64 / SUB as f64);
				x[o] = p[0];
				x[o + 1] = p[1];
				x[o + 2] = p[2];
				continue;
			}
			x[o] += v[o] * dt * (1.0 - damp);
			x[o + 1] += (v[o + 1] * (1.0 - damp) - G * dt) * dt;
			x[o + 2] += v[o + 2] * dt * (1.0 - damp);
		}
		let mut rest = vec![0u8; n + 1];
		for it in 0..IT {
			for k in 0..n {
				let i = if it % 2 == 1 { n - 1 - k } else { k };
				let (a, b, pa, pb) = (i * 3, i * 3 + 3, pinned[i], pinned[i + 1]);
				if pa == 1 && pb == 1 {
					continue;
				}
				let (dx, dy, dz) = (x[b] - x[a], x[b + 1] - x[a + 1], x[b + 2] - x[a + 2]);
				let d = hyp3(dx, dy, dz);
				if d < 1e-12 {
					continue;
				}
				let c = (d - len.map(|l| l.get(i).copied().unwrap_or(f64::NAN)).unwrap_or(seg)) / d;
				let wa = if pa == 1 { 0.0 } else if pb == 1 { 1.0 } else { 0.5 };
				let wb = if pb == 1 { 0.0 } else if pa == 1 { 1.0 } else { 0.5 };
				x[a] += dx * c * wa;
				x[a + 1] += dy * c * wa;
				x[a + 2] += dz * c * wa;
				x[b] -= dx * c * wb;
				x[b + 1] -= dy * c * wb;
				x[b + 2] -= dz * c * wb;
			}
			if !solids.is_empty() {
				near_into(&x, r, n, solids, &lim, &mut near);
				near_made = true;
			}
			for i in 0..=n {
				if pinned[i] == 1 {
					continue;
				}
				let run = i / super::line_push::RUN as usize;
				let (cand, bx): (&[usize], Option<&[f64; 6]>) = if near_made { (near.lists.get(run).map(|v| v.as_slice()).unwrap_or(&[]), near.boxes.get(run)) } else { (&[], None) };
				if push_into(&mut x, r, i, solids, &rr, cand, bx) {
					rest[i] = 1;
				}
			}
		}
		for i in 0..=n {
			let o = i * 3;
			let keep = if rest[i] == 1 { 1.0 - FRICTION } else { 1.0 };
			v[o] = (x[o] - prev[o]) / dt * keep;
			v[o + 1] = (x[o + 1] - prev[o + 1]) / dt;
			v[o + 2] = (x[o + 2] - prev[o + 2]) / dt * keep;
		}
	}
	*xs_mut(l) = x;
	*vs_mut(l) = v;
}

/// The world point an anchor of l fastens its point to on frame f.
fn target_of(l: &Line, a: &JsVal, f: f64, props: &Obj<Prop>, lines: Option<&Lines>, by_id: &Obj<Char>) -> Res<V3> {
	let id = l.id.clone().unwrap_or_default();
	if a.get("kind").str() == Some("hold") {
		let who = js_str(a.get("who"));
		let c = by_id.get(&who).ok_or_else(|| Thrown::Other(format!("Cannot read properties of undefined (reading 'world')")))?;
		let hand = js_n(a.get("hand"));
		let pos = c.world.as_ref().and_then(|w| w.pos.clone()).ok_or_else(|| Thrown::Other("Cannot read properties of undefined (reading 'pos')".into()))?;
		let j = if hand == 0.0 { HAND[0] } else if hand == 1.0 { HAND[1] } else { return Err(Thrown::Other("no hand".into())) };
		return Ok(js_v3(pos.get(&j.to_string())));
	}
	let to = a.get("to");
	if let Some(w) = to.get("world").arr() {
		let w = JsVal::array(w.to_vec());
		return Ok(js_v3(&w));
	}
	if *to.get("joint") != JsVal::Undef {
		return super::share::other_point(by_id, to, f, true);
	}
	let on = to.get("on");
	if *on != JsVal::Undef {
		if let Some(p) = on.str().and_then(|k| props.get(k)) {
			if *to.get("part") == JsVal::Undef {
				return super::share::on_point(props, lines, to, true);
			}
			let boxes = match &p.parts {
				Some(v) if !v.is_nullish() => v.clone(),
				_ => super::parts::part_boxes(p)?,
			};
			let wh = format!("{id} {} at frame {}", js_str(a.get("kind")), js_str(a.get("f0")));
			let part = super::parts::part_of(&boxes, &js_str(to.get("part")), &js_str(on), &wh)?;
			let at = if to.get("at").is_nullish() { [0.0; 3] } else { js_v3(to.get("at")) };
			let t = obj(vec![("on", on.clone()), ("at", JsVal::from_v3(add(js_v3(part.get("c")), at)))]);
			return super::share::on_point(props, lines, &t, true);
		}
	}
	Err(bad(&id, format!("{} at frame {}: to wants {{on: propId, part?, at?}}, {{joint, of: characterId, at?}} or {{world: [x, y, z]}}, got {}", js_str(a.get("kind")), js_str(a.get("f0")), json_str(to))))
}
fn name_of(a: &JsVal) -> String {
	let to = a.get("to");
	if a.get("kind").str() == Some("hold") {
		let h = js_n(a.get("hand"));
		return format!("{}'s {} hand", js_str(a.get("who")), if h == 0.0 { HANDS[0] } else if h == 1.0 { HANDS[1] } else { "undefined" });
	}
	if truthy(to.get("world")) {
		let w: Vec<String> = to.get("world").arr().unwrap_or(&[]).iter().map(|v| num_str(to_fixed(js_n(v), 2).parse::<f64>().unwrap_or(f64::NAN))).collect();
		return format!("the world point [{}]", w.join(", "));
	}
	if *to.get("joint") != JsVal::Undef {
		return format!("{}'s {}", js_str(to.get("of")), js_str(to.get("joint")));
	}
	format!("{}{}", js_str(to.get("on")), if *to.get("part") != JsVal::Undef { format!(" ({})", js_str(to.get("part"))) } else { String::new() })
}
fn carrier_of(a: &JsVal) -> JsVal {
	if a.get("kind").str() == Some("hold") {
		return a.get("who").clone();
	}
	let to = a.get("to");
	if *to.get("joint") != JsVal::Undef {
		return to.get("of").clone();
	}
	or_else(to.get("on"), JsVal::Null)
}

/// Starts and ends the fastenings of line l on frame f.
fn fasten(l: &mut Line, f: f64) {
	let keys: Vec<JsVal> = l.keys.as_ref().and_then(|k| k.arr().map(|a| a.to_vec())).unwrap_or_default();
	let events: Vec<JsVal> = more_get(&l.more, "events").arr().map(|a| a.to_vec()).unwrap_or_default();
	let at_f = |k: &JsVal| matches!(k.get("f"), JsVal::Num(x) if *x == f);
	let mut ends: Vec<JsVal> = keys.iter().filter(|k| at_f(k) && k.get("verb").str() == Some("untie")).cloned().collect();
	ends.extend(events.iter().filter(|e| at_f(e) && truthy(e.get("off"))).cloned());
	let mut starts: Vec<JsVal> = keys.iter().filter(|k| at_f(k) && k.get("verb").str() != Some("untie")).cloned().collect();
	starts.extend(events.iter().filter(|e| at_f(e) && !truthy(e.get("off"))).cloned());
	let anchors = arr_mut(more_mut(&mut l.more, "anchors"));
	for k in &ends {
		if k.get("verb").str() == Some("untie") {
			anchors.retain(|a| {
				a.get("kind").str() == Some("hold")
					|| (if *k.get("at") != JsVal::Undef { !strict_eq(a.get("s"), k.get("at")) } else if *k.get("to") != JsVal::Undef { json_str(a.get("to")) != json_str(k.get("to")) } else { false })
			});
		} else {
			anchors.retain(|a| !(a.get("kind").str() == Some("hold") && strict_eq(a.get("who"), k.get("who")) && (*k.get("hand") == JsVal::Undef || strict_eq(a.get("hand"), k.get("hand")))));
		}
	}
	for k in &starts {
		let a = if truthy(k.get("verb")) {
			let verb = k.get("verb");
			obj(vec![("kind", verb.clone()), ("to", k.get("to").clone()), ("s", if verb.str() == Some("tie") { k.get("at").clone() } else { JsVal::Null }), ("over", or_else(k.get("over"), JsVal::Num(0.0))), ("f0", JsVal::Num(f))])
		} else {
			obj(vec![("kind", JsVal::Str("hold".into())), ("who", k.get("who").clone()), ("hand", k.get("hand").clone()), ("s", or_else(k.get("at"), JsVal::Null)), ("over", JsVal::Num(0.0)), ("f0", JsVal::Num(f))])
		};
		let a_hold = a.get("kind").str() == Some("hold");
		anchors.retain(|b| !(*a.get("s") != JsVal::Null && strict_eq(b.get("s"), a.get("s"))) && !(a_hold && b.get("kind").str() == Some("hold") && strict_eq(b.get("who"), a.get("who")) && strict_eq(b.get("hand"), a.get("hand"))));
		anchors.push(a);
	}
}

struct Fixed {
	i: f64,
	p: V3,
}
/// Point index of anchor a of l, given its target p.
fn index_of(l: &Line, a: &mut JsVal, p: V3, fixed: &[Fixed], f: f64) -> f64 {
	let n = l.n.unwrap_or(f64::NAN);
	let seg = l.seg.unwrap_or(f64::NAN);
	if a.get("kind").str() != Some("over") {
		if *a.get("s") == JsVal::Null {
			obj_set(a, "s", JsVal::Num(nearest(l, p)));
		}
		return max(0.0, min(n, round(js_n(a.get("s")) / seg)));
	}
	if *a.get("i") == JsVal::Undef {
		let x = xs(l);
		let mut d = f64::INFINITY;
		for i in 1..nn(l) {
			let e = hypot3(x[i * 3] - p[0], x[i * 3 + 1] - p[1], x[i * 3 + 2] - p[2]);
			if e < d {
				d = e;
				obj_set(a, "i", JsVal::Num(i as f64));
			}
		}
	}
	let ai = js_n(a.get("i"));
	let mut lo: Vec<&Fixed> = fixed.iter().filter(|b| b.i < ai).collect();
	lo.sort_by(|x, y| cmp_num(y.i - x.i));
	let mut hi: Vec<&Fixed> = fixed.iter().filter(|b| b.i > ai).collect();
	hi.sort_by(|x, y| cmp_num(x.i - y.i));
	if let (Some(lo), Some(hi)) = (lo.first(), hi.first()) {
		if hi.i - lo.i > 1.0 {
			let dl = hypot3(p[0] - lo.p[0], p[1] - lo.p[1], p[2] - lo.p[2]);
			let dh = hypot3(hi.p[0] - p[0], hi.p[1] - p[1], hi.p[2] - p[2]);
			let s = dl + dh;
			let want = max(lo.i + 1.0, min(hi.i - 1.0, round(lo.i + (hi.i - lo.i) * dl / (if s == 0.0 || s.is_nan() { 1.0 } else { s }))));
			let ni = if f == 0.0 { want } else { ai + sign(want - ai) };
			obj_set(a, "i", JsVal::Num(ni));
		}
	}
	js_n(a.get("i"))
}
fn cmp_num(d: f64) -> std::cmp::Ordering {
	if d < 0.0 { std::cmp::Ordering::Less } else if d > 0.0 { std::cmp::Ordering::Greater } else { std::cmp::Ordering::Equal }
}

fn told_push(l: &mut Line, k: &str, v: JsVal) {
	let told = l.told.get_or_insert_with(|| JsVal::object(Vec::new()));
	arr_push(super::prop_frame::obj_mut(told, k), v);
}

/// `solveLines(props, f, ctx)`: solves every line for frame f (after the frame's bodies and props); writes the clip's
/// points.
pub fn solve_lines(props: &Obj<Prop>, lines: &mut Lines, f: f64, ctx: &LineCtx) -> Res<()> {
	if lines.is_empty() {
		return Ok(());
	}
	let solids = solids_at(props, ctx.hollow);
	for k in 0..lines.len() {
		fasten(&mut lines[k].1, f);
		let mut pins: Pins = Vec::new();
		let mut now: Vec<(f64, String, JsVal, JsVal)> = Vec::new();
		let mut fixed: Vec<Fixed> = Vec::new();
		let anchors: Vec<JsVal> = more_get(&lines[k].1.more, "anchors").arr().map(|a| a.to_vec()).unwrap_or_default();
		let mut order: Vec<usize> = (0..anchors.len()).filter(|&n| anchors[n].get("kind").str() != Some("over")).collect();
		order.extend((0..anchors.len()).filter(|&n| anchors[n].get("kind").str() == Some("over")));
		for n in order {
			let mut a = more_get(&lines[k].1.more, "anchors").arr().unwrap()[n].clone();
			let mut p = {
				let (_, l) = &lines[k];
				target_of(l, &a, f, props, Some(&*lines), ctx.by_id)?
			};
			let l = &mut lines[k].1;
			let i = index_of(l, &mut a, p, &fixed, f);
			let iu = i as usize;
			let here = p3(xs(l), iu);
			if a.get("kind").str() != Some("over") {
				fixed.push(Fixed { i, p });
			}
			let seg = l.seg.unwrap_or(f64::NAN);
			let r = l.r.unwrap_or(f64::NAN);
			if *a.get("start") == JsVal::Undef {
				obj_set(&mut a, "start", JsVal::from_v3(here));
				if f > 0.0 && matches!(a.get("over"), JsVal::Num(x) if *x == 0.0) {
					let d = hypot3(p[0] - here[0], p[1] - here[1], p[2] - here[2]);
					if d > 0.05 {
						told_push(l, "jumps", obj(vec![("f", JsVal::Num(f)), ("s", JsVal::Num(to_fixed(i * seg, 2).parse().unwrap_or(f64::NAN))), ("name", JsVal::Str(name_of(&a))), ("d", JsVal::Num(d))]));
					}
				}
			}
			let over = js_n(a.get("over"));
			let f0 = js_n(a.get("f0"));
			if over > 0.0 && f - f0 < over && f > 0.0 {
				p = mix_v(js_v3(a.get("start")), p, smooth((f - f0) / over));
			}
			if p[1] < r {
				told_push(l, "floor", obj(vec![("f", JsVal::Num(f)), ("s", JsVal::Num(to_fixed(i * seg, 2).parse().unwrap_or(f64::NAN))), ("name", JsVal::Str(name_of(&a))), ("d", JsVal::Num(r - p[1]))]));
				p[1] = r;
			}
			pins_set(&mut pins, iu, p);
			now.push((i, name_of(&a), a.get("kind").clone(), carrier_of(&a)));
			arr_mut(more_mut(&mut l.more, "anchors"))[n] = a;
		}
		let l = &mut lines[k].1;
		let id = l.id.clone().unwrap_or_default();
		let mut stepper = |l: &mut Line, pins: &Pins, solids: &[Solid], damp: f64, len: Option<&[f64]>| step(l, pins, solids, damp, len);
		if f == 0.0 {
			let laid = lay_out(l, &pins);
			let seg = l.seg.unwrap_or(f64::NAN);
			for k2 in 0..SETTLE {
				let len: Option<Vec<f64>> = laid.as_ref().filter(|_| k2 < PAY).map(|laid| laid.iter().map(|d| d + (seg - d) * (k2 + 1) as f64 / PAY as f64).collect());
				kept_step(&mut stepper, &format!("{id} 0 {k2}"), l, &pins, &solids, SETTLE_DAMP, len.as_deref())?;
			}
			vs_mut(l).iter_mut().for_each(|v| *v = 0.0);
		}
		kept_step(&mut stepper, &format!("{id} {}", num_str(f)), l, &pins, &solids, DAMP, None)?;
		let n = nn(l);
		if !l.out.as_ref().is_some_and(truthy) {
			let shown_n = more_get(&l.more, "shownKeys").arr().map(|a| a.len()).unwrap_or(0);
			let mut o = obj(vec![
				("id", JsVal::Str(id.clone())),
				("length", JsVal::Num(l.l.unwrap_or(f64::NAN))),
				("thick", JsVal::Num(2.0 * l.r.unwrap_or(f64::NAN))),
				("segments", JsVal::Num(l.n.unwrap_or(f64::NAN))),
				("points", JsVal::Typed("f32".into(), vec![0.0; (ctx.frames as usize) * (n + 1) * 3])),
				("by", JsVal::array(vec![])),
			]);
			if shown_n > 0 {
				obj_set(&mut o, "shown", JsVal::array(vec![]));
			}
			l.out = Some(o);
		}
		let x = xs(l).to_vec();
		let shown = if more_get(&l.more, "shownKeys").arr().is_some_and(|a| !a.is_empty()) || l.out.as_ref().is_some_and(|o| *o.get("shown") != JsVal::Undef) {
			let pk: Vec<PropKey> = FromJs::from_js(more_get(&l.more, "shownKeys"));
			let lp = Prop { id: Some(id.clone()), shown_keys: Some(pk), ..Default::default() };
			Some(super::prop_keys::shown_at(&lp, f)?)
		} else {
			None
		};
		let out = l.out.as_mut().unwrap();
		if let JsVal::Typed(_, pts) = super::prop_frame::obj_mut(out, "points") {
			let at = (f as usize) * (n + 1) * 3;
			for (j, v) in x.iter().enumerate() {
				if at + j < pts.len() {
					pts[at + j] = *v as f32 as f64;
				}
			}
		}
		let mut by: Vec<JsVal> = Vec::new();
		for (_, _, _, b) in &now {
			if truthy(b) && !by.iter().any(|x| strict_eq(x, b)) {
				by.push(b.clone());
			}
		}
		arr_push(super::prop_frame::obj_mut(out, "by"), JsVal::array(by));
		if *out.get("shown") != JsVal::Undef {
			if let Some(s) = shown {
				arr_push(super::prop_frame::obj_mut(out, "shown"), JsVal::Num(s));
			}
		}
		now.sort_by(|a, b| cmp_num(a.0 - b.0));
		let span: Vec<JsVal> = now.into_iter().map(|(i, name, kind, by)| obj(vec![("i", JsVal::Num(i)), ("name", JsVal::Str(name)), ("kind", kind), ("by", by)])).collect();
		told_push(l, "spans", JsVal::array(span));
	}
	Ok(())
}

/// `linesOut(props, hollow)`: the clip's lines and what the tool reads of them ({ clip, aux: { lines, lineSolids } }).
pub fn lines_out(props: &Obj<Prop>, lines: Option<&Lines>, hollow: &[String]) -> Res<JsVal> {
	let empty: Lines = Vec::new();
	let lines = lines.unwrap_or(&empty);
	let solids: Vec<JsVal> = props.0.iter().filter(|(_, p)| !p.id.as_ref().is_some_and(|id| hollow.contains(id))).map(|(_, p)| {
		let boxes: Vec<JsVal> = boxes_of(p).iter().map(|b| obj(vec![("c", b.get("c").clone()), ("q", b.get("q").clone()), ("h", b.get("h").clone())])).collect();
		obj(vec![("id", p.id.as_ref().map(|s| JsVal::Str(s.clone())).unwrap_or(JsVal::Undef)), ("boxes", JsVal::array(boxes))])
	}).collect();
	let clip: Vec<JsVal> = lines.iter().map(|(_, l)| l.out.clone().unwrap_or(JsVal::Undef)).collect();
	let mut aux_lines = JsVal::object(Vec::new());
	for (_, l) in lines {
		let mut e = obj(vec![("seg", JsVal::Num(l.seg.unwrap_or(f64::NAN))), ("R", JsVal::Num(l.r.unwrap_or(f64::NAN)))]);
		if let Some(JsVal::Obj(t)) = &l.told {
			for (k, v) in t.iter() {
				obj_set(&mut e, k, v.clone());
			}
		}
		obj_set(&mut aux_lines, &l.id.clone().unwrap_or_default(), e);
	}
	Ok(obj(vec![("clip", JsVal::array(clip)), ("aux", obj(vec![("lines", aux_lines), ("lineSolids", JsVal::array(solids))]))]))
}

/// `lineHold(id, verb, o, k, keys, events, l)`: a hold or a release of a line by character id: the hand keys and the
/// line's event.
pub fn line_hold(id: &String, verb: &String, o: &JsVal, k: &Key, keys: &mut JsVal, events: &mut JsVal, l: &Line) -> Res<()> {
	let name = ["L", "R"];
	let hand = o.get("hand").str();
	let hands: Option<Vec<usize>> = match hand {
		Some("both") => Some(vec![0, 1]),
		Some("L") => Some(vec![0]),
		Some("R") => Some(vec![1]),
		_ => None,
	};
	let kf = k.f.unwrap_or(f64::NAN);
	if verb == "release" {
		let mut e = obj(vec![("f", JsVal::Num(kf)), ("prop", o.get("prop").clone()), ("who", JsVal::Str(id.clone()))]);
		if let Some(h) = hands.as_ref().filter(|h| h.len() == 1) {
			obj_set(&mut e, "hand", JsVal::Num(h[0] as f64));
		}
		obj_set(&mut e, "off", JsVal::Bool(true));
		arr_push(events, e);
		return Ok(());
	}
	let Some(hands) = hands else { return Err(bad(id, format!("hold at frame {}: hand wants \"L\", \"R\" or \"both\"", num_str(kf)))) };
	let ll = l.l.unwrap_or(f64::NAN);
	for i in hands {
		let oa = o.get("at");
		let at = match oa {
			JsVal::Num(_) => oa.clone(),
			_ => oa.get(name[i]).clone(),
		};
		if *oa != JsVal::Undef && !(matches!(at, JsVal::Num(v) if v.is_finite() && v >= 0.0 && v <= ll)) {
			return Err(bad(id, format!("hold of the line {} at frame {}: at wants metres along it from 0 to {} (one number, or {{L, R}} for both hands), got {}", l.id.clone().unwrap_or_default(), num_str(kf), num_str(ll), json_str(oa))));
		}
		let place = if at == JsVal::Undef { JsVal::Undef } else { obj(vec![("on", o.get("prop").clone()), ("at", at.clone())]) };
		let over = if at == JsVal::Undef { 0.0 } else { max(0.0, ceil(k.over.unwrap_or(f64::NAN))) };
		let list = super::prop_frame::obj_mut(keys, name[i]);
		if over > 0.0 {
			let mut kk = k.to_js();
			obj_set(&mut kk, "to", place.clone());
			arr_push(list, kk);
		}
		let mut keep = obj(vec![("f", JsVal::Num(kf + over)), ("over", JsVal::Num(0.0)), ("ease", JsVal::Str("inout".into()))]);
		obj_set(&mut keep, "fast", k.fast.map(JsVal::Bool).unwrap_or(JsVal::Undef));
		obj_set(&mut keep, "to", JsVal::Str("keep".into()));
		obj_set(&mut keep, "place", place.clone());
		obj_set(&mut keep, "auto", JsVal::Bool(true));
		obj_set(&mut keep, "by", JsVal::Num(kf));
		arr_push(list, keep);
		let mut e = obj(vec![("f", JsVal::Num(kf + over)), ("prop", o.get("prop").clone()), ("who", JsVal::Str(id.clone())), ("hand", JsVal::Num(i as f64))]);
		obj_set(&mut e, "at", at);
		arr_push(events, e);
	}
	Ok(())
}

fn hollow_in(v: &JsVal) -> Vec<String> {
	match v {
		JsVal::Set(items) | JsVal::Arr(items) => items.iter().map(js_str).collect(),
		_ => Vec::new(),
	}
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("lineHold", |call: &mut Call| {
	let id: String = call.arg(0);
	let verb: String = call.arg(1);
	let o: JsVal = call.arg(2);
	let k: Key = call.arg(3);
	let mut keys: JsVal = call.arg(4);
	let mut events: JsVal = call.arg(5);
	let l: Line = line_from_js(&call.args.get(6).cloned().unwrap_or_default());
	let result_ = line_hold(&id, &verb, &o, &k, &mut keys, &mut events, &l);
	call.args[4] = keys;
	call.args[5] = events;
	call.done(result_)
	}),
	("lineProblems", |call: &mut Call| {
	let p: JsVal = call.arg(0);
	let w: String = call.arg(1);
	call.done(Ok(line_problems(&p, &w)))
	}),
	("linesOut", |call: &mut Call| {
	let props = props_in(&call.args[0]);
	let lines = lines_in(&call.args[0]);
	let hollow = hollow_in(&call.args.get(1).cloned().unwrap_or_default());
	let result_ = lines_out(&props, lines.as_ref(), &hollow);
	call.done(result_)
	}),
	("makeLines", |call: &mut Call| {
	let lines: JsVal = call.arg(0);
	let spec: Spec = call.arg(1);
	let result_ = make_lines(&lines, &spec).map(|l| lines_js(&l));
	call.done(result_)
	}),
	("solveLines", |call: &mut Call| {
	let props = props_in(&call.args[0]);
	let mut lines = lines_in(&call.args[0]).unwrap_or_default();
	let f: f64 = call.arg(1);
	let ctx = call.args.get(2).cloned().unwrap_or_default();
	let by_id: Obj<Char> = FromJs::from_js(ctx.get("byId"));
	let hollow = hollow_in(ctx.get("hollow"));
	let lctx = LineCtx { by_id: &by_id, frames: js_n(ctx.get("F")), hollow: &hollow };
	let result_ = solve_lines(&props, &mut lines, f, &lctx);
	let lj = lines_js(&lines);
	if let JsVal::Obj(fields) = &mut call.args[0] {
		if let Some(slot) = fields.iter_mut().find(|(k, _)| k == super::line_point::LINES_KEY) {
			slot.1 = lj.clone();
		}
	}
	// ctx.props is the props argument again
	if let Some(JsVal::Obj(cf)) = call.args.get_mut(2) {
		if let Some((_, JsVal::Obj(fields))) = cf.iter_mut().find(|(k, _)| k == "props") {
			if let Some(slot) = fields.iter_mut().find(|(k, _)| k == super::line_point::LINES_KEY) {
				slot.1 = lj;
			}
		}
	}
	call.done(result_)
	}),
	("splitLines", |call: &mut Call| {
	let def = call.args.get(0).cloned().unwrap_or_default();
	call.done(Ok(split_lines_js(&def)))
	}),
	]
}
