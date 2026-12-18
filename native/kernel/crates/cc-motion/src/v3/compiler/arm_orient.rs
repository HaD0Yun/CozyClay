//! src/motion3/compiler/arm-orient.js: the arm turns a held object, not the wrist alone. The elbow's swivel about the
//! shoulder-wrist axis (a soft minimum over POLES poles), the forearm's twist share and the wrist's rest within its
//! limits; analytic on the pose (no bone moves).
use super::limbs::{back_of, fold_point, palm_axes};
use super::math::{add, align, apply, clamp, cross, dot, len, mat_from_quat, mul, norm, quat_from_mat, scale, sub, t, M3, V3};
use super::quat::{qconj, qexp, qlog, qmul};
use super::skeleton::{Skeleton, State};
use crate::math as jm;

/// [lo, hi] degrees per wrist turn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
	pub twist: [f64; 2],
	pub flex: [f64; 2],
	pub dev: [f64; 2],
}
impl Limits {
	pub fn of(&self, k: &str) -> [f64; 2] {
		match k {
			"twist" => self.twist,
			"flex" => self.flex,
			_ => self.dev,
		}
	}
}
/// Wrist limits in degrees, relative to the hand at rest on the forearm (twist: the forearm's turn).
pub const WRIST_LIMITS: Limits = Limits { twist: [-85.0, 85.0], flex: [-70.0, 70.0], dev: [-35.0, 20.0] };
/// The comfortable part of each range (what observations.wrist counts frames past).
pub const WRIST_COMFORT: Limits = Limits { twist: [-50.0, 50.0], flex: [-40.0, 40.0], dev: [-25.0, 15.0] };
/// The share of the turn about the forearm the forearm bone takes (the hand takes the rest).
pub const FOREARM_SHARE: f64 = 0.5;
/// The direction an arm's elbow points at rest, carried by the bones (pose.js, twoBone).
pub const ELBOW_REST: V3 = [0.0, 0.0, -1.0];
const POLES: usize = 72;
const TEMP: f64 = 0.02;
const OVER: f64 = 400.0;
const PULL: f64 = 0.5;
fn swing() -> f64 {
	100.0 / (180.0 / jm::PI)
}
fn deg() -> f64 {
	180.0 / jm::PI
}
const SHOULDER_COMFORT: f64 = 70.0;
const SHOULDER_SPAN: f64 = 30.0;
const SHOULDER_PRICE: f64 = 2.0;

/// What the hand needs from neutral, degrees, with the flex and deviation axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Need {
	pub twist: f64,
	pub flex: f64,
	pub dev: f64,
	pub ax_f: V3,
	pub ax_d: V3,
}
impl Need {
	pub fn get(&self, k: &str) -> f64 {
		match k {
			"twist" => self.twist,
			"flex" => self.flex,
			_ => self.dev,
		}
	}
}
/// { twist, flex, dev } in degrees (a need without its axes).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turns {
	pub twist: f64,
	pub flex: f64,
	pub dev: f64,
}
impl From<Need> for Turns {
	fn from(n: Need) -> Turns {
		Turns { twist: n.twist, flex: n.flex, dev: n.dev }
	}
}

const KEYS: [&str; 3] = ["twist", "flex", "dev"];

/// A wrist need's price against the comfortable range first and the limits second.
pub fn comfort_price(need: &Need, steep: f64, over: f64) -> f64 {
	let mut cost = 0.0;
	for k in KEYS {
		let v = need.get(k);
		let c = if v >= 0.0 { WRIST_COMFORT.of(k)[1] } else { -WRIST_COMFORT.of(k)[0] };
		let l = if v >= 0.0 { WRIST_LIMITS.of(k)[1] } else { -WRIST_LIMITS.of(k)[0] };
		let a = v.abs();
		cost += if a <= c {
			jm::pow(a / c, 2.0)
		} else {
			1.0 + steep * jm::pow((jm::min(a, l) - c) / jm::max(1e-6, l - c), 2.0) + if a > l { over * jm::pow((a - l) / l, 2.0) } else { 0.0 }
		};
	}
	cost
}

/// The shoulder's price for an elbow at E with the shoulder at S.
pub fn shoulder_price(s: V3, e: V3) -> f64 {
	let u = norm(sub(e, s));
	let el = jm::acos(clamp(-u[1], -1.0, 1.0)) * deg();
	SHOULDER_PRICE * jm::pow(jm::max(0.0, el - SHOULDER_COMFORT) / SHOULDER_SPAN, 2.0)
}

/// What the hand needs from neutral (its rest on the forearm) to goal; axT the forearm axis, l the palm's l axis at neutral.
pub fn wrist_need(neutral: &M3, goal: &M3, ax_t: V3, l: V3) -> Need {
	let mut q = quat_from_mat(&mul(goal, &t(neutral)));
	if q[3] < 0.0 {
		q = [-q[0], -q[1], -q[2], -q[3]];
	}
	let twist = 2.0 * jm::atan2(dot([q[0], q[1], q[2]], ax_t), q[3]);
	let spin = qexp(scale(ax_t, twist));
	let swing = qlog(qmul(q, qconj(spin)));
	let l_twisted = apply(&mat_from_quat(spin), l);
	let ax_f = norm(sub(l_twisted, scale(ax_t, dot(l_twisted, ax_t))));
	let ax_d = cross(ax_t, ax_f);
	Need { twist: twist * deg(), flex: dot(swing, ax_f) * deg(), dev: dot(swing, ax_d) * deg(), ax_f, ax_d }
}

/// The strain of a wrist need (each turn's squared share of its half range, plus OVER times the squared share past a limit).
fn strain_of(need: &Need, margin: f64) -> f64 {
	let mut cost = 0.0;
	for k in KEYS {
		let [lo, hi] = WRIST_LIMITS.of(k);
		let z = (need.get(k) - (lo + hi) / 2.0) / ((hi - lo) / 2.0);
		let over = jm::max(0.0, z.abs() - 1.0 + margin);
		cost += z * z + OVER * over * over;
	}
	cost
}

/// One pole of the landscape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pole {
	pub pv: V3,
	pub need: Need,
	pub elbow: V3,
	pub cost: f64,
}

/// The arm's swivel landscape for hand rotation `goal` with the wrist at W (arm-orient.js landscape).
pub struct Landscape {
	u: V3,
	e1: V3,
	e2: V3,
	s: V3,
	wn: V3,
	along: f64,
	rad: f64,
	fa_dir: V3,
	fa_bend: V3,
	neutral_rel: M3,
	l_local: V3,
	goal: M3,
	margin: f64,
	comfort: bool,
	pub miss: f64,
}

impl Landscape {
	fn off(&self, x: V3) -> V3 {
		sub(x, scale(self.u, dot(x, self.u)))
	}
	pub fn at(&self, th: f64) -> Pole {
		let pv = add(scale(self.e1, jm::cos(th)), scale(self.e2, jm::sin(th)));
		let fdir = sub(self.wn, add(self.s, add(scale(self.u, self.along), scale(pv, self.rad))));
		let neutral = mul(&align(self.fa_dir, self.fa_bend, fdir, pv), &self.neutral_rel);
		let need = wrist_need(&neutral, &self.goal, norm(fdir), apply(&neutral, self.l_local));
		let z = jm::atan2(jm::sin(th), jm::cos(th)).abs() / swing();
		let elbow = add(self.s, add(scale(self.u, self.along), scale(pv, self.rad)));
		let base = if self.comfort { comfort_price(&need, 8.0, 400.0) + shoulder_price(self.s, elbow) } else { strain_of(&need, self.margin) };
		Pole { pv, need, elbow, cost: base + PULL * (1.0 - jm::cos(th)) + OVER * jm::pow(jm::max(0.0, z - 1.0), 2.0) }
	}
	pub fn angle_of(&self, x: V3) -> f64 {
		if len(self.off(x)) > 1e-6 {
			jm::atan2(dot(x, self.e2), dot(x, self.e1))
		} else {
			0.0
		}
	}
	pub fn softmin(&self) -> f64 {
		let all: Vec<Pole> = (0..POLES).map(|i| self.at((2.0 * jm::PI * i as f64) / POLES as f64)).collect();
		let low = jm::min_of(&all.iter().map(|p| p.cost).collect::<Vec<_>>());
		let mean = all.iter().fold([0.0, 0.0, 0.0], |m, p| add(m, scale(p.pv, jm::exp(-(p.cost - low) / TEMP))));
		if len(mean) > 1e-3 {
			self.angle_of(mean)
		} else {
			// findIndex gives -1 when no cost equals low (a NaN landscape)
			let i = all.iter().position(|p| p.cost == low).map(|i| i as f64).unwrap_or(-1.0);
			(2.0 * jm::PI * i) / POLES as f64
		}
	}
}

#[allow(clippy::too_many_arguments)]
pub fn landscape(sk: &Skeleton, s: &State, side: &str, goal: &M3, w: V3, reff: V3, rest_bend: V3, margin: f64, comfort: bool) -> Landscape {
	let a = sk.i(&format!("{side}Arm"));
	let fa = sk.i(&format!("{side}ForeArm"));
	let h = sk.i(&format!("{side}Hand"));
	let sp = s.p[a];
	let la = len(sub(s.p[fa], sp));
	let lb = len(sub(s.p[h], s.p[fa]));
	// the elbow where twoBone puts it: the wrist no further folded than limbs.js foldPoint lets it
	let v = sub(fold_point(sp, w, la, lb, back_of(sk, s)), sp);
	let d = len(v);
	let u = scale(v, 1.0 / jm::max(d, 1e-9));
	let dc = clamp(d, (la - lb).abs() + 1e-4, (la + lb) * 0.9995);
	let along = (la * la - lb * lb + dc * dc) / (2.0 * dc);
	let rad = jm::sqrt(jm::max(la * la - along * along, 0.0));
	let off = |x: V3| sub(x, scale(u, dot(x, u)));
	let e1 = norm(if len(off(reff)) > 1e-6 { off(reff) } else { cross(u, if u[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] }) });
	let e2 = cross(u, e1);
	let wn = add(sp, scale(u, dc));
	let rw = &sk.rest_world_rot;
	let fa_dir = apply(&t(&rw[fa]), sub(sk.rest_world_pos[h], sk.rest_world_pos[fa]));
	let fa_bend = apply(&t(&rw[fa]), rest_bend);
	let neutral_rel = mul(&t(&rw[fa]), &rw[h]);
	let l_local = apply(&t(&s.r[h]), palm_axes(sk, s, side).l);
	Landscape { u, e1, e2, s: sp, wn, along, rad, fa_dir, fa_bend, neutral_rel, l_local, goal: *goal, margin, comfort, miss: jm::max(0.0, d - dc) }
}

/// swivel's options: toward (a planned pole), w (the keys' blend weight), margin, comfort.
#[derive(Clone, Copy, Debug)]
pub struct SwivelOpts {
	pub toward: Option<V3>,
	pub w: f64,
	pub margin: f64,
	pub comfort: bool,
}
impl Default for SwivelOpts {
	fn default() -> Self {
		SwivelOpts { toward: None, w: 1.0, margin: 0.0, comfort: false }
	}
}

/// The answer of swivel: a world pole direction for twoBone and what it needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swivel {
	pub pole: V3,
	pub need: Need,
	pub cost: f64,
	pub miss: f64,
	pub elbow: V3,
}

/// The elbow pole for hand rotation `goal` with the wrist at W (arm-orient.js swivel).
#[allow(clippy::too_many_arguments)]
pub fn swivel(sk: &Skeleton, s: &State, side: &str, goal: &M3, w: V3, reff: V3, rest_bend: V3, o: SwivelOpts) -> Swivel {
	let land = landscape(sk, s, side, goal, w, reff, rest_bend, o.margin, o.comfort);
	let best = match o.toward {
		Some(x) => land.angle_of(x),
		None => land.softmin(),
	};
	let pick = land.at(o.w * jm::atan2(jm::sin(best), jm::cos(best)));
	Swivel { pole: pick.pv, need: pick.need, cost: pick.cost, miss: land.miss, elbow: pick.elbow }
}

#[cfg(test)]
mod tests {
	use super::*;
	use super::super::math::{i3, ry};
	#[test]
	fn needs_and_prices() {
		let n = wrist_need(&i3(), &ry(30.0), [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]);
		assert!((n.twist - 30.0).abs() < 1e-9 && n.flex.abs() < 1e-9 && n.dev.abs() < 1e-9);
		let z = Need { twist: 0.0, flex: 0.0, dev: 0.0, ax_f: [0.0; 3], ax_d: [0.0; 3] };
		assert_eq!(comfort_price(&z, 8.0, 400.0), 0.0);
		let edge = Need { twist: 50.0, ..z };
		assert!((comfort_price(&edge, 8.0, 400.0) - 1.0).abs() < 1e-12);
		assert_eq!(shoulder_price([0.0; 3], [0.0, -1.0, 0.0]), 0.0);
		assert!((shoulder_price([0.0; 3], [1.0, 0.0, 0.0]) - 2.0 * (20.0f64 / 30.0).powi(2)).abs() < 1e-9);
	}
}
