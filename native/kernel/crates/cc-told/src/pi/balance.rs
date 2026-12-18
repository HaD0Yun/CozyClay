//! src/lowvis/pi/balance.mjs (195 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_balance
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Exported values of the JS (constants and tables the port defines here): BALANCE, BALANCE_TEXT.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::{runs as runs_of_frames};
use cc_motion::js::FromJs;
use cc_motion::m::parts::part_boxes_js;
use cc_motion::m::size::build_body_sized_with;
use cc_motion::m::spec_layers::jsv::Fns;
use cc_motion::math::{atan2, q_conj, q_rotate, Q};
use cc_motion::rig::{j, rig};
use cc_motion::state::Char;

fn bmm(v: f64) -> String {
	ns(round(v * 1000.0))
}
/// What the at rest lines count as rest and as a support and whose sides they name, said once in a session.
pub fn balance_text() -> String {
	let bb = BALANCE;
	format!("at rest lines (said once): a body is at rest on a frame that lies in {} frames in a row over which the places of its centre of mass lie within {} mm times its scale of one another, and on each of which its ankles move at most {} mm times its scale to each neighbouring frame, with no tilt, no step, turn or change of posture of its body layer on that frame or a neighbouring one, and no hand, foot or elbow in a blend that ends on a target that lies within {} mm times the scale of the floor or of a prop that does not move and is not a place on its own body, or that is on a prop that moves or on another body, nor within the over frames (12 when not given) of the action that takes it away from such a target. The side a line names is a side of its pelvis (in a lie, feet and head for front and back). The masses are the shares of an adult human body's segments at the body's scale, where they are on that frame (how fast they move is not counted); what it holds or carries is not weighed unless it has a mass. Supports: a foot the engine holds planted, or whose sole is within {} mm times the scale of the floor or of a prop that does not move (the sole: from {} mm behind the ankle to the toe tip, {} mm wide, times the scale; the part of it that is down); until the next step, turn or change of posture of its body layer, in a sit the hips and thighs and in a lie the whole body (on a prop: the part over it), and in a kneel a knee within {} mm times the scale of the floor or of a prop that does not move; a hand or an elbow within {} mm of its target, where the target lies within {} mm times the scale of the floor or of such a prop and is not a place on its own body. Not told: a frame where a hand, an elbow or a foot is on its target on a prop that moves or on another body, a foot that is not planted is on a prop that moves, or the body sits or lies on a prop that moves (supports the engine cannot vouch for), or where no support is counted.", ns(bb.frames), bmm(bb.outside), bmm(bb.still), bmm(bb.near), bmm(bb.on), bmm(bb.heel), bmm(bb.foot), bmm(bb.near), bmm(bb.on), bmm(bb.near))
}
const SIDE: [&str; 2] = ["L", "R"];
const MMB: f64 = 1000.0;
const SAME: f64 = 1e-9;
const POSE_SLOT: [&[&str]; 6] = [&["L", "hands"], &["R", "hands"], &["footL"], &["footR"], &["elbowL"], &["elbowR"]];
const LIMB_B: [Option<(&str, usize)>; 6] = [Some(("L hand", j::LEFT_HAND)), Some(("R hand", j::RIGHT_HAND)), None, None, Some(("L elbow", j::LEFT_FORE_ARM)), Some(("R elbow", j::RIGHT_FORE_ARM))];
const POSTURE: [&str; 3] = ["sit", "kneel", "lie"];
const BODY_V: [&str; 9] = ["idle", "walk", "run", "push", "turn", "sit", "stand", "kneel", "lie"];
const HANDS_V: [&str; 3] = ["carry", "hold", "place"];
fn tip_off(name: &str) -> V3 {
	let r = rig();
	let t = r.tip(name);
	let jn = r.index(name).unwrap();
	[t[0] - r.rest[jn][0], t[1] - r.rest[jn][1], t[2] - r.rest[jn][2]]
}
/// A place of SEGMENTS: a joint, the middle of two, or a joint and an offset in its rest frame.
#[derive(Clone, Copy)]
enum Pl {
	J(usize),
	Mid(usize, usize),
	Off(usize, V3),
}
fn segments() -> Vec<(f64, Pl, Pl, f64)> {
	let mut v = vec![(0.081, Pl::J(j::HEAD), Pl::Off(j::HEAD, tip_off("Head")), 0.5), (0.216, Pl::J(j::SPINE2), Pl::J(j::NECK), 0.5), (0.139, Pl::J(j::SPINE), Pl::J(j::SPINE2), 0.5), (0.142, Pl::J(j::HIPS), Pl::Mid(j::LEFT_UP_LEG, j::RIGHT_UP_LEG), 0.5)];
	for side in ["Left", "Right"] {
		let ix = |n: &str| rig().index(&format!("{side}{n}")).unwrap();
		v.push((0.028, Pl::J(ix("Arm")), Pl::J(ix("ForeArm")), 0.436));
		v.push((0.016, Pl::J(ix("ForeArm")), Pl::J(ix("Hand")), 0.43));
		v.push((0.006, Pl::J(ix("Hand")), Pl::Off(ix("Hand"), tip_off(&format!("{side}Hand"))), 0.4));
		v.push((0.1, Pl::J(ix("UpLeg")), Pl::J(ix("Leg")), 0.433));
		v.push((0.0465, Pl::J(ix("Leg")), Pl::J(ix("Foot")), 0.433));
		v.push((0.0145, Pl::J(ix("Foot")), Pl::Off(ix("Foot"), tip_off(&format!("{side}Foot"))), 0.5));
	}
	v
}
fn soles() -> [Vec<V3>; 2] {
	let ah = rig().ankle_height;
	["Left", "Right"].map(|side| {
		let mut out = Vec::new();
		for o in [tip_off(&format!("{side}Foot")), [0.0, -ah, -BALANCE.heel]] {
			for x in [1.0, -1.0] {
				out.push([o[0] + x * BALANCE.foot / 2.0, o[1], o[2]]);
			}
		}
		out
	})
}
/// outsideHull(p, pts): (how far p lies outside, the nearest hull point).
fn outside_hull(p: [f64; 2], pts: &[[f64; 2]]) -> (f64, [f64; 2]) {
	let cr = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
	let mut sorted = pts.to_vec();
	sort_by(&mut sorted, |a, b| {
		let d = a[0] - b[0];
		if d != 0.0 && !d.is_nan() {
			d
		} else {
			a[1] - b[1]
		}
	});
	let half = |list: &[[f64; 2]]| {
		let mut h: Vec<[f64; 2]> = Vec::new();
		for q in list {
			while h.len() > 1 && cr(h[h.len() - 2], h[h.len() - 1], *q) <= 1e-12 {
				h.pop();
			}
			h.push(*q);
		}
		h.pop();
		h
	};
	let hull: Vec<[f64; 2]> = if sorted.len() < 3 {
		sorted.clone()
	} else {
		let mut rev = sorted.clone();
		rev.reverse();
		let mut a = half(&sorted);
		a.extend(half(&rev));
		a
	};
	let seg = |a: [f64; 2], b: [f64; 2]| {
		let d = [b[0] - a[0], b[1] - a[1]];
		let l = pow(d[0], 2.0) + pow(d[1], 2.0);
		let t = if l != 0.0 && !l.is_nan() { max_of(&[0.0, min_of(&[1.0, ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l])]) } else { 0.0 };
		[a[0] + d[0] * t, a[1] + d[1] * t]
	};
	let hl = hull.len();
	if hl > 2 && (0..hl).all(|i| cr(hull[i], hull[(i + 1) % hl], p) >= 0.0) {
		return (0.0, p);
	}
	let mut best = (f64::INFINITY, [f64::NAN; 2]);
	for i in 0..hl {
		let q = seg(hull[i], hull[(i + 1) % hl]);
		let d = hypot(&[p[0] - q[0], p[1] - q[1]]);
		if d < best.0 {
			best = (d, q);
		}
	}
	best
}
fn way(fwd: f64, left: f64, ends: [&str; 2]) -> String {
	let a = atan2(left, fwd) * 180.0 / std::f64::consts::PI;
	let side = if a > 0.0 { "left" } else { "right" };
	let m = a.abs();
	let end = if m < 90.0 { ends[0] } else { ends[1] };
	let both = if ends[0] == "front" { format!("{end} {side}") } else { format!("{end} and {side}") };
	if m <= 22.5 {
		ends[0].to_string()
	} else if m >= 157.5 {
		ends[1].to_string()
	} else if m < 67.5 || m > 112.5 {
		both
	} else {
		side.to_string()
	}
}
fn span_tags(list: &[f64]) -> Vec<String> {
	let mut out: Vec<(f64, f64)> = Vec::new();
	for &f in list {
		match out.last_mut() {
			Some(r) if r.1 == f - 1.0 => r.1 = f,
			_ => out.push((f, f)),
		}
	}
	out.iter().map(|(a, b)| if a == b { format!("f{}", ns(*a)) } else { format!("f{}-{}", ns(*a), ns(*b)) }).collect()
}
fn verb_is(a: &JsVal, list: &[&str]) -> bool {
	list.iter().any(|v| same(&jsv::at(a, 1), &JsVal::Str(v.to_string())))
}
/// balanceRows(clip, aux, spec, scene).
pub fn balance_rows_r(clip: &JsVal, aux: &JsVal, spec: &JsVal, scene: &JsVal) -> Res<Vec<JsVal>> {
	let mut layer_props: Vec<(String, JsVal)> = Vec::new();
	for p in items(&get(scene, "props")) {
		let turn = num_or(&get(&p, "turn"), 0.0) * std::f64::consts::PI / 180.0;
		let v = obj(vec![("id", get(&p, "id")), ("size", get(&p, "size")), ("parts", part_boxes_js(&get(&p, "parts"))?), ("c", arr(items(&get(&p, "at")))), ("turn", n(turn))]);
		let id = text(&get(&p, "id"));
		match layer_props.iter_mut().find(|(k, _)| *k == id) {
			Some(e) => e.1 = v,
			None => layer_props.push((id, v)),
		}
	}
	let layer_props = JsVal::object(layer_props);
	let (ff, fu) = frames_of(clip);
	let props = items(&get(clip, "props"));
	let statics: Vec<JsVal> = props.iter().filter(|p| alen(&get(p, "pos")) == 3).cloned().collect();
	let movers: Vec<JsVal> = props.iter().filter(|p| alen(&get(p, "pos")) > 3).cloned().collect();
	let moving: Vec<JsVal> = movers.iter().map(|p| get(p, "id")).collect();
	let chars = items(&get(clip, "characters"));
	let char_ids: Vec<JsVal> = chars.iter().map(|c| get(c, "id")).collect();
	let local = |p: &JsVal, pt: V3, f: usize| -> V3 {
		let (pp, pq) = (get(p, "pos"), get(p, "quat"));
		let i = if alen(&pp) == 3 { 0 } else { f };
		let q: Q = [at_n(&pq, i * 4), at_n(&pq, i * 4 + 1), at_n(&pq, i * 4 + 2), at_n(&pq, i * 4 + 3)];
		q_rotate(q_conj(q), [0, 1, 2].map(|k| pt[k] - at_n(&pp, i * 3 + k)))
	};
	let to_box = |p: &JsVal, pt: V3, f: usize| {
		let size = get(p, "size");
		let l: V3 = { let lc = local(p, pt, f); [0, 1, 2].map(|k| lc[k].abs() - at_n(&size, k) / 2.0) };
		hypot(&l.map(|v| max_of(&[v, 0.0]))) + min_of(&[0.0, max_of(&l)])
	};
	let over_top = |p: &JsVal, pt: V3| {
		let l = local(p, pt, 0);
		let size = get(p, "size");
		l[0].abs() <= at_n(&size, 0) / 2.0 && l[2].abs() <= at_n(&size, 2) / 2.0
	};
	// surface(pt, tol, list = statics, f = 0)
	let surface = |pt: V3, tol: f64, list: Option<&[JsVal]>, f: usize| -> JsVal {
		match list {
			None => {
				if pt[1] <= tol {
					return s("the floor");
				}
				statics.iter().find(|p| to_box(p, pt, f) <= tol).map(|p| get(p, "id")).map(|x| if x.is_nullish() { JsVal::Null } else { x }).unwrap_or(JsVal::Null)
			}
			Some(l) => l.iter().find(|p| to_box(p, pt, f) <= tol).map(|p| get(p, "id")).map(|x| if x.is_nullish() { JsVal::Null } else { x }).unwrap_or(JsVal::Null),
		}
	};
	let segs = segments();
	let sl = soles();
	let mut rows = Vec::new();
	let reach_all = get(aux, "reach");
	for c in &chars {
		let sc = num_or(&get(c, "scale"), 1.0);
		let cid = get(c, "id");
		let cids = text(&cid);
		let at = |f: usize, jn: usize| joint_at(c, f, jn);
		let rot = |f: usize, jn: usize| joint_rot(c, f, jn);
		let place = |f: usize, x: Pl| -> V3 {
			match x {
				Pl::J(a) => at(f, a),
				Pl::Mid(a, b) => {
					let (p, q) = (at(f, a), at(f, b));
					[0, 1, 2].map(|k| (p[k] + q[k]) / 2.0)
				}
				Pl::Off(a, o) => {
					let r = q_rotate(rot(f, a), o);
					let p = at(f, a);
					[0, 1, 2].map(|k| p[k] + r[k] * sc)
				}
			}
		};
		let com0 = |f: usize| {
			let mut m = [0.0; 3];
			for (w, a, b, t) in &segs {
				let (p, q) = (place(f, *a), place(f, *b));
				m = [0, 1, 2].map(|k| m[k] + w * (p[k] + (q[k] - p[k]) * t));
			}
			m
		};
		let sole = |f: usize, side: usize| -> Vec<V3> {
			let jn = if side == 0 { j::LEFT_FOOT } else { j::RIGHT_FOOT };
			let mut pts: Vec<V3> = sl[side].iter().map(|o| {
				let d = q_rotate(rot(f, jn), *o);
				let p = at(f, jn);
				[0, 1, 2].map(|k| p[k] + d[k] * sc)
			}).collect();
			sort_by(&mut pts, |a, b| a[1] - b[1]);
			let low = pts[0][1];
			pts.into_iter().filter(|p| p[1] <= low + 0.02 * sc).collect()
		};
		let all = get(spec, &cids);
		let mut acts: Vec<JsVal> = if matches!(all, JsVal::Arr(_)) { items(&all).into_iter().filter(|a| matches!(a, JsVal::Arr(_)) && is_int(&jsv::at(a, 0))).collect() } else { vec![] };
		sort_by(&mut acts, |a, b| num(&jsv::at(a, 0)) - num(&jsv::at(b, 0)));
		let tilts: Vec<JsVal> = acts.iter().filter(|a| same(&jsv::at(a, 1), &s("pose")) && (get(&jsv::at(a, 2), "tilt") != JsVal::Undef || get(&jsv::at(a, 2), "shift") != JsVal::Undef)).cloned().collect();
		let spread_items = |v: &JsVal| -> Vec<JsVal> {
			match v {
				JsVal::Str(t) => t.chars().map(|ch| s(ch.to_string())).collect(),
				_ => items(v),
			}
		};
		let tilted = |f: usize| -> bool {
			let fl = f as f64;
			let Some(i) = tilts.iter().rposition(|a| num(&jsv::at(a, 0)) <= fl) else { return false };
			let k2 = jsv::at(&tilts[i], 2);
			let t = {
				let own = get(&k2, "tilt");
				if !own.is_nullish() {
					own
				} else {
					let before = tilts[..i].iter().rev().find(|a| get(&jsv::at(a, 2), "tilt") != JsVal::Undef).map(|a| get(&jsv::at(a, 2), "tilt")).unwrap_or(JsVal::Undef);
					if before.is_nullish() { arr(vec![]) } else { before }
				}
			};
			let mut vals = vec![jsv::get(&t, "0"), jsv::get(&t, "1")];
			vals.extend(spread_items(&or(&get(&k2, "shift"), arr(vec![]))));
			vals.iter().any(|v| {
				let x = num(&or(v, n(0.0)));
				x != 0.0 && !x.is_nan()
			}) || fl < num(&jsv::at(&tilts[i], 0)) + num_or(&get(&k2, "over"), 12.0)
		};
		let mut fns = Fns::new().with("ground", Box::new(|_: &[JsVal]| n(0.0)));
		let mut layer_acts = items(&or(&get(spec, &cids), arr(vec![])));
		sort_by(&mut layer_acts, |a, b| num(&jsv::get(a, "0")) - num(&jsv::get(b, "0")));
		let scene_char = items(&get(scene, "characters")).into_iter().find(|x| same(&get(x, "id"), &cid)).unwrap_or(JsVal::Undef);
		let ctx = obj(vec![("props", layer_props.clone()), ("ground", JsVal::Fn("ground".into(), None))]);
		let layer = build_body_sized_with(&Char::from_js(&scene_char), &arr(layer_acts), ff, &ctx, &mut fns, sc)?;
		let sig: Vec<Vec<f64>> = items(&layer).iter().map(|bb| {
			let p = get(bb, "p");
			let mut v = vec![at_n(&p, 0), at_n(&p, 2)];
			v.extend(items(&get(bb, "q")).iter().map(num));
			for ft in items(&get(bb, "feet")) {
				let a = get(&ft, "a");
				v.push(at_n(&a, 0));
				v.push(at_n(&a, 2));
				v.extend(items(&get(&ft, "q")).iter().map(num));
			}
			v
		}).collect();
		let same_f = |f: i64, g: i64| -> bool {
			if g < 0 || g as f64 >= ff {
				return true;
			}
			let (a, b) = (&sig[f as usize], &sig[g as usize]);
			a.iter().enumerate().all(|(k, v)| (v - b.get(k).copied().unwrap_or(f64::NAN)).abs() <= SAME)
		};
		let mut since: Vec<usize> = Vec::new();
		for f in 0..fu {
			since.push(if f > 0 && same_f(f as i64, f as i64 - 1) { since[f - 1] } else { f });
		}
		let body: Vec<JsVal> = acts.iter().filter(|a| verb_is(a, &BODY_V)).cloned().collect();
		let posture = |f: usize| -> Option<JsVal> {
			let a = body.iter().rev().find(|a| num(&jsv::at(a, 0)) <= since[f] as f64)?;
			if verb_is(a, &POSTURE) {
				Some(a.clone())
			} else {
				None
			}
		};
		let role = |slot: usize, e: &JsVal| -> JsVal {
			let key = acts.iter().rev().find(|a| same(&jsv::at(a, 0), &get(e, "key")) && same(&jsv::at(a, 1), &s("pose")) && POSE_SLOT[slot].iter().any(|nm| get(&jsv::at(a, 2), nm) != JsVal::Undef));
			let t = key.and_then(|k| POSE_SLOT[slot].iter().map(|nm| get(&jsv::at(k, 2), nm)).find(|v| *v != JsVal::Undef)).unwrap_or(JsVal::Undef);
			if !truthy(&t) || !matches!(t, JsVal::Obj(_) | JsVal::Arr(_)) {
				return JsVal::Null;
			}
			let is_arr = matches!(t, JsVal::Arr(_));
			let id = if is_arr { JsVal::Null } else { [get(&t, "on"), get(&t, "prop"), get(&t, "meet"), get(&t, "chest"), get(&t, "of")].into_iter().find(|x| !x.is_nullish()).unwrap_or(JsVal::Undef) };
			if !id.is_nullish() && (includes(&moving, &id) || (includes(&char_ids, &id) && !same(&id, &cid))) {
				return s("vouch");
			}
			if !is_arr && truthy(&get(&t, "joint")) && (!truthy(&get(&t, "of")) || same(&get(&t, "of"), &cid)) {
				return JsVal::Null;
			}
			let et = get(e, "t");
			surface([at_n(&et, 0), at_n(&et, 1), at_n(&et, 2)], BALANCE.near * sc, None, 0)
		};
		let entry = |f: usize, slot: usize| -> JsVal {
			let e = jsv::at(&jsv::at(&get(&reach_all, &cids), f), slot);
			if e.is_nullish() { JsVal::Null } else { e }
		};
		let next: Vec<Vec<JsVal>> = (0..6).map(|slot| {
			let mut nx = vec![JsVal::Null; fu + 1];
			for f in (0..fu).rev() {
				let e = entry(f, slot);
				nx[f] = if !e.is_nullish() { e } else if !nx[f + 1].is_nullish() { nx[f + 1].clone() } else { JsVal::Null };
			}
			nx
		}).collect();
		let last: Vec<Vec<i64>> = (0..6).map(|slot| {
			let mut nl: Vec<i64> = Vec::new();
			for f in 0..fu {
				nl.push(if truthy(&entry(f, slot)) { f as i64 } else if f > 0 { nl[f - 1] } else { -1 });
			}
			nl
		}).collect();
		let shifting = |f: usize| -> bool {
			(0..6).any(|slot| {
				if truthy(&entry(f, slot)) {
					return false;
				}
				let nf = &next[slot][f];
				if truthy(nf) && fnum(nf, "key") <= f as f64 && truthy(&role(slot, nf)) {
					return true;
				}
				let g = last[slot][f];
				if g < 0 {
					return false;
				}
				if !truthy(&role(slot, &entry(g as usize, slot))) {
					return false;
				}
				let took = acts.iter().rev().find(|a| num(&jsv::at(a, 0)) == g as f64 + 1.0 && (if same(&jsv::at(a, 1), &s("pose")) { POSE_SLOT[slot].iter().any(|k| get(&jsv::at(a, 2), k) != JsVal::Undef) } else { slot < 2 && verb_is(a, &HANDS_V) }));
				let Some(took) = took else { return false };
				let o = jsv::at(took, 2);
				let over = get(&o, "over");
				let lim = if !over.is_nullish() { num(&over) } else if same(&jsv::at(took, 1), &s("hold")) && get(&o, "at") == JsVal::Undef { 0.0 } else { 12.0 };
				f as f64 <= g as f64 + lim
			})
		};
		let coms: Vec<V3> = (0..fu).map(|f| with_held_r(com0(f), &cid, f, clip, aux, sc)).collect();
		let nn = BALANCE.frames as usize;
		let still = |f: usize| -> bool {
			[f as i64 - 1, f as i64 + 1].iter().all(|&g| g < 0 || g as f64 >= ff || [j::LEFT_FOOT, j::RIGHT_FOOT].iter().all(|&jn| {
				let (a, bq) = (at(f, jn), at(g as usize, jn));
				hypot(&[a[0] - bq[0], a[1] - bq[1], a[2] - bq[2]]) <= BALANCE.still * sc
			}))
		};
		let quiet: Vec<bool> = (0..fu).map(|f| still(f) && same_f(f as i64, f as i64 - 1) && same_f(f as i64, f as i64 + 1) && !tilted(f) && !shifting(f)).collect();
		let mut rest = vec![false; fu];
		let in_place = |a: usize| -> bool {
			for i in a..a + nn {
				for jj in i + 1..a + nn {
					let (x, y) = (coms[i], coms[jj]);
					if hypot(&[x[0] - y[0], x[1] - y[1], x[2] - y[2]]) > BALANCE.outside * sc {
						return false;
					}
				}
			}
			true
		};
		let mut run = 0;
		for f in 0..fu {
			run = if quiet[f] { run + 1 } else { 0 };
			if run >= nn && in_place(f + 1 - nn) {
				for x in rest.iter_mut().take(f + 1).skip(f + 1 - nn) {
					*x = true;
				}
			}
		}
		let supports = |f: usize| -> Option<(Vec<V3>, Vec<String>)> {
			let mut pts: Vec<V3> = Vec::new();
			let mut names: Vec<String> = Vec::new();
			let tol = BALANCE.on * sc;
			for side in 0..2 {
				let down = sole(f, side);
				let planted = truthy(&jsv::at(&jsv::at(&get(&get(aux, "contacts"), &cids), f), side));
				let on = if planted { JsVal::Null } else { surface(down[0], tol, None, 0) };
				if planted || truthy(&on) {
					pts.extend(down.iter());
					names.push(format!("{} foot {}", SIDE[side], if planted { "planted".to_string() } else { format!("on {}", text(&on)) }));
				} else if truthy(&surface(down[0], tol, Some(&movers), f)) {
					return None;
				}
			}
			let p = posture(f);
			let pon = p.as_ref().map(|a| get(&jsv::at(a, 2), "on")).unwrap_or(JsVal::Undef);
			let prop = if !pon.is_nullish() { props.iter().find(|q| same(&get(q, "id"), &pon)).cloned() } else { None };
			if let Some(pr) = &prop {
				if includes(&moving, &get(pr, "id")) {
					return None;
				}
			}
			let pv = p.as_ref().map(|a| jsv::at(a, 1)).unwrap_or(JsVal::Undef);
			if same(&pv, &s("sit")) {
				let mut list: Vec<V3> = Vec::new();
				for jn in [j::LEFT_UP_LEG, j::RIGHT_UP_LEG] {
					let (a, k) = (at(f, jn), at(f, jn + 1));
					list.push(a);
					list.push([0, 1, 2].map(|x| (a[x] + k[x]) / 2.0));
				}
				let list: Vec<V3> = list.into_iter().filter(|q| prop.as_ref().is_none_or(|pr| over_top(pr, *q))).collect();
				if !list.is_empty() {
					pts.extend(list);
					names.push(match &prop {
						Some(pr) => format!("the seat on {}", text(&get(pr, "id"))),
						None => "the seat".to_string(),
					});
				}
			}
			if same(&pv, &s("kneel")) {
				for (side, jn) in [j::LEFT_LEG, j::RIGHT_LEG].into_iter().enumerate() {
					if truthy(&surface(at(f, jn), BALANCE.near * sc, None, 0)) {
						pts.push(at(f, jn));
						names.push(format!("{} knee", SIDE[side]));
					}
				}
			}
			if same(&pv, &s("lie")) {
				let list: Vec<V3> = (0..17).map(|jn| at(f, jn)).filter(|q| prop.as_ref().is_none_or(|pr| over_top(pr, *q))).collect();
				if !list.is_empty() {
					pts.extend(list);
					names.push(match &prop {
						Some(pr) => format!("lying on {}", text(&get(pr, "id"))),
						None => "lying".to_string(),
					});
				}
			}
			for slot in 0..6 {
				let e = jsv::at(&jsv::at(&get(&reach_all, &cids), f), slot);
				if !truthy(&e) || fnum(&e, "d") > BALANCE.on {
					continue;
				}
				let on = role(slot, &e);
				if same(&on, &s("vouch")) {
					return None;
				}
				let Some((lname, ljn)) = LIMB_B[slot] else { continue };
				if !truthy(&on) {
					continue;
				}
				pts.push(at(f, ljn));
				names.push(format!("{lname} on its target on {}", text(&on)));
			}
			if pts.is_empty() {
				None
			} else {
				Some((pts, names))
			}
		};
		let mut worst: Option<(usize, f64, [f64; 2], Vec<String>)> = None;
		let mut off: Vec<f64> = Vec::new();
		let mut by_f: Vec<(f64, f64)> = Vec::new();
		for f in 0..fu {
			if !rest[f] {
				continue;
			}
			let Some((pts, names)) = supports(f) else { continue };
			let m = coms[f];
			let (d, near) = outside_hull([m[0], m[2]], &pts.iter().map(|q| [q[0], q[2]]).collect::<Vec<_>>());
			if d <= BALANCE.outside * sc {
				continue;
			}
			off.push(f as f64);
			by_f.push((f as f64, d * MMB));
			if worst.as_ref().is_none_or(|w| d > w.1) {
				worst = Some((f, d, [m[0] - near[0], m[2] - near[1]], names));
			}
		}
		let Some((wf, wd, wv, wnames)) = worst else { continue };
		let held: Vec<String> = props.iter().filter(|p| {
			let id = text(&get(p, "id"));
			let hv = jsv::at(&get(&get(aux, "holders"), &id), wf);
			let hs = if hv.is_nullish() { String::new() } else { text(&hv) };
			!truthy(&get(&get(aux, "mass"), &id)) && hs.split('+').any(|h| h.split(':').next().unwrap_or("") == cids && matches!(cid, JsVal::Str(_)))
		}).map(|p| text(&get(p, "id"))).collect();
		let (l, r) = (at(wf, j::LEFT_UP_LEG), at(wf, j::RIGHT_UP_LEG));
		let (lx, lz) = (l[0] - r[0], l[2] - r[2]);
		let nh = hypot(&[lx, lz]);
		let nh = if nh == 0.0 || nh.is_nan() { 1.0 } else { nh };
		let lie = posture(wf).is_some_and(|a| same(&jsv::at(&a, 1), &s("lie")));
		let side = way((wv[0] * -lz + wv[1] * lx) / nh, (wv[0] * lx + wv[1] * lz) / nh, if lie { ["feet", "head"] } else { ["front", "back"] });
		let tags = span_tags(&off);
		let inst: Vec<JsVal> = runs_of_frames(&by_f, 1.0).iter().map(|r| r.js()).collect();
		rows.push(obj(vec![
			("key", s(format!("balance:{cids}"))),
			("label", s("at rest: centre of mass outside its supports")),
			("short", s("off balance")),
			("value", n(wd * MMB)),
			("unit", s("mm")),
			("frame", n(wf as f64)),
			("who", cid.clone()),
			("worse", n(1.0)),
			("spike", n(BALANCE.outside * sc * MMB)),
			("inst", arr(inst)),
			("listed", b(true)),
			("note", s(format!("toward its {side}; over {} mm on {} frame{} at rest ({}{}); supports at f{wf}: {}{}", ns(round(BALANCE.outside * sc * MMB)), off.len(), if off.len() == 1 { "" } else { "s" }, tags.iter().take(4).cloned().collect::<Vec<_>>().join(", "), if tags.len() > 4 { ", ..." } else { "" }, wnames.join(", "), if held.is_empty() { String::new() } else { format!("; it holds {}, not weighed and not a support", held.join(" and ")) }))),
		]));
	}
	Ok(rows)
}
use crate::pi::instances::jsx::*;
use cc_motion::math::{pow, V3};
use cc_motion::m::load::BODY_MASS;

/// BALANCE: metres at scale 1 (frames: a count).
pub struct Balance {
	pub still: f64,
	pub frames: f64,
	pub outside: f64,
	pub foot: f64,
	pub heel: f64,
	pub near: f64,
	pub on: f64,
}
pub const BALANCE: Balance = Balance { still: 0.002, frames: 12.0, outside: 0.03, foot: 0.09, heel: 0.06, near: 0.1, on: 0.01 };
/// withHeld(m, who, f, clip, aux, s) on Rust values.
pub fn with_held_r(m: V3, who: &JsVal, f: usize, clip: &JsVal, aux: &JsVal, s: f64) -> V3 {
	let mass = get(aux, "mass");
	if !truthy(&mass) {
		return m;
	}
	let mut kg = 0.0;
	let mut at = [0.0; 3];
	let holders = get(aux, "holders");
	for p in items(&get(clip, "props")).iter() {
		let id = text(&get(p, "id"));
		let hv = jsv::at(&get(&holders, &id), f);
		let hs = if hv.is_nullish() { String::new() } else { text(&hv) };
		let h: Vec<&str> = hs.split('+').filter(|x| !x.is_empty()).collect();
		let mine = h.iter().filter(|x| same(&JsVal::Str(x.split(':').next().unwrap_or("").to_string()), who)).count();
		let pm = get(&mass, &id);
		if !truthy(&pm) || mine == 0 || alen(&get(p, "pos")) == 3 {
			continue;
		}
		let w = num(&pm) * mine as f64 / h.len() as f64;
		kg += w;
		let pos = get(p, "pos");
		for k in 0..3 {
			at[k] += w * at_n(&pos, f * 3 + k);
		}
	}
	let mm = BODY_MASS * pow(s, 3.0);
	if kg != 0.0 && !kg.is_nan() {
		[0, 1, 2].map(|k| (mm * m[k] + at[k]) / (mm + kg))
	} else {
		m
	}
}

/// `withHeld(m, who, f, clip, aux, s)`.
pub fn with_held(m: &JsVal, who: &JsVal, f: &JsVal, clip: &JsVal, aux: &JsVal, s: &JsVal) -> Res<JsVal> {
	let mv = [at_n(m, 0), at_n(m, 1), at_n(m, 2)];
	if !truthy(&get(aux, "mass")) {
		return Ok(m.clone());
	}
	let r = with_held_r(mv, who, num(f) as usize, clip, aux, num(s));
	if r == mv && r.iter().all(|x| !x.is_nan()) {
		return Ok(m.clone());
	}
	Ok(nums(&r))
}

/// `balanceRows(clip, aux, spec, scene)`.
pub fn balance_rows(clip: &JsVal, aux: &JsVal, spec: &JsVal, scene: &JsVal) -> Res<JsVal> {
	Ok(arr(balance_rows_r(clip, aux, spec, scene)?))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("withHeld", |call: &mut Call| {
			let m: JsVal = call.arg(0);
			let who: JsVal = call.arg(1);
			let f: JsVal = call.arg(2);
			let clip: JsVal = call.arg(3);
			let aux: JsVal = call.arg(4);
			let s: JsVal = call.arg(5);
			let result_ = with_held(&m, &who, &f, &clip, &aux, &s);
			call.done(result_)
		}),
		("balanceRows", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let spec: JsVal = call.arg(2);
			let scene: JsVal = call.arg(3);
			let result_ = balance_rows(&clip, &aux, &spec, &scene);
			call.done(result_)
		}),
	]
}
