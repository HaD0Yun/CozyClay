//! Figure look: mannequin.js, with its proportion tables mannequin-shapes.js.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/lowvis/looks/mannequin.js 109`: the jointed wooden figure of a drawing class (`man`, `woman`), every part a
//!   loft in rest world space, a dark core at each joint and an engraved centre line on the torso
//! - `src/lowvis/looks/mannequin-shapes.js 168` (MAN, WOMAN)
//!
//! Measured by: through looks (module cases looks.jsonl).
use crate::look_loft::{loft, ribbon, End, FrontPoint, Row, Section, Spec, POINTS};
use crate::look_parts::{attach, create_joint_rig, loose, rest_of};
use crate::looks::{color_lerp, color_style, rig17, to_fixed, Graph, Kind, Look, Mat, Poser, Rgb, V3};
use cc_doc::math as m;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Figure {
	Man,
	Woman,
}

const UP: V3 = [0.0, 1.0, 0.0];
const FRONT: V3 = [0.0, 0.0, 1.0];
const ORIGIN: V3 = [0.0; 3];
const GREY_BOX: &str = "#c2c6c8";
const JOINT_GREY: &str = "#45484b";
const LEAN: f64 = 0.12;
const JOINT_LEAN: f64 = 0.06;
const END_TONE: f64 = 0.8;
const LINE_TONE: f64 = 0.6;
const PEG: [[f64; 2]; 5] = [[-0.97, 0.26], [-0.84, 0.55], [-0.6, 0.8], [-0.3, 0.955], [0.0, 1.0]];

fn reach(joint: &str) -> [f64; 2] {
	match joint {
		"ForeArm" => [0.042, 0.04],
		"Hand" => [0.036, 0.04],
		"Leg" => [0.036, 0.04],
		_ => [0.0, 0.04],
	}
}
fn parent_of(joint: &str) -> &'static str {
	match joint {
		"ForeArm" => "Arm",
		"Hand" => "ForeArm",
		"Leg" => "UpLeg",
		_ => "Leg",
	}
}

// ---- mannequin-shapes.js

fn fixed4(x: f64) -> f64 {
	to_fixed(x, 4).parse().unwrap()
}
fn at(k: usize) -> f64 {
	(2.0 * m::PI * k as f64) / POINTS as f64
}
/// `egg(a, bf, bb, nf, nb)`
fn egg(a: f64, bf: f64, bb: f64, nf: f64, nb: f64) -> Vec<f64> {
	(0..POINTS)
		.map(|k| {
			let c = m::cos(at(k));
			let s = m::sin(at(k)).abs();
			let (b, n) = if c >= 0.0 { (bf, nf) } else { (bb, nb) };
			fixed4(m::pow(m::pow(s / a, n) + m::pow(c.abs() / b, n), -1.0 / n))
		})
		.collect()
}
/// `block(a, bf, bb, c, cb, ab)`
fn block(a: f64, bf: f64, bb: f64, c: f64, cb: f64, ab: f64) -> Vec<[f64; 2]> {
	let k = 1.0 - std::f64::consts::FRAC_1_SQRT_2;
	let half = [[bf, 0.0], [bf, a - c], [bf - c * k, a - c * k], [bf - c, a], [-bb + cb, ab], [-bb + cb * k, ab - cb * k], [-bb, 0.0]];
	let mut out: Vec<[f64; 2]> = half.to_vec();
	out.extend(half[1..6].iter().rev().map(|&[u, v]| [u, -v]));
	out.into_iter().map(|[u, v]| [fixed4(u), fixed4(v)]).collect()
}
fn row(t: f64, os: f64, of: f64, shape: Section) -> Row {
	Row { t, os, of, shape }
}
/// `slab(y, a, zf, zb, c, cb, ab)`
fn slab(y: f64, a: f64, zf: f64, zb: f64, c: f64, cb: Option<f64>, ab: Option<f64>) -> Row {
	row(y, 0.0, (zf + zb) / 2.0, Section::Points(block(a, (zf - zb) / 2.0, (zf - zb) / 2.0, c, cb.unwrap_or(c), ab.unwrap_or(a))))
}
fn sl(y: f64, a: f64, zf: f64, zb: f64, c: f64) -> Row {
	slab(y, a, zf, zb, c, None, None)
}
/// `oval(y, a, zf, zb, nf, nb)`
fn oval(y: f64, a: f64, zf: f64, zb: f64, nf: f64, nb: Option<f64>) -> Row {
	row(y, 0.0, (zf + zb) / 2.0, Section::Radii(egg(a, (zf - zb) / 2.0, (zf - zb) / 2.0, nf, nb.unwrap_or(nf))))
}
/// `bust(row, s, cleft)`
fn bust(r: Row, s: f64, cleft: f64) -> Row {
	let Section::Points(mut p) = r.shape else { unreachable!() };
	p[0][0] += s - cleft;
	p[1][0] += s;
	p[11][0] += s;
	p[2][0] += s * 0.5;
	p[10][0] += s * 0.5;
	row(r.t, r.os, r.of, Section::Points(p))
}
const ROUND: f64 = 2.3;
/// A limb row [t, width, depth, offsetSide, offsetFront, corner].
type LimbRow = (f64, f64, f64, f64, f64, f64);
fn lr(t: f64, w: f64, d: f64) -> LimbRow {
	(t, w, d, 0.0, 0.0, 0.0)
}
/// `limb(rows, kw, kd)`
fn limb(rows: &[LimbRow], kw: f64, kd: f64) -> Vec<Row> {
	rows.iter()
		.map(|&(t, w, d, os, of, c)| {
			let shape = if c != 0.0 { Section::Points(block((w * kw) / 2.0, (d * kd) / 2.0, (d * kd) / 2.0, c * kw.min(kd), c * kw.min(kd), (w * kw) / 2.0)) } else { Section::Radii(egg((w * kw) / 2.0, (d * kd) / 2.0, (d * kd) / 2.0, ROUND, ROUND)) };
			row(t, os * kw, of, shape)
		})
		.collect()
}
/// `sole(rows, kw, kt)`: rows [t, width, height, offsetSide].
fn sole(rows: &[[f64; 4]], kw: f64, kt: f64) -> Vec<Row> {
	rows.iter().map(|&[t, w, h, os]| row(t * kt, os, h * 0.42, Section::Radii(egg((w * kw) / 2.0, h * 0.58, h * 0.42, 3.0, 7.0)))).collect()
}
/// `ball(c, len, w, d, k)`
fn ball(c: f64, len: f64, w: f64, d: f64, k: f64) -> Vec<Row> {
	[-78.0, -60.0, -40.0, -20.0, 0.0, 20.0, 40.0, 60.0, 78.0]
		.iter()
		.map(|&deg| {
			let r = (deg * m::PI) / 180.0;
			let q = (m::cos(r) * k) / 2.0;
			row((c + (len / 2.0) * m::sin(r)) * k, 0.0, 0.0, Section::Radii(egg(w * q, d * q, d * q, 2.0, 2.0)))
		})
		.collect()
}
const HEAD_Y: f64 = 1.67;
const HEAD_Z: f64 = -0.012;
/// `sized(rows, k)`
fn sized(rows: &[Row], k: f64) -> Vec<Row> {
	rows.iter()
		.map(|r| {
			let shape = match &r.shape {
				Section::Radii(v) => Section::Radii(v.iter().map(|x| x * k).collect()),
				Section::Points(v) => Section::Points(v.iter().map(|[a, b]| [a * k, b * k]).collect()),
			};
			row(HEAD_Y + (r.t - HEAD_Y) * k, r.os * k, HEAD_Z + (r.of - HEAD_Z) * k, shape)
		})
		.collect()
}

fn head() -> Vec<Row> {
	vec![
		oval(1.538, 0.028, 0.05, -0.004, 2.2, None),
		oval(1.558, 0.054, 0.072, -0.034, 2.3, None),
		oval(1.598, 0.07, 0.088, -0.076, 2.5, Some(2.1)),
		oval(1.648, 0.078, 0.095, -0.1, 2.6, Some(2.1)),
		oval(1.692, 0.08, 0.094, -0.106, 2.6, Some(2.1)),
		oval(1.732, 0.073, 0.081, -0.098, 2.4, Some(2.1)),
		oval(1.756, 0.056, 0.058, -0.076, 2.2, None),
		oval(1.77, 0.03, 0.026, -0.042, 2.0, None),
		oval(1.774, 0.012, 0.006, -0.018, 2.0, None),
	]
}
fn ear() -> Vec<Row> {
	limb(&[(1.618, 0.01, 0.02, 0.0765, -0.016, 0.0), (1.641, 0.013, 0.03, 0.0785, -0.02, 0.0), (1.664, 0.01, 0.022, 0.0785, -0.023, 0.0)], 1.0, 1.0)
}
const NECK: [LimbRow; 3] = [(1.47, 0.062, 0.064, 0.0, -0.04, 0.0), (1.53, 0.056, 0.058, 0.0, -0.03, 0.0), (1.6, 0.056, 0.058, 0.0, -0.012, 0.0)];
const COLLAR: [LimbRow; 2] = [(1.494, 0.096, 0.086, 0.0, -0.035, 0.0), (1.51, 0.09, 0.08, 0.0, -0.034, 0.0)];
fn shin_rows() -> Vec<LimbRow> {
	vec![lr(0.02, 0.082, 0.088), (0.036, 0.104, 0.114, 0.0, -0.003, 0.0), (0.056, 0.116, 0.13, 0.001, -0.006, 0.0), (0.12, 0.122, 0.14, 0.002, -0.01, 0.0), (0.27, 0.08, 0.098, 0.0, -0.01, 0.0), (0.36, 0.068, 0.082, 0.0, -0.007, 0.0), (0.42, 0.068, 0.08, 0.0, -0.005, 0.0)]
}
const FOOT: [[f64; 4]; 6] = [[0.0, 0.062, 0.05, 0.0], [0.022, 0.08, 0.08, 0.0], [0.07, 0.088, 0.09, 0.0], [0.11, 0.094, 0.078, 0.002], [0.225, 0.104, 0.04, 0.005], [0.262, 0.096, 0.03, 0.004]];
const CAP: [LimbRow; 6] = [(-0.058, 0.05, 0.06, 0.008, 0.006, 0.0), (-0.04, 0.092, 0.106, 0.01, 0.008, 0.0), (-0.008, 0.116, 0.132, 0.012, 0.01, 0.0), (0.05, 0.12, 0.136, 0.012, 0.01, 0.0), (0.115, 0.114, 0.128, 0.01, 0.008, 0.0), (0.135, 0.108, 0.12, 0.009, 0.008, 0.0)];
const UPPER_ARM: [LimbRow; 3] = [(0.0, 0.094, 0.1, 0.004, 0.0, 0.0), (0.1, 0.09, 0.096, 0.003, 0.0, 0.0), (0.252, 0.078, 0.082, 0.0, 0.001, 0.0)];
const FORE_ARM: [LimbRow; 3] = [(0.028, 0.09, 0.096, 0.0, 0.0, 0.0), (0.062, 0.102, 0.11, 0.002, 0.0, 0.0), (0.272, 0.058, 0.068, 0.0, 0.0, 0.0)];
const HAND: [f64; 4] = [0.078, 0.115, 0.085, 0.1];

/// One part of a table: { rows, start, end, hard, line, heel }.
#[derive(Debug, Clone)]
pub struct PartDef {
	pub rows: Vec<Row>,
	pub start: End,
	pub end: End,
	pub hard: Vec<f64>,
	pub line: Option<[f64; 2]>,
	pub heel: f64,
}
fn def(rows: Vec<Row>, start: End, end: End) -> PartDef {
	PartDef { rows, start, end, hard: vec![], line: None, heel: 0.0 }
}
fn flat(rows: Vec<Row>) -> PartDef {
	def(rows, End::Flat, End::Flat)
}
fn cut(rows: Vec<Row>) -> PartDef {
	def(rows, End::Cut, End::Cut)
}

pub struct Table {
	pub head: PartDef,
	pub ear: PartDef,
	pub neck: PartDef,
	pub collar: PartDef,
	pub abdomen: PartDef,
	pub ribcage: PartDef,
	pub pelvis: PartDef,
	pub thigh: PartDef,
	pub shin: PartDef,
	pub foot: PartDef,
	pub cap: PartDef,
	pub upper_arm: PartDef,
	pub fore_arm: PartDef,
	pub hand: PartDef,
	/// ForeArm, Hand, Leg, Foot
	pub cores: [(&'static str, f64); 4],
}

pub fn man() -> Table {
	Table {
		head: flat(head()),
		ear: flat(ear()),
		neck: flat(limb(&NECK, 1.0, 1.0)),
		collar: flat(limb(&COLLAR, 1.0, 1.0)),
		abdomen: PartDef { line: Some([1.096, 1.182]), ..flat(vec![sl(1.035, 0.06, 0.05, -0.05, 0.03), sl(1.06, 0.098, 0.082, -0.084, 0.04), sl(1.09, 0.106, 0.09, -0.092, 0.042), sl(1.14, 0.098, 0.07, -0.086, 0.04), sl(1.185, 0.09, 0.046, -0.076, 0.034), sl(1.215, 0.08, 0.04, -0.07, 0.03), sl(1.24, 0.05, 0.02, -0.05, 0.024)]) },
		ribcage: PartDef { hard: vec![1.335], line: Some([1.2, 1.47]), ..def(vec![sl(1.185, 0.1, 0.056, -0.086, 0.03), sl(1.335, 0.132, 0.118, -0.114, 0.04), sl(1.46, 0.152, 0.096, -0.12, 0.042), sl(1.48, 0.14, 0.086, -0.114, 0.044), sl(1.5, 0.086, 0.036, -0.096, 0.04)], End::Cut, End::Flat) },
		pelvis: PartDef { hard: vec![1.04], line: Some([0.915, 1.082]), ..def(vec![slab(0.9, 0.03, 0.098, -0.078, 0.02, Some(0.03), Some(0.078)), sl(1.04, 0.12, 0.1, -0.106, 0.042), sl(1.064, 0.114, 0.098, -0.1, 0.042), sl(1.068, 0.117, 0.101, -0.103, 0.045), sl(1.09, 0.117, 0.101, -0.103, 0.045)], End::Flat, End::Cut) },
		thigh: def(limb(&[(-0.056, 0.07, 0.08, 0.002, 0.0, 0.0), (-0.032, 0.112, 0.128, 0.003, 0.0, 0.0), (0.0, 0.136, 0.162, 0.004, -0.006, 0.05), (0.05, 0.148, 0.192, 0.006, -0.006, 0.045), (0.24, 0.121, 0.151, 0.003, -0.002, 0.038), (0.418, 0.094, 0.108, 0.0, 0.002, 0.03)], 1.0, 1.0), End::Flat, End::Cut),
		shin: cut(limb(&shin_rows(), 1.0, 1.0)),
		foot: PartDef { heel: 0.062, ..flat(sole(&FOOT, 1.0, 1.0)) },
		cap: def(limb(&CAP, 1.0, 1.0), End::Flat, End::Cut),
		upper_arm: def(limb(&UPPER_ARM, 1.0, 1.0), End::Flat, End::Cut),
		fore_arm: cut(limb(&FORE_ARM, 1.0, 1.0)),
		hand: flat(ball(HAND[0], HAND[1], HAND[2], HAND[3], 1.0)),
		cores: [("ForeArm", 0.037), ("Hand", 0.017), ("Leg", 0.024), ("Foot", 0.02)],
	}
}

pub fn woman() -> Table {
	Table {
		head: flat(sized(&head(), 0.96)),
		ear: flat(sized(&ear(), 0.96)),
		neck: flat(limb(&NECK, 0.88, 0.88)),
		collar: flat(limb(&COLLAR, 0.88, 0.88)),
		abdomen: PartDef { line: Some([1.1, 1.196]), ..flat(vec![sl(1.04, 0.056, 0.048, -0.05, 0.028), sl(1.065, 0.094, 0.08, -0.084, 0.04), sl(1.094, 0.104, 0.088, -0.09, 0.042), sl(1.15, 0.086, 0.066, -0.08, 0.038), sl(1.2, 0.076, 0.046, -0.066, 0.032), sl(1.23, 0.066, 0.04, -0.06, 0.028), sl(1.255, 0.042, 0.02, -0.044, 0.02)]) },
		ribcage: PartDef {
			hard: vec![1.305],
			line: Some([1.215, 1.47]),
			..def(vec![sl(1.2, 0.086, 0.056, -0.076, 0.028), bust(sl(1.305, 0.109, 0.094, -0.098, 0.038), 0.004, 0.0), bust(sl(1.35, 0.116, 0.1, -0.106, 0.04), 0.03, 0.012), sl(1.41, 0.125, 0.094, -0.112, 0.04), sl(1.46, 0.13, 0.08, -0.114, 0.04), sl(1.48, 0.12, 0.07, -0.108, 0.042), sl(1.5, 0.076, 0.03, -0.092, 0.036)], End::Cut, End::Flat)
		},
		pelvis: PartDef { line: Some([0.897, 1.086]), ..def(vec![slab(0.882, 0.03, 0.096, -0.082, 0.02, Some(0.032), Some(0.085)), sl(0.985, 0.158, 0.1, -0.118, 0.056), sl(1.035, 0.142, 0.1, -0.112, 0.052), sl(1.066, 0.112, 0.097, -0.099, 0.046), sl(1.07, 0.115, 0.1, -0.102, 0.049), sl(1.094, 0.115, 0.1, -0.102, 0.049)], End::Flat, End::Cut) },
		thigh: def(limb(&[(-0.056, 0.07, 0.08, 0.004, 0.0, 0.0), (-0.032, 0.114, 0.126, 0.008, 0.0, 0.0), (0.0, 0.142, 0.16, 0.012, -0.006, 0.055), (0.06, 0.166, 0.188, 0.02, -0.004, 0.055), (0.24, 0.128, 0.15, 0.012, 0.002, 0.042), (0.418, 0.092, 0.102, 0.0, 0.006, 0.03)], 1.0, 1.0), End::Flat, End::Cut),
		shin: cut(limb(&shin_rows(), 0.96, 0.96)),
		foot: PartDef { heel: 0.062, ..flat(sole(&FOOT, 0.96, 0.95)) },
		cap: def(limb(&CAP, 0.86, 0.86), End::Flat, End::Cut),
		upper_arm: def(limb(&UPPER_ARM, 0.88, 0.88), End::Flat, End::Cut),
		fore_arm: cut(limb(&FORE_ARM, 0.92, 0.92)),
		hand: flat(ball(HAND[0], HAND[1], HAND[2], HAND[3], 0.92)),
		cores: [("ForeArm", 0.032), ("Hand", 0.015), ("Leg", 0.022), ("Foot", 0.019)],
	}
}

// ---- mannequin.js

struct Laid {
	joint: String,
	dark: bool,
	line: Option<[f64; 2]>,
	spec: Spec,
}

fn layout_parts(shape: &Table) -> Vec<Laid> {
	let mut list = vec![];
	let mut part = |joint: &str, d: &PartDef, origin: V3, axis: V3, side: V3, front: V3, dark: bool| {
		list.push(Laid { joint: joint.into(), dark, line: d.line, spec: Spec { origin, axis, side, front, rows: d.rows.clone(), hard: d.hard.clone(), start: d.start, end: d.end, end_tone: END_TONE } });
	};
	let col = ([0.0; 3], UP, [1.0, 0.0, 0.0], FRONT);
	part("Head", &shape.head, col.0, col.1, col.2, col.3, false);
	for k in [1.0, -1.0] {
		let ear = PartDef { rows: shape.ear.rows.iter().map(|r| Row { os: r.os * k, ..r.clone() }).collect(), ..shape.ear.clone() };
		part("Head", &ear, col.0, col.1, col.2, col.3, false);
	}
	part("Neck", &shape.neck, col.0, col.1, col.2, col.3, false);
	part("Spine2", &shape.collar, col.0, col.1, col.2, col.3, true);
	part("Spine2", &shape.ribcage, col.0, col.1, col.2, col.3, false);
	part("Spine", &shape.abdomen, col.0, col.1, col.2, col.3, false);
	part("Hips", &shape.pelvis, col.0, col.1, col.2, col.3, false);
	let rig = rig17();
	for side in ["Left", "Right"] {
		let out = [if side == "Left" { 1.0 } else { -1.0 }, 0.0, 0.0];
		let j = |n: &str| rest_of(&format!("{side}{n}"));
		let toward = |a: V3, b: V3| [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
		let name = |n: &str| format!("{side}{n}");
		part(&name("UpLeg"), &shape.thigh, j("UpLeg"), toward(j("UpLeg"), j("Leg")), out, FRONT, false);
		part(&name("Leg"), &shape.shin, j("Leg"), toward(j("Leg"), j("Foot")), out, FRONT, false);
		let ankle = j("Foot");
		part(&name("Foot"), &shape.foot, [ankle[0], 0.0, ankle[2] - shape.foot.heel], FRONT, out, UP, false);
		part(&name("Arm"), &shape.cap, j("Arm"), toward(j("Arm"), j("ForeArm")), UP, FRONT, false);
		part(&name("Arm"), &shape.upper_arm, j("Arm"), toward(j("Arm"), j("ForeArm")), UP, FRONT, false);
		part(&name("ForeArm"), &shape.fore_arm, j("ForeArm"), toward(j("ForeArm"), j("Hand")), UP, FRONT, false);
		let tip = rig.tip(&name("Hand"));
		part(&name("Hand"), &shape.hand, j("Hand"), toward(j("Hand"), tip), UP, FRONT, false);
		for (joint, r) in shape.cores {
			let arm = joint == "ForeArm" || joint == "Hand";
			let child = if joint == "Hand" { tip } else { j(if joint == "ForeArm" { "Hand" } else { "Foot" }) };
			let peg = |reach_: f64| {
				let mut rows: Vec<[f64; 2]> = PEG.to_vec();
				rows.push([reach_ / r, 1.0]);
				def(rows.iter().map(|[t, k]| Row { t: t * r, os: 0.0, of: 0.0, shape: Section::Radii(vec![k * r; POINTS]) }).collect(), End::Flat, End::Flat)
			};
			let sideways = if arm { UP } else { out };
			let rc = reach(joint);
			if rc[0] != 0.0 {
				part(&name(joint), &peg(rc[0]), j(joint), toward(j(joint), child), sideways, FRONT, true);
			}
			let parent = parent_of(joint);
			part(&name(parent), &peg(rc[1]), j(joint), toward(j(joint), j(parent)), sideways, FRONT, true);
		}
	}
	list
}

/// `between(points, t0, t1)`
fn between(points: &[FrontPoint], t0: f64, t1: f64) -> Vec<FrontPoint> {
	let mix = |a: V3, b: V3, k: f64| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
	let at = |a: &FrontPoint, b: &FrontPoint, t: f64| {
		let k = (t - a.t) / (b.t - a.t);
		FrontPoint { p: mix(a.p, b.p, k), n: mix(a.n, b.n, k), t }
	};
	let mut out = vec![];
	for i in 0..points.len().saturating_sub(1) {
		let (a, b) = (&points[i], &points[i + 1]);
		if b.t <= t0 || a.t >= t1 {
			continue;
		}
		if out.is_empty() {
			out.push(if a.t < t0 { at(a, b, t0) } else { *a });
		}
		out.push(if b.t > t1 { at(a, b, t1) } else { *b });
	}
	out
}

type Built = Vec<(String, bool, crate::looks::Geometry, Option<crate::looks::Geometry>)>;

/// `geometries(shape)`: the parts' lofts and engraved lines, built once per table and shared (the JS's `built` map).
fn geometries(figure: Figure) -> &'static Built {
	static BUILT: [std::sync::OnceLock<Built>; 2] = [std::sync::OnceLock::new(), std::sync::OnceLock::new()];
	BUILT[figure as usize].get_or_init(|| {
		let shape = match figure {
			Figure::Man => man(),
			Figure::Woman => woman(),
		};
		layout_parts(&shape)
			.into_iter()
			.map(|p| {
				let (geometry, front) = loft(&p.spec);
				let strip = p.line.map(|[t0, t1]| ribbon(&between(&front, t0, t1), 0.004, 0.0006, LINE_TONE));
				(p.joint, p.dark, geometry, strip)
			})
			.collect()
	})
}

/// `mannequin(shape, { tint })`
pub fn build(figure: Figure, tint: Rgb) -> Look {
	let mut g = Graph::default();
	let (root, joints) = create_joint_rig(&mut g);
	let matte = |base: &str, k: f64| Mat { vertex_colors: true, ..Mat::standard(color_lerp(color_style(base).unwrap(), tint, k), 0.7, 0.0) };
	let body_mat = matte(GREY_BOX, LEAN);
	let engraved = g.material(Mat { vertex_colors: true, side: 2, ..Mat::standard(body_mat.color, 0.9, 0.0) }.offset(-2.0, -2.0));
	let body = g.material(body_mat);
	let dark = g.material(matte(JOINT_GREY, JOINT_LEAN));
	for (joint, is_dark, geometry, strip) in geometries(figure) {
		let geo = g.geometry(geometry.clone());
		let mesh = loose(&mut g, Kind::Mesh, geo, if *is_dark { dark } else { body });
		attach(&mut g, &joints, joint, mesh, ORIGIN);
		if let Some(s) = strip {
			let geo = g.geometry(s.clone());
			let line = loose(&mut g, Kind::Mesh, geo, engraved);
			attach(&mut g, &joints, joint, line, ORIGIN);
			g.nodes[line].cast_shadow = false;
		}
	}
	Look { graph: g, root, poser: Poser::Joints { joints, hands: None } }
}

/// The module against the JS original's records: measured through looks (looks.jsonl, the man and woman cases).
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	crate::looks::check(inputs).into_iter().filter(|r| r.case.contains(" man ") || r.case.contains(" woman ")).collect()
}
