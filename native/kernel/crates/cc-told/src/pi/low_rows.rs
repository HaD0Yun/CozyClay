//! src/lowvis/pi/low-rows.mjs (60 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_low_rows
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::balance::{with_held_r, BALANCE};
use crate::pi::held_rows::{inst, seen_of};
use crate::pi::instances::jsx::*;
use crate::pi::instances::{runs, tag, Run};
use cc_motion::m::mass::{centre_of, corners_of, move_inside};
use cc_motion::math::{q_rotate, Q, V3};

const MM: f64 = 1000.0;
fn mm(v: f64) -> f64 {
	round(v * MM)
}
/// lowRows(clip, aux).
pub fn low_rows_r(clip: &JsVal, aux: &JsVal) -> Res<Vec<JsVal>> {
	let ff = num(&get(clip, "frameCount"));
	let seen = seen_of(clip);
	let mut out = Vec::new();
	for c in items(&get(clip, "characters")) {
		let id = get(&c, "id");
		let list = items(&get(&get(aux, "assist"), &text(&id)));
		let sc = num_or(&get(&c, "scale"), 1.0);
		let (cp, cq) = (get(&c, "pos"), get(&c, "quat"));
		let mut by_f: Vec<(f64, f64)> = Vec::new();
		let mut at: Vec<(f64, (Vec<Q>, Vec<f64>))> = Vec::new();
		let lim = min_of(&[ff, list.len() as f64]);
		let mut f = 0usize;
		while (f as f64) < lim {
			let fr = f;
			f += 1;
			if !truthy(&jsv::at(&list[fr], 3)) {
				continue;
			}
			let mut pos: Vec<V3> = Vec::new();
			let mut quat: Vec<Q> = Vec::new();
			for j in 0..17 {
				let i = fr * 17 + j;
				pos.push([at_n(&cp, i * 3), at_n(&cp, i * 3 + 1), at_n(&cp, i * 3 + 2)]);
				quat.push([at_n(&cq, i * 4), at_n(&cq, i * 4 + 1), at_n(&cq, i * 4 + 2), at_n(&cq, i * 4 + 3)]);
			}
			let mut pts: Vec<[f64; 2]> = Vec::new();
			for i in 0..2 {
				let cs = corners_of(&pos, &quat, i, sc);
				let low = min_of(&cs.iter().map(|p| p[1]).collect::<Vec<_>>());
				if low <= BALANCE.on * sc {
					pts.extend(cs.iter().filter(|p| p[1] <= low + 0.02 * sc).map(|p| [p[0], p[2]]));
				}
			}
			if pts.is_empty() {
				continue;
			}
			let m = with_held_r(centre_of(&pos, &quat, sc), &id, fr, clip, aux, sc);
			let d = move_inside(&[m[0], m[2]], &pts, 0.0)?;
			let o = hypot(&d);
			if o <= BALANCE.outside * sc {
				continue;
			}
			by_f.push((fr as f64, o * MM));
			at.push((fr as f64, (quat, d)));
		}
		let rs: Vec<Run> = runs(&by_f, 1.0).into_iter().filter(|r| r.b - r.a + 1.0 >= seen).collect();
		if rs.is_empty() {
			continue;
		}
		let note = |r: &Run| {
			let (quat, d) = at.iter().find(|x| x.0 == r.frame).map(|x| x.1.clone()).unwrap();
			let z = q_rotate(quat[0], [0.0, 0.0, 1.0]);
			let x = q_rotate(quat[0], [1.0, 0.0, 0.0]);
			let fw = -(d[0] * z[0] + d[1] * z[2]);
			let lf = -(d[0] * x[0] + d[1] * x[2]);
			let side = if fw.abs() >= lf.abs() { if fw > 0.0 { "front" } else { "back" } } else if lf > 0.0 { "left" } else { "right" };
			let nn = by_f.iter().filter(|x| x.0 >= r.a && x.0 <= r.b).count();
			let e = list[r.frame as usize].clone();
			let own = get(&jsv::at(&e, 3), "open");
			let assisted = at_n(&e, 0) > 0.0 || at_n(&e, 1) > 0.0;
			let number = |v: &JsVal| if v.is_nullish() { "?".to_string() } else { ns(mm(num(v))) };
			let moved = |v: f64| format!("{} mm {}", ns(mm(v).abs()), if v < 0.0 { "forward" } else { "back" });
			let out_v = get(&own, "out");
			let better = truthy(&own) && !out_v.is_nullish() && num(&out_v) * MM < r.value - BALANCE.outside * sc * MM;
			let then = if better {
				format!("; with no bow, lean or hip key the engine gives the body there: trunk {} deg from upright, knees {} deg, hips {} mm down and {}, centre of mass {} mm outside", ns(round(fnum(&own, "trunk"))), ns(round(fnum(&own, "knee"))), ns(mm(fnum(&own, "drop"))), moved(fnum(&own, "back")), number(&out_v))
			} else if !truthy(&own) && assisted {
				format!("; the reach assist lowers it and puts its hips {}, and that keeps it outside with the feet where they stand (feet nearer the target carry it)", moved(at_n(&e, 2)))
			} else {
				String::new()
			};
			format!("toward its {side}, at a hand target the standing body cannot reach; over {} mm on {nn} frame{}, {}{then}", ns(round(BALANCE.outside * sc * MM)), if nn == 1 { "" } else { "s" }, tag(&n(r.a), &n(r.b)))
		};
		let w = &rs[0];
		out.push(obj(vec![("key", s(format!("low:{}", text(&id)))), ("label", s("centre of mass outside its soles")), ("short", s("low balance")), ("value", n(w.value)), ("unit", s("mm")), ("frame", n(w.frame)), ("who", id.clone()), ("worse", n(1.0)), ("spike", n(BALANCE.outside * sc * MM)), ("note", s(note(w))), ("inst", arr(rs.iter().map(|r| inst(r, note(r))).collect()))]));
	}
	Ok(out)
}
/// besideRest(rows).
pub fn beside_rest_r(rows: &[JsVal]) -> Vec<JsVal> {
	let mut rest: Vec<(JsVal, Vec<JsVal>)> = Vec::new();
	for r in rows.iter().filter(|r| text(&get(r, "key")).starts_with("balance:")) {
		let who = get(r, "who");
		let v = items(&or(&get(r, "inst"), arr(vec![])));
		match rest.iter_mut().find(|(w, _)| includes(std::slice::from_ref(w), &who)) {
			Some(e) => e.1 = v,
			None => rest.push((who, v)),
		}
	}
	let mut out = Vec::new();
	for r in rows {
		let who = get(r, "who");
		let had = rest.iter().find(|(w, _)| includes(std::slice::from_ref(w), &who));
		if !text(&get(r, "key")).starts_with("low:") || had.is_none() {
			out.push(r.clone());
			continue;
		}
		let ys = &had.unwrap().1;
		let inst: Vec<JsVal> = items(&get(r, "inst")).into_iter().filter(|x| !ys.iter().any(|y| fnum(y, "a") <= fnum(x, "b") && fnum(x, "a") <= fnum(y, "b"))).collect();
		if !inst.is_empty() {
			out.push(spread(r, vec![("value", get(&inst[0], "value")), ("frame", get(&inst[0], "frame")), ("note", get(&inst[0], "note")), ("inst", arr(inst.clone()))]));
		}
	}
	out
}

/// `lowRows(clip, aux)`.
pub fn low_rows(clip: &JsVal, aux: &JsVal) -> Res<JsVal> {
	Ok(arr(low_rows_r(clip, aux)?))
}

/// `besideRest(rows)`.
pub fn beside_rest(rows: &JsVal) -> Res<JsVal> {
	Ok(arr(beside_rest_r(&items(rows))))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("lowRows", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let result_ = low_rows(&clip, &aux);
			call.done(result_)
		}),
		("besideRest", |call: &mut Call| {
			let rows: JsVal = call.arg(0);
			let result_ = beside_rest(&rows);
			call.done(result_)
		}),
	]
}
