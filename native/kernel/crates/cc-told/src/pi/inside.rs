//! src/lowvis/pi/inside.mjs (264 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_inside
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): LIMIT.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::held_rows::seen_of;
use crate::pi::instances::jsx::*;
use crate::pi::instances::{runs, tag};
use crate::pi::prompt::{seen as seen_frames, CLIP_FPS};
use cc_motion::js::FromJs;
use cc_motion::m::parts::part_boxes_js;
use cc_motion::m::spec_layers::build_upper_with;
use cc_motion::math::{q_conj, q_rotate, sqrt, Q, V3};
use cc_motion::rig::{j, rig};
use cc_motion::state::Prop;
use cc_motion::types::Obj;
use std::sync::OnceLock;

/// src/lowvis/looks/drawn-solids.js: per look, each solid's joint, corners and triangles (read as solids.js reads it).
const DRAWN_JS: &str = include_str!("../../../../../../src/lowvis/looks/drawn-solids.js");

fn dot(a: V3, b: V3) -> f64 {
	a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
	[a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn sub(a: V3, b: V3) -> V3 {
	[a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn unit(v: V3) -> Option<V3> {
	let l = hypot(&v);
	if l > 1e-9 {
		Some([v[0] / l, v[1] / l, v[2] / l])
	} else {
		None
	}
}

// ---- a JS object literal (drawn-solids.js) as a JS value: bare keys, trailing commas, numbers, strings ----
struct Lit<'a> {
	t: &'a [u8],
	i: usize,
}
impl<'a> Lit<'a> {
	fn ws(&mut self) {
		while self.i < self.t.len() && (self.t[self.i] as char).is_ascii_whitespace() {
			self.i += 1;
		}
	}
	fn value(&mut self) -> JsVal {
		self.ws();
		match self.t[self.i] {
			b'{' => {
				self.i += 1;
				let mut f: Vec<(String, JsVal)> = Vec::new();
				loop {
					self.ws();
					if self.t[self.i] == b'}' {
						self.i += 1;
						break;
					}
					let key = if self.t[self.i] == b'"' {
						self.string()
					} else {
						let a = self.i;
						while self.t[self.i] != b':' && !(self.t[self.i] as char).is_ascii_whitespace() {
							self.i += 1;
						}
						String::from_utf8_lossy(&self.t[a..self.i]).to_string()
					};
					self.ws();
					self.i += 1; // :
					let v = self.value();
					f.push((key, v));
					self.ws();
					if self.t[self.i] == b',' {
						self.i += 1;
					}
				}
				JsVal::object(f)
			}
			b'[' => {
				self.i += 1;
				let mut a = Vec::new();
				loop {
					self.ws();
					if self.t[self.i] == b']' {
						self.i += 1;
						break;
					}
					a.push(self.value());
					self.ws();
					if self.t[self.i] == b',' {
						self.i += 1;
					}
				}
				JsVal::array(a)
			}
			b'"' => JsVal::Str(self.string()),
			_ => {
				let a = self.i;
				while self.i < self.t.len() && matches!(self.t[self.i], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E') {
					self.i += 1;
				}
				JsVal::Num(std::str::from_utf8(&self.t[a..self.i]).unwrap_or("").parse::<f64>().unwrap_or(f64::NAN))
			}
		}
	}
	fn string(&mut self) -> String {
		self.i += 1;
		let a = self.i;
		while self.t[self.i] != b'"' {
			self.i += 1;
		}
		let s = String::from_utf8_lossy(&self.t[a..self.i]).to_string();
		self.i += 1;
		s
	}
}
fn drawn() -> &'static JsVal {
	static D: OnceLock<JsVal> = OnceLock::new();
	D.get_or_init(|| {
		let at = DRAWN_JS.find("export const DRAWN =").map(|i| i + "export const DRAWN =".len()).unwrap_or(0);
		Lit { t: DRAWN_JS.as_bytes(), i: at }.value()
	})
}

/// A look's solid as the measure reads it (solids.js solidOf, then inside.mjs prepared).
pub struct Solid {
	pub joint: usize,
	v: Vec<V3>,
	c: V3,
	h: V3,
	planes: Vec<(V3, f64, f64)>,
	g: V3,
	tris: Vec<(usize, usize, usize, V3, f64, V3, f64)>,
	ri: f64,
	edges: Vec<f64>,
	reach: f64,
}
fn key6(a: V3) -> String {
	a.iter().map(|x| to_fixed(*x, 6)).collect::<Vec<_>>().join(",")
}
fn normal_of(v: &[V3], t: [usize; 3]) -> V3 {
	let (a, b, c) = (v[t[2]], v[t[0]], v[t[1]]);
	let (tx, ty, tz, ux, uy, uz) = (c[0] - b[0], c[1] - b[1], c[2] - b[2], a[0] - b[0], a[1] - b[1], a[2] - b[2]);
	let (x, y, z) = (ty * uz - tz * uy, tz * ux - tx * uz, tx * uy - ty * ux);
	let l = x * x + y * y + z * z;
	if !(l > 0.0) {
		return [0.0, 0.0, 0.0];
	}
	let s = 1.0 / sqrt(l);
	[x * s, y * s, z * s]
}
/// A look's solid as solids.js solidOf gives it: joint, corners, triangles, face normals, edges ([p, q, n1, n2]), box.
pub struct Raw {
	pub joint: usize,
	pub v: Vec<V3>,
	pub t: Vec<[usize; 3]>,
	pub n: Vec<V3>,
	pub e: Vec<(usize, usize, V3, Option<V3>)>,
	pub c: V3,
	pub h: V3,
}
pub fn raw_solid(row: &JsVal) -> Raw {
	let joint = fnum(row, "joint") as usize;
	let v: Vec<V3> = items(&get(row, "v")).iter().map(|p| [at_n(p, 0), at_n(p, 1), at_n(p, 2)]).collect();
	let t: Vec<[usize; 3]> = items(&get(row, "t")).iter().map(|p| [at_n(p, 0) as usize, at_n(p, 1) as usize, at_n(p, 2) as usize]).collect();
	let normals: Vec<V3> = t.iter().map(|tri| normal_of(&v, *tri)).collect();
	let edges_of = |tri: &[usize; 3]| -> Vec<(usize, usize)> { (0..3).map(|i| (tri[(i + 2) % 3], tri[i])).collect() };
	let mut owner: Vec<((usize, usize), usize)> = Vec::new();
	for (f, tri) in t.iter().enumerate() {
		for (p, q) in edges_of(tri) {
			match owner.iter_mut().find(|(k, _)| *k == (p, q)) {
				Some(e) => e.1 = f,
				None => owner.push(((p, q), f)),
			}
		}
	}
	let mut nmap: Vec<(String, V3)> = Vec::new();
	let mut emap: Vec<((usize, usize), (usize, usize, V3, Option<V3>))> = Vec::new();
	for (f, tri) in t.iter().enumerate() {
		let k = key6(normals[f]);
		match nmap.iter_mut().find(|(x, _)| *x == k) {
			Some(e) => e.1 = normals[f],
			None => nmap.push((k, normals[f])),
		}
		for (tail, head) in edges_of(tri) {
			let (p, q) = if tail <= head { (tail, head) } else { (head, tail) };
			let other = owner.iter().find(|(k, _)| *k == (head, tail)).map(|(_, f)| normals[*f]);
			let val = (p, q, normals[f], other);
			match emap.iter_mut().find(|(k, _)| *k == (p, q)) {
				Some(e) => e.1 = val,
				None => emap.push(((p, q), val)),
			}
		}
	}
	let lo: V3 = [0, 1, 2].map(|k| min_of(&v.iter().map(|p| p[k]).collect::<Vec<_>>()));
	let hi: V3 = [0, 1, 2].map(|k| max_of(&v.iter().map(|p| p[k]).collect::<Vec<_>>()));
	let c: V3 = [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0);
	let h: V3 = [0, 1, 2].map(|k| (hi[k] - lo[k]) / 2.0);
	Raw { joint, v, t, n: nmap.into_iter().map(|x| x.1).collect(), e: emap.into_iter().map(|x| x.1).collect(), c, h }
}
/// The raw solids of a look drawn-solids.js keeps (LOOK_SOLIDS[look]()).
pub fn look_raw(look: &str) -> Vec<Raw> {
	items(drawn().get(look)).iter().map(raw_solid).collect()
}
fn solid_of(row: &JsVal) -> Solid {
	let Raw { joint, v, t: _t, n: nlist, e: elist, c, h } = raw_solid(row);
	let t = _t;
	// prepared
	let planes: Vec<(V3, f64, f64)> = nlist.iter().map(|nn| {
		let d: Vec<f64> = v.iter().map(|p| dot(*p, *nn)).collect();
		(*nn, min_of(&d), max_of(&d))
	}).collect();
	let g: V3 = [0, 1, 2].map(|k| v.iter().fold(0.0, |t, p| t + p[k]) / v.len() as f64);
	let tris = t.iter().filter_map(|&[i, jj, k]| {
		let nn = unit(cross(sub(v[jj], v[i]), sub(v[k], v[i])))?;
		let mid: V3 = [0, 1, 2].map(|x| (v[i][x] + v[jj][x] + v[k][x]) / 3.0);
		let rad = max_of(&[i, jj, k].map(|x| hypot(&sub(v[x], mid))));
		Some((i, jj, k, nn, dot(nn, v[i]), mid, rad))
	}).collect();
	let ri = max_of(&[0.0, min_of(&planes.iter().map(|p| p.2 - dot(p.0, g)).collect::<Vec<_>>())]);
	let mut edges: Vec<f64> = Vec::new();
	for (i, jj, n1, n2) in &elist {
		let n2 = n2.unwrap_or([f64::NAN; 3]);
		if let Some(d) = unit(sub(v[*jj], v[*i])) {
			if dot(*n1, n2) < 1.0 - 1e-9 {
				edges.extend(d);
				edges.extend(n1);
				edges.extend(n2);
			}
		}
	}
	let reach = max_of(&v.iter().map(|p| hypot(&sub(*p, c))).collect::<Vec<_>>());
	Solid { joint, v, c, h, planes, g, tris, ri, edges, reach }
}
/// solidsLook(name): the look named when drawn-solids.js has it, else block.
pub fn solids_look(name: &JsVal) -> String {
	let k = text(name);
	if drawn().get(&k) != &JsVal::Undef {
		k
	} else {
		"block".to_string()
	}
}
fn solids_of(name: &JsVal) -> &'static Vec<Solid> {
	static CACHE: OnceLock<std::sync::Mutex<Vec<(String, &'static Vec<Solid>)>>> = OnceLock::new();
	let look = solids_look(name);
	let m = CACHE.get_or_init(|| std::sync::Mutex::new(Vec::new()));
	let mut g = m.lock().unwrap();
	if let Some((_, s)) = g.iter().find(|(k, _)| *k == look) {
		return s;
	}
	let made: &'static Vec<Solid> = Box::leak(Box::new(items(drawn().get(&look)).iter().map(solid_of).collect()));
	g.push((look, made));
	made
}

/// The depth limit, metres.
pub const LIMIT: f64 = 0.025;
const POSTURE: [&str; 4] = ["sit", "stand", "kneel", "lie"];
const BODY: [&str; 9] = ["idle", "walk", "run", "push", "turn", "sit", "stand", "kneel", "lie"];
const AXES: [V3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
const FOREARM: [usize; 2] = [j::LEFT_FORE_ARM, j::RIGHT_FORE_ARM];

/// A box { c, ax, h } or a ball { c, r }.
#[derive(Clone, Debug)]
struct Sh {
	c: V3,
	r: Option<f64>,
	q: Q,
	ax: [V3; 3],
	h: V3,
	reach: f64,
}
fn box_box(a: &Sh, b: &Sh) -> f64 {
	let t = sub(b.c, a.c);
	let mut axes: Vec<V3> = a.ax.to_vec();
	axes.extend(b.ax.iter());
	for u in a.ax.iter() {
		for v in b.ax.iter() {
			if let Some(nn) = unit(cross(*u, *v)) {
				axes.push(nn);
			}
		}
	}
	let mut depth = f64::INFINITY;
	for l in axes {
		let ra = a.h[0] * dot(a.ax[0], l).abs() + a.h[1] * dot(a.ax[1], l).abs() + a.h[2] * dot(a.ax[2], l).abs();
		let rb = b.h[0] * dot(b.ax[0], l).abs() + b.h[1] * dot(b.ax[1], l).abs() + b.h[2] * dot(b.ax[2], l).abs();
		let o = ra + rb - dot(t, l).abs();
		if o <= 0.0 {
			return o;
		}
		depth = min_of(&[depth, o]);
	}
	depth
}
fn ball_box(s: &Sh, b: &Sh) -> f64 {
	let d = sub(s.c, b.c);
	let l: V3 = [0, 1, 2].map(|k| dot(d, b.ax[k]).abs() - b.h[k]);
	s.r.unwrap() - (hypot(&l.map(|v| max_of(&[v, 0.0]))) + min_of(&[0.0, max_of(&l)]))
}
fn depth_of(a: &Sh, b: &Sh) -> f64 {
	match (a.r, b.r) {
		(Some(ra), Some(rb)) => ra + rb - hypot(&sub(a.c, b.c)),
		(Some(_), None) => ball_box(a, b),
		(None, Some(_)) => ball_box(b, a),
		(None, None) => box_box(a, b),
	}
}
fn tri_dist(p: V3, a: V3, b: V3, c: V3) -> f64 {
	let nn = cross(sub(b, a), sub(c, a));
	let side = |x: V3, y: V3| dot(cross(sub(y, x), sub(p, x)), nn) >= 0.0;
	if side(a, b) && side(b, c) && side(c, a) {
		return dot(sub(p, a), nn).abs() / hypot(&nn);
	}
	let seg = |x: V3, y: V3| {
		let xy = sub(y, x);
		let t = max_of(&[0.0, min_of(&[1.0, dot(sub(p, x), xy) / dot(xy, xy)])]);
		hypot(&sub(p, [x[0] + xy[0] * t, x[1] + xy[1] * t, x[2] + xy[2] * t]))
	};
	min_of(&[seg(a, b), seg(b, c), seg(c, a)])
}
fn part_depth(o: &Solid, s: f64, b: &Sh, stop: f64) -> f64 {
	if let Some(r) = b.r {
		let mut out = f64::NEG_INFINITY;
		let mut near: Option<usize> = None;
		for (ti, t) in o.tris.iter().enumerate() {
			let d = dot(b.c, t.3) - t.4 * s;
			if d > out {
				out = d;
				near = Some(ti);
			}
		}
		if out <= 0.0 || out >= r {
			return r - out;
		}
		let c = [b.c[0] / s, b.c[1] / s, b.c[2] / s];
		let tri = |t: &(usize, usize, usize, V3, f64, V3, f64)| tri_dist(c, o.v[t.0], o.v[t.1], o.v[t.2]);
		let ni = near.unwrap();
		let mut best = tri(&o.tris[ni]);
		for (ti, t) in o.tris.iter().enumerate() {
			if ti != ni && hypot(&sub(c, t.5)) - t.6 < best {
				best = min_of(&[best, tri(t)]);
			}
		}
		return r - best * s;
	}
	let mut best = f64::INFINITY;
	let radius = |u: V3| b.h[0] * dot(b.ax[0], u).abs() + b.h[1] * dot(b.ax[1], u).abs() + b.h[2] * dot(b.ax[2], u).abs();
	let over = |best: &mut f64, u: V3, lo: f64, hi: f64| {
		let m = dot(b.c, u);
		let r = radius(u);
		*best = min_of(&[*best, hi - (m - r), m + r - lo]);
		*best <= stop
	};
	let scan = |best: &mut f64, u: V3| {
		let m = dot(b.c, u);
		let r = radius(u);
		let g = dot(o.g, u) * s;
		let ri = o.ri * s;
		if min_of(&[g + ri - m + r, m + r - g + ri]) >= *best {
			return false;
		}
		let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
		for p in &o.v {
			let d = dot(*p, u);
			if d < lo {
				lo = d;
			}
			if d > hi {
				hi = d;
			}
		}
		over(best, u, lo * s, hi * s)
	};
	for p in &o.planes {
		if over(&mut best, p.0, p.1 * s, p.2 * s) {
			return best;
		}
	}
	for a in b.ax.iter() {
		if scan(&mut best, *a) {
			return best;
		}
	}
	let e = &o.edges;
	for &[x, y, z] in b.ax.iter() {
		let mut i = 0;
		while i < e.len() {
			if (e[i + 3] * x + e[i + 4] * y + e[i + 5] * z) * (e[i + 6] * x + e[i + 7] * y + e[i + 8] * z) >= 0.0 {
				i += 9;
				continue;
			}
			if let Some(u) = unit([e[i + 1] * z - e[i + 2] * y, e[i + 2] * x - e[i] * z, e[i] * y - e[i + 1] * x]) {
				if scan(&mut best, u) {
					return best;
				}
			}
			i += 9;
		}
	}
	best
}

/// A span of contact: frames a..b, the joints it is of (none: the whole body), a ride's.
#[derive(Clone, Debug)]
struct Span {
	a: f64,
	b: f64,
	joints: Option<Vec<f64>>,
	ride: bool,
	deep: Option<f64>,
}
struct Touch {
	spans: Vec<Span>,
	lists: Vec<(String, Vec<usize>)>,
}
impl Touch {
	fn put(&mut self, key: String, e: usize) {
		match self.lists.iter_mut().find(|(k, _)| *k == key) {
			Some(l) => l.1.push(e),
			None => self.lists.push((key, vec![e])),
		}
	}
	fn list(&self, key: &str) -> Option<Vec<usize>> {
		self.lists.iter().find(|(k, _)| k == key).map(|(_, l)| l.clone())
	}
}
fn has_joint(e: &Span, joint: Option<f64>) -> bool {
	match (&e.joints, joint) {
		(None, _) | (_, None) => true,
		(Some(js), Some(jn)) => js.contains(&jn),
	}
}
fn touching(t: &Touch, list: &Option<Vec<usize>>, f: f64, joint: Option<f64>) -> bool {
	list.as_ref().is_some_and(|l| l.iter().any(|i| {
		let e = &t.spans[*i];
		f >= e.a && f < e.b && has_joint(e, joint)
	}))
}
fn ride_edge(t: &Touch, list: &Option<Vec<usize>>, f: f64, joint: Option<f64>) -> Option<usize> {
	list.as_ref().and_then(|l| l.iter().copied().find(|i| {
		let e = &t.spans[*i];
		e.ride && e.a <= f && (e.b == f || e.b == f + 1.0) && has_joint(e, joint)
	}))
}
fn ride_keeps(e: &mut Span, f: f64, past: bool) -> bool {
	if past && f == e.b && e.deep == Some(f - 1.0) {
		e.b += 1.0;
	}
	if past && f == e.b - 1.0 {
		e.deep = Some(f);
	}
	f < e.b
}
fn joint_index(name: &JsVal) -> Option<f64> {
	name.str().and_then(|n| rig().index(n)).map(|i| i as f64)
}
fn contacts(spec: &JsVal, aux: &JsVal, ff: f64, def: &JsVal, chars: &[JsVal]) -> Res<Touch> {
	let mut t = Touch { spans: vec![], lists: vec![] };
	let props: Obj<Prop> = Obj(items(&get(def, "props")).iter().map(|p| (text(&get(p, "id")), Prop::from_js(&obj(vec![("size", get(p, "size")), ("turn", n(0.0))])))).collect());
	let dl = items(&get(def, "lines"));
	let lines = if !dl.is_empty() { JsVal::map(dl.iter().map(|l| (get(l, "id"), obj(vec![("id", get(l, "id")), ("L", get(&get(l, "line"), "length"))]))).collect()) } else { JsVal::map(vec![]) };
	let limb: [(&str, Vec<usize>); 4] = [("L", vec![j::LEFT_FORE_ARM]), ("R", vec![j::RIGHT_FORE_ARM]), ("elbowL", vec![j::LEFT_ARM, j::LEFT_FORE_ARM]), ("elbowR", vec![j::RIGHT_ARM, j::RIGHT_FORE_ARM])];
	for c in chars {
		let cid = text(&get(c, "id"));
		let all = get(spec, &cid);
		let mut acts: Vec<JsVal> = if matches!(all, JsVal::Arr(_)) { items(&all).into_iter().filter(|a| matches!(a, JsVal::Arr(_)) && is_int(&jsv::at(a, 0))).collect() } else { vec![] };
		sort_by(&mut acts, |x, y| num(&jsv::at(x, 0)) - num(&jsv::at(y, 0)));
		let body: Vec<JsVal> = acts.iter().filter(|a| BODY.iter().any(|v| same(&jsv::at(a, 1), &s(*v)))).cloned().collect();
		for (i, a) in body.iter().enumerate() {
			let verb = jsv::at(a, 1);
			let on = get(&jsv::at(a, 2), "on");
			if (!same(&verb, &s("sit")) && !same(&verb, &s("lie"))) || !matches!(on, JsVal::Str(_)) {
				continue;
			}
			let mut k = i + 1;
			while k < body.len() && same(&jsv::at(&body[k], 1), &s("idle")) {
				k += 1;
			}
			let nx = body.get(k);
			let n0 = nx.map(|b| num(&jsv::at(b, 0))).unwrap_or(ff);
			let nn = body.get(k + 1).map(|b| num(&jsv::at(b, 0))).unwrap_or(ff) - n0;
			let over = nx.map(|b| get(&jsv::at(b, 2), "over")).unwrap_or(JsVal::Undef);
			let b = match nx {
				None => ff,
				Some(nb) => n0 + if POSTURE.iter().any(|v| same(&jsv::at(nb, 1), &s(*v))) { if over.is_nullish() { nn } else { min_of(&[nn, round(num(&over))]) } } else { 0.0 },
			};
			t.spans.push(Span { a: num(&jsv::at(a, 0)), b, joints: None, ride: false, deep: None });
			let e = t.spans.len() - 1;
			t.put(format!("{cid}|{}", text(&on)), e);
		}
		let up = build_upper_with(&cid, &arr(acts.clone()), &props, &lines, num_or(&get(c, "scale"), 1.0))?;
		let keys = get(&up, "keys");
		for (field, joints) in limb.iter() {
			let list = items(&get(&keys, field));
			for (i, k) in list.iter().enumerate() {
				let to = get(k, "to");
				let on = if truthy(&to) && matches!(to, JsVal::Obj(_)) { or(&get(&to, "on"), get(&to, "prop")) } else { get(&get(k, "place"), "on") };
				if let JsVal::Str(on) = on {
					let b = list.get(i + 1).map(|x| get(x, "f")).filter(|x| !x.is_nullish()).map(|x| num(&x)).unwrap_or(ff);
					t.spans.push(Span { a: fnum(k, "f"), b, joints: Some(joints.iter().map(|x| *x as f64).collect()), ride: false, deep: None });
					let e = t.spans.len() - 1;
					t.put(format!("{cid}|{on}"), e);
				}
			}
		}
	}
	for r in items(&get(aux, "rides")) {
		let began = get(&r, "began");
		if began.is_nullish() {
			continue;
		}
		let mut b = num_or(&get(&r, "next"), ff);
		let prop = text(&get(&r, "prop"));
		let held = get(&get(aux, "holders"), &prop);
		let mut f = num(&began);
		while f < b {
			if truthy(&jsv::at(&held, f as usize)) {
				b = f;
				break;
			}
			f += 1.0;
		}
		let span = Span { a: num(&began), b, joints: None, ride: true, deep: None };
		if truthy(&get(&r, "joint")) {
			let jn = joint_index(&get(&r, "joint")).unwrap_or(f64::NAN);
			t.spans.push(Span { joints: Some(vec![jn]), ..span });
			let e = t.spans.len() - 1;
			t.put(format!("{}|{prop}", text(&get(&r, "of"))), e);
		} else {
			t.spans.push(span);
			let e = t.spans.len() - 1;
			let on = text(&get(&r, "on"));
			t.put(format!("{prop}|{on}"), e);
			t.put(format!("{on}|{prop}"), e);
		}
	}
	Ok(t)
}
struct Case {
	key: String,
	who: JsVal,
	prop: JsVal,
	part: JsVal,
	value: f64,
	frame: f64,
	frames: f64,
	first: f64,
	last: f64,
	limit: f64,
	by_f: Vec<(f64, f64)>,
}
fn note(cases: &mut Vec<Case>, key: &str, who: &JsVal, prop: &JsVal, part: &JsVal, d: f64, f: f64, limit: f64) {
	if d <= limit {
		return;
	}
	let i = match cases.iter().position(|c| c.key == key) {
		Some(i) => i,
		None => {
			cases.push(Case { key: key.to_string(), who: who.clone(), prop: prop.clone(), part: part.clone(), value: 0.0, frame: f, frames: 0.0, first: f, last: -1.0, limit, by_f: vec![] });
			cases.len() - 1
		}
	};
	let e = &mut cases[i];
	if e.last != f {
		e.frames += 1.0;
	}
	e.last = f;
	e.limit = min_of(&[e.limit, limit]);
	match e.by_f.iter_mut().find(|x| x.0 == f) {
		Some(x) => x.1 = max_of(&[x.1, d]),
		None => e.by_f.push((f, max_of(&[0.0, d]))),
	}
	if d > e.value {
		e.value = d;
		e.frame = f;
		e.part = part.clone();
	}
}
/// insideRows(clip, aux, { def, spec, look }).
pub fn inside_rows_r(clip: &JsVal, aux: &JsVal, def: &JsVal, spec: &JsVal, look: &JsVal) -> Res<Vec<JsVal>> {
	let (ff, fu) = frames_of(clip);
	let solids = solids_of(look);
	let dprops = items(&get(def, "props"));
	let hollow: Vec<JsVal> = dprops.iter().filter(|p| get(p, "hollow") == JsVal::Bool(true)).map(|p| get(p, "id")).collect();
	let chars = items(&get(clip, "characters"));
	let mut touch = contacts(&or(spec, obj(vec![])), aux, ff, def, &chars)?;
	let mut cases: Vec<Case> = Vec::new();
	let holders = get(aux, "holders");
	let grips = get(aux, "grips");
	let holding_arms = |id: &str, f: usize, c: &str| -> Option<Vec<usize>> {
		let hv = jsv::at(&get(&holders, id), f);
		let hs = if hv.is_nullish() { String::new() } else { text(&hv) };
		let own: Vec<&str> = hs.split('+').filter(|h| *h == c || h.starts_with(&format!("{c}:"))).collect();
		if own.is_empty() {
			return None;
		}
		let grip = jsv::at(&get(&grips, id), f);
		let mut sides: Vec<usize> = Vec::new();
		for h in own {
			if h == c {
				if same(&get(&grip, "c"), &s(c)) {
					sides.push(FOREARM[(fnum(&grip, "hand") as usize).min(1)]);
				} else {
					sides.push(FOREARM[0]);
					sides.push(FOREARM[1]);
				}
			} else {
				sides.push(FOREARM[if h.ends_with(":L") { 0 } else { 1 }]);
			}
		}
		Some(sides)
	};
	let prop_box = |p: &JsVal, f: usize| -> Sh {
		let (pp, pq) = (get(p, "pos"), get(p, "quat"));
		let i = if alen(&pp) == 3 { 0 } else { f };
		let c = [at_n(&pp, i * 3), at_n(&pp, i * 3 + 1), at_n(&pp, i * 3 + 2)];
		let q = [at_n(&pq, i * 4), at_n(&pq, i * 4 + 1), at_n(&pq, i * 4 + 2), at_n(&pq, i * 4 + 3)];
		let size = get(p, "size");
		if same(&get(p, "shape"), &s("sphere")) {
			let r = at_n(&size, 0) / 2.0;
			Sh { c, r: Some(r), q, ax: [[f64::NAN; 3]; 3], h: [f64::NAN; 3], reach: r }
		} else {
			let h = [at_n(&size, 0) / 2.0, at_n(&size, 1) / 2.0, at_n(&size, 2) / 2.0];
			Sh { c, r: None, q, ax: AXES.map(|a| q_rotate(q, a)), h, reach: hypot(&h) }
		}
	};
	let apart = |a: V3, ra: f64, b: &Sh| {
		let (x, y, z) = (a[0] - b.c[0], a[1] - b.c[1], a[2] - b.c[2]);
		let r = ra + b.reach;
		x * x + y * y + z * z > r * r
	};
	let volume = |p: &JsVal| {
		let sz = get(p, "size");
		at_n(&sz, 0) * at_n(&sz, 1) * at_n(&sz, 2)
	};
	let inner = |p: &JsVal, m: &JsVal| volume(p) < volume(m) || (volume(p) == volume(m) && str_lt(&text(&get(p, "id")), &text(&get(m, "id"))));
	let hidden = |p: &JsVal, f: usize| same(&jsv::at(&get(p, "shown"), f), &n(0.0));
	let mut shapes: Vec<(JsVal, JsVal)> = Vec::new();
	for p in &dprops {
		let v = if same(&get(p, "shape"), &s("sphere")) { JsVal::Null } else { part_boxes_js(&get(p, "parts"))? };
		let id = get(p, "id");
		match shapes.iter_mut().find(|(k, _)| includes(std::slice::from_ref(k), &id)) {
			Some(e) => e.1 = v,
			None => shapes.push((id, v)),
		}
	}
	let drawn_of = |p: &JsVal, b: &Sh| -> Vec<Sh> {
		let id = get(p, "id");
		match shapes.iter().find(|(k, _)| includes(std::slice::from_ref(k), &id)).map(|x| &x.1) {
			Some(JsVal::Arr(list)) => list.iter().map(|x| {
				let h = [at_n(&get(x, "h"), 0), at_n(&get(x, "h"), 1), at_n(&get(x, "h"), 2)];
				let xc = get(x, "c");
				let c = q_rotate(b.q, [at_n(&xc, 0), at_n(&xc, 1), at_n(&xc, 2)]);
				let xq = jsv::quat(&get(x, "q"));
				Sh { c: [b.c[0] + c[0], b.c[1] + c[1], b.c[2] + c[2]], r: None, q: b.q, ax: AXES.map(|a| q_rotate(b.q, q_rotate(xq, a))), h, reach: hypot(&h) }
			}).collect(),
			_ => vec![b.clone()],
		}
	};
	let props: Vec<JsVal> = items(&get(clip, "props")).into_iter().filter(|p| !includes(&hollow, &get(p, "id"))).collect();
	let moving: Vec<bool> = props.iter().map(|p| alen(&get(p, "pos")) > 3).collect();
	let mut boxes: Vec<Sh> = props.iter().map(|p| prop_box(p, 0)).collect();
	let mut drawn: Vec<Vec<Sh>> = props.iter().enumerate().map(|(i, p)| drawn_of(p, &boxes[i])).collect();
	let joints = &rig().joints;
	for f in 0..fu {
		let fl = f as f64;
		for (i, p) in props.iter().enumerate() {
			if moving[i] {
				boxes[i] = prop_box(p, f);
				drawn[i] = drawn_of(p, &boxes[i]);
			}
		}
		for c in &chars {
			let sc = num_or(&get(c, "scale"), 1.0);
			let lim = LIMIT * sc;
			let cid = get(c, "id");
			let cids = text(&cid);
			struct Pt<'a> {
				o: &'a Solid,
				q: Q,
				p: V3,
				sh: Sh,
			}
			let parts: Vec<Pt> = solids.iter().map(|o| {
				let q = joint_rot(c, f, o.joint);
				let pp = joint_at(c, f, o.joint);
				let d = q_rotate(q, o.c);
				Pt { o, q, p: pp, sh: Sh { c: [pp[0] + d[0] * sc, pp[1] + d[1] * sc, pp[2] + d[2] * sc], r: None, q, ax: AXES.map(|a| q_rotate(q, a)), h: o.h.map(|v| v * sc), reach: o.reach * sc } }
			}).collect();
			let at = joint_at(c, f, j::HIPS);
			let all = max_of(&parts.iter().map(|o| hypot(&sub(o.sh.c, at)) + o.sh.reach).collect::<Vec<_>>());
			for (nn, p) in props.iter().enumerate() {
				let b0 = boxes[nn].clone();
				if hidden(p, f) || apart(at, all, &b0) {
					continue;
				}
				let pid = get(p, "id");
				let key = format!("{cids}|{}", text(&pid));
				let list = touch.list(&key);
				if list.as_ref().is_some_and(|l| l.iter().any(|i| {
					let e = &touch.spans[*i];
					fl >= e.a && fl < e.b && e.joints.is_none()
				})) {
					continue;
				}
				let hands = holding_arms(&text(&pid), f, &cids);
				for o in &parts {
					for b in drawn[nn].iter() {
						if hands.as_ref().is_some_and(|h| h.contains(&o.o.joint)) {
							continue;
						}
						if apart(o.sh.c, o.sh.reach, b) {
							continue;
						}
						let jn = Some(o.o.joint as f64);
						let contact = touching(&touch, &list, fl, jn);
						let edge = ride_edge(&touch, &list, fl, jn);
						let up = if contact && edge.is_none() { 0.0 } else { depth_of(&o.sh, b) };
						if up <= lim {
							continue;
						}
						let iq = q_conj(o.q);
						let own = Sh { c: q_rotate(iq, sub(b.c, o.p)), r: b.r, q: b.q, ax: if b.r.is_some() { b.ax } else { b.ax.map(|a| q_rotate(iq, a)) }, h: b.h, reach: b.reach };
						if let Some(ei) = edge {
							let past = part_depth(o.o, sc, &own, lim) > lim;
							if ride_keeps(&mut touch.spans[ei], fl, past) || contact {
								continue;
							}
						}
						let e = cases.iter().find(|x| x.key == key);
						let counted = e.is_some_and(|e| e.last == fl);
						let worst = e.map(|e| e.value).unwrap_or(0.0);
						if counted && up <= worst {
							continue;
						}
						let low = if counted { 0.0 } else { depth_of(&Sh { c: o.o.g.map(|v| v * sc), r: Some(o.o.ri * sc), q: [0.0; 4], ax: [[f64::NAN; 3]; 3], h: [f64::NAN; 3], reach: 0.0 }, &own) };
						let part = s(joints[o.o.joint].clone());
						if low > lim && up <= worst {
							note(&mut cases, &key, &cid, &pid, &part, low, fl, lim);
							continue;
						}
						let d = max_of(&[low, part_depth(o.o, sc, &own, if counted || low > lim { max_of(&[lim, worst]) } else { lim })]);
						note(&mut cases, &key, &cid, &pid, &part, d, fl, lim);
					}
				}
			}
		}
		for i in 0..props.len() {
			if !moving[i] || hidden(&props[i], f) {
				continue;
			}
			let m = &props[i];
			for nn in 0..props.len() {
				let p = &props[nn];
				if nn == i || (moving[nn] && nn < i) || hidden(p, f) || apart(boxes[i].c, boxes[i].reach, &boxes[nn]) {
					continue;
				}
				let list = touch.list(&format!("{}|{}", text(&get(m, "id")), text(&get(p, "id"))));
				let edge = ride_edge(&touch, &list, fl, None);
				let d = if edge.is_none() && touching(&touch, &list, fl, None) {
					0.0
				} else {
					let mut ds: Vec<f64> = Vec::new();
					for a in &drawn[i] {
						for b in &drawn[nn] {
							ds.push(if apart(a.c, a.reach, b) { 0.0 } else { depth_of(a, b) });
						}
					}
					max_of(&ds)
				};
				if d <= LIMIT {
					continue;
				}
				if let Some(ei) = edge {
					if ride_keeps(&mut touch.spans[ei], fl, true) || touching(&touch, &list, fl, None) {
						continue;
					}
				}
				let (x, y) = if moving[nn] && inner(p, m) { (p, m) } else { (m, p) };
				note(&mut cases, &format!("{}|{}", text(&get(x, "id")), text(&get(y, "id"))), &JsVal::Null, &get(y, "id"), &get(x, "id"), d, fl, LIMIT);
			}
		}
	}
	let seen = seen_of(clip);
	Ok(cases.into_iter().filter(|e| e.frames >= seen || e.first == 0.0 || e.last == ff - 1.0).map(|e| {
		let name = if e.who.is_nullish() { e.part.clone() } else { e.who.clone() };
		let inst: Vec<JsVal> = runs(&e.by_f, seen).iter().map(|r| obj(vec![("a", n(r.a)), ("b", n(r.b)), ("value", n(r.value * 1000.0)), ("frame", n(r.frame)), ("tag", s(tag(&n(r.a), &n(r.b))))])).collect();
		obj(vec![("key", s(format!("inside:{}>{}", text(&name), text(&e.prop)))), ("who", e.who), ("prop", e.prop), ("part", e.part), ("value", n(e.value * 1000.0)), ("frame", n(e.frame)), ("frames", n(e.frames)), ("first", n(e.first)), ("last", n(e.last)), ("limit", n(e.limit * 1000.0)), ("inst", arr(inst))])
	}).collect())
}
/// insideText(look, fps).
pub fn inside_text_r(look: &JsVal, fps: f64) -> String {
	let sl = solids_look(look);
	let extra = if truthy(look) && sl != text(look) { format!(", the tool having none for the Studio's {} look", text(look)) } else { String::new() };
	format!("inside lines (said once): on every frame, how deep each body (each part as the {sl} look draws it{extra}, taken as the convex solid around it, at the body's scale; the hands left out) and each prop with moves: true is inside every other prop (a prop with parts: inside its drawn parts): the least distance it would have to move to be clear of it. A pair is told when it is deeper than the limit its line states on {} frames or more (at {} fps the fewest that last a tenth of a second), or on the clip's first or last frame; its line counts the frames it is deeper. Not told and not counted: the forearm of a hand that holds, carries, pushes or places a prop, with that prop, on the frames the engine has it in that hand; a body with the prop it sits or lies on, up to the end of its next change of posture or the start of its next walk, run, push or turn; an elbow's limb with the prop of its target, and the forearm with the prop of its hand's target, until that limb's next key; a prop with the joint or the prop it rides on, while it rides, and after the ride while it has been deeper than the limit on every frame since the ride's last one; anything with a hollow prop; a prop on the frames it is hidden. The engine moves nothing because of it.", ns(seen_frames(fps)), ns(fps))
}

/// `insideRows(clip, aux, { def, spec, look })`.
pub fn inside_rows(clip: &JsVal, aux: &JsVal, arg2: &JsVal) -> Res<JsVal> {
	Ok(arr(inside_rows_r(clip, aux, &get(arg2, "def"), &get(arg2, "spec"), &get(arg2, "look"))?))
}

/// `insideText(look, fps = CLIP_FPS)`.
pub fn inside_text(look: &JsVal, fps: &JsVal) -> Res<JsVal> {
	Ok(s(inside_text_r(look, if *fps == JsVal::Undef { CLIP_FPS } else { num(fps) })))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("insideRows", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let arg2: JsVal = call.arg(2);
			let result_ = inside_rows(&clip, &aux, &arg2);
			call.done(result_)
		}),
		("insideText", |call: &mut Call| {
			let look: JsVal = call.arg(0);
			let fps: JsVal = call.arg(1);
			let result_ = inside_text(&look, &fps);
			call.done(result_)
		}),
	]
}
