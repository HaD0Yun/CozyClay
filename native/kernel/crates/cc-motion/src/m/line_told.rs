//! engine-simple/line-told.js (73 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion line_told` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;
use crate::m::spec_layers::jsv;

const TAUT: f64 = 0.02;
const DEEP: f64 = 0.025;
const SEEN: f64 = 3.0;

fn n2(v: f64) -> String {
	let v = if v.abs() < 0.005 { 0.0 } else { v };
	if v.is_finite() {
		to_fixed(v, 2)
	} else {
		num_str(v)
	}
}
fn label(a: &JsVal) -> String {
	format!("{}{}", if a.get("kind").str() == Some("over") { "over " } else { "" }, jsv::text(a.get("name")))
}
fn pt(pts: &[f64], base: f64, i: f64) -> V3 {
	let g = |k: f64| if k >= 0.0 && k.fract() == 0.0 { pts.get(k as usize).copied().unwrap_or(f64::NAN) } else { f64::NAN };
	[g(base + i * 3.0), g(base + i * 3.0 + 1.0), g(base + i * 3.0 + 2.0)]
}

struct Span {
	key: String,
	a: String,
	b: String,
	frames: f64,
	first: f64,
	last: f64,
	taut: f64,
	over: f64,
	over_at: Option<f64>,
	arc: f64,
	sag: f64,
	sag_at: Option<f64>,
}
struct Deep {
	prop: JsVal,
	mm: f64,
	at: f64,
	frames: f64,
}
struct Report {
	id: JsVal,
	length: JsVal,
	segments: JsVal,
	spans: Vec<Span>,
	inside: Option<Deep>,
	jumps: Vec<JsVal>,
	floor: Vec<JsVal>,
	free: f64,
	lowest: f64,
}

fn line_report(clip: &JsVal, aux: &Aux) -> Res<Vec<Report>> {
	let ff = jsv::num(clip.get("frameCount"));
	let fu = if ff > 0.0 { ff as usize } else { 0 };
	let lines = clip.get("lines");
	let solids = aux.line_solids.clone().filter(|s| !s.is_nullish()).unwrap_or(JsVal::Undef);
	let mut out = Vec::new();
	for line in jsv::items(if lines.is_nullish() { &JsVal::Undef } else { lines }) {
		let id = line.get("id").clone();
		let told = aux.lines.as_ref().map(|l| l.get(&jsv::text(&id)).clone()).unwrap_or(JsVal::Undef);
		let n = jsv::num(line.get("segments"));
		let seg = jsv::num(line.get("length")) / n;
		let r = jsv::num(line.get("thick")) / 2.0;
		let pts = jsv::f64s(line.get("points"));
		let mut spans: Vec<Span> = Vec::new();
		let (mut free, mut lowest) = (0.0, f64::INFINITY);
		let mut deep: Vec<Deep> = Vec::new();
		for f in 0..fu {
			let ft = f as f64;
			let base = ft * (n + 1.0) * 3.0;
			let list = if told.is_nullish() {
				Vec::new()
			} else {
				let sp = told.get("spans");
				if sp.is_nullish() {
					return jsv::fail("told.spans is undefined");
				}
				let row = jsv::at(sp, f);
				let all = jsv::items(if row.is_nullish() { &JsVal::Undef } else { &row });
				all.iter().enumerate().filter(|(k, a)| *k == 0 || !jsv::same(all[k - 1].get("i"), a.get("i"))).map(|(_, a)| a.clone()).collect::<Vec<_>>()
			};
			if list.is_empty() {
				free += 1.0;
			}
			let mut i = 0.0;
			while i <= n {
				lowest = min(lowest, pt(&pts, base, i)[1] - r);
				i += 1.0;
			}
			for k in 0..list.len().saturating_sub(1) {
				let (a, b) = (&list[k], &list[k + 1]);
				let (ai, bi) = (jsv::num(a.get("i")), jsv::num(b.get("i")));
				let (pa, pb) = (pt(&pts, base, ai), pt(&pts, base, bi));
				let arc = (bi - ai) * seg;
				let chord = hypot(&[pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]]);
				let mut sag = 0.0;
				let mut i = ai + 1.0;
				while i < bi {
					let u = (i - ai) / (bi - ai);
					sag = max(sag, pa[1] + (pb[1] - pa[1]) * u - pt(&pts, base, i)[1]);
					i += 1.0;
				}
				let key = format!("{} - {}", label(a), label(b));
				let at = match spans.iter().position(|s| s.key == key) {
					Some(x) => x,
					None => {
						spans.push(Span { key: key.clone(), a: label(a), b: label(b), frames: 0.0, first: ft, last: ft, taut: 0.0, over: 0.0, over_at: None, arc: 0.0, sag: 0.0, sag_at: None });
						spans.len() - 1
					}
				};
				let s = &mut spans[at];
				s.frames += 1.0;
				s.last = ft;
				s.arc = max(s.arc, arc);
				if chord >= (1.0 - TAUT) * arc {
					s.taut += 1.0;
				}
				if chord - arc > s.over {
					s.over = chord - arc;
					s.over_at = Some(ft);
				}
				if chord < (1.0 - TAUT) * arc && sag > s.sag {
					s.sag = sag;
					s.sag_at = Some(ft);
				}
			}
			for solid in jsv::items(&solids) {
				let Some(p) = jsv::items(clip.get("props")).into_iter().find(|q| jsv::same(q.get("id"), solid.get("id"))) else { return jsv::fail("p is undefined") };
				let (pos, quat) = (jsv::f64s(p.get("pos")), jsv::f64s(p.get("quat")));
				let m = if pos.len() == 3 { 0 } else { f };
				let gp = |v: &Vec<f64>, k: usize| v.get(k).copied().unwrap_or(f64::NAN);
				let c = [gp(&pos, m * 3), gp(&pos, m * 3 + 1), gp(&pos, m * 3 + 2)];
				let q = [gp(&quat, m * 4), gp(&quat, m * 4 + 1), gp(&quat, m * 4 + 2), gp(&quat, m * 4 + 3)];
				let mut worst = 0.0;
				for b in jsv::items(solid.get("boxes")) {
					let bc0 = q_rotate(q, jsv::vec3(b.get("c")));
					let bc = [bc0[0] + c[0], bc0[1] + c[1], bc0[2] + c[2]];
					let iq = q_conj(q_mul(q, jsv::quat(b.get("q"))));
					let h = jsv::vec3(b.get("h"));
					let mut j = 0.0;
					while j <= 2.0 * n {
						let at = if j % 2.0 != 0.0 {
							let (p1, p2) = (pt(&pts, base, (j - 1.0) / 2.0), pt(&pts, base, (j + 1.0) / 2.0));
							[0, 1, 2].map(|k| (p1[k] + p2[k]) / 2.0)
						} else {
							pt(&pts, base, j / 2.0)
						};
						let l = q_rotate(iq, [at[0] - bc[0], at[1] - bc[1], at[2] - bc[2]]);
						let pen = min_of(&[0, 1, 2].map(|k| h[k] - l[k].abs()));
						worst = max(worst, pen);
						j += 1.0;
					}
				}
				if worst > DEEP {
					let sid = solid.get("id").clone();
					let at = match deep.iter().position(|d| jsv::same(&d.prop, &sid)) {
						Some(x) => x,
						None => {
							deep.push(Deep { prop: sid, mm: 0.0, at: ft, frames: 0.0 });
							deep.len() - 1
						}
					};
					let d = &mut deep[at];
					d.frames += 1.0;
					if worst * 1000.0 > d.mm {
						d.mm = worst * 1000.0;
						d.at = ft;
					}
				}
			}
		}
		let mut inside: Vec<Deep> = deep.into_iter().filter(|d| d.frames >= SEEN || d.at == 0.0 || d.at == ff - 1.0).collect();
		inside.sort_by(|x, y| crate::m::prop_keys::order(y.mm - x.mm));
		let list = |k: &str| if told.is_nullish() { Vec::new() } else { let v = told.get(k); if v.is_nullish() { Vec::new() } else { jsv::items(v) } };
		out.push(Report { id, length: line.get("length").clone(), segments: line.get("segments").clone(), spans, inside: inside.into_iter().next(), jumps: list("jumps"), floor: list("floor"), free, lowest });
	}
	Ok(out)
}

/// `lineLines(clip, aux)`: the tool's lines block: one line per span, per fastening that jumped, per point under the
/// floor, the deepest prop it is in.
pub fn line_lines(clip: &JsVal, aux: &Aux) -> Res<Vec<String>> {
	let report = line_report(clip, aux)?;
	if report.is_empty() {
		return Ok(Vec::new());
	}
	let mut out = vec!["lines (as the engine solved them):".to_string()];
	for r in &report {
		let free = if r.free != 0.0 { format!("no point fastened on {} frames (it falls and lies); ", num_str(r.free)) } else { String::new() };
		out.push(format!("- {}: {} m in {} segments; {free}lowest point {} m over the floor", jsv::text(&r.id), jsv::text(&r.length), jsv::text(&r.segments), n2(r.lowest)));
		for s in &r.spans {
			let taut = if s.taut != 0.0 {
				let over = if s.over > 0.005 { format!(", the two points up to {} m further apart than the {} m of line between them (f{}; drawn that much longer)", n2(s.over), n2(s.arc), s.over_at.map(num_str).unwrap_or("null".into())) } else { String::new() };
				format!("taut on {} of {} frames{over}", num_str(s.taut), num_str(s.frames))
			} else {
				String::new()
			};
			let slack = if s.taut < s.frames { format!("slack{}, sag up to {} m{}", if s.taut != 0.0 { " on the rest" } else { "" }, n2(s.sag), s.sag_at.map(|f| format!(" (f{})", num_str(f))).unwrap_or_default()) } else { String::new() };
			let both: Vec<String> = [taut, slack].into_iter().filter(|x| !x.is_empty()).collect();
			out.push(format!("  - f{}-{} between {} and {}: {}", num_str(s.first), num_str(s.last), s.a, s.b, both.join("; ")));
		}
		for j in &r.jumps {
			out.push(format!("  - f{}: its point at {} m went {} m to {} in one frame (it was not there when fastened)", jsv::text(j.get("f")), jsv::text(j.get("s")), n2(jsv::num(j.get("d"))), jsv::text(j.get("name"))));
		}
		if !r.floor.is_empty() {
			let mut w = r.floor[0].clone();
			for y in r.floor.iter().skip(1) {
				if jsv::num(y.get("d")) > jsv::num(w.get("d")) {
					w = y.clone();
				}
			}
			out.push(format!("  - its point at {} m ({}) was asked under the floor on {} frames, up to {} m (f{}); kept on the floor", jsv::text(w.get("s")), jsv::text(w.get("name")), r.floor.len(), n2(jsv::num(w.get("d"))), jsv::text(w.get("f"))));
		}
		if let Some(d) = &r.inside {
			out.push(format!("  - inside {} up to {} mm on {} frames (f{})", jsv::text(&d.prop), num_str(round(d.mm)), num_str(d.frames), num_str(d.at)));
		}
	}
	Ok(out)
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("lineLines", |call: &mut Call| {
	let mut clip: JsVal = call.arg(0);
	let mut aux: Aux = call.arg(1);
	let result_ = line_lines(&clip, &aux);
	call.done(result_)
	}),
	]
}
