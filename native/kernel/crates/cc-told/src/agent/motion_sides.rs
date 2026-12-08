//! bin/agent/motion-sides.mjs (57 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact agent_motion_sides
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
#![allow(unused_variables, clippy::all)]
use crate::studio::attach::same_key;
use crate::studio::contacts::{Prop, Row};
use crate::studio::scene::jsx::*;
use cc_motion::math::q_rotate;
use cc_motion::rig::{rig, JOINT_COUNT};
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

const ROWS: usize = 6;
fn r2(v: f64) -> f64 {
	round(v * 100.0) / 100.0 + 0.0
}
fn compass(x: f64, z: f64) -> &'static str {
	if x.abs() >= z.abs() {
		if x >= 0.0 { "+x" } else { "-x" }
	} else if z >= 0.0 {
		"+z"
	} else {
		"-z"
	}
}
fn side_of(v: [f64; 3]) -> &'static str {
	if v[1].abs() >= max2(v[0].abs(), v[2].abs()) {
		if v[1] > 0.0 { "top" } else { "under" }
	} else {
		compass(v[0], v[2])
	}
}
fn normal_of(p: [f64; 3], size: [f64; 3]) -> [f64; 3] {
	let [x, y, z] = p;
	let [w, h, d] = size;
	let sg = |v: f64| { let t = sign(v); if t == 0.0 || t.is_nan() { 1.0 } else { t } };
	let faces = [(x.abs() - w / 2.0, [sg(x), 0.0, 0.0]), (y - h, [0.0, 1.0, 0.0]), (-y, [0.0, -1.0, 0.0]), (z.abs() - d / 2.0, [0.0, 0.0, sg(z)])];
	let mut best = faces[0];
	for f in faces {
		if f.0 > best.0 {
			best = f;
		}
	}
	best.1
}
/// One side row.
#[derive(Clone, Debug)]
pub struct Side {
	pub who: JsVal,
	pub part: String,
	pub sides: Vec<String>,
	pub from: Option<(Vec<String>, [f64; 2])>,
	pub span: String,
}
impl Side {
	pub fn to_js(&self) -> JsVal {
		let mut ob = Ob::new().with("who", self.who.clone()).with("part", s(self.part.clone())).with("sides", strs(&self.sides));
		if let Some((from, m)) = &self.from {
			ob.set("from", strs(from));
			ob.set("m", nums(m));
		}
		ob.with("span", s(self.span.clone())).done()
	}
	pub fn from_js(v: &JsVal) -> Side {
		let m = fl(v.get("m"));
		Side {
			who: v.get("who").clone(),
			part: js_string(v.get("part")),
			sides: arr(v.get("sides")).iter().map(js_string).collect(),
			from: if v.get("from").is_nullish() { None } else { Some((arr(v.get("from")).iter().map(js_string).collect(), [m.first().copied().unwrap_or(f64::NAN), m.get(1).copied().unwrap_or(f64::NAN)])) },
			span: js_string(v.get("span")),
		}
	}
}
/// sidesOf(clip, prop, rows).
pub fn sides_of_rows(clip: &JsVal, prop: &JsVal, rows: &[Row]) -> Vec<Side> {
	let p = Prop::of(prop);
	let size = p.size3();
	let hips_j = rig().index("Hips").unwrap();
	rows.iter()
		.filter(|r| !r.free && r.drawn.is_none())
		.map(|row| {
			let normal = normal_of(row.at, size);
			let body = arr(clip.get("characters")).iter().find(|c| same_key(c.get("id"), &row.who));
			let bpos = body.map(|c| fl(c.get("pos")));
			let (mut sides, mut from): (Vec<String>, Vec<String>) = (vec![], vec![]);
			let mut m = [f64::INFINITY, f64::NEG_INFINITY];
			for &f in &row.frames {
				let sd = side_of(q_rotate(p.frame(f).1, normal)).to_string();
				if !sides.contains(&sd) {
					sides.push(sd);
				}
				let Some(bp) = &bpos else { continue };
				let k = (f * JOINT_COUNT + hips_j) * 3;
				let c = if p.pos.len() > 3 { f * 3 } else { 0 };
				let g = |v: &Vec<f64>, i: usize| v.get(i).copied().unwrap_or(f64::NAN);
				let hips = [g(bp, k) - g(&p.pos, c), g(bp, k + 2) - g(&p.pos, c + 2)];
				let far = hypot(&hips);
				let cp = compass(hips[0], hips[1]).to_string();
				if !from.contains(&cp) {
					from.push(cp);
				}
				m[0] = min2(m[0], far);
				m[1] = max2(m[1], far);
			}
			Side { who: row.who.clone(), part: row.part.clone(), sides, from: if from.is_empty() { None } else { Some((from, m.map(r2))) }, span: if row.from == row.to { format!("f{}", row.from) } else { format!("f{}-{}", row.from, row.to) } }
		})
		.collect()
}
/// `sidesOf(clip, prop, rows)`.
pub fn sides_of(clip: &JsVal, prop: &JsVal, rows: &JsVal) -> Res<JsVal> {
	let rows: Vec<Row> = arr(rows).iter().map(Row::from_js).collect();
	Ok(a(sides_of_rows(clip, prop, &rows).iter().map(Side::to_js).collect()))
}
/// sideLine(label, sides).
pub fn side_line_of(label: &str, sides: &[Side]) -> String {
	let text = |x: &Side| {
		format!(
			"{} {} {}{} {}",
			js_string(&x.who),
			x.part,
			x.sides.iter().map(|sd| if sd == "top" || sd == "under" { sd.clone() } else { format!("{sd} face") }).collect::<Vec<_>>().join(" then "),
			match &x.from { Some((from, m)) => format!(", hips {} {} m", from.join(" then "), if m[0] == m[1] { ns(m[0]) } else { format!("{}-{}", ns(m[0]), ns(m[1])) }), None => String::new() },
			x.span
		)
	};
	let mut parts: Vec<String> = sides.iter().take(ROWS).map(text).collect();
	if sides.len() > ROWS {
		parts.push(format!("{} more", sides.len() - ROWS));
	}
	format!("{label}, world sides met: {}", parts.join("; "))
}
/// `sideLine(label, sides)`.
pub fn side_line(label: &JsVal, sides: &JsVal) -> Res<JsVal> {
	Ok(s(side_line_of(&js_string(label), &arr(sides).iter().map(Side::from_js).collect::<Vec<_>>())))
}
/// travelsOf(clip).
pub fn travels_of_v(clip: &JsVal) -> Vec<JsVal> {
	arr(clip.get("characters"))
		.iter()
		.filter_map(|fig| {
			let pos = fl(fig.get("pos"));
			let (mut x, mut z) = ([f64::INFINITY, f64::NEG_INFINITY], [f64::INFINITY, f64::NEG_INFINITY]);
			let mut k = 0;
			while k + 2 < pos.len() {
				x[0] = min2(x[0], pos[k]);
				x[1] = max2(x[1], pos[k]);
				z[0] = min2(z[0], pos[k + 2]);
				z[1] = max2(z[1], pos[k + 2]);
				k += 3;
			}
			if x[0].is_finite() { Some(o(vec![("id", fig.get("id").clone()), ("x", nums(&x.map(r2))), ("z", nums(&z.map(r2)))])) } else { None }
		})
		.collect()
}
/// `travelsOf(clip)`.
pub fn travels_of(clip: &JsVal) -> Res<JsVal> {
	Ok(a(travels_of_v(clip)))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("sidesOf", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let prop: JsVal = call.arg(1);
			let rows: JsVal = call.arg(2);
			let result_ = sides_of(&clip, &prop, &rows);
			call.done(result_)
		}),
		("sideLine", |call: &mut Call| {
			let label: JsVal = call.arg(0);
			let sides: JsVal = call.arg(1);
			let result_ = side_line(&label, &sides);
			call.done(result_)
		}),
		("travelsOf", |call: &mut Call| {
			let clip: JsVal = call.arg(0);
			let result_ = travels_of(&clip);
			call.done(result_)
		}),
	]
}
