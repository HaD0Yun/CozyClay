//! src/lowvis/pi/measure.mjs (302 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_measure
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Re-exports of the JS (the port uses the module that declares them): bodyText (from ./bodies.mjs); airLines (from ../engine-simple/air-told.js).
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::lowvis::jumps::{group, jumps, Track, JUMP, RIDE_TURN};
use crate::pi::balance::BALANCE;
use crate::pi::bodies::body_rows_r;
use crate::pi::gaps::gap_rows_r;
use crate::pi::held_rows::{assist_rows_r, held_turn_rows_r, place_rows_r};
use crate::pi::inside::inside_rows_r;
use crate::pi::instances::jsx::*;
use crate::pi::instances::{by_action, runs, tag};
use crate::pi::load_rows::{lift_rows_r, load_rows_r};
use crate::pi::low_rows::low_rows_r;
use crate::pi::palm_rows::palm_rows_r;
use crate::pi::reach_why::{reach_why_r, settled_by_r};
use crate::pi::walk_told::{fast_walks_r, raised_told_r, tops_of_r};
use cc_motion::m::prop_frame::PAD;
use cc_motion::m::solve::{MAX_STEP, SOLE, TOE};
use cc_motion::math::{acos, asin, q_conj, q_mul, q_rotate, Q, V3};
use cc_motion::rig::{j, rig};

const FEET: [usize; 2] = [j::LEFT_FOOT, j::RIGHT_FOOT];
const HANDS: [usize; 2] = [j::LEFT_HAND, j::RIGHT_HAND];
const SIDE: [&str; 2] = ["L", "R"];
const MM: f64 = 1000.0;
const DEG: f64 = 180.0 / std::f64::consts::PI;
fn num1(v: f64) -> String {
	ns(round(v * 10.0) / 10.0)
}
fn dist(a: V3, b: V3) -> f64 {
	hypot(&[a[0] - b[0], a[1] - b[1], a[2] - b[2]])
}
/// A JS slice of an array of numbers, negative indices from the end.
fn slice_n(v: &JsVal, start: i64, end: i64) -> Vec<f64> {
	let len = alen(v) as i64;
	let norm = |x: i64| if x < 0 { (len + x).max(0) } else { x.min(len) };
	let (a, b) = (norm(start), norm(end));
	(a..b.max(a)).map(|i| at_n(v, i as usize)).collect()
}
fn v3of(v: &[f64]) -> V3 {
	[v.first().copied().unwrap_or(f64::NAN), v.get(1).copied().unwrap_or(f64::NAN), v.get(2).copied().unwrap_or(f64::NAN)]
}
fn q4of(v: &[f64]) -> Q {
	[v.first().copied().unwrap_or(f64::NAN), v.get(1).copied().unwrap_or(f64::NAN), v.get(2).copied().unwrap_or(f64::NAN), v.get(3).copied().unwrap_or(f64::NAN)]
}
/// propAt(p, f): { c, q }.
fn prop_at(p: &JsVal, f: i64) -> (V3, Q) {
	let pos = get(p, "pos");
	let i = if alen(&pos) == 3 { 0 } else { f };
	(v3of(&slice_n(&pos, i * 3, i * 3 + 3)), q4of(&slice_n(&get(p, "quat"), i * 4, i * 4 + 4)))
}
fn to_box(pt: V3, p: &JsVal, f: i64) -> f64 {
	let (c, q) = prop_at(p, f);
	let size = get(p, "size");
	let l0 = q_rotate(q_conj(q), [pt[0] - c[0], pt[1] - c[1], pt[2] - c[2]]);
	let l: V3 = [0, 1, 2].map(|k| l0[k].abs() - at_n(&size, k) / 2.0);
	hypot(&l.map(|v| max_of(&[v, 0.0]))) + min_of(&[0.0, max_of(&l)])
}
/// A record of the worst: { v, f, who, prop, note }.
#[derive(Clone, Debug)]
struct Rec {
	v: f64,
	f: JsVal,
	who: JsVal,
	prop: JsVal,
	note: JsVal,
}
impl Rec {
	fn new(v: f64, f: f64, who: &JsVal) -> Rec {
		Rec { v, f: n(f), who: who.clone(), prop: JsVal::Undef, note: JsVal::Undef }
	}
}
fn best(a: Option<Rec>, b: Rec, sign: f64) -> Option<Rec> {
	match a {
		None => Some(b),
		Some(a) => {
			if (b.v - a.v) * sign > 0.0 {
				Some(b)
			} else {
				Some(a)
			}
		}
	}
}
fn row(rows: &mut Vec<JsVal>, key: &str, label: &str, rec: &Option<Rec>, unit: &str, scale: f64, extra: Vec<(&str, JsVal)>) {
	if let Some(r) = rec {
		let mut f = vec![("key", s(key)), ("label", s(label)), ("value", n(r.v * scale)), ("unit", s(unit)), ("frame", r.f.clone()), ("who", r.who.clone()), ("prop", r.prop.clone()), ("note", r.note.clone())];
		f.extend(extra);
		rows.push(obj(f));
	}
}
/// measure(clip, aux, { stretch, inside, spec }); aux takes what the body rows write on it.
pub fn measure_r(clip: &JsVal, aux: &mut JsVal, stretch: f64, inside: &JsVal, spec: &JsVal) -> Res<Vec<JsVal>> {
	let (ff, fu) = frames_of(clip);
	let mut rows: Vec<JsVal> = Vec::new();
	let chars = items(&get(clip, "characters"));
	let props = items(&get(clip, "props"));
	let joints = &rig().joints;
	rows.push(obj(vec![("key", s("stretch")), ("label", s("bone stretch")), ("value", n(stretch * MM)), ("unit", s("mm")), ("worse", n(1.0))]));
	let (mut head, mut elbow, mut wrist, mut joint_low, mut foot_low, mut slide, mut slide_step): (Option<Rec>, Option<Rec>, Option<Rec>, Option<Rec>, Option<Rec>, Option<Rec>, Option<Rec>) = (None, None, None, None, None, None, None);
	let contacts = get(aux, "contacts");
	for c in &chars {
		let cid = get(c, "id");
		for f in 0..fu {
			for jn in 0..17 {
				let mut r = Rec::new(joint_at(c, f, jn)[1], f as f64, &cid);
				r.note = s(joints[jn].clone());
				joint_low = best(joint_low, r, -1.0);
			}
			if f == 0 {
				continue;
			}
			let (q, p) = (joint_rot(c, f, j::HEAD), joint_rot(c, f - 1, j::HEAD));
			let sp = |jn: usize| dist(joint_at(c, f, jn), joint_at(c, f - 1, jn));
			head = best(head, Rec::new(2.0 * acos(min_of(&[1.0, (q[0] * p[0] + q[1] * p[1] + q[2] * p[2] + q[3] * p[3]).abs()])), f as f64, &cid), 1.0);
			elbow = best(elbow, Rec::new(max_of(&[sp(j::LEFT_FORE_ARM), sp(j::RIGHT_FORE_ARM)]), f as f64, &cid), 1.0);
			wrist = best(wrist, Rec::new(max_of(&[sp(j::LEFT_HAND), sp(j::RIGHT_HAND)]), f as f64, &cid), 1.0);
		}
		let sc = num_or(&get(c, "scale"), 1.0);
		let cc = jsv::get(&contacts, &text(&cid));
		for (side, &jn) in FEET.iter().enumerate() {
			let mut sum = 0.0;
			let mut prev: Option<[V3; 2]> = None;
			for f in 0..fu {
				let pts = [TOE, SOLE].map(|o| {
					let a = joint_at(c, f, jn);
					let d = q_rotate(joint_rot(c, f, jn), o);
					[a[0] + d[0] * sc, a[1] + d[1] * sc, a[2] + d[2] * sc]
				});
				let mut r = Rec::new(min_of(&[pts[0][1], pts[1][1]]), f as f64, &cid);
				r.note = s(SIDE[side]);
				foot_low = best(foot_low, r, -1.0);
				if !truthy(&jsv::at(&jsv::at(&cc, f), side)) {
					sum = 0.0;
					prev = None;
					continue;
				}
				if let Some(pv) = prev {
					let step = min_of(&[dist(pts[0], pv[0]), dist(pts[1], pv[1])]);
					sum += step;
					let mut r = Rec::new(step, f as f64, &cid);
					r.note = s(SIDE[side]);
					slide_step = best(slide_step, r, 1.0);
					let mut r = Rec::new(sum, f as f64, &cid);
					r.note = s(SIDE[side]);
					slide = best(slide, r, 1.0);
				}
				prev = Some(pts);
			}
		}
	}
	let zero = Some(Rec { v: 0.0, f: JsVal::Undef, who: JsVal::Undef, prop: JsVal::Undef, note: JsVal::Undef });
	row(&mut rows, "slide", "foot slide in one plant", &slide.or(zero.clone()), "mm", MM, vec![("short", s("foot slide")), ("worse", n(1.0)), ("spike", n(20.0))]);
	row(&mut rows, "slideStep", "foot slide per frame", &slide_step.or(zero.clone()), "mm", MM, vec![("short", s("foot slide")), ("worse", n(1.0)), ("spike", n(5.0))]);
	row(&mut rows, "footLow", "lowest foot point", &foot_low, "mm", MM, vec![("short", s("under floor")), ("worse", n(-1.0)), ("spike", n(10.0))]);
	row(&mut rows, "jointLow", "lowest joint", &joint_low, "mm", MM, vec![("short", s("under floor")), ("worse", n(-1.0)), ("spike", n(10.0))]);

	let (mut carry_min, mut carry_max, mut drift, mut turn): (Option<Rec>, Option<Rec>, Option<Rec>, Option<Rec>) = (None, None, None, None);
	let mut free = 0.0;
	let mut free_at: Option<(f64, JsVal)> = None;
	let (holders, grips, keyed) = (get(aux, "holders"), get(aux, "grips"), get(aux, "keyed"));
	for p in &props {
		if alen(&get(p, "pos")) == 3 {
			continue;
		}
		let pid = get(p, "id");
		let pids = text(&pid);
		let (ph, pg, pk) = (jsv::get(&holders, &pids), jsv::get(&grips, &pids), jsv::get(&keyed, &pids));
		let mut rf: Option<(V3, V3, JsVal)> = None;
		for f in 0..fu {
			let hv = jsv::at(&ph, f);
			let holder = chars.iter().find(|ch| same(&get(ch, "id"), &hv));
			let g = jsv::at(&pg, f);
			if f > 0 && !truthy(&hv) && !truthy(&jsv::at(&ph, f - 1)) && !truthy(&jsv::at(&pk, f)) {
				let d = dist(prop_at(p, f as i64).0, prop_at(p, f as i64 - 1).0);
				free += d;
				if d > 1e-6 && free_at.is_none() {
					free_at = Some((f as f64, pid.clone()));
				}
			}
			if let Some(h) = holder {
				if !truthy(&g) {
					for &jn in &HANDS {
						let d = Rec { v: to_box(joint_at(h, f, jn), p, f as i64), f: n(f as f64), who: get(h, "id"), prop: pid.clone(), note: pid.clone() };
						carry_min = best(carry_min, d.clone(), -1.0);
						carry_max = best(carry_max, d, 1.0);
					}
				}
			}
			if !truthy(&g) {
				continue;
			}
			let Some(c) = chars.iter().find(|ch| same(&get(ch, "id"), &get(&g, "c"))) else { continue };
			let jn = HANDS[(fnum(&g, "hand") as usize).min(1)];
			let hq = q_conj(joint_rot(c, f, jn));
			let (pc, pq) = prop_at(p, f as i64);
			let h = joint_at(c, f, jn);
			let off = q_rotate(hq, [pc[0] - h[0], pc[1] - h[1], pc[2] - h[2]]);
			let axis = q_rotate(hq, q_rotate(pq, [0.0, 0.0, 1.0]));
			let from = get(&g, "from");
			if rf.as_ref().is_none_or(|r| !same(&r.2, &from)) {
				rf = Some((off, axis, from));
			}
			let r = rf.as_ref().unwrap();
			let cid = get(c, "id");
			drift = best(drift, Rec { v: dist(off, r.0), f: n(f as f64), who: cid.clone(), prop: pid.clone(), note: pid.clone() }, 1.0);
			let ra = r.1;
			let cr = [axis[1] * ra[2] - axis[2] * ra[1], axis[2] * ra[0] - axis[0] * ra[2], axis[0] * ra[1] - axis[1] * ra[0]];
			turn = best(turn, Rec { v: asin(min_of(&[1.0, hypot(&cr)])), f: n(f as f64), who: cid, prop: pid.clone(), note: pid.clone() }, 1.0);
		}
	}
	let pad = |rec: &Option<Rec>| -> JsVal {
		match rec {
			None => JsVal::Undef,
			Some(r) => n(PAD * chars.iter().find(|c| same(&get(c, "id"), &r.who)).map(|c| num_or(&get(c, "scale"), 1.0)).unwrap_or(1.0) * MM),
		}
	};
	let (pmax, pmin) = (pad(&carry_max), pad(&carry_min));
	row(&mut rows, "carryGap", "carry: widest wrist gap to the prop", &carry_max, "mm", MM, vec![("short", s("carry gap")), ("worse", n(1.0)), ("spike", n(80.0)), ("normal", pmax)]);
	row(&mut rows, "carryIn", "carry: closest wrist to the prop", &carry_min, "mm", MM, vec![("short", s("hand inside")), ("worse", n(-1.0)), ("spike", n(50.0)), ("normal", pmin)]);
	if props.iter().any(|p| alen(&get(p, "pos")) > 3) {
		let r = Some(Rec { v: free, f: free_at.as_ref().map(|x| n(x.0)).unwrap_or(JsVal::Undef), who: JsVal::Undef, prop: free_at.as_ref().map(|x| x.1.clone()).unwrap_or(JsVal::Undef), note: JsVal::Undef });
		row(&mut rows, "freeTravel", "travel of a prop nothing holds or keys", &r, "mm", MM, vec![("short", s("prop drifts")), ("worse", n(1.0)), ("spike", n(1.0))]);
	}
	row(&mut rows, "gripDrift", "prop in one hand: drift", &drift, "mm", MM, vec![("short", s("grip drift")), ("worse", n(1.0)), ("spike", n(5.0)), ("normal", n(0.0))]);
	row(&mut rows, "gripTurn", "prop in one hand: turn", &turn, "deg", DEG, vec![("short", s("grip turn")), ("worse", n(1.0)), ("spike", n(2.0)), ("normal", n(0.0))]);
	for (nk, k) in items(&get(aux, "keyStarts")).iter().enumerate() {
		let kf = fnum(k, "f");
		let kprop = get(k, "prop");
		for p in &props {
			let pids = text(&get(p, "id"));
			let gk = jsv::at(&jsv::get(&grips, &pids), kf as usize);
			if !truthy(&gk) {
				continue;
			}
			let target = props.iter().find(|t| same(&get(t, "id"), &kprop)).cloned().unwrap_or(JsVal::Undef);
			let (c, q) = prop_at(p, kf as i64);
			let mut d = f64::INFINITY;
			let sz2 = at_n(&get(p, "size"), 2);
			for i in 0..=40 {
				let o = q_rotate(q, [0.0, 0.0, (i as f64 / 40.0 - 0.5) * sz2]);
				d = min_of(&[d, to_box([c[0] + o[0], c[1] + o[1], c[2] + o[2]], &target, kf as i64)]);
			}
			rows.push(obj(vec![("key", s(format!("cut:{pids}>{}#{nk}", text(&kprop)))), ("label", s(format!("cut: {pids} to {} when it starts to move", text(&kprop)))), ("short", s("cut gap")), ("value", n(max_of(&[0.0, d]) * MM)), ("unit", s("mm")), ("frame", n(kf)), ("who", get(&gk, "c")), ("prop", kprop.clone()), ("note", s(if d < 0.0 { format!("inside it by {} mm", to_fixed(-d * MM, 0)) } else { "not touching".to_string() })), ("worse", n(1.0)), ("spike", n(30.0)), ("raw", n(d)), ("normal", n(0.0))]));
		}
	}
	row(&mut rows, "headTurn", "fastest head turn", &head, "deg/frame", DEG, vec![("short", s("head turn")), ("worse", n(1.0)), ("spike", n(12.0))]);
	row(&mut rows, "elbow", "fastest elbow", &elbow, "cm/frame", 100.0, vec![("short", s("elbow")), ("worse", n(1.0)), ("spike", n(20.0)), ("word", s("faster"))]);
	row(&mut rows, "wrist", "fastest wrist", &wrist, "cm/frame", 100.0, vec![("short", s("wrist")), ("worse", n(1.0)), ("spike", n(25.0)), ("word", s("faster"))]);
	let over_s = |pt: V3, sp: &JsVal| {
		let (spos, squat, ssize) = (get(sp, "pos"), get(sp, "quat"), get(sp, "size"));
		let l = q_rotate(q_conj(q4of(&slice_n(&squat, 0, 4))), [pt[0] - at_n(&spos, 0), 0.0, pt[2] - at_n(&spos, 2)]);
		l[0].abs() <= at_n(&ssize, 0) / 2.0 && l[2].abs() <= at_n(&ssize, 2) / 2.0
	};
	for e in items(&get(aux, "releases")) {
		let ep = get(&e, "prop");
		let p = props.iter().find(|q| same(&get(q, "id"), &ep)).cloned().unwrap_or(JsVal::Undef);
		let ef = fnum(&e, "f") as i64;
		let cfun = |f: i64| prop_at(&p, f).0;
		let (a, bb, nn) = (cfun(ef - 2), cfun(ef - 1), cfun(ef));
		let (mut low, mut high, mut off) = (f64::INFINITY, f64::NEG_INFINITY, 0);
		let rolling = jsv::get(&get(aux, "rolling"), &text(&ep));
		let psz1 = at_n(&get(&p, "size"), 1);
		let mut f = ef;
		while (f as f64) < ff {
			if !truthy(&jsv::at(&rolling, f.max(0) as usize)) || f < 0 {
				f += 1;
				continue;
			}
			let pc = cfun(f);
			let under: Vec<&JsVal> = props.iter().filter(|sp| alen(&get(sp, "pos")) == 3 && over_s(pc, sp) && at_n(&get(sp, "pos"), 1) + at_n(&get(sp, "size"), 1) / 2.0 < 0.3).collect();
			if under.is_empty() {
				off += 1;
			}
			let mut tops = vec![0.0];
			tops.extend(under.iter().map(|sp| at_n(&get(sp, "pos"), 1) + at_n(&get(sp, "size"), 1) / 2.0));
			let h = pc[1] - psz1 / 2.0 - max_of(&tops);
			low = min_of(&[low, h]);
			high = max_of(&[high, h]);
			f += 1;
		}
		let epf = get(&e, "f");
		let eps = text(&ep);
		let note = if low.is_finite() { s(format!("rolls {}..{} mm over the surface under it, {off} frames with no static prop under it", to_fixed(low * MM, 0), to_fixed(high * MM, 0))) } else { JsVal::Undef };
		rows.push(obj(vec![("key", s(format!("release:{eps}:speed"))), ("label", s(format!("release of {eps}: speed"))), ("value", n(dist(nn, bb) * 24.0)), ("unit", s("m/s")), ("frame", epf.clone()), ("prop", ep.clone()), ("note", note), ("worse", n(0.0))]));
		rows.push(obj(vec![("key", s(format!("release:{eps}:posJump"))), ("label", s(format!("release of {eps}: position jump"))), ("short", s("release jump")), ("value", n(hypot(&[nn[0] - 2.0 * bb[0] + a[0], nn[1] - 2.0 * bb[1] + a[1], nn[2] - 2.0 * bb[2] + a[2]]) * MM)), ("unit", s("mm")), ("frame", epf.clone()), ("prop", ep.clone()), ("worse", n(1.0)), ("spike", n(10.0))]));
		rows.push(obj(vec![("key", s(format!("release:{eps}:speedJump"))), ("label", s(format!("release of {eps}: speed jump"))), ("short", s("release jump")), ("value", n((dist(nn, bb) - dist(bb, a)).abs() * MM)), ("unit", s("mm/frame")), ("frame", epf.clone()), ("prop", ep.clone()), ("worse", n(1.0)), ("spike", n(10.0))]));
	}
	rows.extend(place_rows_r(aux)?);
	for r in items(&get(aux, "rides")) {
		let (rj, rof, ron, rprop) = (get(&r, "joint"), get(&r, "of"), get(&r, "on"), get(&r, "prop"));
		let on = if truthy(&rj) { format!("{}'s {}", text(&rof), text(&rj)) } else { text(&ron) };
		let began = get(&r, "began");
		let rf = fnum(&r, "f");
		let tag_frame = or(&began, get(&r, "f"));
		let next = get(&r, "next");
		let end = num_or(&next, ff);
		let ph = jsv::get(&holders, &text(&rprop));
		let mut runs_h: Vec<(String, f64, f64)> = Vec::new();
		let mut f = rf;
		while f < end {
			let hv = jsv::at(&ph, f as usize);
			let h = if hv.is_nullish() { "nobody".to_string() } else { text(&hv) };
			match runs_h.last_mut() {
				Some(x) if x.0 == h => x.2 = f,
				_ => runs_h.push((h, f, f)),
			}
			f += 1.0;
		}
		let hidden = get(&r, "hidden");
		let why = if truthy(&hidden) {
			format!("the {} key of {} on that frame is written after it and drives {}", text(&hidden), text(&rprop), text(&rprop))
		} else {
			format!("who held it from that frame to {}: {}", if next.is_nullish() { "the last frame".to_string() } else { format!("its next key at f{}", text(&next)) }, runs_h.iter().map(|x| format!("{} f{}-{}", x.0, ns(x.1), ns(x.2))).collect::<Vec<_>>().join(", "))
		};
		if began.is_nullish() {
			rows.push(obj(vec![("key", s(format!("ride:{}:{}", text(&rprop), ns(rf)))), ("label", s(format!("ride: {} never rode on {on}, the key at f{}", text(&rprop), ns(rf)))), ("short", s("no ride")), ("value", n(end - rf)), ("unit", s("frames")), ("frame", tag_frame.clone()), ("who", rof.clone()), ("prop", rprop.clone()), ("note", s(why.clone())), ("worse", n(1.0))]));
		}
		if !truthy(&get(&r, "at")) || !truthy(&began) || !truthy(&get(&r, "rel")) {
			continue;
		}
		let bg = num(&began);
		let car_at = |f: i64| -> (V3, Q) {
			if truthy(&rj) {
				let ch = chars.iter().find(|c| same(&get(c, "id"), &rof)).cloned().unwrap_or(JsVal::Undef);
				let jn = rig().index(&text(&rj)).unwrap_or(usize::MAX);
				if jn == usize::MAX || f < 0 {
					return ([f64::NAN; 3], [f64::NAN; 4]);
				}
				(joint_at(&ch, f as usize, jn), joint_rot(&ch, f as usize, jn))
			} else {
				prop_at(&props.iter().find(|p| same(&get(p, "id"), &ron)).cloned().unwrap_or(JsVal::Undef), f)
			}
		};
		let pr = props.iter().find(|x| same(&get(x, "id"), &rprop)).cloned().unwrap_or(JsVal::Undef);
		let on_car = |f: i64| -> (V3, Q) {
			let (cc, cq) = car_at(f);
			let (pc, pq) = prop_at(&pr, f);
			(q_rotate(q_conj(cq), [pc[0] - cc[0], pc[1] - cc[1], pc[2] - cc[2]]), q_mul(q_conj(cq), pq))
		};
		let (mut wd, mut wf, mut wt) = (0.0, bg, 0.0);
		let rover = get(&r, "over");
		let lim = min_of(&[bg - 1.0 + max_of(&[1.0, num_or(&rover, 0.0).ceil()]), num_or(&get(&r, "off"), end) - 1.0, ff - 1.0]);
		let mut f = bg;
		while f <= lim {
			let (a, bq) = (on_car(f as i64 - 1), on_car(f as i64));
			let d = dist(a.0, bq.0);
			if d > wd {
				wd = d;
				wf = f;
			}
			wt = max_of(&[wt, 2.0 * acos(min_of(&[1.0, (a.1[0] * bq.1[0] + a.1[1] * bq.1[1] + a.1[2] * bq.1[2] + a.1[3] * bq.1[3]).abs()])) * DEG]);
			f += 1.0;
		}
		if wd > JUMP || wt > RIDE_TURN {
			let rel = get(&get(&r, "rel"), "c");
			let cut = get(&r, "cut");
			rows.push(obj(vec![("key", s(format!("ride:{}:{}", text(&rprop), ns(rf)))), ("label", s(format!("ride: {} moved this far in one frame on {on} going to its at", text(&rprop)))), ("short", s("ride jump")), ("value", n(wd * MM)), ("unit", s("mm")), ("frame", n(wf)), ("who", rof.clone()), ("prop", rprop.clone()), ("note", s(format!("turning up to {} deg a frame; it began {} mm from its at, over {} frame{}{}", to_fixed(wt, 0), ns(round(dist(on_car(bg as i64 - 1).0, [at_n(&rel, 0), at_n(&rel, 1), at_n(&rel, 2)]) * MM)), text(&rover), if same(&rover, &n(1.0)) { "" } else { "s" }, if cut.is_nullish() { String::new() } else { format!(", the gap to its key at f{}", text(&cut)) }))), ("worse", n(1.0)), ("spike", n(10.0))]));
		}
	}
	for st in items(&get(aux, "seats")) {
		let feet_in = get(&st, "feetIn");
		if fnum(&st, "off") > 0.01 || truthy(&feet_in) {
			rows.push(obj(vec![("key", s(format!("seat:{}:{}", text(&get(&st, "who")), text(&get(&st, "f"))))), ("label", s(format!("sit: hips end this far off the top of {}", text(&get(&st, "prop"))))), ("short", s("off seat")), ("value", n(fnum(&st, "off") * MM)), ("unit", s("mm")), ("frame", get(&st, "f")), ("who", get(&st, "who")), ("prop", get(&st, "prop")), ("note", if truthy(&feet_in) { s(format!("{} inside {}", if same(&feet_in, &n(1.0)) { "a foot stands" } else { "both feet stand" }, text(&get(&st, "prop")))) } else { JsVal::Undef }), ("worse", n(1.0))]));
		}
	}
	if truthy(inside) {
		for e in inside_rows_r(clip, aux, &get(inside, "def"), &get(inside, "spec"), &get(inside, "look"))? {
			let who = get(&e, "who");
			let fr = fnum(&e, "frames");
			rows.push(obj(vec![("key", get(&e, "key")), ("label", s(format!("{} inside {}", if truthy(&who) { format!("{}'s body", text(&who)) } else { text(&get(&e, "part")) }, text(&get(&e, "prop"))))), ("short", s("inside")), ("value", get(&e, "value")), ("unit", s("mm")), ("frame", get(&e, "frame")), ("who", if who.is_nullish() { JsVal::Undef } else { who.clone() }), ("prop", get(&e, "prop")), ("note", s(format!("{}deeper than {} mm on {} frame{}, from f{} to f{}", if truthy(&who) { format!("deepest part: {}; ", text(&get(&e, "part"))) } else { String::new() }, num1(fnum(&e, "limit")), ns(fr), if fr == 1.0 { "" } else { "s" }, text(&get(&e, "first")), text(&get(&e, "last"))))), ("worse", n(1.0)), ("inst", get(&e, "inst"))]));
		}
		for e in gap_rows_r(clip, aux, &get(inside, "def"), &get(inside, "spec"))? {
			let part = get(&e, "part");
			let limb = get(&e, "limb");
			let fr = fnum(&e, "frames");
			let v = fnum(&e, "value");
			rows.push(obj(vec![("key", get(&e, "key")), ("label", s(format!("{}'s {} to the drawn {}", text(&get(&e, "who")), text(&limb), text(&get(&e, "prop"))))), ("short", s("off drawn")), ("value", n(v.abs())), ("unit", s("mm")), ("frame", get(&e, "frame")), ("who", get(&e, "who")), ("prop", get(&e, "prop")), ("note", s(format!("{}; past {} mm on {} frame{}, from f{} to f{}", if part.is_nullish() { format!("{} the drawn top under the hips", if v > 0.0 { "floats over" } else { "sinks into" }) } else { format!("nearest part {}{}", text(&part), if same(&limb, &s("seat")) { ", none drawn under the hips" } else { "" }) }, num1(fnum(&e, "limit")), ns(fr), if fr == 1.0 { "" } else { "s" }, text(&get(&e, "first")), text(&get(&e, "last"))))), ("worse", n(1.0))]));
		}
	}
	rows.extend(held_turn_rows_r(clip, aux));
	rows.extend(assist_rows_r(clip, aux));
	rows.extend(load_rows_r(clip, aux));
	rows.extend(lift_rows_r(aux));
	rows.extend(low_rows_r(clip, aux)?);
	rows.extend(palm_rows_r(clip, aux));
	if truthy(&get(inside, "bodies")) {
		let (d, sp, lk) = (get(inside, "def"), get(inside, "spec"), get(inside, "look"));
		rows.extend(body_rows_r(clip, aux, &d, &sp, &lk)?);
	}
	let took_why = |w: &JsVal, sc: f64, prop: &JsVal| -> String {
		let mut parts: Vec<String> = Vec::new();
		if truthy(&get(w, "near")) {
			let point = get(w, "point");
			parts.push(if truthy(&point) && !same(&point, &s("wrist")) { format!("the hold gives no at, so its place is the point of the surface of {} nearest the hand's {}", text(prop), text(&point)) } else { format!("the hold gives no at, so its place is the point nearest the hand {} mm off the surface of {}", ns(round(PAD * sc * MM)), text(prop)) });
		}
		if gt(&get(w, "slow"), 0.005) {
			parts.push(format!("late: a wrist moves at most {} mm a frame in the body frame unless its key says fast, and that held it {} mm short of its place on that frame", ns(round(MAX_STEP * sc * MM)), ns(round(fnum(w, "slow") * MM))));
		}
		if gt(&get(w, "beyond"), 0.005) {
			parts.push(format!("the place was {} mm beyond the arm's reach from the shoulder", ns(round(fnum(w, "beyond") * MM))));
		}
		parts.iter().map(|t| format!("; {t}")).collect()
	};
	let each = |list: &JsVal, value: &mut dyn FnMut(&JsVal) -> f64, least: f64, note_at: &mut dyn FnMut(&JsVal) -> Res<String>, more: &mut dyn FnMut(&JsVal) -> Res<Vec<(&'static str, JsVal)>>| -> Res<JsVal> {
		let ks = by_action(list, value, least)?;
		let mut out = Vec::new();
		for k in items(&ks) {
			let mut f = vec![("a", get(&k, "a")), ("b", get(&k, "b")), ("value", n(fnum(&k, "v") * MM)), ("frame", get(&k, "f")), ("tag", s(format!("action f{}", text(&get(&k, "key"))))), ("note", s(note_at(&k)?))];
			f.extend(more(&k)?);
			out.push(obj(f));
		}
		Ok(arr(out))
	};
	let reach = get(aux, "reach");
	for c in &chars {
		let cid = get(c, "id");
		let cids = text(&cid);
		let sc = num_or(&get(c, "scale"), 1.0);
		let rc = items(&jsv::get(&reach, &cids));
		for i in 0..2usize {
			let list_v: Vec<JsVal> = rc.iter().map(|a| { let e = jsv::at(a, i); if e.is_nullish() { JsVal::Null } else { e } }).collect();
			let list = arr(list_v.clone());
			let took_note = |e: &JsVal| format!("{} hand, the action at f{}{}", SIDE[i], text(&get(e, "key")), took_why(&get(e, "tookWhy"), sc, &get(e, "prop")));
			let mut worst: Option<Rec> = None;
			for (f, e) in list_v.iter().enumerate() {
				if num(&get(e, "took")) > worst.as_ref().map(|w| w.v).unwrap_or(0.01) {
					worst = Some(Rec { v: fnum(e, "took"), f: n(f as f64), who: cid.clone(), prop: get(e, "prop"), note: s(took_note(e)) });
				}
			}
			let inst = each(&list, &mut |e| num_or(&get(e, "took"), 0.0), 0.01, &mut |k| Ok(took_note(&list_v[fnum(k, "f") as usize])), &mut |_| Ok(vec![]))?;
			row(&mut rows, &format!("reach:{cids}:{i}:took"), "hand took hold short of its place; the prop was pulled to the hand", &worst, "mm", MM, vec![("short", s("pulled")), ("worse", n(1.0)), ("spike", n(60.0)), ("inst", inst)]);
			let held_note = |e: &JsVal, f: usize| format!("{} hand; the action at f{} has it hold {}, which {} hold on that frame, so it stays on its place on it, off where the action at f{} puts it", SIDE[i], text(&get(e, "key")), text(&get(e, "prop")), text(&jsv::at(&jsv::get(&holders, &text(&get(e, "prop"))), f)), text(&get(e, "heldKey")));
			let mut kept: Option<Rec> = None;
			for (f, e) in list_v.iter().enumerate() {
				if num(&get(e, "held")) > kept.as_ref().map(|w| w.v).unwrap_or(PAD * sc) {
					kept = Some(Rec { v: fnum(e, "held"), f: n(f as f64), who: cid.clone(), prop: get(e, "prop"), note: s(held_note(e, f)) });
				}
			}
			let inst = each(&list, &mut |e| num_or(&get(e, "held"), 0.0), PAD * sc, &mut |k| { let f = fnum(k, "f") as usize; Ok(held_note(&list_v[f], f)) }, &mut |_| Ok(vec![]))?;
			row(&mut rows, &format!("reach:{cids}:{i}:held"), "hand kept on its place on a prop that more hands hold, off where its own action puts it", &kept, "mm", MM, vec![("short", s("held off")), ("worse", n(1.0)), ("spike", n(60.0)), ("inst", inst)]);
		}
	}
	const LIMB: [&str; 6] = ["L hand", "R hand", "L foot", "R foot", "L elbow", "R elbow"];
	const PART: [&str; 3] = ["hand", "foot", "elbow"];
	for c in &chars {
		let cid = get(c, "id");
		let cids = text(&cid);
		let sc = num_or(&get(c, "scale"), 1.0);
		let rc = items(&jsv::get(&reach, &cids));
		for (i, limb) in LIMB.iter().enumerate() {
			let list_v: Vec<JsVal> = rc.iter().map(|a| { let e = jsv::at(a, i); if e.is_nullish() { JsVal::Null } else { e } }).collect();
			let list = arr(list_v.clone());
			let note_of = |key: &JsVal, nn: f64, f: usize, v: f64| -> Res<String> {
				Ok(format!("{limb}, the action at f{}; over 10 mm off on {} frame{}{}", text(key), ns(nn), if nn == 1.0 { "" } else { "s" }, if v > 0.01 { format!("; {}", reach_why_r(&list_v, f, i, sc)?) } else { String::new() }))
			};
			let mut worst: Option<(f64, usize, JsVal)> = None;
			let mut frames = 0.0;
			for (f, e) in list_v.iter().enumerate() {
				if !truthy(e) {
					continue;
				}
				if fnum(e, "d") > 0.01 {
					frames += 1.0;
				}
				if fnum(e, "d") > worst.as_ref().map(|w| w.0).unwrap_or(0.001) {
					worst = Some((fnum(e, "d"), f, get(e, "key")));
				}
			}
			let worst_rec = match &worst {
				Some((v, f, key)) => Some(Rec { v: *v, f: n(*f as f64), who: cid.clone(), prop: JsVal::Undef, note: s(note_of(key, frames, *f, *v)?) }),
				None => None,
			};
			let inst = each(&list, &mut |e| fnum(e, "d"), 0.001, &mut |k| note_of(&get(k, "key"), fnum(k, "frames"), fnum(k, "f") as usize, fnum(k, "v")), &mut |k| Ok(vec![("settled", settled_by_r(&list_v, k, i, sc)?)]))?;
			if worst_rec.is_some() {
				row(&mut rows, &format!("reach:{cids}:{i}"), &format!("{} off its target", PART[i >> 1]), &worst_rec, "mm", MM, vec![("short", s(format!("{} off", PART[i >> 1]))), ("worse", n(1.0)), ("spike", n(60.0)), ("inst", inst)]);
			}
		}
	}
	if truthy(spec) {
		let rides: Vec<JsVal> = rows.iter().filter(|r| same(&get(r, "short"), &s("ride jump"))).cloned().collect();
		rows.extend(jump_rows(clip, spec, &rides));
	}
	Ok(rows)
}
/// jumpRows(clip, spec, rides).
fn jump_rows(clip: &JsVal, spec: &JsVal, rides: &[JsVal]) -> Vec<JsVal> {
	let (ff, _) = frames_of(clip);
	let cm = |v: f64| to_fixed(v * 100.0, 1);
	let mut out = Vec::new();
	let mut near: Vec<(f64, String)> = Vec::new();
	let mut asked: Vec<(String, Vec<f64>)> = Vec::new();
	let add_asked = |asked: &mut Vec<(String, Vec<f64>)>, id: &str, f: f64| match asked.iter_mut().find(|(k, _)| k == id) {
		Some(e) => {
			if !e.1.contains(&f) {
				e.1.push(f)
			}
		}
		None => asked.push((id.to_string(), vec![f])),
	};
	for r in rides {
		add_asked(&mut asked, &text(&get(r, "prop")), fnum(r, "frame"));
	}
	for (id, acts) in entries(spec) {
		let list = if matches!(acts, JsVal::Arr(_)) { items(&acts) } else { vec![] };
		for a in list {
			let f = num(&jsv::at(&a, 0));
			let o = jsv::at(&a, 2);
			let over = get(&o, "over");
			let ks = if num(&over) > 0.0 { vec![f, f + num(&over)] } else { vec![f] };
			for k in ks {
				for d in [-1.0, 0.0, 1.0] {
					let key = k + d;
					if !near.iter().any(|x| x.0 == key || (x.0.is_nan() && key.is_nan())) {
						near.push((key, format!("{id} f{}", text(&jsv::at(&a, 0)))));
					}
				}
			}
			if same(&over, &n(0.0)) || same(&over, &n(1.0)) {
				add_asked(&mut asked, &id, f);
				add_asked(&mut asked, &id, f + 1.0);
			}
		}
	}
	let near_get = |f: f64| near.iter().find(|x| x.0 == f).map(|x| x.1.clone());
	let mut add = |out: &mut Vec<JsVal>, key: String, tracks: &mut Vec<Track>, min: f64, tagf: &dyn Fn(&JsVal) -> Vec<(&'static str, JsVal)>| {
		let mut told = |t: &Track, f: f64| near_get(f).is_some() && !asked.iter().find(|(k, _)| *k == text(&t.id)).is_some_and(|(_, set)| set.contains(&f));
		let Some(g) = group(tracks, ff as i64, min, &mut told) else { return };
		let mut at: Vec<(f64, f64)> = Vec::new();
		for t in tracks.iter_mut() {
			for jmp in jumps(&mut *t.at, ff as i64, min, 0, ff as i64) {
				if told(t, jmp.f) {
					match at.iter_mut().find(|x| x.0 == jmp.f) {
						Some(x) => x.1 = max_of(&[x.1, jmp.size * 100.0]),
						None => at.push((jmp.f, max_of(&[0.0, jmp.size * 100.0]))),
					}
				}
			}
		}
		let inst: Vec<JsVal> = runs(&at, 1.0).iter().map(|r| obj(vec![("a", n(r.a)), ("b", n(r.b)), ("value", n(r.value)), ("frame", n(r.frame)), ("tag", s(tag(&n(r.a), &n(r.b)))), ("of", near_get(r.frame).map(s).unwrap_or(JsVal::Undef))])).collect();
		let gf = fnum(&g, "f");
		let steps: Vec<String> = items(&get(&g, "steps")).iter().map(|x| cm(num(x))).collect();
		let gframes = fnum(&g, "frames");
		let parts: Vec<String> = items(&get(&g, "parts")).iter().map(text).collect();
		let note = format!("{}; steps into f{}, f{}, f{}: {} cm{}{}", text(&get(&g, "part")), ns(gf - 1.0), ns(gf), ns(gf + 1.0), steps.join(", "), if gframes > 1.0 { format!("; {} frames with one, f{}-f{}", ns(gframes), text(&get(&g, "first")), text(&get(&g, "last"))) } else { String::new() }, if parts.len() > 1 { format!(", props {}{}", parts.iter().take(4).cloned().collect::<Vec<_>>().join(", "), if parts.len() > 4 { format!(" and {} more", parts.len() - 4) } else { String::new() }) } else { String::new() });
		let mut f = vec![("key", s(key)), ("label", s("jump between two frames")), ("short", s("jump")), ("value", n(fnum(&g, "size") * 100.0)), ("unit", s("cm")), ("frame", n(gf))];
		f.extend(tagf(&g));
		f.push(("worse", n(1.0)));
		f.push(("spike", n(min * 100.0)));
		f.push(("inst", arr(inst)));
		f.push(("note", s(note)));
		out.push(obj(f));
	};
	for c in items(&get(clip, "characters")) {
		let cid = get(&c, "id");
		let pos = get(&c, "pos");
		let mut tracks = vec![Track { part: s("Hips"), id: cid.clone(), at: Box::new(move |f: i64| v3of(&slice_n(&pos, f * 51, f * 51 + 3))), runs: None }];
		let who = cid.clone();
		add(&mut out, format!("jump:{}", text(&cid)), &mut tracks, JUMP * num_or(&get(&c, "scale"), 1.0), &move |_| vec![("who", who.clone())]);
	}
	let mut tracks: Vec<Track> = items(&get(clip, "props")).into_iter().filter(|p| alen(&get(p, "pos")) > 3).map(|p| {
		let pos = get(&p, "pos");
		Track { part: get(&p, "id"), id: get(&p, "id"), at: Box::new(move |f: i64| v3of(&slice_n(&pos, f * 3, f * 3 + 3))), runs: None }
	}).collect();
	add(&mut out, "jump:props".to_string(), &mut tracks, JUMP, &|g| vec![("prop", get(g, "part"))]);
	out
}
fn badness_r(r: &JsVal) -> f64 {
	let w = fnum(r, "worse");
	if w > 0.0 {
		fnum(r, "value")
	} else if w < 0.0 {
		max_of(&[0.0, -fnum(r, "value")])
	} else {
		0.0
	}
}
/// isSpike(row).
pub fn is_spike_r(r: &JsVal) -> bool {
	!get(r, "spike").is_nullish() && !get(r, "frame").is_nullish() && badness_r(r) > fnum(r, "spike")
}
/// rowId(r).
pub fn row_id_r(r: &JsVal) -> String {
	let o = |k: &str| { let v = get(r, k); if v.is_nullish() { String::new() } else { text(&v) } };
	format!("{}|{}|{}", text(&get(r, "key")), o("who"), o("prop"))
}
/// checkValue(key, c) on Rust values: None where checks.js has no such number.
pub fn check_value_r(key: &str, c: &JsVal) -> Option<f64> {
	if key.starts_with("cut:") {
		if let Some(h) = key.rfind('#') {
			let tail = &key[h + 1..];
			if !tail.is_empty() && tail.chars().all(|ch| ch.is_ascii_digit()) && !key[4..h].contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
				return None;
			}
		}
	}
	if let Some(rest) = key.strip_prefix("release:") {
		for kind in ["speed", "posJump", "speedJump"] {
			if let Some(prop) = rest.strip_suffix(&format!(":{kind}")) {
				if !prop.is_empty() && !prop.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
					let e = items(&get(c, "releases")).into_iter().find(|r| same(&get(r, "prop"), &s(prop)))?;
					let v = if kind == "speed" { fnum(&e, "speed") * 24.0 } else { fnum(&e, kind) * MM };
					return Some(v);
				}
			}
		}
	}
	let opt = |k: &str, scale: f64| { let v = get(c, k); if v.is_nullish() { None } else { Some(num(&v) * scale) } };
	match key {
		"slide" => Some(fnum(c, "slide") * MM),
		"slideStep" => Some(fnum(c, "slideStep") * MM),
		"footLow" => Some(fnum(c, "footLow") * MM),
		"jointLow" => Some(fnum(c, "jointLow") * MM),
		"carryGap" => opt("carryMax", MM),
		"carryIn" => opt("carryMin", MM),
		"freeTravel" => Some(fnum(c, "freeTravel") * MM),
		"gripDrift" => opt("gripDrift", MM),
		"gripTurn" => opt("gripTurn", DEG),
		"headTurn" => { let v = get(c, "headTurn"); if v == JsVal::Undef { None } else { Some(num(&v)) } }
		"elbow" => Some(fnum(c, "elbow") * 100.0),
		"wrist" => Some(fnum(c, "wrist") * 100.0),
		_ => None,
	}
}
const MOVING: [&str; 3] = ["walk", "run", "push"];
const BODY_T: [&str; 10] = ["idle", "walk", "run", "push", "turn", "sit", "stand", "kneel", "lie", "launch"];
fn m2(v: &JsVal) -> Res<String> {
	tf(v, 2)
}
fn m2n(v: f64) -> String {
	to_fixed(v, 2)
}
/// toldText(w): how a written count or stepFrames of a walk differs from what it walked.
fn told_text(w: &JsVal) -> Res<String> {
	let steps = get(w, "steps");
	let (a, nn) = (jsv::at(&steps, 0), jsv::at(&steps, 1));
	let turned = items(&get(w, "turns")).iter().fold(0.0, |k, t| k + fnum(t, "frames"));
	let verb = get(w, "verb");
	let g = or(&get(w, "gait"), verb.clone());
	let asw = get(w, "as");
	let mut because_l: Vec<String> = Vec::new();
	if truthy(&get(&asw, "facing")) {
		because_l.push("it has facing".into());
	}
	if !get(&asw, "under").is_nullish() {
		because_l.push(format!("it goes {} m, under 0.5 m times its body's scale, {} m", m2(&get(w, "distance"))?, m2(&get(&asw, "under"))?));
	}
	let because = because_l.join(" and ");
	let as_ = if same(&g, &verb) { String::new() } else { format!(" (this {} steps as a {}{})", text(&verb), text(&g), if because.is_empty() { String::new() } else { format!(": {because}") }) };
	let lg = |k: &JsVal, l: &JsVal, why: &str| -> Res<String> { Ok(format!("longer than the longest step of a {} that way{why}, {} m", text(k), m2(l)?)) };
	let fu = |k: &JsVal, r: &JsVal| -> Res<String> { Ok(format!("further than a {} at a steady pace of its longest steps that way puts one, {} m", text(k), m2(r)?)) };
	let longer = lg(&g, &get(w, "longest"), &as_)?;
	let further = fu(&g, &get(w, "reach"))?;
	let sp = get(w, "split");
	let sp_why = if truthy(&sp) { if truthy(&get(&sp, "turn")) { String::new() } else if same(&get(&sp, "gait"), &g) { as_.clone() } else { String::new() } } else { String::new() };
	let mut why_l: Vec<String> = Vec::new();
	if fnum(w, "step") > fnum(w, "longest") + 1e-6 {
		why_l.push(longer);
	}
	if !get(w, "far").is_nullish() {
		why_l.push(format!("and put a foot up to {} m from the hips as it lands or lifts, {further}", m2(&get(w, "far"))?));
	}
	let why = why_l.join(", ");
	let mut parts: Vec<String> = Vec::new();
	if !same(&nn, &a) {
		let an = num(&a);
		let body = if an < 2.0 {
			format!("a {} of {} m takes 2 plants at least (the last brings the feet together), steps no longer than the longest of a {} that way{as_}, {} m", text(&verb), m2(&get(w, "distance"))?, text(&g), m2(&get(w, "longest"))?)
		} else {
			let pace = get(w, "pace");
			format!("{} plants over {} m make {} step{} of up to {} m{} (the last plant brings the feet {}), {why}", text(&a), m2(&get(w, "distance"))?, ns(an - 1.0), if an == 2.0 { "" } else { "s" }, m2(&get(w, "step"))?, if truthy(&pace) { format!(" at the pace {}", text(&pace)) } else { String::new() }, if truthy(&get(w, "end")) { "to their end spots" } else { "together" })
		};
		parts.push(format!("steps {} asked: {body}, so it took {} plants", text(&a), text(&nn)));
	}
	if truthy(&sp) {
		let mut inner: Vec<String> = Vec::new();
		if truthy(&get(&sp, "long")) {
			inner.push(format!("{}{}", lg(&get(&sp, "gait"), &get(&sp, "longest"), &sp_why)?, if get(&sp, "was").is_nullish() { String::new() } else { format!(", and than a step there without its end spots, {} m", m2(&get(&sp, "was"))?) }));
		}
		if truthy(&get(&sp, "wide")) {
			inner.push(format!("{}{}", fu(&get(&sp, "gait"), &get(&sp, "reach"))?, if get(&sp, "own").is_nullish() { String::new() } else { format!(", and than that foot lands without its end spot, {} m", m2(&get(&sp, "own"))?) }));
		}
		parts.push(format!("its end spots, which the count is not fitted to, make a step of up to {} m onto them and put a foot {} m from the hips as it lands: {}{}", m2(&get(&sp, "step"))?, m2(&get(&sp, "far"))?, inner.join(", and "), if truthy(&get(&sp, "turn")) { " (it steps onto them as a walk, in its turn on the spot at the end)" } else { "" }));
	}
	let sf = get(w, "stepFrames");
	let (s0, s1) = (jsv::at(&sf, 0), jsv::at(&sf, 1));
	if !s0.is_nullish() && num(&s1) < num(&s0) - 0.05 {
		parts.push(format!("stepFrames {} asked: {} plants at {} frames need {} frames to land, the action has {} (up to the next body action, less 3 to stand still){}, so each step took {}", text(&s0), text(&nn), text(&s0), ns(round(fnum(w, "need"))), ns(round(fnum(w, "room"))), if turned != 0.0 && !turned.is_nan() { format!(" and turns on the spot in {} of them, leaving {}", ns(turned), ns(round(fnum(w, "stepsRoom")))) } else { String::new() }, tf(&s1, 1)?));
	}
	for t in items(&get(w, "turns")) {
		parts.push(format!("it turned on the spot {} ({} plants in {} frames) besides its {} plants", text(&get(&t, "when")), text(&get(&t, "plants")), text(&get(&t, "frames")), text(&nn)));
	}
	Ok(parts.iter().filter(|p| !p.is_empty()).map(|t| format!("the {} at f{}: {t}", text(&verb), text(&get(w, "f")))).collect::<Vec<_>>().join("; "))
}
/// travel(clip, aux, spec).
pub fn travel_r(clip: &JsVal, aux: &JsVal, spec: &JsVal) -> Res<Vec<JsVal>> {
	let (ff, _) = frames_of(clip);
	let fps = num_or(&get(clip, "fps"), 24.0);
	let paths: Vec<JsVal> = items(&get(clip, "props")).iter().filter(|p| alen(&get(p, "pos")) > 3).map(|p| get(p, "id")).collect();
	let mut out = Vec::new();
	for c in items(&get(clip, "characters")) {
		let cid = get(&c, "id");
		let cids = text(&cid);
		let all = get(spec, &cids);
		let mut body: Vec<JsVal> = if matches!(all, JsVal::Arr(_)) { items(&all).into_iter().filter(|x| matches!(x, JsVal::Arr(_)) && BODY_T.iter().any(|v| same(&jsv::at(x, 1), &s(*v)))).collect() } else { vec![] };
		sort_by(&mut body, |x, y| num(&jsv::at(x, 0)) - num(&jsv::at(y, 0)));
		let mut seen = 0.0;
		let pos = get(&c, "pos");
		let cc = jsv::get(&get(aux, "contacts"), &cids);
		let moving_v = |x: Option<&JsVal>| x.is_some_and(|x| MOVING.iter().any(|v| same(&jsv::at(x, 1), &s(*v))));
		let mut i = 0usize;
		while i < body.len() {
			if !moving_v(body.get(i)) {
				i += 1;
				continue;
			}
			let a = num(&jsv::at(&body[i], 0));
			let mut verbs: Vec<String> = Vec::new();
			while moving_v(body.get(i + 1)) {
				let v = text(&jsv::at(&body[i], 1));
				if !verbs.contains(&v) {
					verbs.push(v);
				}
				i += 1;
			}
			let v = text(&jsv::at(&body[i], 1));
			if !verbs.contains(&v) {
				verbs.push(v);
			}
			let b = min_of(&[ff - 1.0, body.get(i + 1).map(|x| jsv::at(x, 0)).filter(|x| !x.is_nullish()).map(|x| num(&x)).unwrap_or(ff - 1.0)]);
			let (mut distance, mut moving, mut steps) = (0.0, 0.0, 0.0);
			let mut f = a + 1.0;
			while f <= b {
				let p = f as usize * 51;
				let q = (f as usize - 1) * 51;
				let d = hypot(&[at_n(&pos, p) - at_n(&pos, q), at_n(&pos, p + 2) - at_n(&pos, q + 2)]);
				if d * fps > 0.05 {
					distance += d;
					moving += 1.0;
				}
				for side in 0..2 {
					if truthy(&jsv::at(&jsv::at(&cc, f as usize), side)) && !truthy(&jsv::at(&jsv::at(&cc, f as usize - 1), side)) {
						steps += 1.0;
					}
				}
				f += 1.0;
			}
			let seconds = moving / fps;
			let mut told: Vec<String> = Vec::new();
			for w in items(&get(aux, "walks")).iter().filter(|w| same(&get(w, "who"), &cid) && fnum(w, "f") >= a && fnum(w, "f") <= b) {
				told.push(told_text(w)?);
			}
			told.extend(fast_walks_r(&c, &body, a, b, ff, fps, &mut seen, &paths));
			told.extend(raised_told_r(&c, &get(aux, "raised"), a, b)?);
			let mut fields = vec![("who", cid.clone()), ("a", n(a)), ("b", n(b)), ("verb", s(verbs.join("+"))), ("distance", n(distance)), ("seconds", n(seconds)), ("speed", n(if seconds != 0.0 { distance / seconds } else { 0.0 })), ("steps", n(steps)), ("cadence", if steps >= 2.0 && seconds != 0.0 { n(steps / seconds * 60.0) } else { JsVal::Null })];
			fields.extend(tops_of_r(&c, &get(aux, "raised"), a, b));
			fields.push(("told", strs(&told)));
			out.push(obj(fields));
			i += 1;
		}
	}
	Ok(out)
}

/// `measure(clip, aux, { stretch = 0, inside = null, spec = null } = {})`.
pub fn measure(clip: &JsVal, aux: &mut JsVal, arg2: &JsVal) -> Res<JsVal> {
	let stretch = num_or(&get(arg2, "stretch"), 0.0);
	let stretch = if get(arg2, "stretch") == JsVal::Undef { 0.0 } else { stretch };
	let inside = or(&get(arg2, "inside"), JsVal::Null);
	let spec = or(&get(arg2, "spec"), JsVal::Null);
	Ok(arr(measure_r(clip, aux, stretch, &inside, &spec)?))
}

/// `checkValue(key, c)`.
pub fn check_value(key: &JsVal, c: &JsVal) -> Res<JsVal> {
	Ok(check_value_r(&text(key), c).map(n).unwrap_or(JsVal::Undef))
}

/// `travel(clip, aux, spec)`.
pub fn travel(clip: &JsVal, aux: &JsVal, spec: &JsVal) -> Res<JsVal> {
	Ok(arr(travel_r(clip, aux, spec)?))
}

/// `badness(row)`.
pub fn badness(row: &JsVal) -> Res<JsVal> {
	Ok(n(badness_r(row)))
}

/// `isSpike(row)`.
pub fn is_spike(row: &JsVal) -> Res<JsVal> {
	Ok(b(is_spike_r(row)))
}

/// `rowId(r)`.
pub fn row_id(r: &JsVal) -> Res<JsVal> {
	Ok(s(row_id_r(r)))
}

/// `inARow(rows, before)`.
pub fn in_a_row(rows: &JsVal, before: &JsVal) -> Res<JsVal> {
	let mut o = obj(vec![]);
	for r in items(rows) {
		if !get(&r, "spike").is_nullish() && badness_r(&r) > fnum(&r, "spike") {
			let id = row_id_r(&r);
			let v = num_or(&get(before, &id), 0.0) + 1.0;
			jsv::set(&mut o, &id, n(v));
		}
	}
	Ok(o)
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("measure", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let mut aux: JsVal = call.arg(1);
			let arg2: JsVal = call.arg(2);
			let result_ = measure(&clip, &mut aux, &arg2);
			call.put(1, &aux);
			call.done(result_)
		}),
		("checkValue", |call: &mut Call| {
			let key: JsVal = call.arg(0);
			let c: JsVal = call.arg(1);
			let result_ = check_value(&key, &c);
			call.done(result_)
		}),
		("travel", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let spec: JsVal = call.arg(2);
			let result_ = travel(&clip, &aux, &spec);
			call.done(result_)
		}),
		("badness", |call: &mut Call| {
			let row: JsVal = call.arg(0);
			let result_ = badness(&row);
			call.done(result_)
		}),
		("isSpike", |call: &mut Call| {
			let row: JsVal = call.arg(0);
			let result_ = is_spike(&row);
			call.done(result_)
		}),
		("rowId", |call: &mut Call| {
			let r: JsVal = call.arg(0);
			let result_ = row_id(&r);
			call.done(result_)
		}),
		("inARow", |call: &mut Call| {
			let rows: JsVal = call.arg(0);
			let before: JsVal = call.arg(1);
			let result_ = in_a_row(&rows, &before);
			call.done(result_)
		}),
		("airLines", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let flights = items(&get(&aux, "flights"));
			call.done(Ok(strs(&cc_motion::m::air_told::air_lines_t(&clip, &flights))))
		}),
		("bodyText", |call: &mut Call| {
			let look: JsVal = call.arg(0);
			call.done(crate::pi::bodies::body_text(&look))
		}),
	]
}
