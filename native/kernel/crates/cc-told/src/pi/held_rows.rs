//! src/lowvis/pi/held-rows.mjs (86 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_held_rows
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;
use crate::pi::instances::{runs, tag, Run};
use crate::pi::prompt::seen as seen_frames;
use cc_motion::math::{acos, q_conj, q_mul, q_rotate, Q};

const DEG: f64 = 180.0 / std::f64::consts::PI;
const MM: f64 = 1000.0;
const SIDE: [&str; 2] = ["L", "R"];
const PLACE_TOL: f64 = 0.01;
const TURN: f64 = 30.0;
const HINGE: f64 = 45.0;

/// seenFrames(clip.fps).
pub fn seen_of(clip: &JsVal) -> f64 {
	let fps = get(clip, "fps");
	seen_frames(if fps == JsVal::Undef { 24.0 } else { num(&fps) })
}
/// An instance of a row: { ...run, tag, note }.
pub fn inst(r: &Run, note: String) -> JsVal {
	obj(vec![("a", n(r.a)), ("b", n(r.b)), ("value", n(r.value)), ("frame", n(r.frame)), ("tag", s(tag(&n(r.a), &n(r.b)))), ("note", s(note))])
}
fn one_hand(aux: &JsVal, id: &str, f: usize) -> Option<(String, f64)> {
	let h = jsv::at(&get(&get(aux, "holders"), id), f);
	if !truthy(&h) {
		return None;
	}
	let hs = text(&h);
	if hs.contains('+') {
		return None;
	}
	let g = jsv::at(&get(&get(aux, "grips"), id), f);
	if truthy(&g) && same(&get(&g, "c"), &h) {
		return Some((hs, num(&get(&g, "hand"))));
	}
	let ch: Vec<char> = hs.chars().collect();
	if ch.len() >= 2 && ch[ch.len() - 2] == ':' && (ch[ch.len() - 1] == 'L' || ch[ch.len() - 1] == 'R') && !hs.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
		let who: String = ch[..ch.len() - 2].iter().collect();
		return Some((who, if ch[ch.len() - 1] == 'L' { 0.0 } else { 1.0 }));
	}
	None
}
fn qf(quat: &JsVal, f: usize) -> Q {
	[at_n(quat, f * 4), at_n(quat, f * 4 + 1), at_n(quat, f * 4 + 2), at_n(quat, f * 4 + 3)]
}
fn count_in(keys: &[f64], a: f64, b: f64) -> usize {
	keys.iter().filter(|f| **f >= a && **f <= b).count()
}
fn plural(n: usize) -> &'static str {
	if n == 1 {
		""
	} else {
		"s"
	}
}
/// heldTurnRows(clip, aux).
pub fn held_turn_rows_r(clip: &JsVal, aux: &JsVal) -> Vec<JsVal> {
	let ff = num(&get(clip, "frameCount"));
	let fu = if ff > 0.0 { ff as usize } else { 0 };
	let seen = seen_of(clip);
	let mut out = Vec::new();
	for p in items(&get(clip, "props")) {
		let quat = get(&p, "quat");
		if alen(&quat) == 4 {
			continue;
		}
		let id = text(&get(&p, "id"));
		struct Case {
			who: String,
			by_f: Vec<(f64, f64)>,
			takes: Vec<(f64, (f64, f64))>,
		}
		let mut cases: Vec<Case> = Vec::new();
		let mut run: Option<(String, f64, Q)> = None;
		for f in 0..fu {
			let Some((who, i)) = one_hand(aux, &id, f) else {
				run = None;
				continue;
			};
			let key = format!("{who}|{}", ns(i));
			if run.as_ref().is_none_or(|r| r.0 != key) {
				run = Some((key, f as f64, qf(&quat, f)));
			}
			let aimed = jsv::at(&jsv::at(&get(&get(aux, "aimed"), &who), f), i as usize);
			if num_or(&aimed, 0.0) > 0.0 {
				run.as_mut().unwrap().2 = qf(&quat, f);
				continue;
			}
			let r = run.as_ref().unwrap();
			let up = q_rotate(q_mul(qf(&quat, f), q_conj(r.2)), [0.0, 1.0, 0.0]);
			let tip = acos(max_of(&[-1.0, min_of(&[1.0, up[1]])])) * DEG;
			if tip <= TURN {
				continue;
			}
			let from = r.1;
			let k = match cases.iter().position(|c| c.who == who) {
				Some(k) => k,
				None => {
					cases.push(Case { who: who.clone(), by_f: vec![], takes: vec![] });
					cases.len() - 1
				}
			};
			cases[k].by_f.push((f as f64, tip));
			cases[k].takes.push((f as f64, (i, from)));
		}
		for e in &cases {
			let rs: Vec<Run> = runs(&e.by_f, seen).into_iter().filter(|r| r.b - r.a + 1.0 >= seen || r.a == 0.0 || r.b == ff - 1.0).collect();
			if rs.is_empty() {
				continue;
			}
			let keys: Vec<f64> = e.by_f.iter().map(|x| x.0).collect();
			let note = |r: &Run| {
				let t = e.takes.iter().find(|x| x.0 == r.frame).map(|x| x.1).unwrap_or((f64::NAN, f64::NAN));
				let nn = count_in(&keys, r.a, r.b);
				format!("in {}'s {} hand alone since f{}, fixed in it as it lay then, and the hand turns with the forearm; tipped over {} deg on {nn} frame{}, f{}-{} (a turn about the vertical not counted)", e.who, SIDE[t.0 as usize], ns(t.1), ns(TURN), plural(nn), ns(r.a), ns(r.b))
			};
			let w = &rs[0];
			out.push(obj(vec![("key", s(format!("heldTurn:{}", e.who))), ("label", s(format!("{id} in one hand tipped from how it lay at the take"))), ("short", s("held tip")), ("value", n(w.value)), ("unit", s("deg")), ("frame", n(w.frame)), ("who", s(e.who.clone())), ("prop", get(&p, "id")), ("note", s(note(w))), ("worse", n(1.0)), ("inst", arr(rs.iter().map(|r| inst(r, note(r))).collect()))]));
		}
	}
	out
}
/// assistRows(clip, aux).
pub fn assist_rows_r(clip: &JsVal, aux: &JsVal) -> Vec<JsVal> {
	let ff = num(&get(clip, "frameCount"));
	let seen = seen_of(clip);
	let mut out = Vec::new();
	for c in items(&get(clip, "characters")) {
		let id = get(&c, "id");
		let list = items(&get(&get(aux, "assist"), &text(&id)));
		let mut by_f: Vec<(f64, f64)> = Vec::new();
		let lim = min_of(&[ff, list.len() as f64]);
		let mut f = 0usize;
		while (f as f64) < lim {
			let v = at_n(&list[f], 0) * DEG;
			if v > HINGE {
				by_f.push((f as f64, v));
			}
			f += 1;
		}
		let rs: Vec<Run> = runs(&by_f, seen).into_iter().filter(|r| r.b - r.a + 1.0 >= seen).collect();
		if rs.is_empty() {
			continue;
		}
		let keys: Vec<f64> = by_f.iter().map(|x| x.0).collect();
		let note = |r: &Run| {
			let mut drop: f64 = 0.0;
			let mut f = r.a;
			while f <= r.b {
				drop = max_of(&[drop, at_n(&list[f as usize], 1)]);
				f += 1.0;
			}
			let nn = count_in(&keys, r.a, r.b);
			format!("toward a hand target past 0.95 of the arm's reach; hips lowered up to {} mm; over {} deg on {nn} frame{}, f{}-{}", ns(round(drop * 1000.0)), ns(HINGE), plural(nn), ns(r.a), ns(r.b))
		};
		let w = &rs[0];
		out.push(obj(vec![("key", s(format!("assist:{}", text(&id)))), ("label", s("hips hinged by the reach assist")), ("short", s("assist hinge")), ("value", n(w.value)), ("unit", s("deg")), ("frame", n(w.frame)), ("who", id.clone()), ("note", s(note(w))), ("worse", n(1.0)), ("inst", arr(rs.iter().map(|r| inst(r, note(r))).collect()))]));
	}
	out
}
/// placeRows(aux).
pub fn place_rows_r(aux: &JsVal) -> Res<Vec<JsVal>> {
	let placed = get(aux, "placed");
	if !matches!(placed, JsVal::Arr(_)) {
		return throw("Cannot read properties of undefined (reading 'map')".into());
	}
	let hands = |p: &JsVal| -> String {
		items(&get(p, "hands")).iter().filter(|h| fnum(h, "d") > PLACE_TOL).map(|h| {
			format!("{}'s {} hand ended {} mm off where the place sends it{}", text(&get(h, "who")), SIDE[fnum(h, "i") as usize % 2], ns(round(fnum(h, "d") * MM)), if fnum(h, "beyond") > 0.005 { format!(", which is {} mm beyond the arm's reach from the shoulder", ns(round(fnum(h, "beyond") * MM))) } else { String::new() })
		}).collect::<Vec<_>>().join("; ")
	};
	Ok(items(&placed).iter().map(|p| {
		let prop = get(p, "prop");
		let on = jsv::at(&get(&get(aux, "holders"), &text(&prop)), fnum(p, "f") as usize);
		let who = match get(p, "who") {
			JsVal::Arr(a) => a.iter().map(|x| if x.is_nullish() { String::new() } else { text(x) }).collect::<Vec<_>>().join(" and "),
			_ => "undefined".to_string(),
		};
		let held = get(p, "held");
		let mut parts: Vec<String> = Vec::new();
		if held == JsVal::Bool(false) {
			parts.push(format!("{who} did not hold {}, so the place did not move it", text(&prop)));
		}
		if fnum(p, "miss") > PLACE_TOL {
			let h = hands(p);
			if !h.is_empty() {
				parts.push(h);
			}
		}
		if truthy(&on) {
			parts.push(format!("{} hold it on", text(&on)));
		}
		let note = parts.join("; ");
		let mut f = vec![
			("key", s(format!("place:{}", text(&prop)))),
			("label", s(if held == JsVal::Bool(false) { format!("place: {} is this far from its target", text(&prop)) } else { format!("place: {} let go this far from its target", text(&prop)) })),
			("short", s("place miss")),
			("value", n(fnum(p, "miss") * MM)),
			("unit", s("mm")),
			("frame", get(p, "f")),
			("prop", prop.clone()),
		];
		if !note.is_empty() {
			f.push(("note", s(note)));
		} else {
			f.push(("normal", n(0.0)));
		}
		if truthy(&held) && !truthy(&on) {
			f.push(("tol", n(PLACE_TOL * MM)));
		}
		f.push(("worse", n(1.0)));
		f.push(("spike", n(30.0)));
		obj(f)
	}).collect())
}

/// `heldTurnRows(clip, aux)`.
pub fn held_turn_rows(clip: &JsVal, aux: &JsVal) -> Res<JsVal> {
	Ok(arr(held_turn_rows_r(clip, aux)))
}

/// `assistRows(clip, aux)`.
pub fn assist_rows(clip: &JsVal, aux: &JsVal) -> Res<JsVal> {
	Ok(arr(assist_rows_r(clip, aux)))
}

/// `placeRows(aux)`.
pub fn place_rows(aux: &JsVal) -> Res<JsVal> {
	Ok(arr(place_rows_r(aux)?))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("heldTurnRows", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let result_ = held_turn_rows(&clip, &aux);
			call.done(result_)
		}),
		("assistRows", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let result_ = assist_rows(&clip, &aux);
			call.done(result_)
		}),
		("placeRows", |call: &mut Call| {
			let aux: JsVal = call.arg(0);
			let result_ = place_rows(&aux);
			call.done(result_)
		}),
	]
}
