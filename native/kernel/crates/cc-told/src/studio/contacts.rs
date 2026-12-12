//! src/lowvis/studio/contacts.js (262 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact studio_contacts
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(clippy::all)]
use super::attach::{same_key, Body};
use super::carried::{drawn_part_of, median, part_solids_of, posed_of};
use super::scene::jsx::*;
use super::scene_pick::cmp_num;
use cc_motion::js::FromJs;
use cc_motion::math::{q_conj, q_rotate};
use cc_motion::rig::{rig, JOINT_COUNT};
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::{Def, Res, Spec};

const TOUCH: f64 = 0.03;
const MIN_SPAN: usize = 3;
const FREE_SPAN: usize = 12;
const MOVE: f64 = 0.1;
const SEAT_UP: f64 = 0.13;
pub const GAP: f64 = 0.03;
const ROWS: usize = 6;
const SAMPLES: usize = 5;
const GAPS: usize = 3;
const FREE: usize = 4;
const TURNED: f64 = 5.0;
pub const PARTS: [&str; 5] = ["left hand", "right hand", "left foot", "right foot", "seat"];
const SEGMENTS: [(&str, [(&str, &str); 4]); 3] = [
	("legs", [("LeftUpLeg", "LeftLeg"), ("LeftLeg", "LeftFoot"), ("RightUpLeg", "RightLeg"), ("RightLeg", "RightFoot")]),
	("hips", [("Hips", "LeftUpLeg"), ("Hips", "RightUpLeg"), ("Hips", "Spine"), ("Spine", "Spine2")]),
	("arms", [("LeftArm", "LeftForeArm"), ("LeftForeArm", "LeftHand"), ("RightArm", "RightForeArm"), ("RightForeArm", "RightHand")]),
];
type V3 = [f64; 3];
type Q = [f64; 4];
fn add(x: V3, y: V3) -> V3 {
	[x[0] + y[0], x[1] + y[1], x[2] + y[2]]
}
fn sub(x: V3, y: V3) -> V3 {
	[x[0] - y[0], x[1] - y[1], x[2] - y[2]]
}
fn mul(x: V3, k: f64) -> V3 {
	[x[0] * k, x[1] * k, x[2] * k]
}
fn r2(v: f64) -> f64 {
	round(v * 100.0) / 100.0
}
fn mm(v: f64) -> f64 {
	round(v * 1000.0)
}
fn j(name: &str) -> usize {
	rig().index(name).unwrap_or(usize::MAX)
}

/// A clip prop's numbers.
pub struct Prop<'a> {
	pub v: &'a JsVal,
	pub id: &'a JsVal,
	pub pos: Vec<f64>,
	pub quat: Vec<f64>,
	pub size: Vec<f64>,
	pub sphere: bool,
	pub shown: Option<Vec<f64>>,
}
impl<'a> Prop<'a> {
	pub fn of(p: &'a JsVal) -> Prop<'a> {
		Prop { v: p, id: p.get("id"), pos: fl(p.get("pos")), quat: fl(p.get("quat")), size: fl(p.get("size")), sphere: p.get("shape").str() == Some("sphere"), shown: if truthy(p.get("shown")) { Some(fl(p.get("shown"))) } else { None } }
	}
	/// sizeOf: [w, h, d] (a sphere's diameter three times).
	pub fn size3(&self) -> V3 {
		let g = |k: usize| self.size.get(k).copied().unwrap_or(f64::NAN);
		if self.sphere { [g(0), g(0), g(0)] } else { [g(0), g(1), g(2)] }
	}
	/// frameOf(p, f): (base pivot, turn).
	pub fn frame(&self, f: usize) -> (V3, Q) {
		let k = if self.pos.len() > 3 { f } else { 0 };
		let q: Q = std::array::from_fn(|i| self.quat.get(k * 4 + i).copied().unwrap_or(f64::NAN));
		let h = if self.sphere { self.size.first().copied().unwrap_or(f64::NAN) } else { self.size.get(1).copied().unwrap_or(f64::NAN) };
		let at: V3 = std::array::from_fn(|i| self.pos.get(k * 3 + i).copied().unwrap_or(f64::NAN));
		(add(at, q_rotate(q, [0.0, -h / 2.0, 0.0])), q)
	}
}
pub fn to_local(fr: &(V3, Q), x: V3) -> V3 {
	q_rotate(q_conj(fr.1), sub(x, fr.0))
}
fn to_box(l: V3, s: V3) -> f64 {
	let e = [l[0].abs() - s[0] / 2.0, (l[1] - s[1] / 2.0).abs() - s[1] / 2.0, l[2].abs() - s[2] / 2.0];
	hypot(&e.map(|v| max2(v, 0.0))) + min2(0.0, max_of(&e))
}

/// `frameOf(p, f)`.
pub fn frame_of(p: &JsVal, f: &JsVal) -> Res<JsVal> {
	let fr = Prop::of(p).frame(f.num().unwrap_or(0.0) as usize);
	Ok(o(vec![("o", nums(&fr.0)), ("q", nums(&fr.1))]))
}

/// bodyOf(c): a body's points.
pub struct BodyPts<'a> {
	pub b: Body<'a>,
	pub s: f64,
}
impl<'a> BodyPts<'a> {
	pub fn of(c: &'a JsVal) -> BodyPts<'a> {
		let b = Body::of(c);
		let s = b.scale;
		BodyPts { b, s }
	}
	pub fn at(&self, f: usize, jj: usize) -> V3 {
		self.b.at(f, jj)
	}
	fn from(&self, f: usize, name: &str, rest: V3) -> V3 {
		let jj = j(name);
		add(self.at(f, jj), q_rotate(self.b.turn(f, jj), mul(sub(rest, rig().rest[jj]), self.s)))
	}
	fn hand(&self, f: usize, side: &str) -> Vec<V3> {
		let name = format!("{side}Hand");
		let w = self.at(f, j(&name));
		let t = self.from(f, &name, rig().tip(&name));
		(0..5).map(|i| add(w, mul(sub(t, w), i as f64 / 4.0))).collect()
	}
	fn foot(&self, f: usize, side: &str) -> Vec<V3> {
		let name = format!("{side}Foot");
		let ar = rig().rest[j(&name)];
		let heel = self.from(f, &name, [ar[0], 0.0, ar[2]]);
		let toe = self.from(f, &name, rig().tip(&name));
		vec![heel, mul(add(heel, toe), 0.5), toe]
	}
	fn seat(&self, f: usize) -> V3 {
		sub(self.at(f, j("Hips")), [0.0, SEAT_UP * self.s, 0.0])
	}
	pub fn points(&self, part: &str, f: usize) -> Vec<V3> {
		if part == "seat" {
			vec![self.seat(f)]
		} else if part.ends_with("hand") {
			self.hand(f, if part.starts_with("left") { "Left" } else { "Right" })
		} else if part.ends_with("foot") {
			self.foot(f, if part.starts_with("left") { "Left" } else { "Right" })
		} else {
			vec![self.at(f, j(part))]
		}
	}
	pub fn place(&self, part: &str, f: usize) -> V3 {
		let pts = self.points(part, f);
		pts[pts.len() >> 1]
	}
}

/// The ties the engine made on frame f: [(character id, [(prop id, [part])])] in the order they were made.
fn ties_at(aux: &JsVal, clip: &JsVal, f: usize) -> Vec<(JsVal, Vec<(JsVal, Vec<String>)>)> {
	let mut out: Vec<(JsVal, Vec<(JsVal, Vec<String>)>)> = Vec::new();
	let mut tie = |cid: &JsVal, pid: &JsVal, part: &str| {
		let i = match out.iter().position(|(c, _)| same_key(c, cid)) { Some(i) => i, None => { out.push((cid.clone(), Vec::new())); out.len() - 1 } };
		let of = &mut out[i].1;
		let k = match of.iter().position(|(p, _)| same_key(p, pid)) { Some(k) => k, None => { of.push((pid.clone(), Vec::new())); of.len() - 1 } };
		if !of[k].1.iter().any(|x| x == part) {
			of[k].1.push(part.to_string());
		}
	};
	if aux.is_nullish() {
		return out;
	}
	let props = arr(clip.get("props"));
	let fs = f.to_string();
	for c in arr(clip.get("characters")) {
		let list = aux.get("reach").get(&js_string(c.get("id"))).get(&fs);
		for (k, e) in arr(list).iter().take(4).enumerate() {
			let on = e.get("on");
			if !on.is_nullish() && props.iter().any(|p| same_key(p.get("id"), on)) {
				tie(c.get("id"), on, PARTS[k]);
			}
		}
	}
	for p in props {
		let pid = js_string(p.get("id"));
		let grip = aux.get("grips").get(&pid).get(&fs);
		let holder = aux.get("holders").get(&pid).get(&fs);
		let hand = grip.get("hand").num();
		if !grip.get("c").is_nullish() && (hand == Some(0.0) || hand == Some(1.0)) {
			tie(grip.get("c"), p.get("id"), PARTS[hand.unwrap() as usize]);
		} else if !holder.is_nullish() {
			tie(holder, p.get("id"), PARTS[0]);
			tie(holder, p.get("id"), PARTS[1]);
		}
	}
	let frames = or_n(clip.get("frameCount"), f64::NAN);
	for r in arr(aux.get("rides")) {
		let joint = js_string(r.get("joint"));
		if rig().index(&joint).is_some() && !r.get("of").is_nullish() && !r.get("began").is_nullish() {
			let began = to_number(r.get("began"));
			let over = or_n(r.get("over"), 0.0);
			let end = if !r.get("off").is_nullish() { to_number(r.get("off")) } else if !r.get("next").is_nullish() { to_number(r.get("next")) } else { frames };
			if f as f64 >= began + max2(0.0, over - 1.0) && (f as f64) < end {
				tie(r.get("of"), r.get("prop"), &joint);
			}
		}
	}
	out
}

/// One row of contactsOf.
#[derive(Clone, Debug)]
pub struct Row {
	pub who: JsVal,
	pub part: String,
	pub from: usize,
	pub to: usize,
	pub at: V3,
	pub frames: Vec<usize>,
	pub tied: bool,
	pub free: bool,
	pub drawn: Option<JsVal>,
}
impl Row {
	pub fn to_js(&self) -> JsVal {
		let mut ob = Ob::new()
			.with("who", self.who.clone())
			.with("part", s(self.part.clone()))
			.with("from", n(self.from as f64))
			.with("to", n(self.to as f64))
			.with("at", nums(&self.at))
			.with("frames", a(self.frames.iter().map(|f| n(*f as f64)).collect()))
			.with("tied", b(self.tied));
		if self.free {
			ob.set("free", b(true));
		}
		if let Some(d) = &self.drawn {
			ob.set("drawn", d.clone());
		}
		ob.done()
	}
	pub fn from_js(v: &JsVal) -> Row {
		let at = fl(v.get("at"));
		Row {
			who: v.get("who").clone(),
			part: js_string(v.get("part")),
			from: or_n(v.get("from"), 0.0) as usize,
			to: or_n(v.get("to"), 0.0) as usize,
			at: std::array::from_fn(|k| at.get(k).copied().unwrap_or(f64::NAN)),
			frames: fl(v.get("frames")).iter().map(|x| *x as usize).collect(),
			tied: truthy(v.get("tied")),
			free: truthy(v.get("free")),
			drawn: if v.get("drawn").is_nullish() { None } else { Some(v.get("drawn").clone()) },
		}
	}
}

fn find_prop<'a>(clip: &'a JsVal, pid: &JsVal) -> Option<&'a JsVal> {
	arr(clip.get("props")).iter().find(|x| same_key(x.get("id"), pid))
}
fn find_char<'a>(clip: &'a JsVal, cid: &JsVal) -> Option<&'a JsVal> {
	arr(clip.get("characters")).iter().find(|x| same_key(x.get("id"), cid))
}

/// contactsOf(clip, aux, look): [(prop id, rows)] for every prop a body meets.
pub fn contacts_of_rows(clip: &JsVal, aux: &JsVal, look: Option<&str>) -> Vec<(JsVal, Vec<Row>)> {
	let frames = or_n(clip.get("frameCount"), 0.0) as usize;
	let chars: Vec<&JsVal> = arr(clip.get("characters")).iter().collect();
	let bodies: Vec<BodyPts> = chars.iter().map(|c| BodyPts::of(c)).collect();
	let props: Vec<Prop> = arr(clip.get("props")).iter().map(Prop::of).collect();
	struct Hit {
		pid: JsVal,
		ci: usize,
		part: String,
		free: bool,
		frames: Vec<(usize, bool)>,
	}
	let mut hits: Vec<Hit> = Vec::new();
	let mut keys: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
	let mut hit = |pid: &JsVal, ci: usize, part: &str, f: usize, tied: bool, free: bool| {
		let key = format!("{}|{}|{}|{}", js_string(pid), js_string(chars[ci].get("id")), part, free);
		let i = match keys.get(&key) {
			Some(i) => *i,
			None => {
				hits.push(Hit { pid: pid.clone(), ci, part: part.to_string(), free, frames: Vec::new() });
				keys.insert(key, hits.len() - 1);
				hits.len() - 1
			}
		};
		let m = &mut hits[i].frames;
		match m.iter_mut().find(|(x, _)| *x == f) {
			Some(e) => e.1 = e.1 || tied,
			None => m.push((f, tied)),
		}
	};
	let hips_j = j("Hips");
	for f in 0..frames {
		let ties = ties_at(aux, clip, f);
		let mut busy: Vec<(usize, String)> = Vec::new();
		let mut seated: Vec<(usize, usize)> = Vec::new();
		for (pi, p) in props.iter().enumerate() {
			if let Some(sh) = &p.shown {
				if !sh.get(f).is_some_and(|v| *v != 0.0 && !v.is_nan()) {
					continue;
				}
			}
			let fr = p.frame(f);
			let size = p.size3();
			for (ci, c) in chars.iter().enumerate() {
				let bp = &bodies[ci];
				let near = |part: &str| min_of(&bp.points(part, f).iter().map(|x| to_box(to_local(&fr, *x), size)).collect::<Vec<_>>()) <= TOUCH * bp.s;
				if let Some((_, of)) = ties.iter().find(|(cid, _)| same_key(cid, c.get("id"))) {
					if let Some((_, parts)) = of.iter().find(|(pid, _)| same_key(pid, p.id)) {
						for part in parts {
							hit(p.id, ci, part, f, true, false);
							busy.push((ci, part.clone()));
						}
					}
				}
				for part in &PARTS[..4] {
					if near(part) {
						hit(p.id, ci, part, f, false, false);
						busy.push((ci, part.to_string()));
					}
				}
				let hips = to_local(&fr, bp.at(f, hips_j));
				if hips[0].abs() <= size[0] / 2.0 && hips[2].abs() <= size[2] / 2.0 && near("seat") {
					hit(p.id, ci, "seat", f, false, false);
					seated.push((pi, ci));
				}
			}
		}
		for (pi, ci) in seated {
			for (k, part) in PARTS[..4].iter().enumerate() {
				let aim = aux.get("reach").get(&js_string(chars[ci].get("id"))).get(&f.to_string()).get(&k.to_string());
				let bp = &bodies[ci];
				if !truthy(aim) || !aim.get("on").is_nullish() || busy.iter().any(|(c, p)| *c == ci && p == part) || (k > 1 && min_of(&bp.points(part, f).iter().map(|x| x[1]).collect::<Vec<_>>()) <= TOUCH * bp.s) {
					continue;
				}
				hit(props[pi].id, ci, part, f, false, true);
			}
		}
	}
	let mut out: Vec<(JsVal, Vec<Row>)> = Vec::new();
	for h in hits {
		let Some(pv) = find_prop(clip, &h.pid) else { continue };
		let p = Prop::of(pv);
		let bp = &bodies[h.ci];
		let mut fs: Vec<usize> = h.frames.iter().map(|(f, _)| *f).collect();
		fs.sort();
		struct Run {
			sum: V3,
			frames: Vec<usize>,
			places: Vec<V3>,
			tied: bool,
		}
		let mut runs: Vec<Run> = Vec::new();
		let tied_at = |f: usize| h.frames.iter().find(|(x, _)| *x == f).map(|(_, t)| *t).unwrap_or(false);
		for &f in &fs {
			let l = to_local(&p.frame(f), bp.place(&h.part, f));
			let joined = match runs.last() {
				Some(last) => f - last.frames.last().unwrap() <= 3 && hypot(&sub(l, mul(last.sum, 1.0 / last.frames.len() as f64))) <= MOVE * max2(1.0, bp.s),
				None => false,
			};
			if joined {
				let last = runs.last_mut().unwrap();
				last.frames.push(f);
				last.places.push(l);
				last.sum = add(last.sum, l);
				last.tied = last.tied || tied_at(f);
			} else {
				runs.push(Run { sum: l, frames: vec![f], places: vec![l], tied: tied_at(f) });
			}
		}
		let cv = chars[h.ci];
		for run in runs {
			if if h.free { run.frames.len() < FREE_SPAN } else { !run.tied && run.frames.len() < MIN_SPAN } {
				continue;
			}
			let at: V3 = std::array::from_fn(|k| r2(median(&run.places.iter().map(|l| l[k]).collect::<Vec<_>>())));
			let mut row = Row { who: cv.get("id").clone(), part: h.part.clone(), from: run.frames[0], to: *run.frames.last().unwrap(), at, frames: run.frames.clone(), tied: run.tied, free: h.free, drawn: None };
			if !PARTS.contains(&h.part.as_str()) {
				let solids: Vec<Vec<V3>> = part_solids_of(look, &h.part).iter().map(|x| x.v.clone()).collect();
				let c = find_char(clip, cv.get("id")).unwrap_or(cv);
				let cb = Body::of(c);
				row.drawn = drawn_part_of(&solids, &cb.pos, &cb.quat, cb.scale, &h.part, &run.frames, &mut |f, x| to_local(&p.frame(f), x), &mut |f| p.frame(f).1);
			}
			match out.iter_mut().find(|(pid, _)| same_key(pid, &h.pid)) {
				Some((_, rows)) => rows.push(row),
				None => out.push((h.pid.clone(), vec![row])),
			}
		}
	}
	out.retain(|(_, rows)| !rows.iter().all(|r| r.free));
	for (_, rows) in out.iter_mut() {
		rows.sort_by(|x, y| { let d = y.frames.len() as f64 - x.frames.len() as f64; if d != 0.0 { cmp_num(d) } else { cmp_num(x.from as f64 - y.from as f64) } });
	}
	out
}
fn look_of(look: &JsVal) -> Option<String> {
	if truthy(look) { Some(js_string(look)) } else { None }
}

/// `contactsOf(clip, aux = null, look = null)` -> Map(prop id -> rows).
pub fn contacts_of(clip: &JsVal, aux: &JsVal, look: &JsVal) -> Res<JsVal> {
	let out = contacts_of_rows(clip, aux, look_of(look).as_deref());
	Ok(JsVal::map(out.into_iter().map(|(pid, rows)| (pid, a(rows.iter().map(Row::to_js).collect()))).collect()))
}

/// `auxOf(scene, spec, clip)`: the engine's aux of the clip built again, or null.
pub fn aux_of(scene: &JsVal, spec: &JsVal, clip: &JsVal) -> Res<JsVal> {
	let chars = arr(scene.get("characters"));
	let cchars = arr(clip.get("characters"));
	if chars.is_empty() || !truthy(spec) || cchars.is_empty() {
		return Ok(NULL);
	}
	let one = chars.iter().find(|c| same_key(c.get("id"), cchars[0].get("id")));
	let body = or_n(cchars[0].get("scale"), 1.0) / one.map(|c| or_n(c.get("scale"), 1.0)).unwrap_or(1.0);
	let world = Ob::new().spread(scene).with("characters", a(chars.iter().map(|c| Ob::new().spread(c).with("scale", n(or_n(c.get("scale"), 1.0) * body)).done()).collect())).done();
	let written = Ob::new().spread(spec).with("demo", s("contacts")).done();
	let built = std::panic::catch_unwind(|| cc_motion::m::engine::build_clip(&Spec::from_js(&written), &Def::from_js(&world)));
	let Ok(Ok(built)) = built else { return Ok(NULL) };
	let again = cc_motion::js::ToJs::to_js(&built.clip);
	let frames = or_n(clip.get("frameCount"), f64::NAN);
	let achars = arr(again.get("characters"));
	if or_n(again.get("frameCount"), f64::NAN) != frames || achars.len() != cchars.len() {
		return Ok(NULL);
	}
	let off = |x: &JsVal, y: &JsVal, f: usize| {
		let (p, q) = (fl(x.get("pos")), fl(y.get("pos")));
		hypot(&(0..3).map(|k| p.get(f * JOINT_COUNT * 3 + k).copied().unwrap_or(f64::NAN) - q.get(f * JOINT_COUNT * 3 + k).copied().unwrap_or(f64::NAN)).collect::<Vec<_>>())
	};
	let last = (frames - 1.0).max(0.0) as usize;
	let ok = cchars.iter().enumerate().all(|(i, c)| same_key(achars[i].get("id"), c.get("id")) && off(c, &achars[i], 0) < 0.002 && off(c, &achars[i], last) < 0.002);
	Ok(if ok { cc_motion::js::ToJs::to_js(&built.aux) } else { NULL })
}

fn spread_frames(list: &[usize], k: usize) -> Vec<usize> {
	if list.len() <= k {
		return list.to_vec();
	}
	(0..k).map(|i| list[round((i * (list.len() - 1)) as f64 / (k - 1) as f64) as usize]).collect()
}

/// The probes of one prop's rows (probesOf).
#[derive(Clone, Debug, Default)]
pub struct Probes {
	/// (row, f, local points, world points)
	pub parts: Vec<(usize, usize, Vec<V3>, Vec<V3>)>,
	/// (row, f, local, world, up)
	pub seats: Vec<(usize, usize, V3, V3, f64)>,
	/// (who, group, f, local, world)
	pub inside: Vec<(JsVal, String, usize, Vec<V3>, Vec<V3>)>,
	/// (row, f, t per solid, local per solid, world per solid)
	pub solids: Vec<(usize, usize, Vec<JsVal>, Vec<Vec<V3>>, Vec<Vec<V3>>)>,
}
fn pts_js(v: &[V3]) -> JsVal {
	a(v.iter().map(|p| nums(p)).collect())
}
impl Probes {
	pub fn to_js(&self) -> JsVal {
		o(vec![
			("parts", a(self.parts.iter().map(|(r, f, l, w)| o(vec![("row", n(*r as f64)), ("f", n(*f as f64)), ("local", pts_js(l)), ("world", pts_js(w))])).collect())),
			("seats", a(self.seats.iter().map(|(r, f, l, w, up)| o(vec![("row", n(*r as f64)), ("f", n(*f as f64)), ("local", nums(l)), ("world", nums(w)), ("up", n(*up))])).collect())),
			("inside", a(self.inside.iter().map(|(who, g, f, l, w)| o(vec![("who", who.clone()), ("group", s(g.clone())), ("f", n(*f as f64)), ("local", pts_js(l)), ("world", pts_js(w))])).collect())),
			("solids", a(self.solids.iter().map(|(r, f, t, l, w)| o(vec![("row", n(*r as f64)), ("f", n(*f as f64)), ("t", a(t.clone())), ("local", a(l.iter().map(|x| pts_js(x)).collect())), ("world", a(w.iter().map(|x| pts_js(x)).collect()))])).collect())),
		])
	}
	pub fn from_js(v: &JsVal) -> Probes {
		let p3 = |x: &JsVal| -> V3 { let y = fl(x); std::array::from_fn(|k| y.get(k).copied().unwrap_or(f64::NAN)) };
		let pts = |x: &JsVal| -> Vec<V3> { arr(x).iter().map(p3).collect() };
		let u = |x: &JsVal| or_n(x, 0.0) as usize;
		Probes {
			parts: arr(v.get("parts")).iter().map(|e| (u(e.get("row")), u(e.get("f")), pts(e.get("local")), pts(e.get("world")))).collect(),
			seats: arr(v.get("seats")).iter().map(|e| (u(e.get("row")), u(e.get("f")), p3(e.get("local")), p3(e.get("world")), or_n(e.get("up"), f64::NAN))).collect(),
			inside: arr(v.get("inside")).iter().map(|e| (e.get("who").clone(), js_string(e.get("group")), u(e.get("f")), pts(e.get("local")), pts(e.get("world")))).collect(),
			solids: arr(v.get("solids")).iter().map(|e| (u(e.get("row")), u(e.get("f")), arr(e.get("t")).to_vec(), arr(e.get("local")).iter().map(pts).collect(), arr(e.get("world")).iter().map(pts).collect())).collect(),
		}
	}
}

/// probesOf(clip, pid, rows, look).
pub fn probes_of_rows(clip: &JsVal, pid: &JsVal, rows: &[Row], look: Option<&str>) -> Probes {
	let mut out = Probes::default();
	let Some(pv) = find_prop(clip, pid) else { return out };
	let p = Prop::of(pv);
	let both = |f: usize, pts: &[V3]| { let fr = p.frame(f); (pts.iter().map(|x| to_local(&fr, *x)).collect::<Vec<_>>(), pts.to_vec()) };
	let body = |who: &JsVal| find_char(clip, who).map(BodyPts::of);
	for (k, row) in rows.iter().enumerate() {
		let Some(bp) = body(&row.who) else { continue };
		let drawn = if row.drawn.is_some() { Some(part_solids_of(look, &row.part)) } else { None };
		for f in spread_frames(&row.frames, SAMPLES) {
			if row.part == "seat" {
				let (l, w) = both(f, &[bp.at(f, j("Hips"))]);
				out.seats.push((k, f, l[0], w[0], SEAT_UP * bp.s));
			} else if PARTS.contains(&row.part.as_str()) {
				let (l, w) = both(f, &bp.points(&row.part, f));
				out.parts.push((k, f, l, w));
			} else if let Some(d) = &drawn {
				let c = find_char(clip, &row.who).unwrap();
				let cb = Body::of(c);
				let corners: Vec<Vec<V3>> = d.iter().map(|x| x.v.clone()).collect();
				let mut ls = Vec::new();
				let mut ws = Vec::new();
				for pts in posed_of(&corners, &cb.pos, &cb.quat, cb.scale, j(&row.part), f) {
					let (l, w) = both(f, &pts);
					ls.push(l);
					ws.push(w);
				}
				out.solids.push((k, f, d.iter().map(|x| x.t_js.clone()).collect(), ls, ws));
			}
		}
	}
	let mut whos: Vec<JsVal> = Vec::new();
	for r in rows {
		if !whos.iter().any(|w| same_key(w, &r.who)) {
			whos.push(r.who.clone());
		}
	}
	for who in whos {
		let Some(bp) = body(&who) else { continue };
		let mut frames: Vec<usize> = Vec::new();
		for r in rows.iter().filter(|r| same_key(&r.who, &who)) {
			for f in &r.frames {
				if !frames.contains(f) {
					frames.push(*f);
				}
			}
		}
		frames.sort();
		for f in spread_frames(&frames, SAMPLES) {
			for (group, segs) in SEGMENTS {
				let mut pts = Vec::new();
				for (pa, pz) in segs {
					for i in 0..5 {
						if i < 4 || !pz.ends_with("Hand") {
							let (xa, xz) = (bp.at(f, j(pa)), bp.at(f, j(pz)));
							pts.push(add(xa, mul(sub(xz, xa), i as f64 / 4.0)));
						}
					}
				}
				let (l, w) = both(f, &pts);
				out.inside.push((who.clone(), group.to_string(), f, l, w));
			}
		}
	}
	out
}
/// `probesOf(clip, pid, rows, look = null)`.
pub fn probes_of(clip: &JsVal, pid: &JsVal, rows: &JsVal, look: &JsVal) -> Res<JsVal> {
	let rows: Vec<Row> = arr(rows).iter().map(Row::from_js).collect();
	Ok(probes_of_rows(clip, pid, &rows, look_of(look).as_deref()).to_js())
}

fn span(row: &Row) -> String {
	if row.from == row.to { format!("f{}", row.from) } else { format!("f{}-{}", row.from, row.to) }
}
fn named(row: &Row) -> String {
	format!("{} {}", js_string(&row.who), row.part)
}
fn list(v: &[f64]) -> String {
	format!("[{}]", v.iter().map(|x| ns(*x)).collect::<Vec<_>>().join(", "))
}
fn cut(texts: Vec<String>, k: usize) -> Vec<String> {
	let more = texts.len().saturating_sub(k);
	let mut out: Vec<String> = texts.into_iter().take(k).collect();
	if more > 0 {
		out.push(format!("{more} more"));
	}
	out
}
const FREE_HEAD: &str = "aimed at no object while the seat meets it: ";

/// contactLine(label, rows).
pub fn contact_line_of(label: &str, rows: &[Row]) -> String {
	let part = |d: &JsVal| {
		let turn = or_n(d.get("turn"), f64::NAN);
		format!("its drawn part {} m spans {} to {}{}", fl(d.get("size")).iter().map(|x| ns(*x)).collect::<Vec<_>>().join(" x "), list(&fl(d.get("lo"))), list(&fl(d.get("hi"))), if turn > TURNED { format!(" (turned {}° to these axes)", ns(turn)) } else { String::new() })
	};
	let text = |row: &Row| match &row.drawn {
		Some(d) => format!("{} {}: {}", named(row), span(row), part(d)),
		None => format!("{} at {} {}", named(row), list(&row.at), span(row)),
	};
	let free: Vec<&Row> = rows.iter().filter(|r| r.free).collect();
	format!(
		"{label}, where bodies meet it: {}{}",
		cut(rows.iter().filter(|r| !r.free).map(text).collect(), ROWS).join("; "),
		if free.is_empty() { String::new() } else { format!("; {FREE_HEAD}{}", cut(free.iter().map(|r| text(r)).collect(), FREE).join("; ")) }
	)
}
/// `contactLine(label, rows)`.
pub fn contact_line(label: &JsVal, rows: &JsVal) -> Res<JsVal> {
	let rows: Vec<Row> = arr(rows).iter().map(Row::from_js).collect();
	Ok(s(contact_line_of(&js_string(label), &rows)))
}

/// One gap: size, frames, text.
#[derive(Clone, Debug)]
pub struct Gap {
	pub size: f64,
	pub frames: f64,
	pub text: String,
}
/// The measured numbers of one object (contact_gaps answer, in probesOf's order).
#[derive(Clone, Debug, Default)]
pub struct Measured {
	pub parts: Vec<Option<Vec<f64>>>,
	pub seats: Vec<JsVal>,
	pub inside: Vec<Option<Vec<f64>>>,
	pub solids: Vec<JsVal>,
}
/// gapsOf(rows, probes, measured) -> (gaps worst first, within, free).
pub fn gaps_of_rows(rows: &[Row], probes: &Probes, measured: &Measured) -> (Vec<Gap>, f64, Vec<Gap>) {
	let mut out: Vec<Gap> = Vec::new();
	let mut free: Vec<Gap> = Vec::new();
	let mut count = 0.0;
	for (k, row) in rows.iter().enumerate() {
		if row.part == "seat" {
			let ds: Vec<(&(usize, usize, V3, V3, f64), JsVal)> = probes.seats.iter().enumerate().filter(|(_, sp)| sp.0 == k).map(|(i, sp)| (sp, measured.seats.get(i).cloned().unwrap_or(U))).collect();
			let tops: Vec<(&(usize, usize, V3, V3, f64), f64)> = ds.iter().filter(|(_, t)| is_fin(t)).map(|(sp, t)| (*sp, t.num().unwrap())).collect();
			if ds.is_empty() {
				continue;
			}
			count += 1.0;
			if tops.len() * 2 < ds.len() {
				out.push(Gap { size: median(&ds.iter().map(|(sp, _)| sp.2[1] - sp.4).collect::<Vec<_>>()), frames: row.frames.len() as f64, text: format!("{} at {} {}: nothing drawn under it", named(row), list(&row.at), span(row)) });
				continue;
			}
			let g = median(&tops.iter().map(|(sp, t)| sp.2[1] - t - sp.4).collect::<Vec<_>>());
			if g.abs() > GAP {
				out.push(Gap { size: g.abs(), frames: row.frames.len() as f64, text: format!("{} at {} {}: {}", named(row), list(&row.at), span(row), if g > 0.0 { format!("floats {} mm over the drawn surface under it", ns(mm(g))) } else { format!("sinks {} mm below the drawn surface", ns(mm(-g))) }) });
			}
			continue;
		}
		if row.drawn.is_some() {
			let gs: Vec<f64> = probes.solids.iter().enumerate().filter(|(i, sp)| sp.0 == k && is_fin(measured.solids.get(*i).unwrap_or(&U))).map(|(i, _)| measured.solids[i].num().unwrap()).collect();
			if gs.is_empty() {
				continue;
			}
			count += 1.0;
			let g = median(&gs);
			let text = format!("{}'s drawn part {}: {}", named(row), span(row), if g > 0.0 { format!("{} mm from the drawn look", ns(mm(g))) } else { format!("the drawn look {} mm inside it", ns(mm(-g))) });
			if g.abs() > GAP {
				out.push(Gap { size: g.abs(), frames: row.frames.len() as f64, text });
			}
			continue;
		}
		let ds: Vec<&Vec<f64>> = probes.parts.iter().enumerate().filter(|(_, sp)| sp.0 == k).filter_map(|(i, _)| measured.parts.get(i).and_then(|d| d.as_ref())).filter(|d| !d.is_empty()).collect();
		if ds.is_empty() {
			continue;
		}
		if !row.free {
			count += 1.0;
		}
		let off = median(&ds.iter().map(|d| max2(0.0, min_of(d))).collect::<Vec<_>>());
		let deep = median(&ds.iter().map(|d| -max_of(d)).collect::<Vec<_>>());
		let to = if row.free { &mut free } else { &mut out };
		if off > GAP {
			to.push(Gap { size: off, frames: row.frames.len() as f64, text: format!("{} at {} {}: {} mm from the drawn look", named(row), list(&row.at), span(row), ns(mm(off))) });
		} else if deep > GAP {
			to.push(Gap { size: deep, frames: row.frames.len() as f64, text: format!("{} at {} {}: {} mm inside the drawn look", named(row), list(&row.at), span(row), ns(mm(deep))) });
		}
	}
	let within = count - out.len() as f64;
	struct Deep {
		key: String,
		d: f64,
		nn: f64,
		of: f64,
		who: JsVal,
		f: Option<usize>,
	}
	let mut deepest: Vec<Deep> = Vec::new();
	for (i, sp) in probes.inside.iter().enumerate() {
		let vals = measured.inside.get(i).cloned().flatten().unwrap_or_default();
		let mut all = vec![0.0];
		all.extend(vals);
		let d = -min_of(&all);
		let key = format!("{} {}", js_string(&sp.0), sp.1);
		let e = match deepest.iter_mut().position(|e| e.key == key) {
			Some(x) => &mut deepest[x],
			None => {
				deepest.push(Deep { key: key.clone(), d: 0.0, nn: 0.0, of: 0.0, who: sp.0.clone(), f: None });
				deepest.last_mut().unwrap()
			}
		};
		e.of += 1.0;
		if d > GAP {
			e.nn += 1.0;
		}
		if d > e.d {
			e.d = d;
			e.f = Some(sp.2);
		}
	}
	let met = |who: &JsVal| {
		let mut set: Vec<usize> = Vec::new();
		for r in rows.iter().filter(|r| same_key(&r.who, who) && !r.free) {
			for f in &r.frames {
				if !set.contains(f) {
					set.push(*f);
				}
			}
		}
		set.len() as f64
	};
	for e in &deepest {
		if e.d > GAP {
			out.push(Gap { size: e.d, frames: (met(&e.who) * e.nn) / e.of, text: format!("{} {} mm inside the drawn look at f{}", e.key, ns(mm(e.d)), e.f.map(|f| f.to_string()).unwrap_or_else(|| "undefined".into())) });
		}
	}
	let worst = |x: &Gap, y: &Gap| cmp_num(y.size * y.frames - x.size * x.frames);
	out.sort_by(worst);
	free.sort_by(worst);
	(out, within, free)
}
fn gap_js(g: &Gap) -> JsVal {
	o(vec![("size", n(g.size)), ("frames", n(g.frames)), ("text", s(g.text.clone()))])
}
pub fn measured_of(v: &JsVal) -> Measured {
	let lists = |x: &JsVal| -> Vec<Option<Vec<f64>>> { arr(x).iter().map(|d| if is_arr(d) { Some(fl(d)) } else { None }).collect() };
	Measured { parts: lists(v.get("parts")), seats: arr(v.get("seats")).to_vec(), inside: lists(v.get("inside")), solids: arr(v.get("solids")).to_vec() }
}
/// `gapsOf(rows, probes, measured)`.
pub fn gaps_of(rows: &JsVal, probes: &JsVal, measured: &JsVal) -> Res<JsVal> {
	let rows: Vec<Row> = arr(rows).iter().map(Row::from_js).collect();
	let (gaps, within, free) = gaps_of_rows(&rows, &Probes::from_js(probes), &measured_of(measured));
	Ok(o(vec![("gaps", a(gaps.iter().map(gap_js).collect())), ("within", n(within)), ("free", a(free.iter().map(gap_js).collect()))]))
}

/// gapLine(label, { gaps, within, free }): one line, or None when none is off.
pub fn gap_line_of(label: &str, gaps: &[Gap], within: f64, free: &[Gap]) -> Option<String> {
	if gaps.is_empty() && free.is_empty() {
		return None;
	}
	let mut told: Vec<String> = Vec::new();
	if !gaps.is_empty() {
		told.extend(cut(gaps.iter().map(|g| g.text.clone()).collect(), GAPS));
		if within > 0.0 {
			told.push(format!("{} contact{} within {} m", ns(within), if within == 1.0 { "" } else { "s" }, ns(GAP)));
		}
	}
	if !free.is_empty() {
		told.push(format!("{FREE_HEAD}{}", cut(free.iter().map(|g| g.text.clone()).collect(), FREE).join("; ")));
	}
	Some(format!("{label}, off the drawn look: {}", told.join("; ")))
}
/// `gapLine(label, { gaps, within, free = [] })`.
pub fn gap_line(label: &JsVal, arg1: &JsVal) -> Res<JsVal> {
	let g = |x: &JsVal| -> Vec<Gap> { arr(x).iter().map(|e| Gap { size: or_n(e.get("size"), f64::NAN), frames: or_n(e.get("frames"), f64::NAN), text: js_string(e.get("text")) }).collect() };
	Ok(match gap_line_of(&js_string(label), &g(arg1.get("gaps")), or_n(arg1.get("within"), f64::NAN), &g(arg1.get("free"))) {
		Some(t) => s(t),
		None => NULL,
	})
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("frameOf", |call: &mut Call| {
			let p: JsVal = call.arg(0);
			let f: JsVal = call.arg(1);
			let result_ = frame_of(&p, &f);
			call.done(result_)
		}),
		("contactsOf", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let look: JsVal = call.arg(2);
			let result_ = contacts_of(&clip, &aux, &look);
			call.done(result_)
		}),
		("auxOf", |call: &mut Call| {
			let scene: JsVal = call.arg(0);
			let spec: JsVal = call.arg(1);
			let clip: JsVal = call.arg(2);
			let result_ = aux_of(&scene, &spec, &clip);
			call.done(result_)
		}),
		("probesOf", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let pid: JsVal = call.arg(1);
			let rows: JsVal = call.arg(2);
			let look: JsVal = call.arg(3);
			let result_ = probes_of(&clip, &pid, &rows, &look);
			call.done(result_)
		}),
		("contactLine", |call: &mut Call| {
			let label: JsVal = call.arg(0);
			let rows: JsVal = call.arg(1);
			let result_ = contact_line(&label, &rows);
			call.done(result_)
		}),
		("gapsOf", |call: &mut Call| {
			let rows: JsVal = call.arg(0);
			let probes: JsVal = call.arg(1);
			let measured: JsVal = call.arg(2);
			let result_ = gaps_of(&rows, &probes, &measured);
			call.done(result_)
		}),
		("gapLine", |call: &mut Call| {
			let label: JsVal = call.arg(0);
			let arg1: JsVal = call.arg(1);
			let result_ = gap_line(&label, &arg1);
			call.done(result_)
		}),
	]
}
