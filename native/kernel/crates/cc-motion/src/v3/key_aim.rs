//! src/motion3/key-aim.js (C16): aim keys. A held-object key may give aim [x, y, z], the world direction the object's +Y
//! points, with an optional roll (degrees about that direction), in place of the quaternion rot. An aim key turns the
//! object the shortest way from where the plain carry holds it at that key's frame onto aim, then by roll.
//! Without roll the key takes the roll the arm holds most easily: ROLLS candidate rolls scored by the strain of the arm
//! (hold.js holdCost), a pass over the keys in order picks one per key with a light price on how far the object turns
//! from the key before, and a golden-section search settles each pick within its step. The quaternion is rounded to
//! 1e-5 and kept on the hemisphere of the key before it. lean (degrees) lets the compiler lean aim itself up to that
//! far: the aim and AZIMUTHS directions leaned lean/2 and lean, each at every roll, scored the same way.
use crate::v3::compiler::math::{add, cross, norm, scale, sub, Q4 as Q, V as V3};
use crate::v3::compiler::quat::{arc_quat, axis_quat, qdot, qmul, qnorm, qrot};
use crate::v3::jsv;
use cc_doc::math as m;

const ROLLS: usize = 24;
const STEP: f64 = 360.0 / ROLLS as f64;
const TURN: f64 = 0.2;
const GOLDEN: usize = 12;
const AZIMUTHS: usize = 8;

fn round5(v: f64) -> f64 {
	m::round(v * 1e5) / 1e5
}
/// The turn between two unit quaternions, radians.
fn turn(a: Q, b: Q) -> f64 {
	2.0 * m::acos(jsv::min(1.0, qdot(a, b).abs()))
}

/// One key as key-aim reads it: its frame's pos, aim (or rot), roll and lean.
#[derive(Clone, Debug, Default)]
pub struct AimKey {
	pub pos: V3,
	pub aim: Option<V3>,
	pub rot: Option<Q>,
	pub roll: Option<f64>,
	pub lean: Option<f64>,
}

/// Where a leaning key puts the object: a lean pivots about the object's top (its +Y end, `top` m above its base
/// pivot), so a cup's rim stays where aim put it; any other key's pos.
pub fn lean_pos(key: &AimKey, q: Q, top: f64) -> V3 {
	match key.aim {
		Some(aim) if key.lean.map_or(false, |l| l > 0.0) && top > 0.0 => add(key.pos, scale(sub(norm(aim), qrot(q, [0.0, 1.0, 0.0])), top)),
		_ => key.pos,
	}
}

/// aim d and the directions leaned lean/2 and lean deg from it toward AZIMUTHS sides.
fn leaned_aims(d: V3, lean: f64) -> Vec<V3> {
	let side = norm(cross(d, if d[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }));
	let up = cross(d, side);
	let mut out = vec![d];
	for deg in [lean / 2.0, lean] {
		for j in 0..AZIMUTHS {
			let a = (2.0 * m::PI * j as f64) / AZIMUTHS as f64;
			let t = (jsv::min(deg, 45.0) * m::PI) / 180.0;
			let w = add(scale(side, m::cos(a)), scale(up, m::sin(a)));
			out.push(norm(add(scale(d, m::cos(t)), scale(w, m::sin(t)))));
		}
	}
	out
}

/// A candidate: its quaternion, cost, roll, and for a leaning key the direction it rolls about.
#[derive(Clone)]
struct Cand {
	q: Q,
	cost: f64,
	r: f64,
	rolled: Option<usize>,
	fixed_roll: bool,
}

/// The pick per key: DP over candidates per key, a TURN price on the squared turn between neighbours.
fn chain(cands: &[Vec<Cand>]) -> Vec<usize> {
	let mut best: Vec<(f64, isize)> = cands[0].iter().map(|c| (c.cost, -1)).collect();
	let mut back = vec![best.clone()];
	for i in 1..cands.len() {
		best = cands[i].iter().map(|c| {
			let mut pick = (f64::INFINITY, -1isize);
			for (j, p) in cands[i - 1].iter().enumerate() {
				let t = back[i - 1][j].0 + TURN * turn(p.q, c.q).powi(2);
				if t < pick.0 {
					pick = (t, j as isize);
				}
			}
			(pick.0 + c.cost, pick.1)
		}).collect();
		back.push(best.clone());
	}
	let mut picks = vec![0usize; cands.len()];
	let mut j = (0..best.len()).fold(0, |mm, k| if best[k].0 < best[mm].0 { k } else { mm }) as isize;
	for i in (0..cands.len()).rev() {
		picks[i] = j as usize;
		j = back[i][j as usize].1;
	}
	picks
}

/// Golden-section search of f on [lo, hi].
fn golden(f: &dyn Fn(f64) -> f64, lo: f64, hi: f64) -> f64 {
	let g = (m::sqrt(5.0) - 1.0) / 2.0;
	let (mut a, mut b) = (lo, hi);
	let mut c = b - g * (b - a);
	let mut d = a + g * (b - a);
	let (mut fc, mut fd) = (f(c), f(d));
	for _ in 0..GOLDEN {
		if fc < fd {
			b = d;
			d = c;
			fd = fc;
			c = b - g * (b - a);
			fc = f(c);
		} else {
			a = c;
			c = d;
			fc = fd;
			d = a + g * (b - a);
			fd = f(d);
		}
	}
	(a + b) / 2.0
}

/// How each key resolves before the pick.
enum At {
	Fixed(Q),
	/// rolls about this aim: q(r) = axisQuat(d, r) * q0
	Rolled(V3, Q),
	/// leaning: the rolled forms of each leaned direction, and the given roll
	Leans(Vec<(V3, Q)>, Option<f64>),
}

fn rolled(form: &(V3, Q), r: f64) -> Q {
	qmul(axis_quat(form.0, r), form.1)
}

/// The rot of each key (keys sorted by f): a rot key's own, an aim key's resolved quaternion [x, y, z, w]. plain(i) is
/// the rotation the plain carry gives the object at key i's frame (asked for aim keys only). strain(i, q), when given,
/// is the arm's cost of holding key i at rotation q; it picks the roll of aim keys that give none.
pub fn key_rots(keys: &[AimKey], plain: &dyn Fn(usize) -> Q, strain: Option<&dyn Fn(usize, Q) -> f64>) -> Vec<Q> {
	if keys.is_empty() {
		return Vec::new();
	}
	let mut at: Vec<At> = keys.iter().enumerate().map(|(i, k)| {
		let Some(aim) = k.aim else { return At::Fixed(qnorm(k.rot.unwrap_or([f64::NAN; 4]))) };
		let from = qnorm(plain(i));
		let aimed = |d: V3| (d, qmul(arc_quat(norm(qrot(from, [0.0, 1.0, 0.0])), d), from));
		if k.lean.map_or(false, |l| l > 0.0) && strain.is_some() {
			return At::Leans(leaned_aims(norm(aim), k.lean.unwrap()).into_iter().map(aimed).collect(), k.roll);
		}
		let form = aimed(norm(aim));
		if k.roll.is_some() || strain.is_none() {
			// `k.roll ? rolled(k.roll) : rolled(0)`
			At::Fixed(rolled(&form, k.roll.filter(|r| *r != 0.0 && !r.is_nan()).unwrap_or(0.0)))
		} else {
			At::Rolled(form.0, form.1)
		}
	}).collect();
	let rolls_of = |roll: Option<f64>| -> Vec<f64> { match roll { Some(r) => vec![r], None => (0..ROLLS).map(|j| j as f64 * STEP - 180.0).collect() } };
	let mut lean_forms: Vec<Vec<(V3, Q)>> = vec![Vec::new(); keys.len()];
	let cands: Vec<Vec<Cand>> = at.iter().enumerate().map(|(i, a)| match a {
		At::Fixed(q) => vec![Cand { q: *q, cost: 0.0, r: 0.0, rolled: None, fixed_roll: false }],
		At::Leans(forms, roll) => {
			lean_forms[i] = forms.clone();
			let s = strain.unwrap();
			forms.iter().enumerate().flat_map(|(fi, form)| rolls_of(*roll).into_iter().map(move |r| {
				let q = rolled(form, r);
				Cand { q, cost: s(i, q), r, rolled: Some(fi), fixed_roll: roll.is_some() }
			})).collect()
		}
		At::Rolled(d, q0) => {
			let s = strain.unwrap();
			(0..ROLLS).map(|j| {
				let r = j as f64 * STEP - 180.0;
				let q = rolled(&(*d, *q0), r);
				Cand { q, cost: s(i, q), r, rolled: None, fixed_roll: false }
			}).collect()
		}
	}).collect();
	let picks = chain(&cands);
	let chosen: Vec<Cand> = cands.iter().enumerate().map(|(i, c)| c[picks[i]].clone()).collect();
	// a leaning key keeps the direction it picked; its roll is refined below like any other (unless given)
	for i in 0..at.len() {
		if let At::Leans(..) = at[i] {
			let c = &chosen[i];
			at[i] = if c.fixed_roll { At::Fixed(c.q) } else { let f = lean_forms[i][c.rolled.unwrap()]; At::Rolled(f.0, f.1) };
		}
	}
	let mut rots = Vec::new();
	let mut prev: Option<Q> = None;
	for (i, a) in at.iter().enumerate() {
		if keys[i].aim.is_none() {
			rots.push(keys[i].rot.unwrap_or([f64::NAN; 4]));
			if let At::Fixed(q) = a {
				prev = Some(*q);
			}
			continue;
		}
		let q = match a {
			At::Fixed(q) => *q,
			At::Rolled(d, q0) => {
				let s = strain.unwrap();
				let form = (*d, *q0);
				let near: Vec<&Cand> = [i.checked_sub(1).and_then(|j| chosen.get(j)), chosen.get(i + 1)].into_iter().flatten().collect();
				let f = |r: f64| {
					let qr = rolled(&form, r);
					s(i, qr) + near.iter().fold(0.0, |sum, n| sum + TURN * turn(n.q, qr).powi(2))
				};
				rolled(&form, golden(&f, chosen[i].r - STEP / 2.0, chosen[i].r + STEP / 2.0))
			}
			At::Leans(..) => unreachable!(),
		};
		let mut q = q.map(round5);
		if let Some(p) = prev {
			if qdot(q, p) < 0.0 {
				q = q.map(|v| -v);
			}
		}
		rots.push(q);
		prev = Some(qnorm(q));
	}
	rots
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn aims_turn_plus_y_onto_aim() {
		let keys = vec![
			AimKey { pos: [0.0, 1.0, 0.0], rot: Some([0.0, 0.0, 0.0, 1.0]), ..Default::default() },
			AimKey { pos: [0.0, 1.0, 0.0], aim: Some([1.0, 0.0, 0.0]), roll: Some(0.0), ..Default::default() },
		];
		let rots = key_rots(&keys, &|_| [0.0, 0.0, 0.0, 1.0], None);
		let y = qrot(rots[1], [0.0, 1.0, 0.0]);
		assert!((y[0] - 1.0).abs() < 1e-4 && y[1].abs() < 1e-4);
		// a strain that prefers a roll near 90 deg: the pick and the golden refinement land there
		let strain = |_: usize, q: Q| { let z = qrot(q, [0.0, 0.0, 1.0]); (z[1] - 1.0).powi(2) };
		let keys = vec![AimKey { pos: [0.0, 1.0, 0.0], aim: Some([1.0, 0.0, 0.0]), ..Default::default() }];
		let rots = key_rots(&keys, &|_| [0.0, 0.0, 0.0, 1.0], Some(&strain));
		let z = qrot(rots[0], [0.0, 0.0, 1.0]);
		assert!(z[1] > 0.999, "{z:?}");
	}
}
