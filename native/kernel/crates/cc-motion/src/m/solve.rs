//! engine-simple/solve.js (306 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion solve` against the module's traces.
//!
//! Effector-level pose solver: a body state B plus upper-body overrides U become the 17 world positions and rotations
//! of the clip convention (the JS header has the fields of B and U). B and U are read from their JS objects (`Bx`,
//! `Ux`); a hand's `palm` is one object shared by every copy of U that a solve makes (as the JS's spreads share it:
//! hand-hold.js writes its turn and samples there), here an `Rc<RefCell>` that `Ux::to_js` writes back.
//! The pose is a JS object as the JS returns it. Where the JS defers the arms of a pose that the reach assist's search
//! reads only for its legs (low-reach.js lowBalance gives posed a function), the port defers them too (`Arms`): the
//! hand-hold and touch calls they make happen when, and only when, the JS makes them.
#![allow(clippy::all)]
use std::cell::RefCell;
use std::rc::Rc;

use crate::js::JsVal;
use crate::m::{arm_turn, hand_hold, hand_turn, knee, leg_reach, low_reach, touch};
use crate::math::*;
use crate::rig::{j, rig, JOINT_COUNT};
use crate::state::{Body, Upper};
use crate::trace::{Adapter, Call};
use crate::types::*;

/// JS value helpers shared by this lane's modules: truthiness, `??`, numbers as JS arithmetic reads them, objects.
pub(crate) mod jx {
	use crate::js::JsVal;
	use crate::math::{Q, V3};

	/// JS truthiness.
	pub fn truthy(v: &JsVal) -> bool {
		match v {
			JsVal::Undef | JsVal::Null => false,
			JsVal::Bool(b) => *b,
			JsVal::Num(n) => *n != 0.0 && !n.is_nan(),
			JsVal::Str(s) => !s.is_empty(),
			_ => true,
		}
	}
	/// A number's truthiness.
	pub fn tn(x: f64) -> bool {
		x != 0.0 && !x.is_nan()
	}
	/// A value in JS arithmetic: undefined NaN, null 0, booleans 0 and 1.
	pub fn num(v: &JsVal) -> f64 {
		match v {
			JsVal::Num(n) => *n,
			JsVal::Null => 0.0,
			JsVal::Bool(b) => *b as u8 as f64,
			JsVal::Str(s) => s.trim().parse().unwrap_or(f64::NAN),
			_ => f64::NAN,
		}
	}
	/// `v ?? d` for a number.
	pub fn or(v: &JsVal, d: f64) -> f64 {
		if v.is_nullish() {
			d
		} else {
			num(v)
		}
	}
	/// None for null or undefined, else the number.
	pub fn on(v: &JsVal) -> Option<f64> {
		if v.is_nullish() {
			None
		} else {
			Some(num(v))
		}
	}
	/// Item i of an array (undefined past its end or for a non-array).
	pub fn at(v: &JsVal, i: usize) -> &JsVal {
		static UNDEF: JsVal = JsVal::Undef;
		match v {
			JsVal::Arr(a) => a.get(i).unwrap_or(&UNDEF),
			_ => &UNDEF,
		}
	}
	/// A point: its three items as numbers (NaN where missing).
	pub fn v3(v: &JsVal) -> V3 {
		match v {
			JsVal::Typed(_, a) => [0, 1, 2].map(|k| a.get(k).copied().unwrap_or(f64::NAN)),
			_ => [0, 1, 2].map(|k| num(at(v, k))),
		}
	}
	pub fn q4(v: &JsVal) -> Q {
		match v {
			JsVal::Typed(_, a) => [0, 1, 2, 3].map(|k| a.get(k).copied().unwrap_or(f64::NAN)),
			_ => [0, 1, 2, 3].map(|k| num(at(v, k))),
		}
	}
	/// A point, or None for null or undefined.
	pub fn ov3(v: &JsVal) -> Option<V3> {
		if v.is_nullish() {
			None
		} else {
			Some(v3(v))
		}
	}
	/// A point where the value is truthy (`x ? ... : ...` on an array or nothing).
	pub fn tv3(v: &JsVal) -> Option<V3> {
		if truthy(v) {
			Some(v3(v))
		} else {
			None
		}
	}
	pub fn oq4(v: &JsVal) -> Option<Q> {
		if v.is_nullish() {
			None
		} else {
			Some(q4(v))
		}
	}
	pub fn n(x: f64) -> JsVal {
		JsVal::Num(x)
	}
	pub fn p3(v: V3) -> JsVal {
		JsVal::from_v3(v)
	}
	pub fn pq(q: Q) -> JsVal {
		JsVal::from_q4(q)
	}
	pub fn obj(f: Vec<(&str, JsVal)>) -> JsVal {
		JsVal::object(f.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
	}
	pub fn arr(v: Vec<JsVal>) -> JsVal {
		JsVal::array(v)
	}
	/// `o[k] = v` (an object: in place or added; an array: item k, grown with holes).
	pub fn set(o: &mut JsVal, k: &str, v: JsVal) {
		match o {
			JsVal::Obj(f) => match f.iter_mut().find(|(x, _)| x == k) {
				Some(slot) => slot.1 = v,
				None => f.push((k.to_string(), v)),
			},
			JsVal::Arr(a) => {
				if let Ok(i) = k.parse::<usize>() {
					while a.len() <= i {
						a.push(JsVal::Undef);
					}
					a[i] = v;
				}
			}
			_ => {}
		}
	}
	/// `delete o[k]`.
	pub fn del(o: &mut JsVal, k: &str) {
		if let JsVal::Obj(f) = o {
			if f.iter().any(|(x, _)| x == k) {
				f.retain(|(x, _)| x != k);
			}
		}
	}
	/// `{ ...o, k: v, ... }`.
	pub fn with(o: &JsVal, f: Vec<(&str, JsVal)>) -> JsVal {
		let mut out = match o {
			JsVal::Obj(_) => o.clone(),
			_ => JsVal::object(Vec::new()),
		};
		for (k, v) in f {
			set(&mut out, k, v);
		}
		out
	}
	/// The items of an array (none for another value).
	pub fn items(v: &JsVal) -> Vec<JsVal> {
		match v {
			JsVal::Arr(a) => a.to_vec(),
			JsVal::Typed(_, a) => a.iter().map(|x| JsVal::Num(*x)).collect(),
			_ => Vec::new(),
		}
	}
}

// ---- the module's exported values, as the JS has them at load ----
pub const ARM_LEN: f64 = 0.5617035618790659;
pub const LEG_LEN: f64 = 0.8889923574165064;
pub const MAX_STEP: f64 = 0.12;
pub const SOLE: V3 = [0.0, -0.08729483932050527, 0.0];
pub const TOE: V3 = [-9.952709621730005e-8, -0.08729352632990911, 0.19988693606101998];
/// rad, m a frame: the most the reach assist's hinge and drop grow in a frame.
const DOWN: [f64; 2] = [0.45, 0.12];

/// A side of the figure (SIDES).
#[derive(Clone, Copy, Debug)]
pub struct Side {
	pub s: f64,
	pub arm: usize,
	pub fore: usize,
	pub hand: usize,
	pub up: usize,
	pub leg: usize,
	pub foot: usize,
}
pub const SIDES: [Side; 2] = [
	Side { s: 1.0, arm: j::LEFT_ARM, fore: j::LEFT_FORE_ARM, hand: j::LEFT_HAND, up: j::LEFT_UP_LEG, leg: j::LEFT_LEG, foot: j::LEFT_FOOT },
	Side { s: -1.0, arm: j::RIGHT_ARM, fore: j::RIGHT_FORE_ARM, hand: j::RIGHT_HAND, up: j::RIGHT_UP_LEG, leg: j::RIGHT_LEG, foot: j::RIGHT_FOOT },
];

fn off(jn: usize) -> V3 {
	rig().offset[jn]
}

// ---- B and U as the solve reads them ----

/// A foot of a body state.
#[derive(Clone, Debug)]
pub struct Fx {
	pub a: V3,
	pub q: Q,
	pub planted: bool,
	pub floor: Option<f64>,
	pub key: JsVal,
}
/// A body state B (its JS object in `v`).
#[derive(Clone, Debug)]
pub struct Bx {
	pub v: JsVal,
	pub p: V3,
	pub q: Q,
	pub yaw: f64,
	pub lean: f64,
	pub twist: f64,
	/// `B.roll ?? 0`, `B.rollChest ?? 0`.
	pub roll: f64,
	pub roll_chest: f64,
	pub feet: Vec<Fx>,
	pub hands: Vec<V3>,
}
impl Bx {
	pub fn from_js(v: &JsVal) -> Bx {
		let feet = jx::items(v.get("feet"))
			.iter()
			.map(|f| Fx { a: jx::v3(f.get("a")), q: jx::q4(f.get("q")), planted: jx::truthy(f.get("planted")), floor: jx::on(f.get("floor")), key: f.get("key").clone() })
			.collect();
		Bx {
			v: v.clone(),
			p: jx::v3(v.get("p")),
			q: jx::q4(v.get("q")),
			yaw: jx::num(v.get("yaw")),
			lean: jx::num(v.get("lean")),
			twist: jx::num(v.get("twist")),
			roll: jx::or(v.get("roll"), 0.0),
			roll_chest: jx::or(v.get("rollChest"), 0.0),
			feet,
			hands: jx::items(v.get("hands")).iter().map(jx::v3).collect(),
		}
	}
	pub fn reach(&self) -> &JsVal {
		self.v.get("reach")
	}
	/// `B.reach?.set` is there.
	pub fn travel(&self) -> bool {
		jx::truthy(self.reach().get("set"))
	}
	pub fn floor(&self, i: usize) -> f64 {
		self.feet.get(i).and_then(|f| f.floor).unwrap_or(0.0)
	}
}

/// An elbow target of a hand.
#[derive(Clone, Debug)]
pub struct Elbow {
	pub from: Option<V3>,
	pub to: Option<V3>,
	pub w: f64,
	pub fast: bool,
}
/// A hand of U (its JS object in `raw`; its palm, shared by the copies of U, in `palm`).
#[derive(Clone, Debug)]
pub struct Hand {
	pub raw: JsVal,
	pub from: Option<V3>,
	pub to: Option<V3>,
	pub w: f64,
	pub line: bool,
	pub offset: Option<V3>,
	pub swing: Option<V3>,
	pub led: Option<V3>,
	pub flow: Option<V3>,
	pub lead: Option<V3>,
	pub prev: Option<V3>,
	pub from_at: Option<V3>,
	pub aimed: Option<f64>,
	pub elbow: Option<Elbow>,
	pub lift: JsVal,
	pub touch: JsVal,
	pub palm: Option<Rc<RefCell<JsVal>>>,
}
impl Hand {
	pub fn parse(raw: &JsVal, palm: Option<Rc<RefCell<JsVal>>>) -> Hand {
		let g = |k: &str| raw.get(k);
		let elbow = if jx::truthy(g("elbow")) {
			let e = g("elbow");
			Some(Elbow { from: jx::tv3(e.get("from")), to: jx::tv3(e.get("to")), w: jx::num(e.get("w")), fast: jx::truthy(e.get("fast")) })
		} else {
			None
		};
		Hand {
			raw: raw.clone(),
			from: jx::tv3(g("from")),
			to: jx::tv3(g("to")),
			w: jx::num(g("w")),
			line: jx::truthy(g("line")),
			offset: jx::tv3(g("offset")),
			swing: jx::tv3(g("swing")),
			led: jx::tv3(g("led")),
			flow: jx::tv3(g("flow")),
			lead: jx::ov3(g("lead")),
			prev: jx::tv3(g("prev")),
			from_at: jx::tv3(g("fromAt")),
			aimed: jx::on(g("aimed")),
			elbow,
			lift: g("lift").clone(),
			touch: g("touch").clone(),
			palm,
		}
	}
	pub fn from_js(raw: &JsVal) -> Hand {
		let palm = if jx::truthy(raw.get("palm")) { Some(Rc::new(RefCell::new(raw.get("palm").clone()))) } else { None };
		Hand::parse(raw, palm)
	}
	/// `{ ...h, k: v, ... }`: the same palm.
	pub fn with(&self, f: Vec<(&str, JsVal)>) -> Hand {
		Hand::parse(&jx::with(&self.raw, f), self.palm.clone())
	}
	/// The hand's JS object with its palm as the solves left it.
	pub fn to_js(&self) -> JsVal {
		match &self.palm {
			Some(p) => jx::with(&self.raw, vec![("palm", p.borrow().clone())]),
			None => self.raw.clone(),
		}
	}
	pub fn has_lift(&self) -> bool {
		jx::truthy(&self.lift)
	}
	/// `h.touch?.off` as a point where it is truthy.
	pub fn touch_off(&self) -> Option<V3> {
		jx::tv3(self.touch.get("off"))
	}
}
/// The upper layer U (its JS object in `v`, its hands parsed).
#[derive(Clone, Debug)]
pub struct Ux {
	pub v: JsVal,
	pub hands: Vec<Option<Hand>>,
}
impl Ux {
	pub fn from_js(v: &JsVal) -> Ux {
		Ux { v: v.clone(), hands: jx::items(v.get("hands")).iter().map(|h| if h.is_nullish() { None } else { Some(Hand::from_js(h)) }).collect() }
	}
	pub fn get(&self, k: &str) -> &JsVal {
		self.v.get(k)
	}
	pub fn hand(&self, i: usize) -> Option<&Hand> {
		self.hands.get(i).and_then(|h| h.as_ref())
	}
	/// `{ ...U, k: v, ... }` (its hands, and their palms, the same).
	pub fn with(&self, f: Vec<(&str, JsVal)>) -> Ux {
		Ux { v: jx::with(&self.v, f), hands: self.hands.clone() }
	}
	/// `{ ...U, hands }`.
	pub fn with_hands(&self, hands: Vec<Option<Hand>>) -> Ux {
		Ux { v: self.v.clone(), hands }
	}
	/// U's JS object, its hands as the solves left them.
	pub fn to_js(&self) -> JsVal {
		if self.v.get("hands").is_nullish() && self.hands.is_empty() {
			return self.v.clone();
		}
		jx::with(&self.v, vec![("hands", JsVal::array(self.hands.iter().map(|h| h.as_ref().map(|h| h.to_js()).unwrap_or(JsVal::Null)).collect()))])
	}
}

// ---- the arm's geometry ----

/// Blend of two hand points along an arc about the shoulder (direction and distance apart), not through the body.
pub fn arc(a: V3, b: V3, w: f64, sh: V3) -> Res<V3> {
	Ok(arc_of(a, b, w, sh))
}
pub fn arc_of(a: V3, b: V3, w: f64, sh: V3) -> V3 {
	let (da, db) = (sub(a, sh), sub(b, sh));
	let d = mix_v(norm(da), norm(db), w);
	let k = clamp01((len(d) - 0.1) / 0.3) * clamp01((min(len(da), len(db)) - 0.12) / 0.2);
	let line = mix_v(a, b, w);
	if k <= 0.0 {
		line
	} else {
		mix_v(line, add(sh, mul(norm(d), mix(len(da), len(db), w))), k)
	}
}

/// Elbow direction from where the hand is relative to the shoulder (chest frame).
fn elbow_pole(s: &Side, sh: V3, hand: V3, q2: Q) -> V3 {
	let n = mul(q_rotate(q_conj(q2), sub(hand, sh)), 1.0 / ARM_LEN);
	let up = clamp01(n[1] + 0.2);
	let fold = clamp01(1.0 - len(n));
	q_rotate(q2, [s.s * (0.2 + 1.1 * up + 0.9 * fold + 0.5 * max(0.0, -s.s * n[0])), -0.6 + 0.3 * up, -0.7 * (1.0 - up)])
}

/// The pole that bends an elbow from `root` toward `p` (the part of it across the line to the hand `dir`).
fn toward(p: V3, root: V3, dir: V3, fallback: V3) -> V3 {
	let v = sub(p, root);
	let across = sub(v, mul(dir, dot(v, dir)));
	if len(across) > 1e-6 {
		norm(across)
	} else {
		fallback
	}
}

/// The turn that takes unit direction a the part w of the way to unit direction b.
fn turn_part(a: V3, b: V3, w: f64, side: V3) -> Q {
	let ax = cross(a, b);
	let s = len(ax);
	q_axis_angle(if s > 1e-9 { mul(ax, 1.0 / s) } else { side }, w * atan2(s, dot(a, b)))
}

/// A wrist with no target of its own turned with the whole arm toward an elbow target.
fn free_wrist(sh: V3, w: V3, pole: V3, e: &Elbow, free: f64, s: &Side, side: V3) -> (V3, V3) {
	let arm = limb(sh, w, pole, s.fore, s.hand, [0.0, 0.0, -1.0]);
	let own = norm(sub(arm.mid, sh));
	let at = |q: Option<V3>| match q {
		Some(q) => norm(sub(q, sh)),
		None => own,
	};
	let from = at(e.from);
	let q = q_slerp([0.0, 0.0, 0.0, 1.0], q_mul(turn_part(from, at(e.to), e.w, side), turn_part(own, from, 1.0, side)), free);
	(add(sh, q_rotate(q, sub(w, sh))), q_rotate(q, arm.perp))
}
/// A turned arm held to the hands' top speed.
fn swing_capped(sh: V3, prev: V3, w: V3, pole: V3, side: V3) -> (V3, V3) {
	let (a, b) = (sub(prev, sh), sub(w, sh));
	let at = |k: f64| add(sh, mul(q_rotate(turn_part(norm(a), norm(b), k, side), norm(a)), mix(len(a), len(b), k)));
	let (mut lo, mut hi) = (0.0, 1.0);
	for _ in 0..20 {
		let k = (lo + hi) / 2.0;
		if len(sub(at(k), prev)) > MAX_STEP {
			hi = k;
		} else {
			lo = k;
		}
	}
	let wrist = at(lo);
	(wrist, q_rotate(turn_part(norm(b), norm(sub(wrist, sh)), 1.0, side), pole))
}

/// The forearm's world turn of arm i with the shoulder at sh, the chest turned q2 and the wrist at w.
pub fn fore_at(i: f64, sh: V3, q2: Q, w: V3, s: f64) -> Res<Q> {
	let side = &SIDES[i as usize];
	let (a, b) = (mul(sh, 1.0 / s), mul(w, 1.0 / s));
	Ok(limb(a, b, elbow_pole(side, a, b, q2), side.fore, side.hand, [0.0, 0.0, -1.0]).ql)
}

/// A two-bone limb as solved.
#[derive(Clone, Copy, Debug)]
pub struct Limb {
	pub mid: V3,
	pub end: V3,
	pub perp: V3,
	pub qu: Q,
	pub ql: Q,
}
/// Two-bone IK: joints jm (middle) and je (end) hang from `root`; the middle joint bends toward `pole`.
pub fn limb(root: V3, target: V3, pole: V3, jm: usize, je: usize, rest_pole: V3) -> Limb {
	let (l1, l2) = (len(off(jm)), len(off(je)));
	let d = sub(target, root);
	let ld = len(d);
	let dist = min(max(ld, (l1 - l2).abs() + 1e-4), (l1 + l2) * 0.9995);
	let dir = if ld > 1e-9 { mul(d, 1.0 / ld) } else { [0.0, -1.0, 0.0] };
	let a = (l1 * l1 - l2 * l2 + dist * dist) / (2.0 * dist);
	let h = sqrt(max(0.0, l1 * l1 - a * a));
	let mut perp = sub(pole, mul(dir, dot(pole, dir)));
	let lp = len(perp);
	perp = if lp < 1e-6 { norm(q_rotate(q_frame(dir, Z), Y)) } else if lp > 1e-9 { mul(perp, 1.0 / lp) } else { Y };
	let mid = add(root, add(mul(dir, a), mul(perp, h)));
	let end = add(root, mul(dir, dist));
	Limb { mid, end, perp, qu: q_mul(q_frame(sub(mid, root), perp), rest_frame(off(jm), rest_pole)), ql: q_mul(q_frame(sub(end, mid), perp), rest_frame(off(je), rest_pole)) }
}

/// A foot with the toe tip and the heel on or over the floor.
#[derive(Clone, Copy, Debug)]
pub struct Floored {
	pub q: Q,
	pub a: V3,
	pub lift: f64,
}
fn on_floor(b: &Bx) -> Vec<Floored> {
	b.feet
		.iter()
		.map(|f| {
			let low = min_of(&[0.0, q_rotate(f.q, TOE)[1], q_rotate(f.q, SOLE)[1]]);
			let fl = f.floor.unwrap_or(0.0);
			Floored { q: f.q, a: [f.a[0], max(f.a[1], fl - low), f.a[2]], lift: max(0.0, fl - low - f.a[1]) }
		})
		.collect()
}
/// -> (lower: metres down until the planted feet are in reach, most: metres over their reach before that).
fn in_reach(hips: V3, qp: Q, b: &Bx, feet: &[Floored]) -> (f64, Option<f64>) {
	let (mut lower, mut most): (f64, Option<f64>) = (0.0, None);
	for (i, s) in SIDES.iter().enumerate() {
		if !b.feet.get(i).is_some_and(|f| f.planted) {
			continue;
		}
		let hj = add(hips, q_rotate(qp, off(s.up)));
		let a = feet[i].a;
		let r = 0.998 * LEG_LEN;
		let over = hj[1] - lower - a[1] - sqrt(max(0.0, r * r - (hj[0] - a[0]) * (hj[0] - a[0]) - (hj[2] - a[2]) * (hj[2] - a[2])));
		most = Some(max(most.unwrap_or(f64::NEG_INFINITY), over + lower));
		if over > 0.0 {
			lower += over;
		}
	}
	(lower, most)
}
/// The pelvis of a body state: B.roll tips it.
fn pelvis_of(b: &Bx) -> Q {
	if jx::tn(b.roll) {
		q_mul(b.q, q_z(b.roll))
	} else {
		b.q
	}
}
/// The Hips' height over the floor of a body state as the body layer made it.
fn high_of(p: V3, b: &Bx) -> f64 {
	p[1] - max_of(&b.feet.iter().map(|f| f.floor.unwrap_or(0.0)).collect::<Vec<_>>())
}

/// Lowering for a travelling body and the heights and overreach calculated for its neighbours.
pub(super) fn travel_lower(mark: &mut JsVal, yaw: f64, mv: V3, turn: f64, bb: f64) -> Res<f64> {
	let plain = !jx::tn(turn) && !jx::tn(bb) && !mv.iter().any(|v| v.abs() > 1e-12);
	let mut over_of = |nv: &JsVal| -> Option<f64> {
		let nb = Bx::from_js(nv);
		let hp = if plain { nb.p } else { add(nb.p, q_rotate(q_y(nb.yaw - yaw), mv)) };
		let qp = if plain { pelvis_of(&nb) } else { q_mul(q_mul(q_y(turn), pelvis_of(&nb)), q_x(0.6 * bb)) };
		in_reach(hp, qp, &nb, &on_floor(&nb)).1
	};
	let mut high = |nv: &JsVal| -> f64 {
		let nb = Bx::from_js(nv);
		high_of(nb.p, &nb)
	};
	leg_reach::reach_around_x(mark, &mut over_of, plain, &mut high)
}

/// A torso of posed: the Hips, pelvis, spine and chest turns and shoulders, and the hands' points.
#[derive(Clone, Debug)]
pub struct Torso {
	pub hips: V3,
	pub qp: Q,
	pub q1: Q,
	pub q2: Q,
	pub sh: [V3; 2],
	pub hand: [V3; 2],
	pub lead: [V3; 2],
	pub slow: [f64; 2],
	pub bent: [Option<V3>; 2],
}

/// What posed is given as its fourth argument: nothing, "left", or a function (the arms deferred).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Later {
	None,
	Left,
	Lazy,
}
/// The arms of a pose made later (low-reach.js full): they fill its pos, quat, slow, late, palmed, touched, touchD.
pub type Arms = Box<dyn FnOnce(&mut JsVal) -> Res<()>>;

/// The torso maker's fixed inputs.
struct Frame<'a> {
	b: &'a Bx,
	u: &'a Ux,
	h: Vec<Option<Hand>>,
	back: f64,
	yaw_q: Q,
	fwd: V3,
	hips0: V3,
	lean0: f64,
	qt: Q,
	z1: Option<Q>,
	z2: Option<Q>,
	y1: Q,
	y2: Q,
	turned: [bool; 2],
	bow: f64,
}
impl<'a> Frame<'a> {
	fn hand(&self, i: usize) -> Option<&Hand> {
		self.h.get(i).and_then(|h| h.as_ref())
	}
	fn torso(&self, bend: f64, drop: f64, extra: f64, sh0: Option<[V3; 2]>) -> Torso {
		let b = bend + self.bow;
		let hips = [self.hips0[0] - self.fwd[0] * self.back, self.hips0[1] - drop - extra, self.hips0[2] - self.fwd[2] * self.back];
		let qp = q_mul(self.qt, q_x(0.6 * b));
		let lean = self.lean0 + 0.4 * b;
		let q1 = q_mul(match self.z1 { Some(z) => q_mul(qp, z), None => qp }, q_mul(self.y1, q_x(0.4 * lean)));
		let q2 = q_mul(match self.z2 { Some(z) => q_mul(qp, z), None => qp }, q_mul(self.y2, q_x(lean)));
		let p2 = add(add(hips, q_rotate(qp, off(j::SPINE))), q_rotate(q1, off(j::SPINE2)));
		let sh = [add(p2, q_rotate(q2, off(SIDES[0].arm))), add(p2, q_rotate(q2, off(SIDES[1].arm)))];
		let s0 = sh0.unwrap_or(sh);
		let down = drop + extra;
		let (hand, lead, slow, bent) = self.torso_hands(hips, sh, s0, down);
		Torso { hips, qp, q1, q2, sh, hand, lead, slow, bent }
	}
	/// A hand at most MAX_STEP from where it was last frame -> [point, metres the cap held it back past the arm's reach].
	fn capped(t: V3, prev: V3, sh: V3) -> (V3, f64) {
		let d = sub(t, prev);
		let l = len(d);
		if l > MAX_STEP {
			(add(prev, mul(d, MAX_STEP / l)), max(0.0, l - MAX_STEP - max(0.0, len(sub(t, sh)) - ARM_LEN)))
		} else {
			(t, 0.0)
		}
	}
	fn torso_hands(&self, hips: V3, sh: [V3; 2], sh0: [V3; 2], down: f64) -> ([V3; 2], [V3; 2], [f64; 2], [Option<V3>; 2]) {
		let cap = Frame::capped;
		let up: Vec<Option<V3>> = if self.h.iter().any(|h| h.as_ref().is_some_and(|h| h.has_lift())) {
			let mid = mul(add(sh[0], sh[1]), 0.5);
			let ups: Vec<Option<crate::m::held_reach::Up>> =
				self.h.iter().map(|h| h.as_ref().filter(|h| h.has_lift()).map(|h| crate::m::held_reach::lifted_of(&h.lift, self.b.p, self.yaw_q, jx::ov3(self.u.get("hip")), self.back, down, mid))).collect();
			crate::m::held_reach::reached_of(&ups, &sh, 0.95 * ARM_LEN, self.fwd)
		} else {
			Vec::new()
		};
		let mut slow = [0.0, 0.0];
		let mut lead = [[f64::NAN; 3]; 2];
		let mut bent: [Option<V3>; 2] = [None, None];
		let mut hand = [[f64::NAN; 3]; 2];
		for i in 0..2 {
			let rest = add(hips, q_rotate(self.b.q, self.b.hands.get(i).copied().unwrap_or([f64::NAN; 3])));
			let Some(h) = self.hand(i) else {
				lead[i] = rest;
				hand[i] = rest;
				continue;
			};
			let ui = up.get(i).copied().flatten();
			let (from, to) = (h.from.unwrap_or(rest), h.to.unwrap_or(rest));
			let mut t = if h.line { mix_v(from, to, h.w) } else { arc_of(from, to, h.w, sh0[i]) };
			if let Some(u) = ui {
				t = u;
			}
			if let Some(o) = h.offset {
				t = add(t, o);
			}
			let far = h.from_at.is_some() && h.w < 1.0 && ui.is_none();
			let tb = if far {
				let fa = h.from_at.unwrap();
				add(if h.line { mix_v(fa, to, h.w) } else { arc_of(fa, to, h.w, sh0[i]) }, h.offset.unwrap_or([0.0; 3]))
			} else {
				t
			};
			let turned = self.turned[i];
			let touch_off = h.touch_off().is_some();
			lead[i] = match h.lead {
				Some(l) => l,
				None => match h.swing {
					Some(sw) => match h.led {
						Some(led) if !turned => cap(sub(tb, sw), led, sh[i]).0,
						_ => sub(tb, sw),
					},
					None => match (h.flow, h.prev) {
						(Some(_), Some(prev)) if !turned => cap(tb, prev, sh[i]).0,
						_ => tb,
					},
				},
			};
			if let Some(fl) = h.flow {
				t = add(t, fl);
			}
			let cap_t = h.prev.is_some() && !turned && !touch_off;
			if cap_t {
				let (c, s) = cap(t, h.prev.unwrap(), sh[i]);
				t = c;
				slow[i] = s;
			}
			if far {
				bent[i] = Some(match h.flow {
					Some(fl) => add(tb, fl),
					None => tb,
				});
			}
			if !(h.flow.is_some() || jx::truthy(h.raw.get("lead")) || h.swing.is_some()) {
				lead[i] = if !far {
					t
				} else if h.prev.is_some() && !turned && !touch_off {
					cap(tb, h.prev.unwrap(), sh[i]).0
				} else {
					tb
				};
			}
			hand[i] = t;
		}
		(hand, lead, slow, bent)
	}
}

/// solve(B, U): the pose of body state B under the upper layer U; the reach assist's body for a low hand target
/// balanced over the feet (low-reach.js).
pub fn solve(b: &Body, u: &Upper) -> Res<JsVal> {
	use crate::js::ToJs;
	let mut ux = Ux::from_js(&u.to_js());
	solve_x(&Bx::from_js(&b.to_js()), &mut ux)
}
/// solve on JS objects (U's palms written back into `u`).
pub fn solve_js(b: &JsVal, u: &mut JsVal) -> Res<JsVal> {
	let mut ux = Ux::from_js(u);
	let r = solve_x(&Bx::from_js(b), &mut ux);
	*u = ux.to_js();
	r
}
/// solve on the parsed B and U.
pub fn solve_x(b: &Bx, u: &Ux) -> Res<JsVal> {
	let mut at = |b: &Bx, u: &Ux, back: f64, later: Later| posed(b, u, back, later);
	low_reach::low_balance_x(b, u, &mut at)
}

/// posed: solve with the pelvis `back` m back along the heading (low-reach.js lowBalance; later: below).
pub fn posed(bx: &Bx, ux: &Ux, back: f64, later: Later) -> Res<(JsVal, Option<Arms>)> {
	let yaw_q = q_y(bx.yaw);
	let fwd = q_rotate(yaw_q, Z);
	let hn = ux.hands.len();
	let h: Vec<Option<Hand>> = (0..2).map(|i| ux.hand(i).cloned()).collect();
	let hip_u = jx::ov3(ux.get("hip"));
	let hips0 = add(bx.p, q_rotate(yaw_q, hip_u.unwrap_or([0.0; 3])));
	let lean0 = bx.lean + jx::or(ux.get("lean"), 0.0);
	let twist = bx.twist + jx::or(ux.get("twist"), 0.0);
	let active: [bool; 2] = [0, 1].map(|i| h[i].as_ref().is_some_and(|h| h.from.is_some() || h.to.is_some()));
	let aimed: [f64; 2] = [0, 1].map(|i| match &h[i] {
		Some(h) => h.aimed.unwrap_or((if h.from.is_some() { 1.0 - h.w } else { 0.0 }) + (if h.to.is_some() { h.w } else { 0.0 })),
		None => 0.0,
	});
	let turned: [bool; 2] = [0, 1].map(|i| h[i].as_ref().is_some_and(|h| h.elbow.is_some() && aimed[i] < 1.0));
	let (mut bend, mut drop) = (0.0f64, 0.0f64);
	let (roll, roll_c) = (bx.roll, bx.roll_chest);
	let qb = if jx::tn(roll) { q_mul(bx.q, q_z(roll)) } else { bx.q };
	let qt = q_mul(q_y(jx::or(ux.get("hipTurn"), 0.0)), qb);
	let rolled = jx::tn(roll) || jx::tn(roll_c);
	let fr = Frame {
		b: bx,
		u: ux,
		h: h.clone(),
		back,
		yaw_q,
		fwd,
		hips0,
		lean0,
		qt,
		z1: if rolled { Some(q_z(0.5 * (roll_c - roll))) } else { None },
		z2: if rolled { Some(q_z(roll_c - roll)) } else { None },
		y1: q_y(0.4 * twist),
		y2: q_y(twist),
		turned,
		bow: jx::or(ux.get("bow"), 0.0),
	};
	let mut t = fr.torso(bend, drop, 0.0, None);
	let sh0 = t.sh;
	let qp0 = t.qp;
	let t0 = t.clone();
	let lift = |i: usize| h[i].as_ref().is_some_and(|h| h.has_lift());
	let counted: [bool; 2] = [0, 1].map(|i| active[i] && !lift(i) && t0.lead[i][1] < t0.sh[i][1] + 0.1);
	let past = |p: &Torso, i: usize| if counted[i] { (len(sub(p.lead[i], p.sh[i])) - 0.95 * ARM_LEN) * aimed[i] } else { 0.0 };
	let need = |p: &Torso| max_of(&[past(p, 0), past(p, 1)]);
	let over = [max(0.0, past(&t0, 0)), max(0.0, past(&t0, 1))];
	let in_front = |p: V3| clamp01((dot(sub(p, t0.hips), fwd) + 0.1) / 0.3);
	let reach = 0.95 * ARM_LEN;
	// the two ends of the hands' blends
	let end_of = |from: bool| -> Option<low_reach::End<'_, Torso>> {
		let at: [Option<V3>; 2] = [0, 1].map(|i| {
			let hh = h[i].as_ref()?;
			let end = if from { hh.from } else { hh.to };
			let ok = active[i] && !hh.has_lift() && end.is_some() && (if from { hh.w < 1.0 } else { hh.w > 0.0 });
			if !ok {
				return None;
			}
			let base = if from { hh.from_at.or(end) } else { end };
			Some(sub(add(base.unwrap(), hh.offset.unwrap_or([0.0; 3])), hh.swing.unwrap_or([0.0; 3])))
		});
		let on = [0, 1].map(|i| at[i].is_some_and(|a| a[1] < t0.sh[i][1] + 0.1));
		let far = move |p: &Torso, i: usize| if on[i] { len(sub(at[i].unwrap(), p.sh[i])) - reach } else { 0.0 };
		let out = [max(0.0, far(&t0, 0)), max(0.0, far(&t0, 1))];
		if out[0] + out[1] > 0.0 {
			let mut sum = 0.0;
			for i in 0..2 {
				sum = sum + if jx::tn(out[i]) { out[i] * in_front(at[i].unwrap()) } else { out[i] };
			}
			Some(low_reach::End { need: Box::new(move |p: &Torso| max(far(p, 0), far(p, 1))), ahead: sum / (out[0] + out[1]) })
		} else {
			None
		}
	};
	let assist = ux.get("assist");
	let asked_u = ux.get("asked");
	let kept = jx::truthy(asked_u)
		&& (0..2).any(|i| {
			h[i].as_ref().is_some_and(|hh| active[i] && !hh.has_lift() && hh.from.is_some() && hh.to.is_some() && hh.w == 1.0 && len(sub(hh.from.unwrap(), hh.to.unwrap())) == 0.0)
		});
	let (mut spent, mut short, mut asked) = (false, 0.0, None::<JsVal>);
	let frames = jx::or(ux.get("frames"), 1.0);
	if !jx::truthy(ux.get("noAssist")) && need(&t) > 0.0 {
		let low = max(
			0.0,
			if bx.travel() {
				-(hip_u.map(|x| x[1]).unwrap_or(0.0))
			} else {
				rig().rest[j::HIPS][1] - high_of(hips0, bx)
			},
		);
		let most = if jx::truthy(assist) {
			let all_in = (0..2).all(|i| !counted[i] || h[i].as_ref().is_some_and(|hh| hh.w >= 1.0));
			Some([if all_in { jx::num(assist.get("bend")) + DOWN[0] * frames } else { f64::INFINITY }, jx::num(assist.get("drop")) + DOWN[1] * frames])
		} else {
			None
		};
		let mut ahead_sum = 0.0;
		for i in 0..2 {
			ahead_sum = ahead_sum + if jx::tn(over[i]) { over[i] * in_front(t0.lead[i]) } else { over[i] };
		}
		let ends = if kept { None } else { Some(vec![end_of(true), end_of(false)]) };
		let state = RefCell::new((bend, drop));
		let mut at = |b: f64, d: f64| -> Res<Torso> {
			*state.borrow_mut() = (b, d);
			Ok(fr.torso(b, d, 0.0, Some(sh0)))
		};
		let mut need_b = |p: &Torso| need(p);
		let s = low_reach::LowS {
			at: &mut at,
			need: &mut need_b,
			asked: if kept { Some(low_reach::asked_of(asked_u)) } else { None },
			ends,
			ahead: ahead_sum / (over[0] + over[1]),
			bow: fr.bow,
			lean0,
			low,
			cap: min(0.58, max(0.0, hips0[1] - 0.45)),
			most,
		};
		let r = low_reach::lowered_x(s)?;
		let (b, d) = *state.borrow();
		bend = b;
		drop = d;
		spent = r.spent;
		short = r.short;
		asked = Some(r.asked);
		t = fr.torso(bend, drop, 0.0, Some(sh0));
	}
	let adds = bend + drop / LEG_LEN;
	let low = (0..2).any(|i| h[i].as_ref().is_some_and(|hh| active[i] && !hh.has_lift() && low_reach::past_standing_of(bx.p, bx.yaw, t.lead[i], i) > 0.0));
	if jx::truthy(assist) && !jx::truthy(ux.get("noAssist")) {
		let n = min_of(&(0..hn).map(|i| ux.hand(i).map(|hh| jx::or(hh.lift.get("n"), f64::INFINITY)).unwrap_or(f64::INFINITY)).collect::<Vec<_>>());
		let ease = crate::m::held_reach::EASE;
		let rate = |most: f64, left: f64| {
			if n == f64::INFINITY {
				most
			} else {
				min(most * min(1.0, (n + 1.0) / ease), max(sqrt(2.0 * most / ease * max(0.0, left)), most / ease))
			}
		};
		let (ab, ad) = (jx::num(assist.get("bend")), jx::num(assist.get("drop")));
		bend = max(bend, ab - frames * rate(0.09, ab - bend));
		drop = max(drop, ad - frames * rate(0.035, ad - drop));
		bend = min(bend, ab + DOWN[0] * frames);
		t = fr.torso(bend, drop, 0.0, Some(sh0));
	}
	let quiet = !(0..hn).any(|i| {
		ux.hand(i).is_some_and(|hh| match &hh.palm {
			Some(p) => {
				let s = p.borrow().get("slot").clone();
				!jx::truthy(s.get("C")) || jx::truthy(s.get("samples"))
			}
			None => false,
		})
	});
	if later == Later::Left && quiet {
		return Ok((jx::obj(vec![("left", if jx::tn(bend) || jx::tn(drop) { jx::n(short) } else { JsVal::Undef })]), None));
	}
	let feet = on_floor(bx);
	let (mut lower, _) = in_reach(t.hips, t.qp, bx, &feet);
	let sunk = if jx::tn(bend) || jx::tn(drop) || jx::tn(back) { max(0.0, lower - in_reach(hips0, qp0, bx, &feet).0) } else { 0.0 };
	if bx.travel() {
		let mv = sub(t.hips, bx.p);
		let turn = jx::or(ux.get("hipTurn"), 0.0);
		let bb = bend + fr.bow;
		let mut mark = bx.reach().clone();
		lower = max(lower, travel_lower(&mut mark, bx.yaw, mv, turn, bb)?);
	}
	if lower > 0.0 {
		t = fr.torso(bend, drop, lower, Some(sh0));
	}

	let mut pb = PoseBuf::new();
	let look = ux.get("look");
	let (ly, lp) = if look.is_nullish() { (0.0, 0.0) } else { (jx::num(jx::at(look, 0)), jx::num(jx::at(look, 1))) };
	pb.pos[0] = Some(t.hips);
	pb.quat[0] = Some(t.qp);
	pb.quat[1] = Some(t.q1);
	pb.quat[2] = Some(t.q2);
	pb.quat[3] = Some(q_mul(t.q2, q_mul(q_y(0.5 * ly), q_x(0.5 * lp))));
	pb.quat[4] = Some(q_mul(t.q2, q_mul(q_y(ly), q_x(lp))));
	for jn in 1..=4 {
		pb.place(jn);
	}
	let mut knees: [Option<knee::Knee>; 2] = [None, None];
	let ramp = ux.get("ramp").clone();
	let arm_ctx = ArmCtx { h: h.clone(), aimed, turned, ramp };
	let mut leg = |pb: &mut PoseBuf, i: usize| -> Res<()> {
		let s = &SIDES[i];
		pb.place(s.up);
		let pole = add(q_rotate(t.qp, Z), mul(q_rotate(feet[i].q, Z), 0.5));
		let prev = knee::KneePrev::from_js(jx::at(ux.get("knee"), i));
		let k = knee::knee_pole_x(t.qp, pb.p(s.up), feet[i].a, pole, prev.as_ref(), bx.floor(i));
		let l = limb(pb.p(s.up), feet[i].a, k.pole, s.leg, s.foot, Z);
		knees[i] = Some(k);
		pb.quat[s.up] = Some(l.qu);
		pb.quat[s.leg] = Some(l.ql);
		pb.quat[s.foot] = Some(feet[i].q);
		pb.place(s.leg);
		pb.place(s.foot);
		Ok(())
	};
	let lazy = later == Later::Lazy && quiet;
	let mut ts = t.slow;
	if lazy {
		leg(&mut pb, 0)?;
		leg(&mut pb, 1)?;
	} else {
		for i in 0..2 {
			arm(&arm_ctx, &t, &mut ts, &mut pb, i)?;
			leg(&mut pb, i)?;
		}
	}
	let tells = if lazy {
		[
			(0..hn).any(|i| ux.hand(i).is_some_and(|hh| jx::truthy(hh.touch.get("m")))),
			(0..hn).any(|i| ux.hand(i).is_some_and(|hh| jx::truthy(&hh.touch) && hh.palm.is_none() && (jx::truthy(hh.touch.get("m")) || jx::truthy(hh.touch.get("L"))))),
		]
	} else {
		[jx::truthy(&pb.touched[0]) || jx::truthy(&pb.touched[1]), jx::truthy(&pb.touch_d[0]) || jx::truthy(&pb.touch_d[1])]
	};
	let mut assist_o = vec![("bend", jx::n(bend)), ("drop", jx::n(drop))];
	if sunk > 1e-4 {
		assist_o.push(("sunk", jx::n(sunk)));
	}
	if spent {
		assist_o.push(("spent", JsVal::Bool(true)));
	}
	let mut f: Vec<(&str, JsVal)> = vec![("pos", JsVal::Undef), ("quat", JsVal::Undef), ("assist", jx::obj(assist_o))];
	if low {
		f.push(("low", JsVal::Bool(true)));
	}
	if jx::tn(bend) || jx::tn(drop) {
		f.push(("left", jx::n(short)));
	}
	if let Some(a) = asked {
		if jx::truthy(&a) {
			f.push(("asked", a));
		}
	}
	f.push(("adds", jx::n(adds)));
	f.push(("slow", JsVal::Undef));
	f.push(("lead", jx::arr(t.lead.iter().map(|p| jx::p3(*p)).collect())));
	f.push(("late", JsVal::Undef));
	f.push(("lift", jx::arr(feet.iter().map(|x| jx::n(x.lift)).collect())));
	f.push(("knee", jx::arr(knees.iter().map(|k| k.as_ref().map(|k| k.out()).unwrap_or(JsVal::Undef)).collect())));
	f.push(("palmed", JsVal::Undef));
	if tells[0] {
		f.push(("touched", JsVal::Undef));
	}
	if tells[1] {
		f.push(("touchD", JsVal::Undef));
	}
	let mut pose = jx::obj(f);
	pb.slow = ts;
	pb.write(&mut pose);
	if lazy {
		let tt = t.clone();
		let arms: Arms = Box::new(move |pose: &mut JsVal| {
			let mut pb = pb;
			let mut ts = pb.slow;
			arm(&arm_ctx, &tt, &mut ts, &mut pb, 0)?;
			arm(&arm_ctx, &tt, &mut ts, &mut pb, 1)?;
			pb.slow = ts;
			pb.write(pose);
			Ok(())
		});
		return Ok((pose, Some(arms)));
	}
	Ok((pose, None))
}

/// The parts of a pose the arms and legs fill in.
#[derive(Clone)]
struct PoseBuf {
	pos: [Option<V3>; JOINT_COUNT],
	quat: [Option<Q>; JOINT_COUNT],
	slow: [f64; 2],
	late: [f64; 2],
	palmed: [bool; 2],
	touched: [JsVal; 2],
	touch_d: [JsVal; 2],
}
impl PoseBuf {
	fn new() -> PoseBuf {
		PoseBuf { pos: [None; JOINT_COUNT], quat: [None; JOINT_COUNT], slow: [0.0; 2], late: [0.0; 2], palmed: [false; 2], touched: [JsVal::Null, JsVal::Null], touch_d: [JsVal::Null, JsVal::Null] }
	}
	fn p(&self, jn: usize) -> V3 {
		self.pos[jn].unwrap_or([f64::NAN; 3])
	}
	fn place(&mut self, jn: usize) {
		let pa = rig().parent[jn] as usize;
		let q = self.quat[pa].unwrap_or([f64::NAN; 4]);
		self.pos[jn] = Some(add(self.p(pa), q_rotate(q, off(jn))));
	}
	/// Writes the fields it holds into the pose object (those the pose has).
	fn write(&self, pose: &mut JsVal) {
		jx::set(pose, "pos", JsVal::array(self.pos.iter().map(|p| p.map(jx::p3).unwrap_or(JsVal::Undef)).collect()));
		jx::set(pose, "quat", JsVal::array(self.quat.iter().map(|q| q.map(jx::pq).unwrap_or(JsVal::Undef)).collect()));
		jx::set(pose, "slow", jx::arr(self.slow.iter().map(|x| jx::n(*x)).collect()));
		jx::set(pose, "late", jx::arr(self.late.iter().map(|x| jx::n(*x)).collect()));
		jx::set(pose, "palmed", jx::arr(self.palmed.iter().map(|x| JsVal::Bool(*x)).collect()));
		if pose.at("/touched").is_some() {
			jx::set(pose, "touched", jx::arr(self.touched.to_vec()));
		}
		if pose.at("/touchD").is_some() {
			jx::set(pose, "touchD", jx::arr(self.touch_d.to_vec()));
		}
	}
}

/// What the arms read besides the torso.
#[derive(Clone)]
struct ArmCtx {
	h: Vec<Option<Hand>>,
	aimed: [f64; 2],
	turned: [bool; 2],
	ramp: JsVal,
}

/// The arm of side i (posed's arm).
fn arm(c: &ArmCtx, t: &Torso, ts: &mut [f64; 2], pb: &mut PoseBuf, i: usize) -> Res<()> {
	let s = &SIDES[i];
	pb.place(s.arm);
	let hh = c.h[i].as_ref();
	let e = hh.and_then(|x| x.elbow.clone());
	let sh = pb.p(s.arm);
	let tch = hh.map(|x| x.touch.clone()).unwrap_or(JsVal::Undef);
	let tch_off = hh.and_then(|x| x.touch_off());
	let base = t.hand[i];
	let palm = hh.and_then(|x| x.palm.clone());
	let prev = hh.and_then(|x| x.prev);
	let aim_pole = |w: V3| -> V3 {
		let e = e.as_ref().unwrap();
		let p = elbow_pole(s, sh, w, t.q2);
		let dir = norm(sub(w, sh));
		let own = toward(add(sh, p), sh, dir, p);
		let at = |q: Option<V3>| match q {
			Some(q) => toward(q, sh, dir, own),
			None => own,
		};
		mix_v(at(e.from), at(e.to), e.w)
	};
	let paced = |w: V3, ts: &mut [f64; 2]| -> V3 {
		match (tch_off, prev) {
			(Some(_), Some(pv)) => {
				let (cc, sl) = Frame::capped(w, pv, sh);
				ts[i] = sl;
				cc
			}
			_ => w,
		}
	};
	let mut wrist = paced(base, ts);
	let mut a: Limb;
	let mut d: JsVal;
	let bent = elbow_pole(s, sh, t.bent[i].unwrap_or(base), t.q2);
	let mut st = hand_turn::WristSt::default();
	loop {
		let mut bend = bent;
		if c.turned[i] {
			let ee = e.as_ref().unwrap();
			let side = q_rotate(t.q2, X);
			let free = free_wrist(sh, wrist, bend, ee, 1.0 - c.aimed[i], s, side);
			let capped = prev.is_some_and(|pv| !ee.fast && len(sub(free.0, pv)) > MAX_STEP);
			let held = if capped { swing_capped(sh, prev.unwrap(), free.0, free.1, side) } else { free };
			wrist = held.0;
			bend = held.1;
			if capped {
				ts[i] = len(sub(free.0, wrist));
				pb.late[i] = len(sub(limb(sh, free.0, free.1, s.fore, s.hand, [0.0, 0.0, -1.0]).mid, limb(sh, wrist, bend, s.fore, s.hand, [0.0, 0.0, -1.0]).mid));
			}
			if c.aimed[i] > 0.0 {
				bend = mix_v(bend, aim_pole(wrist), c.aimed[i]);
			}
		} else if e.is_some() {
			bend = aim_pole(wrist);
		}
		a = limb(sh, wrist, bend, s.fore, s.hand, [0.0, 0.0, -1.0]);
		pb.quat[s.arm] = Some(a.qu);
		pb.quat[s.fore] = Some(a.ql);
		let ramp = jx::at(&c.ramp, i).clone();
		let r = hand_turn::hand_turn_x(s.hand, &a, hh, &ramp)?;
		pb.quat[s.hand] = Some(r.0);
		d = r.1;
		if let Some(sq) = st.q {
			pb.quat[s.hand] = Some(if palm.is_some() { sq } else { q_mul(a.ql, arm_turn::within_range_x(q_mul(q_conj(a.ql), sq), s.hand)) });
		}
		if tch_off.is_none() || st.last {
			break;
		}
		let toff = tch_off.unwrap();
		let qh = pb.quat[s.hand].unwrap();
		let pull = if tch.get("pull").is_nullish() { jx::num(tch.get("w")) } else { jx::num(tch.get("pull")) };
		let nw = paced(sub(base, mul(q_rotate(qh, toff), pull)), ts);
		match hand_turn::next_wrist_x(&mut st, nw, wrist, qh) {
			Some(nx) => wrist = nx,
			None => break,
		}
	}
	pb.place(s.fore);
	pb.place(s.hand);
	let qh = pb.quat[s.hand].unwrap();
	if let Some(p) = &palm {
		pb.palmed[i] = hand_hold::hold_turn(qh, a.ql, &mut p.borrow_mut())?;
	}
	if jx::truthy(tch.get("m")) {
		pb.touched[i] = touch::touch_left(q_mul(q_conj(a.ql), qh), qh, &tch, s.hand as f64)?;
	}
	if jx::truthy(&d) && palm.is_none() {
		pb.touch_d[i] = d;
	}
	Ok(())
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("arc", |call: &mut Call| {
			let a: V3 = call.arg(0);
			let b: V3 = call.arg(1);
			let w: f64 = call.arg(2);
			let sh: V3 = call.arg(3);
			call.done(arc(a, b, w, sh))
		}),
		("foreAt", |call: &mut Call| {
			let i: f64 = call.arg(0);
			let sh: V3 = call.arg(1);
			let q2: Q = call.arg(2);
			let w: V3 = call.arg(3);
			let s = if call.args.get(4).is_none_or(|x| matches!(x, JsVal::Undef)) { 1.0 } else { call.arg(4) };
			call.done(fore_at(i, sh, q2, w, s))
		}),
		("solve", |call: &mut Call| {
			let b: JsVal = call.arg(0);
			let mut u: JsVal = if call.args.get(1).is_none_or(|x| matches!(x, JsVal::Undef)) { jx::obj(vec![]) } else { call.arg(1) };
			let r = solve_js(&b, &mut u);
			if call.args.len() > 1 {
				call.put(1, &u);
			}
			call.done(r)
		}),
	]
}

/// Differential check of this lane's modules against the JS on inputs of our own: CC_SOLVE_DIFF=<cases.jsonl> (JSON lines
/// { fn, args, out } that the JS modules gave), run with `cargo test -p cc-motion --lib m::solve::diff -- --nocapture`.
/// Without the variable it checks nothing.
#[cfg(test)]
mod diff {
	use super::*;
	use crate::js::{self, FromJs, ToJs};
	use crate::m::{arm_turn, balance, hand_ramp, held_reach, knee, leg_reach, load, low_reach, mass, size};
	use crate::state::{Char, Prop};

	fn arg<T: FromJs>(a: &[JsVal], i: usize) -> T {
		T::from_js(a.get(i).unwrap_or(&JsVal::Undef))
	}
	fn res(r: Res<JsVal>) -> JsVal {
		match r {
			Ok(v) => v,
			Err(e) => jx::obj(vec![("threw", JsVal::Str(format!("{e:?}")))]),
		}
	}
	fn run_one(fname: &str, case: &JsVal) -> Result<(), String> {
		let a = jx::items(case.get("args"));
		let want = case.get("out").clone();
		let got: JsVal = match fname {
			"solve" => {
				let mut u = a[1].clone();
				res(solve_js(&a[0], &mut u))
			}
			"solveSized" => res(size::solve_sized_x(&Bx::from_js(&a[0]), &Ux::from_js(&a[1]), arg(&a, 2))),
			"arcSized" => res(size::arc_sized(arg(&a, 0), arg(&a, 1), arg(&a, 2), arg(&a, 3), arg(&a, 4)).map(|v| jx::p3(v))),
			"arc" => res(arc(arg(&a, 0), arg(&a, 1), arg(&a, 2), arg(&a, 3)).map(|v| jx::p3(v))),
			"foreAt" => res(fore_at(arg(&a, 0), arg(&a, 1), arg(&a, 2), arg(&a, 3), arg(&a, 4)).map(|q| jx::pq(q))),
			"kneePole" => res(knee::knee_pole(arg(&a, 0), arg(&a, 1), arg(&a, 2), arg(&a, 3), &a[4], arg(&a, 5))),
			"palmFor" => res(arm_turn::palm_for(arg(&a, 0), arg(&a, 1), a.get(2).unwrap_or(&JsVal::Undef))),
			"pastRange" => res(arm_turn::past_range(arg(&a, 0), arg(&a, 1))),
			"withinRange" => res(arm_turn::within_range(arg(&a, 0), arg(&a, 1)).map(|q| jx::pq(q))),
			"wristAngles" => res(arm_turn::wrist_angles(&a[0], &a[1])),
			"planTurn" => res(arm_turn::plan_turn(&a[0], arg(&a, 1), arg(&a, 2), a.get(3).unwrap_or(&JsVal::Undef))),
			"lifted" => res(held_reach::lifted(&a[0], &a[1], arg(&a, 2), &a[3], arg(&a, 4), arg(&a, 5), arg(&a, 6))),
			"reached" => res(held_reach::reached(&a[0], &a[1], arg(&a, 2), arg(&a, 3))),
			"moveInside" => res(mass::move_inside(&arg::<Vec<f64>>(&a, 0), &mass::pts_of(&a[1]), arg(&a, 2)).map(|v| v.to_js())),
			"rampPlan" => res(hand_ramp::ramp_plan(&a[0], &a[1], arg(&a, 2))),
			"pastStanding" => res(low_reach::past_standing(&a[0], &a[1], arg(&a, 2)).map(jx::n)),
			"massNotes" => res(load::mass_notes(&arg(&a, 0)).map(|v| v.to_js())),
			"free" => res(load::free(arg(&a, 0)).map(jx::n)),
			"loadBalance" => {
				let mut c: Char = arg(&a, 0);
				let b: Body = arg(&a, 2);
				let mut u: Upper = arg(&a, 3);
				let props: Obj<Prop> = arg(&a, 4);
				let mut aux: Aux = arg(&a, 5);
				load::balance(&mut c, arg(&a, 1), &b, &mut u, &props, &mut aux).map_err(|e| format!("{e:?}"))?;
				let want = jx::obj(vec![("U", want.get("U").clone()), ("load", want.get("aux").get("load").clone()), ("held", want.get("held").clone())]);
				let got = jx::obj(vec![("U", u.to_js()), ("load", aux.load.clone().unwrap_or(JsVal::Undef)), ("held", c.held.clone().unwrap_or(JsVal::Null))]);
				return js::same(&want, &got, 1e-5).map_err(|(p, w)| format!("{p}: {w}"));
			}
			"reachPlan" => {
				let mut frames: Vec<JsVal> = Vec::new();
				let mut run: Vec<usize> = Vec::new();
				let flush = |frames: &mut Vec<JsVal>, run: &mut Vec<usize>| {
					for &i in run.iter() {
						jx::set(&mut frames[i], "reach", JsVal::object(Vec::new()));
					}
					run.clear();
				};
				for (f, p) in jx::items(case.get("plan")).iter().enumerate() {
					if !p.get("copyOf").is_nullish() {
						flush(&mut frames, &mut run);
						let src = frames[jx::num(p.get("copyOf")) as usize].clone();
						frames.push(jx::with(&src, vec![("id", jx::n(f as f64))]));
					} else {
						let b = jx::obj(vec![("id", jx::n(f as f64))]);
						if jx::truthy(p.get("marked")) {
							run.push(frames.len());
						} else {
							flush(&mut frames, &mut run);
						}
						frames.push(b);
					}
				}
				flush(&mut frames, &mut run);
				let mut arr = JsVal::array(frames);
				leg_reach::reach_together(&mut arr).map_err(|e| format!("{e:?}"))?;
				JsVal::array(
					jx::items(&arr)
						.iter()
						.map(|b| {
							let r = b.get("reach");
							if !jx::truthy(r) {
								return jx::arr(vec![JsVal::Bool(false), JsVal::Null, JsVal::Null]);
							}
							let set = r.get("set");
							let ids = if jx::truthy(set) { JsVal::array(jx::items(set.get("frames")).iter().map(|x| x.get("id").clone()).collect()) } else { JsVal::Null };
							jx::arr(vec![JsVal::Bool(true), if r.get("t").is_nullish() { JsVal::Null } else { r.get("t").clone() }, ids])
						})
						.collect(),
				)
			}
			"balanceRun" => {
				std::env::set_var("LOWVIS_BALANCE_ASSIST", "1");
				let mut c: Char = Char::from_js(case.get("c"));
				let bodies = c.body.clone().unwrap_or_default();
				let spec = case.get("spec").clone();
				let ff = jx::num(case.get("F"));
				for (n, st) in jx::items(case.get("steps")).iter().enumerate() {
					let f = jx::num(st.get("f"));
					c.body_now = bodies.get(f as usize).cloned();
					let mut u = Upper::from_js(st.get("U"));
					let ctx = jx::obj(vec![("spec", spec.clone()), ("props", jx::obj(vec![])), ("F", jx::n(ff)), ("pass", st.get("pass").clone())]);
					let got = res(balance::balance_solve(&mut c, f, &mut u, &ctx));
					js::same(st.get("out"), &got, 1e-5).map_err(|(p, w)| format!("step {n} (f {f}, pass {}): {p}: {w}", jx::num(st.get("pass"))))?;
				}
				return Ok(());
			}
			other => return Err(format!("no runner for {other}")),
		};
		if jx::truthy(want.get("threw")) {
			return if jx::truthy(got.get("threw")) { Ok(()) } else { Err(format!("JS threw {}, the port gave a value", js::short(want.get("threw")))) };
		}
		js::same(&want, &got, 1e-5).map_err(|(p, w)| format!("{p}: {w}"))
	}

	#[test]
	fn diff() {
		let Ok(path) = std::env::var("CC_SOLVE_DIFF") else { return };
		let text = std::fs::read_to_string(&path).expect("cases");
		let mut by: Vec<(String, usize, usize, Vec<String>)> = Vec::new();
		for line in text.lines().filter(|l| !l.trim().is_empty()) {
			let case = js::parse(line).expect("a case");
			let fname = case.get("fn").str().unwrap_or("").to_string();
			let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_one(&fname, &case))).unwrap_or_else(|p| Err(format!("panicked: {:?}", p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())))));
			let slot = match by.iter().position(|x| x.0 == fname) {
				Some(i) => i,
				None => {
					by.push((fname.clone(), 0, 0, Vec::new()));
					by.len() - 1
				}
			};
			by[slot].1 += 1;
			match r {
				Ok(()) => by[slot].2 += 1,
				Err(e) => {
					if by[slot].3.len() < 4 {
						by[slot].3.push(e)
					}
				}
			}
		}
		let mut bad = 0;
		for (f, n, ok, errs) in &by {
			println!("diff {f}: {ok} of {n} the same");
			for e in errs {
				println!("    {e}");
			}
			bad += n - ok;
		}
		assert_eq!(bad, 0, "{bad} cases differ from the JS");
	}
}
