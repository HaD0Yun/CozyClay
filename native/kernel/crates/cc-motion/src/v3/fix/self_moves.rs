//! fix/self-moves.js. The levers the self repair (self_repair.rs) moves an arm with, and the moves it tries on one frame.
//! An arm on its IK moves its wrist target (ctx.skinPush) or turns its elbow about the shoulder-wrist line (ctx.swivel);
//! pose.js scales both by the arm's IK weight, so a move asks them divided by it. An arm on FK moves by its angles
//! (ctx.fkArm): `out` raises it out from the body and `bend` bends its elbow more (or less). An arm part on its IK takes
//! those as far as it is on FK, so a move asks them as they are, where that part is over FK_MIN.

use std::cell::Cell;
use std::rc::Rc;

use super::ext::{add, len, norm, scale, side_of, sub, turn_weight, Host, V3};
use super::self_hits::{arm_hit, clasp_at, hand_hold, ArmHit, Hold};
use super::take::{num_or, FkArm, Frame, Out};
use crate::math as jm;

const MARGIN: f64 = 0.004;
pub const GAIN: f64 = 0.002;
const PUSH_MAX: f64 = 0.2;
const WIDE_MAX: f64 = 0.3;
const TURN_MAX: f64 = 180.0;
const OUT_MAX: f64 = 45.0;
const BEND_MAX: f64 = 60.0;
const FK_MIN: f64 = 0.05;
const REACH: [f64; 3] = [0.95, 0.85, 0.75];
const PUSHES: [f64; 3] = [1.0, 1.75, 2.5];
const TURNS: [f64; 5] = [15.0, 30.0, 45.0, 60.0, 90.0];
const WIDE: [f64; 3] = [1.0, 1.75, 2.5];
const WIDE_TURNS: [f64; 2] = [120.0, 150.0];
const OUTS: [f64; 4] = [1.0, 1.75, 2.5, 4.0];
const BENDS: [f64; 3] = [1.0, 2.0, 3.0];
const DEG: f64 = 180.0 / std::f64::consts::PI;

/// The levers of a side at a frame, or a move of them: the wrist target offset, the elbow turn and the FK angles.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lever {
	pub push: Option<V3>,
	pub turn: Option<f64>,
	pub out: Option<f64>,
	pub bend: Option<f64>,
}

fn truthy(x: Option<f64>) -> bool {
	x.is_some_and(|v| v != 0.0 && !v.is_nan())
}

/// leverAt(out, k, f).
pub fn lever_at<X: Clone>(out: &Out<X>, k: &str, f: i64) -> Lever {
	let fk = out.ctx.fk_arm.of(k).get(&f);
	Lever { push: out.ctx.skin_push.of(k).get(&f).copied(), turn: out.ctx.swivel.of(k).get(&f).copied(), out: fk.map(|x| x.out), bend: fk.map(|x| x.bend) }
}

/// setLever(out, k, f, v).
pub fn set_lever<X: Clone>(out: &mut Out<X>, k: &str, f: i64, v: Lever) {
	let ctx = &mut out.ctx;
	match v.push {
		Some(p) => {
			ctx.skin_push.of_mut(k).insert(f, p);
		}
		None => {
			ctx.skin_push.of_mut(k).remove(&f);
		}
	}
	if truthy(v.turn) {
		ctx.swivel.of_mut(k).insert(f, v.turn.unwrap());
	} else {
		ctx.swivel.of_mut(k).remove(&f);
	}
	if truthy(v.out) || truthy(v.bend) {
		ctx.fk_arm.of_mut(k).insert(f, FkArm { out: v.out.unwrap_or(0.0), bend: v.bend.unwrap_or(0.0) });
	} else {
		ctx.fk_arm.of_mut(k).remove(&f);
	}
}

/// added(v, mv, tp, ti, tf): levers v with move mv added.
fn added(v: Lever, mv: &Lever, tp: f64, ti: f64, tf: f64) -> Lever {
	Lever {
		push: match mv.push {
			Some(p) => Some(add(v.push.unwrap_or([0.0; 3]), scale(p, tp))),
			None => v.push,
		},
		turn: if truthy(mv.turn) { Some(v.turn.unwrap_or(0.0) + mv.turn.unwrap() * ti) } else { v.turn },
		out: if truthy(mv.out) { Some(v.out.unwrap_or(0.0) + mv.out.unwrap() * tf) } else { v.out },
		bend: if truthy(mv.bend) { Some(v.bend.unwrap_or(0.0) + mv.bend.unwrap() * tf) } else { v.bend },
	}
}

/// weightAt(out, k, j): how far side k's arm is on its IK on frame index j.
fn weight_at<X: Clone>(out: &Out<X>, k: &str, j: usize) -> f64 {
	turn_weight(num_or(&out.frames[j].c, &format!("armw_{k}"), 0.0))
}
/// fkAt(out, k, j): how far it is on FK.
fn fk_at<X: Clone>(out: &Out<X>, k: &str, j: usize) -> f64 {
	1.0 - jm::min(1.0, jm::max(0.0, num_or(&out.frames[j].c, &format!("armw_{k}"), 0.0)))
}
pub fn is_fk(mv: &Lever) -> bool {
	truthy(mv.out) || truthy(mv.bend)
}

/// What apply changed: the levers and solved frames to put back.
pub struct Undo {
	k: String,
	was: Vec<(usize, Lever, Rc<Frame>)>,
}

impl Undo {
	/// undo(): puts back the levers and the solved frames as they were.
	pub fn undo<X: Clone>(self, out: &mut Out<X>) {
		let f0 = out.f0;
		for (j, v, fr) in self.was {
			set_lever(out, &self.k, f0 + j as i64, v);
			out.frames[j] = fr;
		}
	}
}

/// apply(out, engine, k, mv, at): sets move mv on side k at frame indices `at` ([j, share]) and solves them; every frame
/// solved counts on `solved` (the repair's budget).
pub fn apply<H: Host>(out: &mut Out<H::X>, engine: &mut H, solved: &Cell<usize>, k: &str, mv: &Lever, at: &[(usize, f64)]) -> Undo {
	let f0 = out.f0;
	let mut was = vec![];
	for &(j, t0) in at {
		// a wrist push or an FK move fades with the weight that holds the hand; an elbow turn keeps the hand where it is
		let tw = weight_at(out, k, j);
		let ik = tw >= 1e-3;
		let fk = is_fk(mv) && fk_at(out, k, j) >= 1e-3;
		let t = if mv.push.is_some() || fk { t0 * (1.0 - hand_hold(out.spec(), &out.frames[j], f0 + j as i64, k, clasp_at(out, j)).1) } else { t0 };
		let tp = if mv.push.is_some() && ik { t / tw } else { 0.0 };
		let ti = if truthy(mv.turn) && ik { t0 / tw } else { 0.0 };
		let tf = if fk { t } else { 0.0 };
		if !(tp > 0.0 || ti > 0.0 || tf > 0.0) {
			continue;
		}
		let now = lever_at(out, k, f0 + j as i64);
		was.push((j, now, out.frames[j].clone()));
		set_lever(out, k, f0 + j as i64, added(now, mv, tp, ti, tf));
	}
	let frames: Vec<i64> = was.iter().map(|(j, _, _)| f0 + *j as i64).collect();
	solved.set(solved.get() + frames.len());
	engine.solve(out, &frames);
	Undo { k: k.into(), was }
}

/// fkMoves(out, k, i, h, P0, a, e, was, floor): the FK moves of side k for hit h on frame index i.
#[allow(clippy::too_many_arguments)]
fn fk_moves<X: Clone>(out: &Out<X>, k: &str, i: usize, h: &ArmHit, p0: &[V3], a: usize, e: usize, was: &Lever, floor: f64) -> Vec<Lever> {
	let fkw = fk_at(out, k, i);
	let c = &out.frames[i].c;
	let mut moves = vec![];
	let need = h.past + MARGIN;
	let hp = h.p.unwrap_or([f64::NAN; 3]);
	let at = |p: V3, j: usize| jm::max(0.05, len(sub(p, p0[j])));
	let o = (DEG * need) / at(hp, a) / fkw;
	let b = (DEG * need) / at(hp, e) / fkw;
	let part = h.b == Some(out.sk().i(&format!("{}Arm", side_of(k))));
	let ok_out = |x: f64| was.out.unwrap_or(0.0) + x <= OUT_MAX;
	let abend = num_or(c, &format!("abend_{k}"), 0.0);
	let ok_bend = |x: f64| (was.bend.unwrap_or(0.0) + x).abs() <= BEND_MAX && jm::min(floor, abend + was.bend.unwrap_or(0.0)) + x >= 0.0;
	for m in OUTS {
		if ok_out(o * m) {
			moves.push(Lever { out: Some(o * m), ..Default::default() });
		}
	}
	if !part {
		for m in BENDS {
			for sg in [1.0, -1.0] {
				if ok_bend(sg * b * m) {
					moves.push(Lever { bend: Some(sg * b * m), ..Default::default() });
				}
			}
		}
	}
	if !part && ok_out(o) && ok_bend(b) {
		moves.push(Lever { out: Some(o), bend: Some(b), ..Default::default() });
	}
	moves
}

/// A move tried on its frame: whether it clears the hit, how much the elbow and wrist moved, what it took off.
#[derive(Clone, Debug)]
pub struct Tried {
	pub mv: Lever,
	pub clear: bool,
	pub size: f64,
	pub gain: f64,
	n: usize,
}

/// The nearest move that kept the elbow down: its hit then.
#[derive(Clone, Debug)]
pub struct Nearest {
	pub part: Option<String>,
	pub into: Option<String>,
	pub past: f64,
}

/// movesFor's answer: the moves that help, best first, and why none helps.
pub struct Moves {
	pub list: Vec<Tried>,
	pub nearest: Option<Nearest>,
	pub lifts: bool,
}

/// `a || b` over comparator numbers: the first that is not 0 (NaN reads 0).
fn or(v: &[f64]) -> f64 {
	v.iter().copied().find(|x| *x != 0.0 && !x.is_nan()).unwrap_or(0.0)
}

/// movesFor(out, engine, body, k, i, h, known, wider, floor): the moves of side k on frame index i for its hit h, each
/// tried on that frame alone, best first.
#[allow(clippy::too_many_arguments)]
pub fn moves_for<H: Host>(out: &mut Out<H::X>, engine: &mut H, solved: &Cell<usize>, body: &H::Body, k: &str, i: usize, h: &ArmHit, known: Option<&Vec<String>>, wider: bool, floor: f64) -> Moves {
	let sk = out.ctx.sk.clone();
	let side = side_of(k);
	let fr = out.frames[i].clone();
	let was = lever_at(out, k, out.f0 + i as i64);
	let (a, e, w) = (sk.i(&format!("{side}Arm")), sk.i(&format!("{side}ForeArm")), sk.i(&format!("{side}Hand")));
	let p0 = fr.s.p.clone();
	let rise0 = jm::max(0.0, p0[e][1] - p0[a][1]);
	let tw = weight_at(out, k, i);
	let mut moves: Vec<Lever> = vec![];
	let mut wide: Vec<Lever> = vec![];
	// a push that takes the wrist farther from the shoulder than r of the arm's length slides back onto that sphere
	let l = len(sub(p0[e], p0[a])) + len(sub(p0[w], p0[e]));
	let in_reach = |v: V3, r: f64| {
		let to = sub(add(p0[w], v), p0[a]);
		let d = len(to);
		if d > r * l {
			sub(add(p0[a], scale(to, (r * l) / d)), p0[w])
		} else {
			v
		}
	};
	// a push past PUSH_MAX in all is not tried; one of the wider set stops at WIDE_MAX
	let push = |into_wide: bool, mut v: V3, max: f64, moves: &mut Vec<Lever>, wide: &mut Vec<Lever>| {
		let now = scale(was.push.unwrap_or([0.0; 3]), tw);
		let all = len(add(now, v));
		if max > PUSH_MAX && all > max {
			v = sub(scale(add(now, v), max / all), now);
		}
		let dup = moves.iter().chain(wide.iter()).any(|x| x.push.is_some_and(|p| len(sub(p, v)) < 1e-6));
		if !dup && len(add(now, v)) <= max + 1e-12 {
			let m = Lever { push: Some(v), ..Default::default() };
			if into_wide {
				wide.push(m);
			} else {
				moves.push(m);
			}
		}
	};
	let past = h.past;
	let hp = h.p.unwrap_or([f64::NAN; 3]);
	let skip = h.b.map(|b| engine.body_skip(body, b)).unwrap_or_default();
	if tw >= 0.05 && h.hold.is_none() {
		if let Some(nrm) = engine.body_normal(body, &fr.s, hp, &skip) {
			for m in PUSHES {
				for r in REACH {
					push(false, in_reach(scale(nrm, m * (past + MARGIN)), r), PUSH_MAX, &mut moves, &mut wide);
				}
			}
		}
	}
	// the wider set, tried where none of those clears the frame: the wrist over the skin rather than into it (forward,
	// up, out to the arm's side and between, as well as along the normal), by the depth times the lever from the shoulder
	// to the hit, up to WIDE_MAX in all, and the elbow turned farther
	if wider && tw >= 0.05 && h.hold.is_none() {
		let nrm = engine.body_normal(body, &fr.s, hp, &skip);
		let yaw = (num_or(&fr.c, "yaw", 0.0) * std::f64::consts::PI) / 180.0;
		let fwd = [jm::sin(yaw), 0.0, jm::cos(yaw)];
		let sd = scale([jm::cos(yaw), 0.0, -jm::sin(yaw)], if k == "l" { 1.0 } else { -1.0 });
		let lever = jm::min(3.0, l / jm::max(0.1, len(sub(hp, p0[a]))));
		let mut dirs: Vec<V3> = nrm.into_iter().collect();
		dirs.extend([fwd, [0.0, 1.0, 0.0], sd, norm(add(fwd, [0.0, 1.0, 0.0])), norm(add(fwd, sd))]);
		for m in WIDE {
			for d in &dirs {
				for r in REACH {
					push(true, in_reach(scale(*d, m * lever * (past + MARGIN)), r), WIDE_MAX, &mut moves, &mut wide);
				}
			}
		}
	}
	if tw >= 0.05 {
		let cur = was.turn.unwrap_or(0.0) * tw;
		for d in TURNS {
			for sg in [1.0, -1.0] {
				if (cur + sg * d).abs() <= TURN_MAX {
					moves.push(Lever { turn: Some(sg * d), ..Default::default() });
				}
			}
		}
		if wider {
			for d in WIDE_TURNS {
				for sg in [1.0, -1.0] {
					if (cur + sg * d).abs() <= TURN_MAX {
						wide.push(Lever { turn: Some(sg * d), ..Default::default() });
					}
				}
			}
		}
	}
	// a hand the take holds (on the body, on an anchor, a grasp or a contact) keeps its place: no FK move
	if fk_at(out, k, i) >= FK_MIN && (h.hold.is_none() || h.hold == Some(Hold::Fk)) {
		moves.extend(fk_moves(out, k, i, h, &p0, a, e, &was, floor));
	}
	// why none helps: the nearest of those that keep the elbow down (its hit then), and whether one that would help lifts it
	let mut nearest: Option<Nearest> = None;
	let mut lifts = false;
	let mut tried = |list: &[Lever], out: &mut Out<H::X>, engine: &mut H| -> Vec<Tried> {
		let mut keep = vec![];
		for mv in list {
			let undo = apply(out, engine, solved, k, mv, &[(i, 1.0)]);
			let p = out.frames[i].s.p.clone();
			let hit = arm_hit(engine, out, body, i, k, known);
			let past = hit.as_ref().map_or(f64::NEG_INFINITY, |x| x.past);
			let size = len(sub(p[e], p0[e])) + len(sub(p[w], p0[w]));
			let gain = h.past - past;
			let high = p[e][1] - p[a][1] > rise0 + 1e-9;
			undo.undo(out);
			if high {
				lifts = lifts || past <= 0.0 || gain >= GAIN;
			} else if let Some(hit) = &hit {
				if nearest.as_ref().is_none_or(|nb| past < nb.past) {
					nearest = Some(Nearest { part: hit.part.clone(), into: hit.into.clone(), past });
				}
			}
			if !high && (past <= 0.0 || gain >= GAIN) {
				keep.push(Tried { mv: *mv, clear: past <= 0.0, size, gain, n: 0 });
			}
		}
		keep
	};
	let mut ok = tried(&moves, out, engine);
	if wider && !ok.iter().any(|m| m.clear) {
		let more = tried(&wide, out, engine);
		ok.extend(more);
	}
	for (n, m) in ok.iter_mut().enumerate() {
		m.n = n;
	}
	// ties keep the order tried (deterministic)
	ok.sort_by(|p, q| {
		let b = |x: bool| if x { 1.0 } else { 0.0 };
		let inner = if p.clear { p.size - q.size } else { or(&[q.gain - p.gain, p.size - q.size]) };
		let v = or(&[b(q.clear) - b(p.clear), inner, p.n as f64 - q.n as f64]);
		v.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
	});
	Moves { list: ok, nearest, lifts }
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn added_scales_each_lever_by_its_share() {
		let v = Lever { push: Some([0.01, 0.0, 0.0]), turn: Some(10.0), ..Default::default() };
		let mv = Lever { push: Some([0.0, 0.02, 0.0]), turn: Some(15.0), ..Default::default() };
		let a = added(v, &mv, 0.5, 2.0, 1.0);
		assert_eq!(a.push, Some([0.01, 0.01, 0.0]));
		assert_eq!(a.turn, Some(40.0));
		assert_eq!(a.out, None);
		let fk = added(Lever::default(), &Lever { out: Some(5.0), ..Default::default() }, 0.0, 0.0, 0.5);
		assert_eq!(fk.out, Some(2.5));
	}

	#[test]
	fn or_takes_the_first_number_that_decides() {
		assert_eq!(or(&[0.0, f64::NAN, -2.0, 5.0]), -2.0);
		assert_eq!(or(&[0.0, 0.0]), 0.0);
	}
}
