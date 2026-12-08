//! src/lowvis/pi/bodies.mjs (258 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_bodies
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::gaps::GAP;
use crate::pi::held_rows::seen_of;
use crate::pi::inside::{look_raw, LIMIT};
use crate::pi::instances::jsx::*;
use cc_motion::m::body_parts::body_look;
use cc_motion::m::parts::part_boxes_js;
use cc_motion::m::solve::{SOLE, TOE};
use cc_motion::math::{q_mul, q_rotate, Q, V3};
use cc_motion::rig::{j, rig};

fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn apart(a: V3, b: V3, r: f64) -> bool {
	let (x, y, z) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
	x * x + y * y + z * z > r * r
}
fn unit(v: V3) -> Option<V3> {
	let l = hypot(&v);
	if l > 1e-12 {
		Some([v[0] / l, v[1] / l, v[2] / l])
	} else {
		None
	}
}
fn num1(v: f64) -> String {
	ns(round(v * 10.0) / 10.0)
}
const LIMB: [&str; 4] = ["L hand", "R hand", "L foot", "R foot"];
const HAND: [usize; 2] = [j::LEFT_HAND, j::RIGHT_HAND];
const FOOT: [usize; 2] = [j::LEFT_FOOT, j::RIGHT_FOOT];
const CHAIN: [[usize; 3]; 4] = [[j::LEFT_ARM, j::LEFT_FORE_ARM, j::LEFT_HAND], [j::RIGHT_ARM, j::RIGHT_FORE_ARM, j::RIGHT_HAND], [j::LEFT_UP_LEG, j::LEFT_LEG, j::LEFT_FOOT], [j::RIGHT_UP_LEG, j::RIGHT_LEG, j::RIGHT_FOOT]];
const HANDS_MOVE: [&str; 3] = ["carry", "hold", "place"];
fn chain_of(jn: usize) -> i64 {
	CHAIN.iter().position(|ch| ch.contains(&jn)).map(|i| i as i64).unwrap_or(-1)
}
fn arms() -> Vec<usize> {
	CHAIN[0].iter().chain(CHAIN[1].iter()).copied().collect()
}
fn limbs_all() -> Vec<usize> {
	CHAIN.iter().flatten().copied().collect()
}
fn tip(jn: usize) -> Option<V3> {
	let r = rig();
	let name = &r.joints[jn];
	r.tips.iter().find(|(k, _)| k == name).map(|(_, t)| [t[0] - r.rest[jn][0], t[1] - r.rest[jn][1], t[2] - r.rest[jn][2]])
}
fn bone_length(jn: usize) -> f64 {
	let r = rig();
	let mut l = 0.0;
	let mut k = jn;
	while r.parent[k] >= 0 {
		l += hypot(&r.offset[k]);
		k = r.parent[k] as usize;
	}
	l
}
fn joint_name(jn: usize) -> String {
	rig().joints[jn].clone()
}

/// A convex solid in its own frame: corners, triangles, face planes, edge directions, edges, the ball around it.
#[derive(Clone, Debug)]
struct Shape {
	v: Vec<V3>,
	tris: Vec<[usize; 3]>,
	n: Vec<V3>,
	off: Vec<f64>,
	d: Vec<V3>,
	e: Vec<(usize, usize)>,
	r: f64,
	g: V3,
}
fn shape_of(v: Vec<V3>, t: &[[usize; 3]], e: Vec<(usize, usize)>) -> Shape {
	let mut nl: Vec<V3> = Vec::new();
	for tr in t {
		if let Some(m) = unit(cross(sub(v[tr[1]], v[tr[0]]), sub(v[tr[2]], v[tr[0]]))) {
			if !nl.iter().any(|x| dot(*x, m) > 1.0 - 1e-9) {
				nl.push(m);
			}
		}
	}
	let g: V3 = [0, 1, 2].map(|k| v.iter().fold(0.0, |s, p| s + p[k]) / v.len() as f64);
	let mut d: Vec<V3> = Vec::new();
	for (a, b) in &e {
		if let Some(u) = unit(sub(v[*b], v[*a])) {
			if !d.iter().any(|x| dot(*x, u).abs() > 1.0 - 1e-9) {
				d.push(u);
			}
		}
	}
	let off = nl.iter().map(|m| max_of(&v.iter().map(|p| dot(*p, *m)).collect::<Vec<_>>())).collect();
	let r = max_of(&v.iter().map(|p| hypot(&sub(*p, g))).collect::<Vec<_>>());
	Shape { v, tris: t.to_vec(), n: nl, off, d, e, r, g }
}
struct Solids {
	solids: Vec<(usize, Shape)>,
	reach: f64,
}
fn solids_of(look: &JsVal) -> &'static Solids {
	use std::sync::{Mutex, OnceLock};
	static CACHE: OnceLock<Mutex<Vec<(String, &'static Solids)>>> = OnceLock::new();
	let name = body_look(look);
	let m = CACHE.get_or_init(|| Mutex::new(Vec::new()));
	let mut g = m.lock().unwrap();
	if let Some((_, s)) = g.iter().find(|(k, _)| *k == name) {
		return s;
	}
	let solids: Vec<(usize, Shape)> = look_raw(&name).into_iter().map(|o| (o.joint, shape_of(o.v.clone(), &o.t, o.e.iter().map(|x| (x.0, x.1)).collect()))).collect();
	let mut all: Vec<f64> = solids.iter().map(|(jn, o)| bone_length(*jn) + max_of(&o.v.iter().map(|p| hypot(p)).collect::<Vec<_>>())).collect();
	for jn in limbs_all() {
		if let Some(t) = tip(jn) {
			all.push(bone_length(jn) + hypot(&t));
		}
	}
	let made: &'static Solids = Box::leak(Box::new(Solids { solids, reach: max_of(&all) }));
	g.push((name, made));
	made
}
const BOX_T: [[usize; 3]; 12] = [[0, 1, 3], [0, 3, 2], [4, 6, 7], [4, 7, 5], [0, 4, 5], [0, 5, 1], [2, 3, 7], [2, 7, 6], [0, 2, 6], [0, 6, 4], [1, 5, 7], [1, 7, 3]];
const BOX_E: [(usize, usize); 12] = [(0, 1), (2, 3), (4, 5), (6, 7), (0, 2), (1, 3), (4, 6), (5, 7), (0, 4), (1, 5), (2, 6), (3, 7)];
/// A shape where the measures read it: in the world (a prop's box) or placed (a body's part about its joint).
#[derive(Clone, Debug)]
struct W {
	local: Shape,
	placed: bool,
	pp: V3,
	iq: Q,
	s: f64,
	v: Vec<V3>,
	n: Vec<V3>,
	d: Vec<V3>,
	g: V3,
	r: f64,
	ball: Option<(V3, f64)>,
}
fn box_shape(c: V3, q: Q, h: V3) -> W {
	let v: Vec<V3> = (0..8).map(|i| {
		let l = q_rotate(q, [if i & 4 != 0 { 1.0 } else { -1.0 } * h[0], if i & 2 != 0 { 1.0 } else { -1.0 } * h[1], if i & 1 != 0 { 1.0 } else { -1.0 } * h[2]]);
		[c[0] + l[0], c[1] + l[1], c[2] + l[2]]
	}).collect();
	let sh = shape_of(v, &BOX_T, BOX_E.to_vec());
	W { v: sh.v.clone(), n: sh.n.clone(), d: sh.d.clone(), g: sh.g, r: sh.r, local: sh, placed: false, pp: [0.0; 3], iq: [0.0, 0.0, 0.0, 1.0], s: 1.0, ball: None }
}
fn placed(o: &Shape, pp: V3, q: Q, s: f64) -> W {
	let w = |x: V3| {
		let r = q_rotate(q, x);
		[pp[0] + r[0] * s, pp[1] + r[1] * s, pp[2] + r[2] * s]
	};
	W { v: o.v.iter().map(|x| w(*x)).collect(), n: o.n.iter().map(|x| q_rotate(q, *x)).collect(), d: o.d.iter().map(|x| q_rotate(q, *x)).collect(), g: w(o.g), r: o.r * s, local: o.clone(), placed: true, pp, iq: [-q[0], -q[1], -q[2], q[3]], s, ball: None }
}
fn tri_dist(p: V3, a: V3, b: V3, c: V3) -> f64 {
	let nn = cross(sub(b, a), sub(c, a));
	let side = |x: V3, y: V3| dot(cross(sub(y, x), sub(p, x)), nn) >= 0.0;
	if dot(nn, nn) > 1e-24 && side(a, b) && side(b, c) && side(c, a) {
		return dot(sub(p, a), nn).abs() / hypot(&nn);
	}
	min_of(&[seg_point(p, a, b), seg_point(p, b, c), seg_point(p, c, a)])
}
fn seg_point(p: V3, a: V3, b: V3) -> f64 {
	let ab = sub(b, a);
	let l = dot(ab, ab);
	let t = if l > 0.0 { max_of(&[0.0, min_of(&[1.0, dot(sub(p, a), ab) / l])]) } else { 0.0 };
	hypot(&sub(p, [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t]))
}
fn seg_seg(a: V3, b: V3, c: V3, d: V3) -> f64 {
	let (u, v, w) = (sub(b, a), sub(d, c), sub(a, c));
	let (aa, bb, cc, dd, ee) = (dot(u, u), dot(u, v), dot(v, v), dot(u, w), dot(v, w));
	let den = aa * cc - bb * bb;
	let mut s = if den > 1e-18 { max_of(&[0.0, min_of(&[1.0, (bb * ee - cc * dd) / den])]) } else { 0.0 };
	let mut t = if cc > 0.0 { (bb * s + ee) / cc } else { 0.0 };
	if t < 0.0 || t > 1.0 {
		t = max_of(&[0.0, min_of(&[1.0, t])]);
		s = if aa > 0.0 { max_of(&[0.0, min_of(&[1.0, (bb * t - dd) / aa])]) } else { 0.0 };
	}
	hypot(&sub([a[0] + u[0] * s, a[1] + u[1] * s, a[2] + u[2] * s], [c[0] + v[0] * t, c[1] + v[1] * t, c[2] + v[2] * t]))
}
fn point_sd(w: &W, p: V3, only: bool) -> f64 {
	let o = &w.local;
	let k = if w.placed { w.s } else { 1.0 };
	let l = if w.placed { q_rotate(w.iq, sub(p, w.pp)).map(|x| x / k) } else { p };
	let mut m = f64::NEG_INFINITY;
	for i in 0..o.n.len() {
		m = max_of(&[m, dot(l, o.n[i]) - o.off[i]]);
	}
	if m <= 0.0 || only {
		return m * k;
	}
	let mut best = f64::INFINITY;
	for t in &o.tris {
		best = min_of(&[best, tri_dist(l, o.v[t[0]], o.v[t[1]], o.v[t[2]])]);
	}
	best * k
}
fn line_depth(w: &W, p: V3, q: V3) -> f64 {
	let o = &w.local;
	let a = q_rotate(w.iq, sub(p, w.pp));
	let b = q_rotate(w.iq, sub(q, w.pp));
	let aa: Vec<f64> = o.n.iter().enumerate().map(|(i, nn)| o.off[i] * w.s - dot(*nn, a)).collect();
	let bb: Vec<f64> = o.n.iter().map(|nn| dot(*nn, a) - dot(*nn, b)).collect();
	let g = |t: f64| {
		let mut m = f64::INFINITY;
		for i in 0..aa.len() {
			m = min_of(&[m, aa[i] + bb[i] * t]);
		}
		m
	};
	let (mut lo, mut hi) = (0.0, 1.0);
	for _ in 0..40 {
		let m1 = lo + (hi - lo) / 3.0;
		let m2 = hi - (hi - lo) / 3.0;
		if g(m1) < g(m2) {
			lo = m1;
		} else {
			hi = m2;
		}
	}
	g((lo + hi) / 2.0)
}
fn overlap(a: &W, b: &W, stop: f64) -> f64 {
	let mut depth = f64::INFINITY;
	let mut along = |u: V3| {
		let (mut a0, mut a1, mut b0, mut b1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
		for p in &a.v {
			let x = dot(*p, u);
			a0 = min_of(&[a0, x]);
			a1 = max_of(&[a1, x]);
		}
		for p in &b.v {
			let x = dot(*p, u);
			b0 = min_of(&[b0, x]);
			b1 = max_of(&[b1, x]);
		}
		depth = min_of(&[depth, a1 - b0, b1 - a0]);
		depth <= stop
	};
	for u in a.n.iter().chain(b.n.iter()) {
		if along(*u) {
			return depth;
		}
	}
	for x in &a.d {
		for y in &b.d {
			if let Some(u) = unit(cross(*x, *y)) {
				if along(u) {
					return depth;
				}
			}
		}
	}
	depth
}
fn shape_sd(a: &W, b: &W) -> f64 {
	if !apart(a.g, b.g, a.r + b.r) {
		let d = overlap(a, b, 0.0);
		if d > 0.0 {
			return -d;
		}
	}
	let mut best = f64::INFINITY;
	for p in &a.v {
		for t in &b.local.tris {
			best = min_of(&[best, tri_dist(*p, b.v[t[0]], b.v[t[1]], b.v[t[2]])]);
		}
	}
	for p in &b.v {
		for t in &a.local.tris {
			best = min_of(&[best, tri_dist(*p, a.v[t[0]], a.v[t[1]], a.v[t[2]])]);
		}
	}
	for (x, y) in &a.local.e {
		for (c, d) in &b.local.e {
			best = min_of(&[best, seg_seg(a.v[*x], a.v[*y], b.v[*c], b.v[*d])]);
		}
	}
	best
}
/// One pair's record of a case.
#[derive(Clone)]
struct PairRec {
	value: f64,
	frame: f64,
	frames: Vec<f64>,
	what: JsVal,
}
struct Case {
	key: String,
	kind: String,
	who: JsVal,
	body: JsVal,
	limb: JsVal,
	prop: JsVal,
	limits: Vec<f64>,
	pairs: Vec<(String, PairRec)>,
}
fn note(cases: &mut Vec<Case>, key: String, base: impl FnOnce() -> Case, v: f64, f: f64, what: JsVal) {
	let i = match cases.iter().position(|c| c.key == key) {
		Some(i) => i,
		None => {
			let mut c = base();
			c.key = key.clone();
			cases.push(c);
			cases.len() - 1
		}
	};
	let k = match get(&what, "pair") {
		JsVal::Undef | JsVal::Null => String::new(),
		x => text(&x),
	};
	let e = &mut cases[i];
	let pi = match e.pairs.iter().position(|(x, _)| *x == k) {
		Some(pi) => pi,
		None => {
			e.pairs.push((k, PairRec { value: 0.0, frame: f64::NAN, frames: vec![], what: JsVal::Undef }));
			e.pairs.len() - 1
		}
	};
	let p = &mut e.pairs[pi].1;
	if !p.frames.contains(&f) {
		p.frames.push(f);
	}
	if v > p.value {
		p.value = v;
		p.frame = f;
		p.what = what;
	}
}
fn base_case(kind: &str) -> Case {
	Case { key: String::new(), kind: kind.into(), who: JsVal::Undef, body: JsVal::Undef, limb: JsVal::Undef, prop: JsVal::Undef, limits: vec![], pairs: vec![] }
}
/// The first frame a hand holds the prop a ride carries.
fn held_from(aux: &JsVal, r: &JsVal, ff: f64) -> f64 {
	let end = num_or(&get(r, "next"), ff);
	let held = get(&get(aux, "holders"), &text(&get(r, "prop")));
	let mut f = fnum(r, "began");
	while f < end {
		if truthy(&jsv::at(&held, f as usize)) {
			return f;
		}
		f += 1.0;
	}
	ff
}
/// bodyRows(clip, aux, { def, spec, look }); aux takes the rides' cut as the JS writes it.
pub fn body_rows_r(clip: &JsVal, aux: &mut JsVal, def: &JsVal, spec: &JsVal, look: &JsVal) -> Res<Vec<JsVal>> {
	let (ff, fu) = frames_of(clip);
	let seen = seen_of(clip);
	let so = solids_of(look);
	let chars = items(&get(clip, "characters"));
	let mut cases: Vec<Case> = Vec::new();
	let scale = |c: &JsVal| num_or(&get(c, "scale"), 1.0);
	let off = |c: &JsVal, f: usize, jn: usize, v: V3| {
		let a = joint_at(c, f, jn);
		let d = q_rotate(joint_rot(c, f, jn), v);
		let sc = scale(c);
		[a[0] + d[0] * sc, a[1] + d[1] * sc, a[2] + d[2] * sc]
	};
	let line_of = |c: &JsVal, f: usize, jn: usize| -> (V3, V3) {
		let q = match tip(jn) {
			Some(t) => off(c, f, jn, t),
			None => joint_at(c, f, rig().parent.iter().position(|p| *p == jn as i32).unwrap_or(usize::MAX).min(16)),
		};
		(joint_at(c, f, jn), q)
	};
	let hand_pts = |c: &JsVal, f: usize, i: usize| -> Vec<V3> {
		let (w, t) = line_of(c, f, HAND[i]);
		(0..5).map(|nn| [0, 1, 2].map(|k| w[k] + (t[k] - w[k]) * nn as f64 / 4.0)).collect()
	};
	let foot_pts = |c: &JsVal, f: usize, i: usize| vec![off(c, f, FOOT[i], SOLE), off(c, f, FOOT[i], TOE)];
	let posed = |c: &JsVal, f: usize| -> Vec<(usize, W)> { so.solids.iter().map(|(jn, o)| (*jn, placed(o, joint_at(c, f, *jn), joint_rot(c, f, *jn), scale(c)))).collect() };
	// the tied targets and their spans, per character (by index; a later character of the same id answers for the id)
	let ids: Vec<String> = chars.iter().map(|c| text(&get(c, "id"))).collect();
	let last_of = |id: &str| ids.iter().rposition(|x| x == id);
	let mut tied: Vec<[Vec<(f64, JsVal)>; 4]> = vec![Default::default(); chars.len()];
	let mut spans: Vec<[Vec<(f64, Option<f64>, JsVal)>; 4]> = vec![Default::default(); chars.len()];
	for (ci, c) in chars.iter().enumerate() {
		let k = last_of(&ids[ci]).unwrap();
		let all = get(spec, &ids[ci]);
		let mut acts: Vec<JsVal> = if matches!(all, JsVal::Arr(_)) { items(&all).into_iter().filter(|a| matches!(a, JsVal::Arr(_)) && is_int(&jsv::at(a, 0))).collect() } else { vec![] };
		sort_by(&mut acts, |x, y| num(&jsv::at(x, 0)) - num(&jsv::at(y, 0)));
		for a in &acts {
			let (f0, verb, o) = (num(&jsv::at(a, 0)), jsv::at(a, 1), jsv::at(a, 2));
			let hands = HANDS_MOVE.iter().any(|v| same(&verb, &s(*v)));
			let to: Vec<JsVal> = if same(&verb, &s("pose")) && truthy(&o) { vec![or(&get(&o, "L"), get(&o, "hands")), or(&get(&o, "R"), get(&o, "hands")), get(&o, "footL"), get(&o, "footR")] } else { vec![] };
			for i in 0..4 {
				let ti = to.get(i).cloned().unwrap_or(JsVal::Undef);
				if ti == JsVal::Undef && !(hands && i < 2) {
					continue;
				}
				if let Some(open) = spans[k][i].last_mut() {
					if open.1.is_none() {
						open.1 = Some(f0);
					}
				}
				let body = if truthy(&ti) && matches!(ti, JsVal::Obj(_)) && matches!(get(&ti, "joint"), JsVal::Str(_)) { Some(or(&get(&ti, "of"), s(ids[ci].clone()))) } else { None };
				if let Some(b) = body {
					match tied[k][i].iter_mut().find(|x| x.0 == f0) {
						Some(e) => e.1 = b.clone(),
						None => tied[k][i].push((f0, b.clone())),
					}
					spans[k][i].push((f0, None, b));
				}
			}
		}
	}
	let body_of = |id: &JsVal| -> Option<usize> { if id.is_nullish() { None } else { last_of(&text(id)) } };
	let props = items(&get(clip, "props"));
	let dprops = items(&get(def, "props"));
	let shape_def = |id: &JsVal| -> Option<JsVal> { dprops.iter().rev().find(|p| same(&get(p, "id"), id)).cloned() };
	// riding(f): mutates the rides' cut as the JS does
	let riding = |aux: &mut JsVal, f: usize| -> Vec<(JsVal, usize, usize)> {
		let fl = f as f64;
		let mut out = Vec::new();
		let n_rides = alen(&get(aux, "rides"));
		for k in 0..n_rides {
			let r = jsv::at(&get(aux, "rides"), k);
			let mut ok = truthy(&get(&r, "joint")) && !get(&r, "began").is_nullish() && fl >= fnum(&r, "began") + max_of(&[0.0, num_or(&get(&r, "over"), 0.0) - 1.0]) && fl < num_or(&get(&r, "next"), ff);
			if ok {
				let cut = if get(&r, "cut").is_nullish() {
					let c = held_from(aux, &r, ff);
					let rides = jsv::field(aux, "rides");
					if let Some(e) = rides.at_mut(&format!("/{k}")) {
						jsv::set(e, "cut", n(c));
					}
					n(c)
				} else {
					get(&r, "cut")
				};
				ok = num(&cut) > fl;
			}
			let p = if ok { props.iter().position(|x| same(&get(x, "id"), &get(&r, "prop"))) } else { None };
			let b = body_of(&get(&r, "of"));
			if let (Some(p), Some(b)) = (p, b) {
				if !same(&jsv::at(&get(&props[p], "shown"), f), &n(0.0)) {
					out.push((jsv::at(&get(aux, "rides"), k), p, b));
				}
			}
		}
		out
	};
	let prop_shapes = |p: &JsVal, f: usize| -> Res<Vec<W>> {
		let (pp, pq) = (get(p, "pos"), get(p, "quat"));
		let k = if alen(&pp) == 3 { 0 } else { f };
		let c = [at_n(&pp, k * 3), at_n(&pp, k * 3 + 1), at_n(&pp, k * 3 + 2)];
		let q = [at_n(&pq, k * 4), at_n(&pq, k * 4 + 1), at_n(&pq, k * 4 + 2), at_n(&pq, k * 4 + 3)];
		let size = get(p, "size");
		if same(&get(p, "shape"), &s("sphere")) {
			let mut w = box_shape([0.0; 3], [0.0, 0.0, 0.0, 1.0], [0.0; 3]);
			w.ball = Some((c, at_n(&size, 0) / 2.0));
			return Ok(vec![w]);
		}
		let boxes = part_boxes_js(&get(&shape_def(&get(p, "id")).unwrap_or(JsVal::Undef), "parts"))?;
		let list: Vec<(V3, Q, V3)> = if truthy(&boxes) {
			items(&boxes).iter().map(|b| (jsv::vec3(&get(b, "c")), jsv::quat(&get(b, "q")), jsv::vec3(&get(b, "h")))).collect()
		} else {
			vec![([0.0; 3], [0.0, 0.0, 0.0, 1.0], [at_n(&size, 0) / 2.0, at_n(&size, 1) / 2.0, at_n(&size, 2) / 2.0])]
		};
		Ok(list.into_iter().map(|(bc, bq, bh)| {
			let o = q_rotate(q, bc);
			box_shape([c[0] + o[0], c[1] + o[1], c[2] + o[2]], q_mul(q, bq), bh)
		}).collect())
	};
	let nearest = |list: &[W], parts: &[(usize, W)]| -> (f64, JsVal) {
		let mut best = (f64::INFINITY, JsVal::Null);
		for x in list {
			for (jn, w) in parts {
				if x.ball.is_none() && hypot(&sub(x.g, w.g)) - x.r - w.r >= best.0 {
					continue;
				}
				let d = match x.ball {
					Some((c, r)) => point_sd(w, c, false) - r,
					None => shape_sd(x, w),
				};
				if d < best.0 {
					best = (d, s(joint_name(*jn)));
				}
			}
		}
		best
	};
	let mut left: Vec<(String, f64)> = Vec::new();
	let reach_aux = get(aux, "reach");
	for f in 0..fu {
		let fl = f as f64;
		let pz: Vec<Vec<(usize, W)>> = chars.iter().map(|c| posed(c, f)).collect();
		let pset = |id: &str| -> &Vec<(usize, W)> { &pz[last_of(id).unwrap()] };
		// tied hands and feet
		for (ci, c) in chars.iter().enumerate() {
			let k = last_of(&ids[ci]).unwrap();
			for i in 0..4 {
				let key = get(&jsv::at(&jsv::at(&get(&reach_aux, &ids[ci]), f), i), "key");
				let to = if key.is_nullish() { None } else { tied[k][i].iter().find(|x| includes(std::slice::from_ref(&n(x.0)), &key)).map(|x| x.1.clone()) };
				let Some(to) = to else { continue };
				if !truthy(&to) {
					continue;
				}
				let Some(bi) = body_of(&to) else { continue };
				let pts = if i < 2 { hand_pts(c, f, i) } else { foot_pts(c, f, i - 2) };
				let own = bi == ci;
				let sc = scale(c);
				let mut deep = (0.0, JsVal::Null);
				let mut near = (f64::INFINITY, JsVal::Null);
				let parts: Vec<&(usize, W)> = pset(&ids[bi]).iter().filter(|x| !(own && CHAIN[i].contains(&x.0))).collect();
				let bound: Vec<Vec<f64>> = parts.iter().map(|(_, w)| pts.iter().map(|p| point_sd(w, *p, true)).collect()).collect();
				for (nn, (jn, _)) in parts.iter().enumerate() {
					for d in &bound[nn] {
						if -d > deep.0 {
							deep = (-d, s(joint_name(*jn)));
						}
					}
				}
				if !(deep.0 > LIMIT * sc) {
					for (nn, (jn, w)) in parts.iter().enumerate() {
						for (kk, p) in pts.iter().enumerate() {
							if bound[nn][kk] >= near.0 {
								continue;
							}
							let d = max_of(&[0.0, point_sd(w, *p, false)]);
							if d < near.0 {
								near = (d, s(joint_name(*jn)));
							}
						}
					}
				}
				let inside = deep.0 > LIMIT * sc;
				let gone = !inside && near.0 > GAP * sc && {
					let rs = riding(aux, f);
					let mut any = false;
					for (_, p, b) in rs {
						if b != bi {
							continue;
						}
						if prop_shapes(&props[p], f)?.iter().any(|x| pts.iter().any(|q| (match x.ball { Some((c, r)) => hypot(&sub(*q, c)) - r, None => point_sd(x, *q, false) }) <= GAP * sc)) {
							any = true;
							break;
						}
					}
					!any
				};
				if inside || gone {
					let (who, body) = (get(c, "id"), get(&chars[bi], "id"));
					let what = if inside { obj(vec![("inside", b(true)), ("part", deep.1.clone())]) } else { obj(vec![("part", near.1.clone())]) };
					note(&mut cases, format!("body:{}.{}>{}", ids[ci], LIMB[i], ids[bi]), || Case { who, body, limb: s(LIMB[i]), limits: vec![LIMIT * sc, GAP * sc], ..base_case("tied") }, if inside { deep.0 } else { near.0 }, fl, what);
				}
			}
		}
		// rides on a joint with a drawn part
		for (r, p, bi) in riding(aux, f) {
			let rj = get(&r, "joint");
			let jn = rj.str().and_then(|x| rig().index(x));
			let parts: Vec<(usize, W)> = pset(&ids[bi]).iter().filter(|x| Some(x.0) == jn).cloned().collect();
			if parts.is_empty() {
				continue;
			}
			let sc = scale(&chars[bi]);
			let list = prop_shapes(&props[p], f)?;
			let mut near = nearest(&list, &parts);
			let hollow = shape_def(&get(&props[p], "id")).map(|d| get(&d, "hollow")).unwrap_or(JsVal::Undef);
			let inside = hollow != JsVal::Bool(true) && -near.0 > LIMIT * sc;
			if near.0 > GAP * sc {
				near = nearest(&list, pset(&ids[bi]));
			}
			let gone = near.0 > GAP * sc;
			if inside || gone {
				let prop = get(&r, "prop");
				let body = get(&chars[bi], "id");
				note(&mut cases, format!("body:{}.ride>{}", text(&prop), ids[bi]), || Case { prop, body, limits: vec![LIMIT * sc, GAP * sc], limb: JsVal::Undef, ..base_case("ride") }, near.0.abs(), fl, obj(vec![("inside", b(inside)), ("part", near.1.clone())]));
			}
		}
		// limbs through bodies
		for ia in 0..chars.len() {
			for ib in ia..chars.len() {
				let (a, bb) = (&chars[ia], &chars[ib]);
				let own = ia == ib;
				let sc = min_of(&[scale(a), scale(bb)]);
				let lim = LIMIT * sc;
				if !own && apart(joint_at(a, f, j::HIPS), joint_at(bb, f, j::HIPS), so.reach * (scale(a) + scale(bb))) {
					continue;
				}
				let name = |c: &JsVal, x: &str| if own { x.to_string() } else { format!("{}'s {x}", text(&get(c, "id"))) };
				let mut pairs: Vec<(String, String, String, f64)> = Vec::new();
				let mut limbs = |c: &JsVal, d: &JsVal, left: &mut Vec<(String, f64)>, pairs: &mut Vec<(String, String, String, f64)>| {
					let (cid, did) = (text(&get(c, "id")), text(&get(d, "id")));
					let ck = last_of(&cid).unwrap();
					for jn in if own { arms() } else { limbs_all() } {
						let i = chain_of(jn) as usize;
						let hand = if CHAIN[i][2] == jn { Some(format!("{cid} {i} {did}")) } else { None };
						let (p, q) = line_of(c, f, jn);
						let mut deep: Vec<(String, f64)> = Vec::new();
						if let Some(h) = &hand {
							if spans[ck][i].iter().any(|e| same(&e.2, &s(did.clone())) && fl >= e.0 && fl < e.1.unwrap_or(ff)) {
								match left.iter_mut().find(|x| x.0 == *h) {
									Some(e) => e.1 = fl,
									None => left.push((h.clone(), fl)),
								}
								continue;
							}
						}
						for (yj, yw) in pset(&did) {
							if !(own && (chain_of(*yj) == i as i64 || rig().parent[jn] == *yj as i32)) && seg_point(yw.g, p, q) <= yw.r {
								let v = line_depth(yw, p, q);
								if v > lim {
									deep.push((joint_name(*yj), v));
								}
							}
						}
						if let Some(h) = &hand {
							if !deep.is_empty() && left.iter().find(|x| x.0 == *h).map(|x| x.1) == Some(fl - 1.0) {
								left.iter_mut().find(|x| x.0 == *h).unwrap().1 = fl;
								continue;
							}
						}
						for (y, v) in deep {
							pairs.push((format!("{cid} {}|{y}", joint_name(jn)), name(c, &joint_name(jn)), name(d, &y), v));
						}
					}
				};
				limbs(a, bb, &mut left, &mut pairs);
				if !own {
					limbs(bb, a, &mut left, &mut pairs);
					for (xj, xw) in pset(&ids[ia]) {
						for (yj, yw) in pset(&ids[ib]) {
							if chain_of(*xj) < 0 && chain_of(*yj) < 0 && !apart(xw.g, yw.g, xw.r + yw.r) {
								let v = overlap(xw, yw, lim);
								if v > lim {
									pairs.push((format!("{} {}|{}", ids[ia], joint_name(*xj), joint_name(*yj)), name(a, &joint_name(*xj)), name(bb, &joint_name(*yj)), v));
								}
							}
						}
					}
				}
				for (pair, x, y, v) in pairs {
					let (who, body) = (get(a, "id"), get(bb, "id"));
					note(&mut cases, format!("body:{}.limbs>{}", ids[ia], ids[ib]), || Case { who, body, limits: vec![lim], ..base_case("through") }, v, fl, obj(vec![("pair", s(pair)), ("x", s(x)), ("y", s(y))]));
				}
			}
		}
	}
	// told: the pairs past the limit on enough frames; a case's row is its deepest such pair
	let mut rows: Vec<(f64, JsVal)> = Vec::new();
	for e in &cases {
		let pairs: Vec<&PairRec> = e.pairs.iter().map(|x| &x.1).filter(|p| p.frames.len() as f64 >= seen).collect();
		let mut top: Option<&PairRec> = None;
		for p in &pairs {
			if p.value > top.map(|t| t.value).unwrap_or(0.0) {
				top = Some(p);
			}
		}
		let Some(top) = top else { continue };
		let mut frames: Vec<f64> = Vec::new();
		for p in &pairs {
			for f in &p.frames {
				if !frames.contains(f) {
					frames.push(*f);
				}
			}
		}
		sort_nums(&mut frames);
		rows.push((top.value, row_of(e, top, &frames, pairs.len() as f64 - 1.0)));
	}
	sort_by(&mut rows, |x, y| y.0 - x.0);
	Ok(rows.into_iter().map(|x| x.1).collect())
}
/// rowOf(e): a case as the row measure.mjs tells.
fn row_of(e: &Case, top: &PairRec, frames: &[f64], more: f64) -> JsVal {
	let nf = frames.len();
	let span = format!("on {nf} frame{}, from f{} to f{}", if nf == 1 { "" } else { "s" }, ns(frames[0]), ns(frames[nf - 1]));
	let mm = |v: f64| num1(v * 1000.0);
	let of = if same(&e.who, &e.body) { "its own drawn body".to_string() } else { format!("the drawn body of {}", text(&e.body)) };
	let mut f = vec![("key", s(e.key.clone())), ("value", n(top.value * 1000.0)), ("unit", s("mm")), ("frame", n(top.frame)), ("worse", n(1.0))];
	let w = &top.what;
	let inside = truthy(&get(w, "inside"));
	if e.kind == "tied" {
		f.push(("label", s(format!("{}'s {} on {of}", text(&e.who), text(&e.limb)))));
		f.push(("short", s("off body")));
		f.push(("who", e.who.clone()));
		f.push(("note", s(format!("{}; past {} mm inside or {} mm off {span}", if inside { format!("inside its part {}", text(&get(w, "part"))) } else { format!("off the body, its nearest part {}", text(&get(w, "part"))) }, mm(e.limits[0]), mm(e.limits[1])))));
	} else if e.kind == "ride" {
		f.push(("label", s(format!("{} riding the drawn body of {}", text(&e.prop), text(&e.body)))));
		f.push(("short", s("ride body")));
		f.push(("who", e.body.clone()));
		f.push(("prop", e.prop.clone()));
		f.push(("note", s(format!("{}; past {} mm in or {} mm off {span}", if inside { format!("sunk into its part {}, on whose joint it rides", text(&get(w, "part"))) } else { format!("off the body, its nearest part {}", text(&get(w, "part"))) }, mm(e.limits[0]), mm(e.limits[1])))));
	} else {
		f.push(("label", s(if same(&e.who, &e.body) { format!("{}'s body through its own drawn body", text(&e.who)) } else { format!("the drawn bodies of {} and {} through each other", text(&e.who), text(&e.body)) })));
		f.push(("short", s("through")));
		f.push(("who", e.who.clone()));
		f.push(("note", s(format!("deepest: {} in {}{}; deeper than {} mm {span}", text(&get(w, "x")), text(&get(w, "y")), if more > 0.0 { format!(", and {} more pair{} of parts", ns(more), if more == 1.0 { "" } else { "s" }) } else { String::new() }, mm(e.limits[0])))));
	}
	obj(f)
}
/// bodyText(look).
pub fn body_text_r(look: &JsVal) -> String {
	format!("body lines (said once): measured against each body as the {} look draws it (each part the convex solid around it, at the body's scale; hands are not parts), on every frame. A hand (wrist to finger tip) or a foot (sole and toe tip) whose target is a place on a body, after its blend: inside or off that body's nearest part past the limits its line states (on the own body the limb's own arm or leg left out; not off while on a prop that rides the body). A prop riding a joint with a drawn part, its box (its drawn parts; a ball as a ball): sunk into that part by the least move that clears it (a box around a part: no less than the part's size; a hollow prop is not told as sunk), or off every part of the body. Through: an upper arm, forearm, thigh, shin, hand or foot is the line of its joints (to the finger or toe tip), told by that line's depth inside a part, so not while it rests on one: a body's arms in its own parts (the arm's own and the part it hangs from left out; its own legs not measured), any limb in another body's parts, two bodies' other parts in each other as solids; each pair of parts by its own frames, the deepest named. Not counted: a hand or foot inside the body its target is on, up to its next key and while it leaves it (its own line says it). The engine moves nothing because of it.", body_look(look))
}

/// `bodyRows(clip, aux, { def, spec, look })`.
pub fn body_rows(clip: &JsVal, aux: &mut JsVal, arg2: &JsVal) -> Res<JsVal> {
	Ok(arr(body_rows_r(clip, aux, &get(arg2, "def"), &get(arg2, "spec"), &get(arg2, "look"))?))
}

/// `bodyText(look)`.
pub fn body_text(look: &JsVal) -> Res<JsVal> {
	Ok(s(body_text_r(look)))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("bodyRows", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let mut aux: JsVal = call.arg(1);
			let arg2: JsVal = call.arg(2);
			let result_ = body_rows(&clip, &mut aux, &arg2);
			call.put(1, &aux);
			call.done(result_)
		}),
		("bodyText", |call: &mut Call| {
			let look: JsVal = call.arg(0);
			let result_ = body_text(&look);
			call.done(result_)
		}),
	]
}
