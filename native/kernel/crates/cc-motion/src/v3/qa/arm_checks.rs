//! qa/arm-checks.js: QA ARM warnings (lane arm): an elbow that reads awkward while the hand works, though nothing
//! collides or breaks. A working arm (on its IK, or a hand a keyed carry leads, compiler/hold.js) is read on each frame
//! in the chest's frame, the hand not overhead (the wrist below the top of the head plus OVERHEAD):
//!   over the head  the elbow above the head's centre: the upper arm wraps over the head
//!   high           the upper arm more than HIGH deg from hanging (90 level): the elbow over the shoulder
//!   wing           the upper arm more than WING deg out to the side in the chest's frontal plane with the hand
//!                  within NEAR m of the trunk's axis: the elbow flared out while the hand works by the body
//! Runs of at least MIN frames on a side (gaps of GAP at most) make one line, worst first, at most LINES of them in
//! qa.warnings. They are warnings, not QA groups: they never fail a take, repair does not chase them, and the output
//! budget keeps them after every group (report.js). Each says the frames, the side and the spec change that fixes it:
//! on a keyed carry the object's keys there (lean FACE_LEAN; with that, the pos lower and nearer the chest), on an IK
//! arm the elbow pole (elbow_<side>, body frame: x out to the character's left, -y down, z forward).
use super::host::*;
use crate::math as jm;
use cc_doc::Value;

const HIGH: f64 = 105.0;
const WING: f64 = 75.0;
const NEAR: f64 = 0.3;
const OVERHEAD: f64 = 0.1;
const MIN: usize = 4;
const GAP: i64 = 6;
const LINES: usize = 2;
const WORKS: f64 = 0.5;
const DEG: f64 = 180.0 / jm::PI;

fn sides(k: &str) -> &'static str {
	if k == "l" {
		"Left"
	} else {
		"Right"
	}
}
fn order(kind: &str) -> u8 {
	match kind {
		"over the head" => 0,
		"high" => 1,
		_ => 2,
	}
}

/// What an arm reads like: { kind, deg, held }.
#[derive(Clone, Debug, PartialEq)]
pub struct ArmPose {
	pub kind: &'static str,
	pub deg: f64,
	pub held: bool,
}

/// What the arm of side k reads like on solved frame { s, diag, c }, or None (not working, or natural).
pub fn arm_pose(sk: &Skeleton, fr: &Frame, k: &str) -> Option<ArmPose> {
	let (s, diag, c) = (&fr.s, &fr.diag, &fr.c);
	let hold = get(diag, &format!("hold_{k}"));
	let held = num(get(hold, "w")).unwrap_or(0.0) > WORKS && !truthy(get(hold, "second"));
	if !held && !(num(get(c, &format!("armw_{k}"))).unwrap_or(0.0) > WORKS) {
		return None;
	}
	let side = sides(k);
	let (sh, el_, wr) = (s.p[sk.ix(&format!("{side}Arm"))], s.p[sk.ix(&format!("{side}ForeArm"))], s.p[sk.ix(&format!("{side}Hand"))]);
	let chest = sk.i("Spine2").unwrap_or_else(|| sk.ix("Hips"));
	let up = carried(sk, s, chest, [0.0, 1.0, 0.0]);
	let out = scale(carried(sk, s, chest, [1.0, 0.0, 0.0]), if k == "l" { 1.0 } else { -1.0 });
	let head = bone_point(s, sk.ix("Head"), sk.landmarks.head_centre);
	if dot(sub(wr, head), up) > sk.landmarks.head_radii[1] + OVERHEAD {
		return None;
	}
	let v = sub(el_, sh);
	let el = jm::acos(clamp(-dot(v, up) / len(v), -1.0, 1.0)) * DEG;
	let flare = jm::atan2(dot(v, out), -dot(v, up)) * DEG;
	if dot(sub(el_, head), up) > 0.0 {
		return Some(ArmPose { kind: "over the head", deg: el, held });
	}
	if el > HIGH {
		return Some(ArmPose { kind: "high", deg: el, held });
	}
	let axis = sub(wr, s.p[sk.ix("Spine")]);
	let across = len(sub(axis, scale(up, dot(axis, up))));
	if flare > WING && across < NEAR {
		return Some(ArmPose { kind: "wing", deg: flare, held });
	}
	None
}

/// The keyed carry hand k holds and its keys within timeline frames f0..f1, else the one nearest f: (id, picks).
fn carry_at(out: &dyn Out, k: &str, f0: f64, f1: f64, f: f64) -> Option<(String, Vec<(usize, Value)>)> {
	let spec = out.spec();
	for (id, o) in out.keyed_entries(spec) {
		if s(get(get(get(spec, "props"), &super::goals::vstr(get(&o, "prop"))), "hand")) != Some(k) {
			continue;
		}
		let entry = out.hold_entry(&id).unwrap_or_else(|| o.clone());
		let keys = arr(get(&entry, "keys")).to_vec();
		let kf = |key: &Value| out.time_map(num(get(key, "f")).unwrap_or(f64::NAN));
		let within: Vec<(usize, Value)> = keys.iter().enumerate().filter(|(_, key)| kf(key) >= f0 && kf(key) <= f1).map(|(i, key)| (i, key.clone())).collect();
		let mut near = 0;
		for j in 0..keys.len() {
			if (kf(&keys[j]) - f).abs() < (kf(&keys[near]) - f).abs() {
				near = j;
			}
		}
		let picks = if within.is_empty() { vec![(near, keys.get(near).cloned().unwrap_or(Value::Null))] } else { within };
		return Some((id, picks));
	}
	None
}

fn r2(v: f64) -> f64 {
	jm::round(v * 100.0) / 100.0
}
fn listed(id: &str, picks: &[(usize, Value)]) -> String {
	picks.iter().map(|(i, key)| format!("objects.{id}.keys[{i}] (f{})", super::goals::vstr(get(key, "f")))).collect::<Vec<_>>().join(", ")
}

/// One run of awkward frames on a side.
#[derive(Clone, Debug)]
struct Run {
	k: &'static str,
	kind: &'static str,
	held: bool,
	first: i64,
	worst: i64,
	last: i64,
	deg: f64,
	n: usize,
	mouth: bool,
}

/// The spec change that fixes run g (see the header).
fn fix_for(sk: &Skeleton, out: &dyn Out, g: &Run) -> String {
	let k = g.k;
	let sx = if k == "l" { 1.0 } else { -1.0 };
	let c = if g.held { carry_at(out, k, g.first as f64, g.last as f64, g.worst as f64) } else { None };
	if let Some((id, picks)) = c {
		let lean: Vec<(usize, Value)> = picks.iter().filter(|(_, key)| truthy(get(key, "aim")) && !num(get(key, "lean")).is_some_and(|l| l >= FACE_LEAN)).cloned().collect();
		if !lean.is_empty() {
			return format!("give {} lean {} (tips the aim to the hand's side, the elbow stays down)", listed(&id, &lean), ns(FACE_LEAN));
		}
		// lower, and nearer the chest across the ground, read on the frame of the run's worst key
		let n = out.frames().len() as f64;
		let fi = jm::max(0.0, jm::min(n - 1.0, jm::round((g.worst - out.f0()) as f64))) as usize;
		let fr = &out.frames()[fi];
		let p = v3(get(&picks[0].1, "pos")).unwrap_or([f64::NAN; 3]);
		let chest = sk.i("Spine2").unwrap_or_else(|| sk.ix("Hips"));
		let to = sub(fr.s.p[chest], p);
		let h = jm::hypot2(to[0], to[2]);
		let h = if h == 0.0 || h.is_nan() { 1.0 } else { h };
		return format!("move {} pos by [{}, -0.08, {}] (lower, nearer the chest)", listed(&id, &picks), ns(r2((0.05 * to[0]) / h)), ns(r2((0.05 * to[2]) / h)));
	}
	// the pole in the body frame: down, a little out, and for a hand by the face in front of the chest
	let wing = g.kind == "wing";
	let pole = if wing { [r2(0.1 * sx), -1.0, 0.2] } else { [r2(0.3 * sx), -1.0, if g.mouth { 0.35 } else { -0.2 }] };
	format!(
		"key elbow_{k} [{}] from f{} to f{} (down{}{})",
		pole.iter().map(|x| ns(*x)).collect::<Vec<_>>().join(", "),
		g.first,
		g.last,
		if wing { " and in" } else { " and a little out" },
		if g.mouth { ", in front of the chest" } else { "" }
	)
}

fn words(kind: &str) -> &'static str {
	match kind {
		"over the head" => "upper arm wraps over the head",
		"high" => "elbow over the shoulder",
		_ => "elbow flared out to the side",
	}
}

/// ARM warning lines of a compile (out.frames solved; frames absolute with out.f0): the worst LINES runs, worst first.
/// [] when every working arm reads natural.
pub fn arm_warnings(sk: &Skeleton, out: &dyn Out) -> Vec<String> {
	let mut runs: Vec<Run> = Vec::new();
	let f0 = out.f0();
	let head = sk.ix("Head");
	for k in ["l", "r"] {
		let mut run: Option<Run> = None;
		let close = |run: &mut Option<Run>, runs: &mut Vec<Run>| {
			if let Some(r) = run.take() {
				if r.n >= MIN {
					runs.push(r);
				}
			}
		};
		for (i, fr) in out.frames().iter().enumerate() {
			let a = arm_pose(sk, fr, k);
			let f = i as i64 + f0;
			if let Some(r) = &run {
				if f - r.last > GAP || a.as_ref().is_some_and(|a| a.held != r.held) {
					close(&mut run, &mut runs);
				}
			}
			let Some(a) = a else { continue };
			let mouth = len(sub(fr.s.p[sk.ix(&format!("{}Hand", sides(k)))], bone_point(&fr.s, head, sk.landmarks.mouth))) < 0.25;
			let r = run.get_or_insert(Run { k, kind: a.kind, held: a.held, first: f, worst: f, last: f, deg: a.deg, n: 0, mouth: false });
			r.last = f;
			r.n += 1;
			r.mouth = r.mouth || mouth;
			if order(a.kind) < order(r.kind) || (a.kind == r.kind && a.deg > r.deg) {
				r.kind = a.kind;
				r.deg = a.deg;
				r.worst = f;
			}
		}
		close(&mut run, &mut runs);
	}
	runs.sort_by(|a, b| order(a.kind).cmp(&order(b.kind)).then(b.n.cmp(&a.n)));
	runs.iter()
		.take(LINES)
		.map(|g| format!("ARM arm_{} {} f{}-f{} (worst f{}, upper arm {}deg {}): {}", g.k, words(g.kind), g.first, g.last, g.worst, ns(jm::round(g.deg)), if g.kind == "wing" { "out" } else { "up" }, fix_for(sk, out, g)))
		.collect()
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn pole_text() {
		assert_eq!(r2(0.3 * -1.0), -0.3);
		assert_eq!(listed("cup", &[(2, cc_doc::json::parse(r#"{"f":40}"#).unwrap())]), "objects.cup.keys[2] (f40)");
		assert_eq!(words("wing"), "elbow flared out to the side");
	}
}
