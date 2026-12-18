//! fix/turn.js. A planted flat foot keeps its heading (lane Q1). While both its heel and its ball are planted (QA's
//! definition: under plantH over the ground, qa/ground.js, and still), the foot cannot turn without one of them sliding:
//! a flat foot under the body's weight grips the floor. A turn the channels ask for then (fyaw_<k>, or the body's yaw when
//! fyaw_<k> is not keyed) waits: the foot keeps the heading it planted with until its heel or its toes come up or it
//! lifts, and then eases onto the keyed heading at about TURN_RATE degrees a frame. With the heel up it turns on its ball
//! (slide.rs holds the ball and pivots the foot there), in the air it turns freely. A foot that turns only while a heel
//! or ball is up, and a flat foot that does not turn, are left as they were.

use std::collections::BTreeSet;

use cc_doc::Value;

use super::ease::round4;
use super::ext::{qa_limit, Host, Sole};
use super::take::{n, obj, Out};
use crate::math as jm;

const TURN_RATE: f64 = 6.0;
const DECAY: f64 = 4.0;
const TOL: f64 = 1.0;

fn smooth(t: f64) -> f64 {
	t * t * (3.0 - 2.0 * t)
}

/// holdTurns(out, engine): holds the heading of flat planted feet (fyaw_<k>), eases it onto the keys once a heel or ball
/// is up; re-solves those frames.
pub fn hold_turns<H: Host>(out: &mut Out<H::X>, engine: &mut H) -> Option<Value> {
	let nf = out.n();
	let h = qa_limit("plantH");
	let mut touched = BTreeSet::new();
	let mut order = vec![];
	let mut worst: f64 = 0.0;
	for (k, side) in [("l", "Left"), ("r", "Right")] {
		let fyaw = format!("fyaw_{k}");
		let keyed_name = if out.baked.contains_key(&fyaw) { fyaw.clone() } else { "yaw".to_string() };
		if !out.baked.contains_key(&format!("foot_{k}")) || !out.baked.contains_key(&keyed_name) {
			continue;
		}
		let keyed = out.baked[&keyed_name].clone();
		let sole: Vec<Sole> = (0..nf).map(|i| engine.ground_sole(out, i as i64, side)).collect();
		let down = |i: usize, key: &str| {
			let (a, b) = (sole[i].get(key)[1], sole[i - 1].get(key)[1]);
			a < h && b < h && (a - b).abs() < 0.0005
		};
		let flat = |i: usize| i > 0 && i < nf && down(i, "heel") && down(i, "ball");
		let f0 = out.f0;
		// the keyed heading per frame (a number; a missing one reads NaN, as undefined does in arithmetic)
		let want: Vec<f64> = (0..nf).map(|i| keyed.get((f0 + i as i64) as usize).and_then(|v| v.as_f64()).unwrap_or(f64::NAN)).collect();
		let missing: Vec<bool> = (0..nf).map(|i| keyed.get((f0 + i as i64) as usize).and_then(|v| v.as_f64()).is_none()).collect();
		let mut yaw = want.clone();
		let mut i = 1;
		while i < nf {
			if !flat(i) {
				i += 1;
				continue;
			}
			let held = yaw[i - 1];
			let mut j = i;
			let mut turn: f64 = 0.0;
			while flat(j) {
				turn = jm::max(turn, (yaw[j] - held).abs());
				j += 1;
			}
			// a turn within TOL degrees (the heel moves under 3 mm) is left as it is
			if turn <= TOL {
				i = j;
				continue;
			}
			worst = jm::max(worst, turn);
			for m in i..j {
				yaw[m] = held;
			}
			// then onto the keyed heading, as long as the foot does not plant flat again
			let gap = if j < nf { want[j] - held } else { 0.0 };
			let ease = jm::max(DECAY, jm::ceil(gap.abs() / TURN_RATE));
			let mut m = 0usize;
			while gap != 0.0 && !gap.is_nan() && (m as f64) < ease && j + m < nf && !flat(j + m) {
				yaw[j + m] = want[j + m] - gap * (1.0 - smooth((m as f64 + 1.0) / (ease + 1.0)));
				m += 1;
			}
			i = j;
		}
		// `v !== want[i]`: a NaN the arithmetic made reads moved, a heading that is not there (undefined) does not
		let moved: Vec<bool> = (0..nf).map(|i| !(missing[i] && yaw[i].is_nan()) && !(yaw[i] == want[i])).collect();
		if !moved.iter().any(|m| *m) {
			continue;
		}
		let mut ch = keyed;
		for (i, m) in moved.iter().enumerate() {
			if *m {
				let f = f0 + i as i64;
				ch[f as usize] = Value::Num(yaw[i]);
				if touched.insert(f) {
					order.push(f);
				}
			}
		}
		out.baked.insert(fyaw, ch);
	}
	if touched.is_empty() {
		return None;
	}
	engine.solve(out, &order);
	Some(obj(vec![("frames", n(touched.len() as f64)), ("max", n(round4(worst)))]))
}
