//! qa/gait-observe.js: measured, not judged (output.observations.gait): how a take's walks compare with a person's.
//! Only inside the walks (start to last step, compiler/head-steady.js walkSpans, and the PAD frames after it where the
//! last step lands). A heel strikes where its sole point comes down under QA's plant height. From the strikes: the
//! steps, the cadence, the step length and speed. Over each stride: the share of it that foot is on the ground, and
//! the pelvis's peak-to-peak motion with the stride's own trend taken out: its turn, its obliquity, its rise and fall
//! and its side to side. Warnings past the ranges (RANGES) a person's walk keeps; never a QA group, never qa.ok.
//! Ranges: pelvis rotation 9.5 +-2 SD and obliquity 7.4 +-2 SD degrees (Bruening et al. 2017, 44 adults); cadence
//! normal 100-115, warned outside 80-140; stance 60% of a stride; the hips' rise and fall 2.7-5 cm is provisional.
use super::checks::qa_limit;
use super::ground::{ground_sole, GroundSole};
use super::host::*;
use crate::math as jm;
use cc_doc::Value;

const DEG: f64 = 180.0 / jm::PI;
const PAD: f64 = 12.0;
const MIN_STEPS: usize = 4;
const CADENCE: [f64; 2] = [80.0, 140.0];
const STANCE: [f64; 2] = [0.55, 0.65];
const ROTATION: [f64; 2] = [3.7, 15.3];
const OBLIQUITY: [f64; 2] = [2.4, 12.4];
const VERTICAL: [f64; 2] = [2.7, 5.0];

fn r(x: f64, d: usize) -> f64 {
	let p = [1.0, 10.0, 100.0, 1000.0][d];
	jm::round(x * p) / p
}

pub const GAIT_UNITS: &str = "gait (walks, warnings not QA): cadence [steps/min, normal]; stepLength m; speed m/s; stance [L, R] stride share down; pelvis p-p a stride: rotation, obliquity deg, vertical (range provisional), lateral cm";

/// Peak to peak of xs[a..b] less the line from xs[a] to xs[b].
fn swing(xs: &[f64], a: usize, b: usize) -> f64 {
	let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
	for f in a..=b {
		let v = xs[f] - (xs[a] + ((xs[b] - xs[a]) * (f - a) as f64) / (b - a) as f64);
		lo = jm::min(lo, v);
		hi = jm::max(hi, v);
	}
	hi - lo
}

fn unwrap(xs: &[f64]) -> Vec<f64> {
	let mut o: Vec<f64> = Vec::with_capacity(xs.len());
	for (i, v) in xs.iter().enumerate() {
		let x = if i > 0 { o[i - 1] + (v - xs[i - 1]) - 360.0 * jm::round((v - xs[i - 1]) / 360.0) } else { *v };
		o.push(x);
	}
	o
}

fn mean(xs: &[f64]) -> f64 {
	xs.iter().fold(0.0, |a, b| a + b) / xs.len() as f64
}

/// One stride [a, b]: the pelvis's rotation, obliquity (deg) and vertical, lateral (cm) peak to peak.
fn pelvis_of(yaw: &[f64], tilt: &[f64], hips: &[V3], a: usize, b: usize) -> [f64; 4] {
	let (ax, az) = (hips[a][0], hips[a][2]);
	let (dx, dz) = (hips[b][0] - ax, hips[b][2] - az);
	let d = jm::hypot2(dx, dz);
	let d = if d == 0.0 || d.is_nan() { 1.0 } else { d };
	let side: Vec<f64> = hips.iter().map(|p| ((p[0] - ax) * dz - (p[2] - az) * dx) / d).collect();
	let ys: Vec<f64> = hips.iter().map(|p| p[1]).collect();
	[swing(yaw, a, b), swing(tilt, a, b), 100.0 * swing(&ys, a, b), 100.0 * swing(&side, a, b)]
}

/// observeGait(sk, out, keys) -> observations.gait or None; keys are the compiled keys (walk.js tags their src).
pub fn observe_gait(sk: &Skeleton, out: &dyn Out, keys: &[Value]) -> Option<Value> {
	let frames = out.frames();
	let n = frames.len();
	let f0 = out.f0() as f64;
	let fps = out.fps().unwrap_or(24.0);
	let plant_h = qa_limit("plantH");
	// a retime keeps its keys on fractional frames (fix/retime.js): the spans are frame indices
	let spans: Vec<(usize, usize)> = out
		.walk_spans(keys)
		.into_iter()
		.map(|(a, b)| (jm::max(0.0, jm::round(a - f0)), jm::min(n as f64 - 1.0, jm::round(b - f0) + PAD)))
		.filter(|(a, b)| b > a)
		.map(|(a, b)| (a as usize, b as usize))
		.collect();
	if spans.is_empty() {
		return None;
	}
	let mut sole: [Vec<Option<GroundSole>>; 2] = [vec![None; n], vec![None; n]];
	for &(a, b) in &spans {
		for f in a..=b {
			for (si, side) in ["Left", "Right"].iter().enumerate() {
				if sole[si][f].is_none() {
					sole[si][f] = Some(ground_sole(out, f, side));
				}
			}
		}
	}
	let hips_i = sk.ix("Hips");
	let (lu, ru) = (sk.ix("LeftUpLeg"), sk.ix("RightUpLeg"));
	let hips: Vec<V3> = frames.iter().map(|fr| fr.s.p[hips_i]).collect();
	let line: Vec<V3> = frames.iter().map(|fr| sub(fr.s.p[ru], fr.s.p[lu])).collect();
	let yaw = unwrap(&line.iter().map(|v| jm::atan2(v[0], v[2]) * DEG).collect::<Vec<_>>());
	let tilt: Vec<f64> = line.iter().map(|v| jm::atan2(v[1], jm::hypot2(v[0], v[2])) * DEG).collect();
	let (mut steps, mut time, mut path) = (0usize, 0.0, 0.0);
	let mut stance: [Vec<f64>; 2] = [Vec::new(), Vec::new()];
	let mut pelvis: Vec<[f64; 4]> = Vec::new();
	let at = |si: usize, f: usize| sole[si][f].expect("a sole inside a walk span");
	for &(a, b) in &spans {
		let mut strikes: Vec<usize> = Vec::new();
		for si in 0..2 {
			let mut own = Vec::new();
			for f in a + 1..=b {
				if at(si, f).get("heel")[1] < plant_h && at(si, f - 1).get("heel")[1] >= plant_h {
					own.push(f);
				}
			}
			strikes.extend(&own);
			for i in 1..own.len() {
				let (s0, s1) = (own[i - 1], own[i]);
				let mut down = 0.0;
				for f in s0..s1 {
					down += if jm::min(at(si, f).get("heel")[1], at(si, f).get("ball")[1]) < plant_h { 1.0 } else { 0.0 };
				}
				stance[si].push(down / (s1 - s0) as f64);
				pelvis.push(pelvis_of(&yaw, &tilt, &hips, s0, s1));
			}
		}
		strikes.sort();
		if strikes.len() < 2 {
			continue;
		}
		steps += strikes.len() - 1;
		time += (strikes[strikes.len() - 1] - strikes[0]) as f64 / fps;
		for i in 1..strikes.len() {
			path += jm::hypot2(hips[strikes[i]][0] - hips[strikes[i - 1]][0], hips[strikes[i]][2] - hips[strikes[i - 1]][2]);
		}
	}
	if steps < MIN_STEPS || pelvis.is_empty() {
		return Some(Value::obj(vec![("steps", Value::Num(steps as f64))]));
	}
	let cadence = (steps as f64 / time) * 60.0;
	let st: Vec<Option<f64>> = (0..2).map(|si| if stance[si].is_empty() { None } else { Some(r(mean(&stance[si]), 2)) }).collect();
	let m: Vec<f64> = (0..4).map(|i| mean(&pelvis.iter().map(|p| p[i]).collect::<Vec<_>>())).collect();
	let (rotation, obliquity, vertical, lateral) = (m[0], m[1], m[2], m[3]);
	let mut warnings: Vec<Value> = Vec::new();
	let mut warn = |name: &str, v: f64, [lo, hi]: [f64; 2]| {
		if v < lo {
			warnings.push(Value::str(format!("{name} {} < {}", ns(v), ns(lo))));
		} else if v > hi {
			warnings.push(Value::str(format!("{name} {} > {}", ns(v), ns(hi))));
		}
	};
	warn("cadence", r(cadence, 1), CADENCE);
	for (i, v) in st.iter().enumerate() {
		if let Some(v) = v {
			warn(&format!("stance {}", &"LR"[i..i + 1]), *v, STANCE);
		}
	}
	warn("rotation", r(rotation, 1), ROTATION);
	warn("obliquity", r(obliquity, 1), OBLIQUITY);
	warn("vertical", r(vertical, 2), VERTICAL);
	let opt = |v: Option<f64>| v.map_or(Value::Null, Value::Num);
	Some(Value::obj(vec![
		("steps", Value::Num(steps as f64)),
		("cadence", Value::Arr(vec![Value::Num(r(cadence, 1)), Value::str("100-115")])),
		("stepLength", Value::Num(r(path / steps as f64, 3))),
		("speed", Value::Num(r(path / time, 2))),
		("stance", Value::Arr(vec![opt(st[0]), opt(st[1])])),
		(
			"pelvis",
			Value::obj(vec![
				("rotation", Value::Num(r(rotation, 1))),
				("obliquity", Value::Num(r(obliquity, 1))),
				("vertical", Value::Num(r(vertical, 2))),
				("lateral", Value::Num(r(lateral, 2))),
			]),
		),
		("warnings", Value::Arr(warnings)),
	]))
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn helpers() {
		assert_eq!(unwrap(&[170.0, -170.0, -160.0]), vec![170.0, 190.0, 200.0]);
		assert!((swing(&[0.0, 2.0, 2.0], 0, 2) - 1.0).abs() < 1e-12);
		assert_eq!(r(1.23456, 2), 1.23);
		assert_eq!(mean(&[1.0, 2.0, 3.0]), 2.0);
	}
}
