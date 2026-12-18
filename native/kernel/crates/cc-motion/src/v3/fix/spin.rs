//! fix/spin.js. Spin fix (spec.fix.spin): in the air nothing turns the body, so its angular momentum about the centre of
//! mass stays what it left the ground with: a body that tucks spins faster, one that opens out slows (L = I w). Per flight
//! whose keyed root turns MIN_TURN or more between the anchors A (the frame before takeoff) and B (the frame after
//! landing), the root's turn (yaw, pitch, roll) is re-timed along its own path, the limbs keeping their own timing, so
//! that the momentum L(f) = h(f) + J(f) n w(f) stays as near one vector c as a turn about the keyed axis n can (least
//! squares, rates); the keyed total turn from A to B is kept. Where the vector re-time reads over SAME on QA SPIN, the
//! re-time about n alone (axisRates) is solved too, and the vector stands only where keepVector says so; else the axis
//! re-time is kept (fixed.spin.axis). The world targets that ride the body and the knee and elbow poles turn with the
//! root; a foot's fyaw turns with the root's yaw. A flight whose keyed turn turns back by more than BACK_SHARE, whose
//! limbs would turn the root backward, on a rig missing a segment bone, that the re-time would put into what the keyed
//! flight stayed out of (flight_gate.rs) or leave drifting more than before and over SPIN_TOL is left and reported
//! (fixed.spin.left). A run whose hips do not fall (FLOAT) stays for QA's arc hint, as in ballistic.rs.

use cc_doc::Value;

use super::ballistic::{floats, RIDERS};
use super::ext::{add, apply, deg, dot, hyp, mul, rx, ry, rz, scale, sub, tilt_frame, tr, Host, M3, MIN_TURN, SPIN_TOL, V3};
use super::flight_gate::{hit_says, Gate};
use super::take::{n, obj, s, span, v3, vv, Out};
use crate::math as jm;

/// The share of the total turn a keyed turn may run backward and still be one turn.
const BACK_SHARE: f64 = 0.02;
/// QA SPIN's reading by which the vector re-time may read over the axis re-time of the same flight.
const SAME: f64 = 0.02;
const PASSES: usize = 3;
const POLES: [&str; 4] = ["knee_l", "knee_r", "elbow_l", "elbow_r"];

/// keepVector(d, ref): the vector re-time reading d may stand against `ref`: at most SAME over it, and under SPIN_TOL
/// wherever ref is.
pub fn keep_vector(d: f64, rf: f64) -> bool {
	d <= rf + SAME && (d <= SPIN_TOL || rf > SPIN_TOL)
}

/// Euler channels { yaw, pitch, roll } at an absolute frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Euler {
	pub yaw: f64,
	pub pitch: f64,
	pub roll: f64,
}

/// turnOf: the root's world turn from Euler angles.
fn turn(e: Euler) -> M3 {
	mul(ry(e.yaw), mul(rx(e.pitch), rz(e.roll)))
}

/// poleFrame(y, p, r): the frame pose.js reads the poles in: the tilt frame past upright, else the yaw.
fn pole_frame(e: Euler) -> M3 {
	tilt_frame(e.yaw, e.pitch, e.roll).map(|t| t.1).unwrap_or_else(|| ry(e.yaw))
}

/// keyedTurn's answer: the unit axis, the angle along it per frame from A (the monotone envelope), the total.
#[derive(Clone, Debug, PartialEq)]
pub enum KeyedTurn {
	Back,
	Turn { n: V3, theta: Vec<f64>, total: f64 },
}

/// keyedTurn(e, A, B): the keyed turn over A..B, Back when it turns back, None under MIN_TURN. `rv` is
/// qa/inertia.js rotationVector.
pub fn keyed_turn(euler: &dyn Fn(i64) -> Euler, rv: &dyn Fn(M3) -> V3, fa: i64, fb: i64) -> Option<KeyedTurn> {
	let steps: Vec<V3> = ((fa + 1)..=fb).map(|f| rv(mul(turn(euler(f)), tr(turn(euler(f - 1)))))).collect();
	let sum = steps.iter().fold([0.0; 3], |acc, v| add(acc, *v));
	let size = hyp(sum);
	if deg(size) < MIN_TURN {
		return None;
	}
	let nn = [sum[0] / size, sum[1] / size, sum[2] / size];
	let mut theta = vec![0.0];
	for v in &steps {
		let last = theta[theta.len() - 1];
		theta.push(last + dot(*v, nn));
	}
	let total = theta[theta.len() - 1];
	let (mut top, mut back): (f64, f64) = (0.0, 0.0);
	let envelope: Vec<f64> = theta
		.iter()
		.map(|t| {
			top = jm::max(top, *t);
			back = jm::max(back, top - t);
			jm::min(top, total)
		})
		.collect();
	if back > BACK_SHARE * total {
		Some(KeyedTurn::Back)
	} else {
		Some(KeyedTurn::Turn { n: nn, theta: envelope, total })
	}
}

/// frameAtTurn(theta, t): the fractional frame (A-based) where the keyed turn reaches angle t.
pub fn frame_at_turn(theta: &[f64], t: f64) -> f64 {
	let mut i = 1;
	while i < theta.len() - 1 && theta[i] < t {
		i += 1;
	}
	let sp = theta[i] - theta[i - 1];
	(i - 1) as f64 + if sp > 1e-12 { jm::min(1.0, jm::max(0.0, (t - theta[i - 1]) / sp)) } else { 0.0 }
}

/// One air frame's momentum the limbs carry (h) and J n (u).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
	pub h: V3,
	pub u: V3,
}

/// solveLinear(M, y): x of M x = y (Gaussian elimination, partial pivoting).
pub fn solve_linear(m: &[Vec<f64>], y: &[f64]) -> Vec<f64> {
	let nn = y.len();
	let mut a: Vec<Vec<f64>> = m.iter().enumerate().map(|(i, row)| row.iter().copied().chain([y[i]]).collect()).collect();
	for c in 0..nn {
		let mut p = c;
		for (i, row) in a[c..].iter().enumerate() {
			if row[c].abs() > a[p][c].abs() {
				p = c + i;
			}
		}
		a.swap(c, p);
		for r in (c + 1)..nn {
			let k = a[r][c] / a[c][c];
			for j in c..=nn {
				a[r][j] -= k * a[c][j];
			}
		}
	}
	let mut x = vec![0.0; nn];
	for r in (0..nn).rev() {
		let s = a[r][(r + 1)..nn].iter().enumerate().fold(0.0, |s, (j, v)| s + v * x[r + 1 + j]);
		x[r] = (a[r][nn] - s) / a[r][r];
	}
	x
}

/// rates(rows, wt, target): the root's turning speed per air frame (rad/s) that keeps L = h + w u nearest one vector in
/// least squares (weights wt), with sum wt w = target.
pub fn rates(rows: &[Row], wt: &[f64], target: f64) -> Vec<f64> {
	let mut m = vec![vec![0.0; 4]; 4];
	let mut y = vec![0.0, 0.0, 0.0, target];
	for (f, Row { h, u }) in rows.iter().enumerate() {
		let q = dot(*u, *u);
		let uh = dot(*u, *h);
		for i in 0..3 {
			for j in 0..3 {
				m[i][j] += wt[f] * ((if i == j { 1.0 } else { 0.0 }) - (u[i] * u[j]) / q);
			}
			m[i][3] -= (wt[f] * u[i]) / q;
			m[3][i] += (wt[f] * u[i]) / q;
			y[i] += wt[f] * (h[i] - (u[i] * uh) / q);
		}
		m[3][3] += wt[f] / q;
		y[3] += (wt[f] * uh) / q;
	}
	let x = solve_linear(&m, &y);
	let (c, lambda) = ([x[0], x[1], x[2]], x[3]);
	rows.iter().map(|Row { h, u }| (dot(*u, sub(c, *h)) + lambda) / dot(*u, *u)).collect()
}

/// axisRates(rows, wt, target, n): L_n = h_n + I_n w held at one value about the keyed axis n alone.
pub fn axis_rates(rows: &[Row], wt: &[f64], target: f64, nn: V3) -> Vec<f64> {
	let hn: Vec<f64> = rows.iter().map(|r| dot(r.h, nn)).collect();
	let ii: Vec<f64> = rows.iter().map(|r| dot(r.u, nn)).collect();
	let num = rows.iter().enumerate().fold(0.0, |s, (i, _)| s + wt[i] * hn[i] / ii[i]);
	let den = rows.iter().enumerate().fold(0.0, |s, (i, _)| s + wt[i] / ii[i]);
	let l0 = (target + num) / den;
	(0..rows.len()).map(|i| (l0 - hn[i]) / ii[i]).collect()
}

/// footTurned(toe, was, now, D, fy, fp, near): a foot's [fyaw, fpitch] once the body turns by D from `was` to `now`.
pub fn foot_turned(toe: V3, was: Euler, now: Euler, d: M3, fy: f64, fp: f64, near: f64) -> (f64, f64) {
	let r0 = [0.0, toe[1], toe[2]];
	let phi = jm::atan2(-toe[1], toe[2]);
	let (tw, tn) = (tilt_frame(was.yaw, was.pitch, was.roll), tilt_frame(now.yaw, now.pitch, now.roll));
	let x = apply(rx(fp), r0);
	let want = match tw {
		Some((y, r)) => apply(r, apply(ry(fy - y), x)),
		None => apply(ry(fy), x),
	};
	let dd = match tn {
		Some((_, r)) => apply(tr(r), apply(d, want)),
		None => apply(d, want),
	};
	let yaw = tn.map_or(0.0, |t| t.0) + deg(jm::atan2(dd[0], dd[2]));
	(yaw + 360.0 * jm::round((near - yaw) / 360.0), jm::max(-60.0, jm::min(90.0, deg(jm::atan2(-dd[1], jm::hypot2(dd[0], dd[2])) - phi))))
}

/// The original tracks a run re-times from: [channel, values] (None where the JS has none).
type Orig = Vec<(String, Option<Vec<Value>>)>;

fn orig_of<'a>(orig: &'a Orig, ch: &str) -> Option<&'a Vec<Value>> {
	orig.iter().find(|(k, _)| k == ch).and_then(|(_, v)| v.as_ref())
}

fn num_at(track: Option<&Vec<Value>>, f: i64) -> Option<f64> {
	track.and_then(|t| t.get(f as usize)).and_then(|v| v.as_f64())
}

/// retimeFrame(baked, orig, f, u, toes): writes the re-timed turn at absolute frame f: Euler at fractional frame u of the
/// original track, riders, poles and feet turned with it.
fn retime_frame<X: Clone>(out: &mut Out<X>, orig: &Orig, f: i64, u: f64, toes: &[(&str, Option<V3>); 2]) {
	let yaw_len = orig_of(orig, "yaw").map_or(0, |t| t.len()) as i64;
	let lo = jm::floor(u) as i64;
	let hi = (lo + 1).min(yaw_len - 1);
	let t = u - lo as f64;
	let at = |ch: &str, i: i64| num_at(orig_of(orig, ch), i).unwrap_or(f64::NAN);
	let lerp = |ch: &str| at(ch, lo) + (at(ch, hi) - at(ch, lo)) * t;
	let e = Euler { yaw: lerp("yaw"), pitch: lerp("pitch"), roll: lerp("roll") };
	let was = Euler { yaw: at("yaw", f), pitch: at("pitch", f), roll: at("roll", f) };
	let d = mul(turn(e), tr(turn(was)));
	for (ch, v) in [("yaw", e.yaw), ("pitch", e.pitch), ("roll", e.roll)] {
		if let Some(track) = out.baked.get_mut(ch) {
			track[f as usize] = Value::Num(v);
		}
	}
	let root = orig_of(orig, "root").and_then(|t| t.get(f as usize)).and_then(v3).unwrap_or([f64::NAN; 3]);
	for ch in &RIDERS[1..] {
		if let Some(p) = orig_of(orig, ch).and_then(|t| t.get(f as usize)).and_then(v3) {
			out.baked.get_mut(*ch).unwrap()[f as usize] = vv(add(root, apply(d, sub(p, root))));
		}
	}
	let (pw, pn) = (pole_frame(was), pole_frame(e));
	for ch in POLES {
		if let Some(p) = orig_of(orig, ch).and_then(|t| t.get(f as usize)).and_then(v3) {
			out.baked.get_mut(ch).unwrap()[f as usize] = vv(apply(tr(pn), apply(d, apply(pw, p))));
		}
	}
	for (k, toe) in toes {
		let (fyaw, fpitch) = (format!("fyaw_{k}"), format!("fpitch_{k}"));
		let Some(fy) = num_at(orig_of(orig, &fyaw), f) else { continue };
		let fp = num_at(orig_of(orig, &fpitch), f);
		match (fp, toe) {
			(Some(fp), Some(toe)) => {
				let (y, p) = foot_turned(*toe, was, e, d, fy, fp, fy + e.yaw - was.yaw);
				out.baked.get_mut(&fyaw).unwrap()[f as usize] = Value::Num(y);
				out.baked.get_mut(&fpitch).unwrap()[f as usize] = Value::Num(p);
			}
			_ => out.baked.get_mut(&fyaw).unwrap()[f as usize] = Value::Num(fy + e.yaw - was.yaw),
		}
	}
}

/// The Euler channels at absolute frame f, a channel the take has not baked reading 0.
fn euler_at<X: Clone>(out: &Out<X>, f: i64) -> Euler {
	let at = |ch: &str| match out.baked.get(ch) {
		Some(t) => t.get(f as usize).and_then(|v| v.as_f64()).unwrap_or(f64::NAN),
		None => 0.0,
	};
	Euler { yaw: at("yaw"), pitch: at("pitch"), roll: at("roll") }
}

/// measure(out, a, b, n): per air frame a..b the momentum the limbs carry and J n, from the solved frames; None on a rig
/// missing a segment bone.
fn measure<H: Host>(host: &H, out: &Out<H::X>, a: i64, b: i64, nn: V3) -> Option<Vec<Row>> {
	let fps = out.fps.unwrap_or(24.0);
	let f0 = out.f0;
	let mut rows = vec![];
	for i in a..=b {
		let (l, j) = host.momentum_of(out, i, fps)?;
		let f = i + f0;
		let w = dot(host.rotation_vector(mul(turn(euler_at(out, f + 1)), tr(turn(euler_at(out, f - 1))))), nn) * fps / 2.0;
		let u = apply(j, nn);
		rows.push(Row { h: sub(l, scale(u, w)), u });
	}
	Some(rows)
}

struct Attempt {
	why: Option<String>,
	moved: f64,
	d1: f64,
}

/// spinFix(out, engine, runs, gate).
pub fn spin_fix<H: Host>(out: &mut Out<H::X>, engine: &mut H, runs: &[(i64, i64)], gate: &Gate) -> Option<Value> {
	let f0 = out.f0;
	let fps = out.fps.unwrap_or(24.0);
	let sk = out.ctx.sk.clone();
	let mut at: Vec<String> = vec![];
	let mut left: Vec<Value> = vec![];
	let mut axis: Vec<String> = vec![];
	let toes: [(&str, Option<V3>); 2] = [("l", "Left"), ("r", "Right")].map(|(k, side)| {
		let (toe, foot) = (sk.at(&format!("{side}ToeBase")), sk.at(&format!("{side}Foot")));
		(k, match (toe, foot) {
			(Some(t), Some(f)) => Some(sub(sk.rest_world_pos[t], sk.rest_world_pos[f])),
			_ => None,
		})
	});
	if !["yaw", "pitch", "roll"].iter().any(|ch| out.baked.contains_key(*ch)) {
		return None;
	}
	let total_len = out.n() + f0 as usize;
	let (mut frames, mut max, mut before, mut after) = (0i64, 0.0f64, 0.0f64, 0.0f64);
	for &(a, b) in runs {
		let (fa, fb) = (a - 1 + f0, b + 1 + f0);
		let kt = {
			let o: &Out<H::X> = out;
			let h: &H = engine;
			keyed_turn(&|f| euler_at(o, f), &|r| h.rotation_vector(r), fa, fb)
		};
		let Some(kt) = kt else { continue };
		if floats(engine, out, a, b) {
			continue;
		}
		let (tn, theta, total) = match kt {
			KeyedTurn::Back => {
				left.push(obj(vec![("at", s(span(a + f0, b + f0))), ("why", s("the keyed turn turns back inside the flight: left as keyed"))]));
				continue;
			}
			KeyedTurn::Turn { n, theta, total } => (n, theta, total),
		};
		let mut names: Vec<&str> = vec!["yaw", "pitch", "roll"];
		names.extend(RIDERS);
		names.extend(POLES);
		names.extend(["fyaw_l", "fyaw_r", "fpitch_l", "fpitch_r"]);
		let orig: Orig = names
			.iter()
			.map(|ch| {
				let v = match out.baked.get(*ch) {
					Some(t) => Some(t.clone()),
					None if ["yaw", "pitch", "roll"].contains(ch) => Some(vec![Value::Num(0.0); total_len]),
					None => None,
				};
				(ch.to_string(), v)
			})
			.collect();
		if orig_of(&orig, "root").is_none() {
			continue;
		}
		let d0 = engine.run_drift(out, a, b);
		let run_frames: Vec<i64> = (0..=(b - a)).map(|i| a + f0 + i).collect();
		let label = span(a + f0, b + f0);
		// back to the keyed values: every channel this run wrote
		let restore = |out: &mut Out<H::X>, engine: &mut H| {
			for (ch, v) in &orig {
				let Some(v) = v else { continue };
				if let Some(track) = out.baked.get_mut(ch) {
					for f in (a + f0)..=(b + f0) {
						track[f as usize] = v[f as usize].clone();
					}
				}
			}
			engine.solve(out, &run_frames);
		};
		let attempt = |out: &mut Out<H::X>, engine: &mut H, axis_only: bool| -> Attempt {
			let mut moved: f64 = 0.0;
			let mut why: Option<String> = None;
			for _ in 0..PASSES {
				if why.is_some() {
					break;
				}
				let Some(rows) = measure(engine, out, a, b, tn) else {
					why = Some("the rig has no bone for a body segment, so its momentum cannot be read: left as keyed".into());
					break;
				};
				let wt: Vec<f64> = (0..rows.len()).map(|i| if i == 0 || i == rows.len() - 1 { 1.5 } else { 1.0 }).collect();
				let w: Vec<f64> = if axis_only { axis_rates(&rows, &wt, total * fps, tn) } else { rates(&rows, &wt, total * fps) }.into_iter().map(|v| v / fps).collect();
				if w.iter().any(|v| !(*v > 0.0)) {
					why = Some("the limbs alone would turn the root backward: left as keyed".into());
					break;
				}
				let mut ext = vec![w[0]];
				ext.extend(&w);
				ext.push(w[w.len() - 1]);
				let mut th = 0.0;
				for i in 1..ext.len() - 1 {
					th += (ext[i - 1] + ext[i]) / 2.0;
					let f = fa + i as i64;
					let u = fa as f64 + frame_at_turn(&theta, th);
					moved = jm::max(moved, deg(th - theta[i]).abs());
					retime_frame(out, &orig, f, u, &toes);
				}
				engine.solve(out, &run_frames);
			}
			let hit = if why.is_some() { None } else { gate.hit(engine, out, a, b) };
			let d1 = if why.is_some() { 0.0 } else { engine.run_drift(out, a, b) };
			if let Some(hit) = hit {
				why = Some(format!("re-timed, it would {} where the flight did not: left as it was", hit_says(&hit)));
			} else if d1 > d0 && d1 > SPIN_TOL {
				why = Some(format!("re-timed, it would drift more ({} -> {}): left as it was", jm::to_fixed(d0, 3), jm::to_fixed(d1, 3)));
			}
			Attempt { why, moved, d1 }
		};
		// the vector re-time; where it reads over SAME on QA SPIN, the axis re-time too (keepVector)
		let vec_ = attempt(out, engine, false);
		let mut pick = None;
		if vec_.why.is_some() || vec_.d1 > SAME {
			let kept = if vec_.why.is_some() {
				None
			} else {
				let ch: Vec<(String, Vec<Value>)> = orig
					.iter()
					.filter(|(c, v)| v.is_some() && out.baked.contains_key(c))
					.map(|(c, _)| (c.clone(), out.baked[c][(a + f0) as usize..=(b + f0) as usize].to_vec()))
					.collect();
				Some((ch, out.frames[a as usize..=b as usize].to_vec()))
			};
			restore(out, engine);
			let ax = attempt(out, engine, true);
			let rf = if ax.why.is_some() { d0 } else { ax.d1 };
			match kept {
				Some((ch, frs)) if keep_vector(vec_.d1, rf) => {
					for (c, v) in ch {
						let track = out.baked.get_mut(&c).unwrap();
						for (i, x) in v.into_iter().enumerate() {
							track[(a + f0) as usize + i] = x;
						}
					}
					for (i, fr) in frs.into_iter().enumerate() {
						out.frames[a as usize + i] = fr;
					}
				}
				_ => {
					if ax.why.is_none() {
						axis.push(label.clone());
					}
					pick = Some(ax);
				}
			}
		}
		let Attempt { why, moved, d1 } = pick.unwrap_or(vec_);
		if let Some(why) = why {
			restore(out, engine);
			left.push(obj(vec![("at", s(label)), ("why", s(why))]));
			continue;
		}
		before = jm::max(before, d0);
		after = jm::max(after, d1);
		at.push(label);
		frames += b - a + 1;
		max = jm::max(max, moved);
	}
	if at.is_empty() && left.is_empty() {
		return None;
	}
	let mut fields = vec![
		("runs", n(at.len() as f64)),
		("frames", n(frames as f64)),
		("max", n(jm::round(max * 10.0) / 10.0)),
		("drift", Value::Arr(vec![n(jm::round(before * 1000.0) / 1000.0), n(jm::round(after * 1000.0) / 1000.0)])),
		("at", Value::Arr(at.into_iter().map(s).collect())),
	];
	let has_axis = !axis.is_empty();
	if has_axis {
		fields.push(("axis", Value::Arr(axis.into_iter().map(s).collect())));
	}
	if !left.is_empty() {
		fields.push(("left", Value::Arr(left)));
	}
	fields.push((
		"how",
		s(format!(
			"the root's turn re-timed in the air so the angular momentum about the centre of mass stays constant (faster tucked, slower open), the keyed total turn kept{}",
			if has_axis { "; axis: flights held along the turn's axis alone, where holding the whole vector read worse on SPIN" } else { "" }
		)),
	));
	Some(obj(fields))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn solve_linear_solves_a_pivoted_system() {
		// 0 x + y = 2, x + y = 3 -> x = 1, y = 2 (the first row needs the pivot)
		let x = solve_linear(&[vec![0.0, 1.0], vec![1.0, 1.0]], &[2.0, 3.0]);
		assert_eq!(x, vec![1.0, 2.0]);
	}

	#[test]
	fn axis_rates_hold_one_momentum_and_the_total() {
		let nn = [0.0, 1.0, 0.0];
		let rows = vec![Row { h: [0.0; 3], u: [0.0, 2.0, 0.0] }, Row { h: [0.0; 3], u: [0.0, 1.0, 0.0] }];
		let w = axis_rates(&rows, &[1.0, 1.0], 3.0, nn);
		// I w the same, sum w = 3: tucked (I 1) twice as fast as open (I 2)
		assert!((w[0] - 1.0).abs() < 1e-12 && (w[1] - 2.0).abs() < 1e-12, "{w:?}");
		// the vector re-time on a body symmetric about n reads the same
		let v = rates(&rows, &[1.0, 1.0], 3.0);
		assert!((v[0] - 1.0).abs() < 1e-9 && (v[1] - 2.0).abs() < 1e-9, "{v:?}");
	}

	#[test]
	fn frame_at_turn_reads_the_envelope() {
		let theta = [0.0, 1.0, 3.0, 4.0];
		assert_eq!(frame_at_turn(&theta, 0.5), 0.5);
		assert_eq!(frame_at_turn(&theta, 2.0), 1.5);
		assert_eq!(frame_at_turn(&theta, 9.0), 3.0);
	}

	#[test]
	fn keyed_turn_reads_a_yaw_turn() {
		// 0, 20, 40, 60 deg of yaw: one turn about +Y of 60 deg
		let e = |f: i64| Euler { yaw: 20.0 * f as f64, pitch: 0.0, roll: 0.0 };
		// rotation vector of a pure yaw matrix: angle about +Y (rotationVector of ry(d))
		let rv = |r: M3| [0.0, jm::atan2(r[0][2], r[0][0]), 0.0];
		match keyed_turn(&e, &rv, 0, 3) {
			Some(KeyedTurn::Turn { n, theta, total }) => {
				assert_eq!(n, [0.0, 1.0, 0.0]);
				assert_eq!(theta.len(), 4);
				assert!((total - 60f64.to_radians()).abs() < 1e-12);
			}
			other => panic!("{other:?}"),
		}
		// under MIN_TURN: none
		let small = |f: i64| Euler { yaw: 5.0 * f as f64, pitch: 0.0, roll: 0.0 };
		assert_eq!(keyed_turn(&small, &rv, 0, 3), None);
	}

	#[test]
	fn keep_vector_rule() {
		assert!(keep_vector(0.1, 0.09));
		assert!(!keep_vector(0.15, 0.1));
		assert!(keep_vector(0.25, 0.24));
		assert!(!keep_vector(0.21, 0.195));
		assert!(keep_vector(0.25, 0.3));
	}
}
