//! src/lowvis/pi/answer-parts.mjs (35 lines), ported one to one into the crate cc-told (lane told-compile, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact pi_answer_parts
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use cc_motion::js::JsVal;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;
use crate::pi::instances::jsx::*;
use crate::pi::measure::{is_spike_r, travel_r};
use cc_motion::math::{atan2, q_rotate};

fn num2(v: f64) -> String {
	to_fixed(if v.abs() < 0.005 { 0.0 } else { v }, 2)
}
fn badness(r: &JsVal) -> f64 {
	let w = fnum(r, "worse");
	if w > 0.0 {
		fnum(r, "value")
	} else if w < 0.0 {
		max_of(&[0.0, -fnum(r, "value")])
	} else {
		0.0
	}
}
/// stateTable(clip, frames).
pub fn state_table_r(clip: &JsVal, frames: &[f64]) -> String {
	let at = |c: &JsVal, f: usize, jn: usize| {
		let p = get(c, "pos");
		let i = (f * 17 + jn) * 3;
		format!("{} {} {}", num2(at_n(&p, i)), num2(at_n(&p, i + 1)), num2(at_n(&p, i + 2)))
	};
	let yaw = |c: &JsVal, f: usize| {
		let q = get(c, "quat");
		let i = f * 17 * 4;
		let d = q_rotate([at_n(&q, i), at_n(&q, i + 1), at_n(&q, i + 2), at_n(&q, i + 3)], [0.0, 0.0, 1.0]);
		ns(round(atan2(d[0], d[2]) * 180.0 / std::f64::consts::PI))
	};
	let travel = |p: &JsVal| {
		let pos = get(p, "pos");
		let mut d: f64 = 0.0;
		let mut i = 3;
		while i < alen(&pos) {
			d = max_of(&[d, hypot(&[at_n(&pos, i) - at_n(&pos, 0), at_n(&pos, i + 1) - at_n(&pos, 1), at_n(&pos, i + 2) - at_n(&pos, 2)])]);
			i += 3;
		}
		d
	};
	let mut movers: Vec<JsVal> = items(&get(clip, "props")).into_iter().filter(|p| alen(&get(p, "pos")) > 3 && travel(p) > 0.01).collect();
	sort_by(&mut movers, |a, b| travel(b) - travel(a));
	movers.truncate(4);
	let chars = items(&get(clip, "characters"));
	let mut head: Vec<String> = vec!["f".into()];
	for c in &chars {
		let id = text(&get(c, "id"));
		head.extend([format!("{id} hips"), "yaw".into(), format!("{id} L wrist"), format!("{id} R wrist")]);
	}
	head.extend(movers.iter().map(|p| text(&get(p, "id"))));
	let lines: Vec<Vec<String>> = frames.iter().map(|&f| {
		let fu = f as usize;
		let mut l = vec![ns(f)];
		for c in &chars {
			l.extend([at(c, fu, 0), yaw(c, fu), at(c, fu, 7), at(c, fu, 10)]);
		}
		for p in &movers {
			let pos = get(p, "pos");
			l.push(format!("{} {} {}", num2(at_n(&pos, fu * 3)), num2(at_n(&pos, fu * 3 + 1)), num2(at_n(&pos, fu * 3 + 2))));
		}
		l
	}).collect();
	let width: Vec<usize> = head.iter().enumerate().map(|(k, h)| lines.iter().map(|l| len16(&l[k])).chain(std::iter::once(len16(h))).max().unwrap()).collect();
	std::iter::once(&head).chain(lines.iter()).map(|l| {
		let row = l.iter().enumerate().map(|(k, v)| format!("{v}{}", " ".repeat(width[k].saturating_sub(len16(v))))).collect::<Vec<_>>().join("  ");
		row.trim_end_matches(is_space).to_string()
	}).collect::<Vec<_>>().join("\n")
}
/// One spike a strip shows.
#[derive(Clone, Debug)]
pub struct Spike {
	pub frame: f64,
	pub who: JsVal,
	pub label: String,
	pub frames: Vec<f64>,
	pub focus: Vec<JsVal>,
}
/// spikes(rows, F).
pub fn spikes_r(rows: &[JsVal], ff: f64) -> Vec<Spike> {
	let mut picked: Vec<Spike> = Vec::new();
	let mut list: Vec<JsVal> = rows.iter().filter(|r| is_spike_r(r)).cloned().collect();
	sort_by(&mut list, |a, b| badness(b) / fnum(b, "spike") - badness(a) / fnum(a, "spike"));
	for r in list {
		let rf = fnum(&r, "frame");
		let short = text(&get(&r, "short"));
		if let Some(near) = picked.iter_mut().find(|p| (p.frame - rf).abs() <= 2.0 && same(&p.who, &get(&r, "who"))) {
			if !near.label.contains(&short) && len16(&near.label) < 22 {
				near.label.push_str(&format!("+{short}"));
			}
			continue;
		}
		if picked.len() < 3 {
			let mut frames: Vec<f64> = Vec::new();
			for f in [rf - 1.0, rf, rf + 1.0] {
				let v = max_of(&[0.0, min_of(&[ff - 1.0, f])]);
				if !frames.contains(&v) {
					frames.push(v);
				}
			}
			picked.push(Spike { frame: rf, who: get(&r, "who"), label: short, frames, focus: [get(&r, "who"), get(&r, "prop")].into_iter().filter(truthy).collect() });
		}
	}
	picked
}
/// travelLines(clip, aux, spec).
pub fn travel_lines_r(clip: &JsVal, aux: &JsVal, spec: &JsVal) -> Res<Vec<String>> {
	let list = travel_r(clip, aux, spec)?;
	if list.is_empty() {
		return Ok(vec![]);
	}
	let mut out = vec!["travel (what each stretch of walk, run or push came out as):".to_string()];
	for t in &list {
		let steps = fnum(t, "steps");
		let cad = get(t, "cadence");
		let tops = get(t, "tops");
		out.push(format!("- {} f{}-{} {}: {} m in {} s = {} m/s, {} step{}{}{}{}", text(&get(t, "who")), text(&get(t, "a")), text(&get(t, "b")), text(&get(t, "verb")), num2(fnum(t, "distance")), num2(fnum(t, "seconds")), num2(fnum(t, "speed")), ns(steps), if steps == 1.0 { "" } else { "s" }, if cad.is_nullish() { String::new() } else { format!(" = {} per minute", ns(round(num(&cad)))) }, if truthy(&tops) { format!(", {} on a top (up to {} m)", text(&get(&tops, "n")), num2(fnum(&tops, "most"))) } else { String::new() }, items(&get(t, "told")).iter().map(|x| format!("; {}", text(x))).collect::<String>()));
	}
	Ok(out)
}

/// `stateTable(clip, frames)`.
pub fn state_table(clip: &JsVal, frames: &JsVal) -> Res<JsVal> {
	Ok(s(state_table_r(clip, &items(frames).iter().map(num).collect::<Vec<_>>())))
}

/// `spikes(rows, F)`.
pub fn spikes(rows: &JsVal, f: &JsVal) -> Res<JsVal> {
	Ok(arr(spikes_r(&items(rows), num(f)).into_iter().map(|p| obj(vec![("frame", n(p.frame)), ("who", p.who), ("label", s(p.label)), ("frames", nums(&p.frames)), ("focus", arr(p.focus))])).collect()))
}

/// `travelLines(clip, aux, spec)`.
pub fn travel_lines(clip: &JsVal, aux: &JsVal, spec: &JsVal) -> Res<JsVal> {
	Ok(strs(&travel_lines_r(clip, aux, spec)?))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("stateTable", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let frames: JsVal = call.arg(1);
			let result_ = state_table(&clip, &frames);
			call.done(result_)
		}),
		("spikes", |call: &mut Call| {
			let rows: JsVal = call.arg(0);
			let f: JsVal = call.arg(1);
			let result_ = spikes(&rows, &f);
			call.done(result_)
		}),
		("travelLines", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let aux: JsVal = call.arg(1);
			let spec: JsVal = call.arg(2);
			let result_ = travel_lines(&clip, &aux, &spec);
			call.done(result_)
		}),
	]
}
