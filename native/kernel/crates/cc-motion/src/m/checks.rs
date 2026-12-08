//! engine-simple/checks.js (116 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion checks` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;
use crate::m::spec_layers::jsv;

use crate::m::solve::{SOLE, TOE};
use crate::rig::{j as J, JOINT_COUNT};

const FEET: [usize; 2] = [J::LEFT_FOOT, J::RIGHT_FOOT];
const HANDS: [usize; 2] = [J::LEFT_HAND, J::RIGHT_HAND];

/// `a.slice(start, end)` with the JS's negative indices.
fn slice(a: &[f64], start: i64, end: i64) -> Vec<f64> {
	let n = a.len() as i64;
	let fix = |x: i64| if x < 0 { max(0.0, (n + x) as f64) as i64 } else { x.min(n) };
	let (s, e) = (fix(start), fix(end));
	if s >= e {
		Vec::new()
	} else {
		a[s as usize..e as usize].to_vec()
	}
}
fn g(a: &[f64], i: usize) -> f64 {
	a.get(i).copied().unwrap_or(f64::NAN)
}
fn v(a: &[f64]) -> V3 {
	[g(a, 0), g(a, 1), g(a, 2)]
}
fn qv(a: &[f64]) -> Q {
	[g(a, 0), g(a, 1), g(a, 2), g(a, 3)]
}
fn ix(f: f64, k: f64) -> i64 {
	if f.is_finite() {
		(f * k) as i64
	} else {
		i64::MIN / 4
	}
}

struct Ch {
	id: JsVal,
	pos: Vec<f64>,
	quat: Vec<f64>,
	scale: f64,
}
struct Pr {
	id: JsVal,
	pos: Vec<f64>,
	quat: Vec<f64>,
	size: Vec<f64>,
}
impl Pr {
	/// propAt(p, f): { c, q } (a static prop's one place).
	fn at(&self, f: f64) -> (V3, Q) {
		let i = if self.pos.len() == 3 { 0.0 } else { f };
		(v(&slice(&self.pos, ix(i, 3.0), ix(i, 3.0) + 3)), qv(&slice(&self.quat, ix(i, 4.0), ix(i, 4.0) + 4)))
	}
	fn c(&self, f: f64) -> V3 {
		self.at(f).0
	}
	fn size(&self, k: usize) -> f64 {
		g(&self.size, k)
	}
}
fn at(c: &Ch, f: usize, j: usize) -> V3 {
	let i = (f * JOINT_COUNT + j) * 3;
	[g(&c.pos, i), g(&c.pos, i + 1), g(&c.pos, i + 2)]
}
fn rot(c: &Ch, f: usize, j: usize) -> Q {
	let i = (f * JOINT_COUNT + j) * 4;
	[g(&c.quat, i), g(&c.quat, i + 1), g(&c.quat, i + 2), g(&c.quat, i + 3)]
}
fn contact(c: &Ch, f: usize, j: usize) -> [V3; 2] {
	[TOE, SOLE].map(|o| {
		let a = at(c, f, j);
		let d = q_rotate(rot(c, f, j), o);
		let s = c.scale;
		[a[0] + d[0] * s, a[1] + d[1] * s, a[2] + d[2] * s]
	})
}
fn dist(a: V3, b: V3) -> f64 {
	hypot(&[a[0] - b[0], a[1] - b[1], a[2] - b[2]])
}
/// Signed distance from a world point to a prop's box at frame f (negative = inside).
fn to_box(pt: V3, p: &Pr, f: f64) -> f64 {
	let (c, q) = p.at(f);
	let l = q_rotate(q_conj(q), [pt[0] - c[0], pt[1] - c[1], pt[2] - c[2]]);
	let l = [0, 1, 2].map(|k| l[k].abs() - p.size(k) / 2.0);
	hypot(&l.map(|x| max(x, 0.0))) + min(0.0, max_of(&l))
}
/// A world point over (or under) a static prop's footprint.
fn over(pt: V3, s: &Pr) -> bool {
	let l = q_rotate(q_conj(qv(&slice(&s.quat, 0, 4))), [pt[0] - g(&s.pos, 0), 0.0, pt[2] - g(&s.pos, 2)]);
	l[0].abs() <= s.size(0) / 2.0 && l[2].abs() <= s.size(2) / 2.0
}
fn opt(x: Option<f64>) -> JsVal {
	x.map(jsv::n).unwrap_or(JsVal::Null)
}

/// `checkClip(clip, aux)`: self-checks measured from a finished (parsed) clip.
pub fn check_clip(clip: &JsVal, aux: &Aux) -> Res<JsVal> {
	let ff = jsv::num(clip.get("frameCount"));
	let fu = if ff > 0.0 { ff as usize } else { 0 };
	let chars: Vec<Ch> = jsv::items(clip.get("characters")).iter().map(|c| Ch { id: c.get("id").clone(), pos: jsv::f64s(c.get("pos")), quat: jsv::f64s(c.get("quat")), scale: if c.get("scale").is_nullish() { 1.0 } else { jsv::num(c.get("scale")) } }).collect();
	let props: Vec<Pr> = jsv::items(clip.get("props")).iter().map(|p| Pr { id: p.get("id").clone(), pos: jsv::f64s(p.get("pos")), quat: jsv::f64s(p.get("quat")), size: jsv::f64s(p.get("size")) }).collect();
	let find = |id: &JsVal| props.iter().find(|p| jsv::same(&p.id, id));
	let (mut slide, mut slide_step, mut foot_low, mut joint_low) = (0.0, 0.0, f64::INFINITY, f64::INFINITY);
	let (mut carry_min, mut carry_max, mut carry_frames, mut free_travel): (Option<f64>, Option<f64>, f64, f64) = (None, None, 0.0, 0.0);
	let (mut grip_drift, mut grip_turn): (Option<f64>, Option<f64>) = (None, None);
	let (mut head_turn, mut elbow, mut wrist) = (0.0, 0.0, 0.0);
	let (mut cuts, mut releases, mut launches) = (Vec::new(), Vec::new(), Vec::new());
	for c in &chars {
		for f in 1..fu {
			let (q, p) = (rot(c, f, J::HEAD), rot(c, f - 1, J::HEAD));
			let sp = |j: usize| {
				let (a, b) = (at(c, f, j), at(c, f - 1, j));
				hypot(&[a[0] - b[0], a[1] - b[1], a[2] - b[2]])
			};
			head_turn = max(head_turn, 2.0 * acos(min(1.0, (q[0] * p[0] + q[1] * p[1] + q[2] * p[2] + q[3] * p[3]).abs())) * 180.0 / PI);
			elbow = max_of(&[elbow, sp(J::LEFT_FORE_ARM), sp(J::RIGHT_FORE_ARM)]);
			wrist = max_of(&[wrist, sp(J::LEFT_HAND), sp(J::RIGHT_HAND)]);
		}
	}
	for e in &aux.releases {
		let Some(p) = find(e.get("prop")) else { return jsv::fail("p is undefined") };
		let ef = jsv::num(e.get("f"));
		let (a, b, n) = (p.c(ef - 2.0), p.c(ef - 1.0), p.c(ef));
		let mut low = f64::INFINITY;
		let mut high = f64::NEG_INFINITY;
		let mut off = 0.0;
		let rolling = aux.rolling.get(e.get("prop").str().unwrap_or(""));
		let mut f = ef;
		while f < ff {
			let Some(rolling) = rolling else { return jsv::fail("aux.rolling[e.prop] is undefined") };
			if !(f >= 0.0 && rolling.get(f as usize).copied().unwrap_or(false)) {
				f += 1.0;
				continue;
			}
			let pc = p.c(f);
			let under: Vec<&Pr> = props.iter().filter(|s| s.pos.len() == 3 && over(pc, s) && g(&s.pos, 1) + s.size(1) / 2.0 < 0.3).collect();
			if under.is_empty() {
				off += 1.0;
			}
			let mut tops = vec![0.0];
			tops.extend(under.iter().map(|s| g(&s.pos, 1) + s.size(1) / 2.0));
			let h = pc[1] - p.size(1) / 2.0 - max_of(&tops);
			low = min(low, h);
			high = max(high, h);
			f += 1.0;
		}
		releases.push(jsv::obj(vec![
			("prop", e.get("prop").clone()),
			("f", e.get("f").clone()),
			("posJump", jsv::n(hypot(&[n[0] - 2.0 * b[0] + a[0], n[1] - 2.0 * b[1] + a[1], n[2] - 2.0 * b[2] + a[2]]))),
			("speedJump", jsv::n((dist(n, b) - dist(b, a)).abs())),
			("speed", jsv::n(dist(n, b))),
			("low", jsv::n(low)),
			("high", jsv::n(high)),
			("off", jsv::n(off)),
		]));
	}
	for e in &aux.launches {
		let Some(p) = find(e.get("prop")) else { return jsv::fail("p is undefined") };
		let ef = jsv::num(e.get("f"));
		let rad = p.size(1) / 2.0;
		let seg = |pt: V3, a: V3, b: V3| {
			let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
			let t = min(1.0, max(0.0, ((pt[0] - a[0]) * ab[0] + (pt[1] - a[1]) * ab[1] + (pt[2] - a[2]) * ab[2]) / (pow(ab[0], 2.0) + pow(ab[1], 2.0) + pow(ab[2], 2.0))));
			dist(pt, [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t])
		};
		let speed = if ef + 1.0 < ff { dist(p.c(ef + 1.0), p.c(ef)) } else { 0.0 };
		let mut before = 0.0;
		let mut f = 0.0;
		while f <= ef {
			before = max(before, dist(p.c(f), p.c(0.0)));
			f += 1.0;
		}
		let mut touch: Option<(JsVal, &str, f64)> = None;
		let efu = ef as usize;
		for ch in &chars {
			for (side, j) in FEET.iter().enumerate() {
				let [toe, sole] = contact(ch, efu, *j);
				let d = min(seg(p.c(ef), at(ch, efu, *j), toe), seg(p.c(ef), sole, toe)) - rad;
				if touch.as_ref().is_none_or(|t| d < t.2) {
					touch = Some((ch.id.clone(), if side == 1 { "R" } else { "L" }, d));
				}
			}
		}
		let walls: Vec<&Pr> = props.iter().filter(|s| s.pos.len() == 3 && g(&s.pos, 1) + s.size(1) / 2.0 > 0.3).collect();
		let (mut low, mut high, mut wall, mut stop): (f64, f64, Option<f64>, JsVal) = (f64::INFINITY, f64::NEG_INFINITY, None, e.get("f").clone());
		for f in 0..fu {
			let ft = f as f64;
			low = min(low, p.c(ft)[1] - rad);
			high = max(high, p.c(ft)[1] - rad);
			if f == 0 {
				continue;
			}
			let (a, b) = (p.c(ft - 1.0), p.c(ft));
			if dist(a, b) > 1e-6 {
				stop = jsv::n(ft);
			}
			for s in &walls {
				for n in 0..=16 {
					let nn = n as f64;
					let pt = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * nn / 16.0);
					wall = Some(min(wall.unwrap_or(f64::INFINITY), to_box(pt, s, 0.0) - rad));
				}
			}
		}
		let rest = p.c(ff - 1.0);
		let touch = touch.map(|(who, foot, d)| jsv::obj(vec![("who", who), ("foot", jsv::s(foot)), ("dist", jsv::n(d))])).unwrap_or(JsVal::Null);
		launches.push(jsv::obj(vec![
			("prop", e.get("prop").clone()),
			("f", e.get("f").clone()),
			("before", jsv::n(before)),
			("touch", touch),
			("speed", jsv::n(speed)),
			("low", jsv::n(low)),
			("high", jsv::n(high)),
			("wall", opt(wall)),
			("stop", stop),
			("rest", jsv::v3(rest)),
		]));
	}
	for c in &chars {
		for f in 0..fu {
			for j in 0..JOINT_COUNT {
				joint_low = min(joint_low, g(&c.pos, (f * JOINT_COUNT + j) * 3 + 1));
			}
		}
		let contacts = aux.contacts.get(c.id.str().unwrap_or(""));
		for (side, j) in FEET.iter().enumerate() {
			let mut sum = 0.0;
			let mut prev: Option<[V3; 2]> = None;
			for f in 0..fu {
				let pts = contact(c, f, *j);
				foot_low = min_of(&[foot_low, pts[0][1], pts[1][1]]);
				let Some(cs) = contacts else { return jsv::fail("aux.contacts[c.id] is undefined") };
				let Some(row) = cs.get(f) else { return jsv::fail("aux.contacts[c.id][f] is undefined") };
				if !row[side] {
					sum = 0.0;
					prev = None;
					continue;
				}
				if let Some(pv) = prev {
					let step = min_of(&[0, 1].map(|k| dist(pts[k], pv[k])));
					sum += step;
					slide_step = max(slide_step, step);
					slide = max(slide, sum);
				}
				prev = Some(pts);
			}
		}
	}
	let holders_of = |p: &Pr| aux.holders.get(p.id.str().unwrap_or("")).ok_or(Thrown::Other("aux.holders[p.id] is undefined".into()));
	let grips_of = |p: &Pr| aux.grips.get(p.id.str().unwrap_or("")).ok_or(Thrown::Other("aux.grips[p.id] is undefined".into()));
	let cell = |l: &Vec<JsVal>, f: usize| l.get(f).cloned().unwrap_or(JsVal::Undef);
	for p in &props {
		if p.pos.len() == 3 {
			continue;
		}
		for f in 0..fu {
			let holders = holders_of(p)?;
			let Some(c) = chars.iter().find(|ch| jsv::same(&ch.id, &cell(holders, f))) else { continue };
			if jsv::truthy(&cell(grips_of(p)?, f)) {
				continue;
			}
			carry_frames += 1.0;
			let centre = v(&slice(&p.pos, (f * 3) as i64, (f * 3 + 3) as i64));
			let q = q_conj(qv(&slice(&p.quat, (f * 4) as i64, (f * 4 + 4) as i64)));
			for j in HANDS {
				let h = at(c, f, j);
				let l = q_rotate(q, [h[0] - centre[0], h[1] - centre[1], h[2] - centre[2]]);
				let l = [0, 1, 2].map(|k| l[k].abs() - p.size(k) / 2.0);
				let d = hypot(&l.map(|x| max(x, 0.0))) + min(0.0, max_of(&l));
				carry_min = Some(min(carry_min.unwrap_or(d), d));
				carry_max = Some(max(carry_max.unwrap_or(d), d));
			}
		}
	}
	for p in &props {
		if p.pos.len() == 3 {
			continue;
		}
		let keyed = aux.keyed.get(p.id.str().unwrap_or(""));
		for f in 1..fu {
			let holders = holders_of(p)?;
			if !jsv::truthy(&cell(holders, f)) && !jsv::truthy(&cell(holders, f - 1)) {
				let Some(k) = keyed else { return jsv::fail("aux.keyed[p.id] is undefined") };
				if !k.get(f).copied().unwrap_or(false) {
					free_travel += hypot(&[g(&p.pos, f * 3) - g(&p.pos, f * 3 - 3), g(&p.pos, f * 3 + 1) - g(&p.pos, f * 3 - 2), g(&p.pos, f * 3 + 2) - g(&p.pos, f * 3 - 1)]);
				}
			}
		}
		let mut rf: Option<(V3, V3, JsVal)> = None;
		for f in 0..fu {
			let gr = cell(grips_of(p)?, f);
			let c = if jsv::truthy(&gr) { chars.iter().find(|ch| jsv::same(&ch.id, gr.get("c"))) } else { None };
			let Some(c) = c else { continue };
			let hand = jsv::num(gr.get("hand"));
			let Some(j) = (if hand == 0.0 || hand == 1.0 { Some(HANDS[hand as usize]) } else { None }) else { return jsv::fail("HANDS[g.hand] is undefined") };
			let hq = q_conj(rot(c, f, j));
			let (pc, pq) = p.at(f as f64);
			let h = at(c, f, j);
			let off = q_rotate(hq, [pc[0] - h[0], pc[1] - h[1], pc[2] - h[2]]);
			let axis = q_rotate(hq, q_rotate(pq, [0.0, 0.0, 1.0]));
			if rf.as_ref().is_none_or(|r| !jsv::same(&r.2, gr.get("from"))) {
				rf = Some((off, axis, gr.get("from").clone()));
			}
			let (ro, ra, _) = rf.as_ref().unwrap();
			grip_drift = Some(max(grip_drift.unwrap_or(0.0), hypot(&[off[0] - ro[0], off[1] - ro[1], off[2] - ro[2]])));
			let cr = hypot(&[axis[1] * ra[2] - axis[2] * ra[1], axis[2] * ra[0] - axis[0] * ra[2], axis[0] * ra[1] - axis[1] * ra[0]]);
			grip_turn = Some(max(grip_turn.unwrap_or(0.0), asin(min(1.0, cr))));
		}
	}
	for k in &aux.key_starts {
		for p in &props {
			let kf = jsv::num(k.get("f"));
			let gr = aux.grips.get(p.id.str().unwrap_or("")).map(|l| if kf >= 0.0 && kf.fract() == 0.0 { cell(l, kf as usize) } else { JsVal::Undef }).unwrap_or(JsVal::Undef);
			if !jsv::truthy(&gr) {
				continue;
			}
			let Some(target) = find(k.get("prop")) else { return jsv::fail("target is undefined") };
			let (c, q) = p.at(kf);
			let mut d = f64::INFINITY;
			for n in 0..=40 {
				let o = q_rotate(q, [0.0, 0.0, (n as f64 / 40.0 - 0.5) * p.size(2)]);
				d = min(d, to_box([c[0] + o[0], c[1] + o[1], c[2] + o[2]], target, kf));
			}
			cuts.push(jsv::obj(vec![("f", k.get("f").clone()), ("blade", p.id.clone()), ("target", k.get("prop").clone()), ("dist", jsv::n(d))]));
		}
	}
	Ok(jsv::obj(vec![
		("slide", jsv::n(slide)),
		("slideStep", jsv::n(slide_step)),
		("footLow", jsv::n(foot_low)),
		("jointLow", jsv::n(joint_low)),
		("carryMin", opt(carry_min)),
		("carryMax", opt(carry_max)),
		("carryFrames", jsv::n(carry_frames)),
		("freeTravel", jsv::n(free_travel)),
		("gripDrift", opt(grip_drift)),
		("gripTurn", opt(grip_turn)),
		("cuts", jsv::arr(cuts)),
		("headTurn", jsv::n(head_turn)),
		("elbow", jsv::n(elbow)),
		("wrist", jsv::n(wrist)),
		("releases", jsv::arr(releases)),
		("launches", jsv::arr(launches)),
	]))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("checkClip", |call: &mut Call| {
	let mut clip: JsVal = call.arg(0);
	let mut aux: Aux = call.arg(1);
	let result_ = check_clip(&clip, &aux);
	call.done(result_)
	}),
	]
}
