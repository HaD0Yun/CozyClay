//! src/motion3/compiler/socket-grip.js: the hand of a fit whose anchor takes a grasp holds the object by its socket.
//! The palm frame comes from the socket; with no side given the hand rolls about the axis to where the arm holds it most
//! easily, and the knuckle line may tilt on it (an oblique grip, priced, up to TILT deg). The fingers' point stays where
//! the fit put it; the elbow swivels to the least strained pole. A carry held by a socket keeps, after the grab, the
//! wrist turn it had on the grab frame.
use super::anchors::anchor_socket;
use super::arm_orient::{swivel, wrist_need, SwivelOpts, Turns, ELBOW_REST, WRIST_COMFORT, WRIST_LIMITS};
use super::compile::{entries, m3_js, m3_of, truthy, Out};
use super::hold::{aim_arm, orient, Pose3};
use super::limbs::{palm_axes, two_bone, PalmAxes, Stop};
use super::math::{apply, axis_rot, col, cols, cross, dot, len, mul, norm, scale, sub, t, M3, V3};
use super::overlap::prop_key;
use super::pose::{Chans, Diag, Res};
use super::seam;
use super::skeleton::{Skeleton, State};
use crate::js::JsVal;
use crate::math as jm;

const ITER: usize = 3;
const ROLLS: usize = 12;
const TEMP: f64 = 0.05;
const PULL: f64 = 0.3;
fn deg() -> f64 {
	180.0 / jm::PI
}
const TILT: f64 = 40.0;
const SLANT: f64 = 1.0;
const STEADY: f64 = 0.3;
const TILTS: [f64; 5] = [-TILT, -TILT / 2.0, 0.0, TILT / 2.0, TILT];

/// The Boltzmann-weighted mean of [value, cost] pairs at a softer temperature (STEADY).
fn mean(all: &[(f64, f64)]) -> f64 {
	let low = jm::min_of(&all.iter().map(|x| x.1).collect::<Vec<_>>());
	let e: Vec<(f64, f64)> = all.iter().map(|(a, c)| (*a, jm::exp(-(c - low) / STEADY))).collect();
	e.iter().fold(0.0, |m, (a, x)| m + a * x) / e.iter().fold(0.0, |m, (_, x)| m + x)
}

/// The Boltzmann-weighted circular mean of ROLLS angles under cost(th).
fn softmin(cost: &dyn Fn(f64) -> f64) -> f64 {
	let all: Vec<(f64, f64)> = (0..ROLLS)
		.map(|i| {
			let th = (2.0 * jm::PI * i as f64) / ROLLS as f64 - jm::PI;
			(th, cost(th))
		})
		.collect();
	let low = jm::min_of(&all.iter().map(|x| x.1).collect::<Vec<_>>());
	let m = all.iter().fold([0.0, 0.0], |acc, (th, v)| {
		let e = jm::exp(-(v - low) / TEMP);
		[acc[0] + e * jm::cos(*th), acc[1] + e * jm::sin(*th)]
	});
	jm::atan2(m[1], m[0])
}
fn cols_of(a: &PalmAxes) -> M3 {
	cols(a.d, a.l, a.n)
}

/// True when the anchor named `name` takes a grasp (an object anchor with `grasp`).
pub fn grasp_anchor(spec: &JsVal, name: &str) -> bool {
	let a = spec.get("anchors").get(name);
	a.get("kind").str() == Some("object") && truthy(a.get("grasp"))
}

/// True when the agent's own keys (spec.keys, not a skill's or a generator's) turn hand k's wrist.
pub fn own_wrist(spec: &JsVal, k: &str) -> bool {
	spec.get("keys").arr().unwrap_or(&[]).iter().any(|key| {
		let src = key.get("src");
		(!truthy(src) || src.str().is_some_and(|s| s.starts_with("keys["))) && (!matches!(key.get("set").get(&format!("wtwist_{k}")), JsVal::Undef) || !matches!(key.get("set").get(&format!("wflex_{k}")), JsVal::Undef))
	})
}

/// True when a grasp fit of hand k is anchored on body or group `id` (on it, a part of it, or a group holding it).
pub fn grasped_by(spec: &JsVal, scene: &JsVal, id: &str, k: &str) -> bool {
	let env = seam::env();
	let parts = env.parts_of(scene, id);
	spec.get("fits").arr().unwrap_or(&[]).iter().any(|fit| {
		let anchor = prop_key(fit.get("anchor"));
		if fit.get("side").str() != Some(k) || !grasp_anchor(spec, &anchor) {
			return false;
		}
		let at = prop_key(spec.get("anchors").get(&anchor).get("object"));
		at == id || parts.contains(&at) || env.parts_of(scene, &at).iter().any(|p| parts.contains(p))
	})
}

/// The carry hand k holds at frame f by a socket: { id, grab, keyed }.
#[derive(Clone, Debug, PartialEq)]
pub struct SocketCarry {
	pub id: String,
	pub grab: f64,
	pub keyed: bool,
}
pub fn socket_carry(out: &Out, k: &str, f: f64) -> Res<Option<SocketCarry>> {
	let ctx = &out.ctx;
	let spec = &ctx.spec;
	if !spec.get("fits").arr().unwrap_or(&[]).iter().any(|fit| fit.get("side").str() == Some(k) && grasp_anchor(spec, &prop_key(fit.get("anchor")))) {
		return Ok(None);
	}
	for (id, o) in entries(spec.get("objects")) {
		if truthy(o.get("prop")) && out.object_hand(&id, f)?.as_deref() == Some(k) && grasped_by(spec, &ctx.scene, &id, k) {
			let keyed = o.get("keys").arr().is_some_and(|a| !a.is_empty());
			return Ok(Some(SocketCarry { id, grab: out.carry_span(&o).0, keyed }));
		}
	}
	Ok(None)
}

/// A planned grasp frame: { R, roll, tilt }.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GraspPlan {
	pub r: M3,
	pub roll: f64,
	pub tilt: f64,
}

/// The world socket and grasp of a fit without one (grip.rs: an upright thin body under a plain anchor).
pub struct Implicit {
	pub w: JsVal,
	pub grasp: String,
}

/// socketHand: turn the hand of fit `on` (fit, w) into its anchor's socket grasp; effector(st) is the fit's effector
/// point on a pose.
#[allow(clippy::too_many_arguments)]
pub fn socket_hand(out: &Out, s: &mut State, side: &str, k: &str, c: &Chans, diag: &mut Diag, fit: &JsVal, on_w: f64, effector: &dyn Fn(&State) -> V3, implicit: Option<Implicit>, f: Option<f64>) -> Res<()> {
	let ctx = &out.ctx;
	let sk: &Skeleton = &ctx.sk;
	let env = seam::env();
	let a = sk.i(&format!("{side}Arm"));
	let fa = sk.i(&format!("{side}ForeArm"));
	let h = sk.i(&format!("{side}Hand"));
	let plain = s.r[fa];
	let anchor = prop_key(fit.get("anchor"));
	let w = match &implicit {
		Some(i) => i.w.clone(),
		None => anchor_socket(out, &anchor, s, diag, Some(c), Some(k))?,
	};
	let ff = effector(s);
	let fwd = norm(sub(s.p[h], s.p[fa]));
	// a support hold's arm is placed as a flat palm's, the fingers on the forearm's line (towardDown turns them after)
	let grasp = match &implicit {
		Some(i) => i.grasp.clone(),
		None => prop_key(ctx.spec.get("anchors").get(&anchor).get("grasp")),
	};
	let yaw = c.get("yaw").map(|x| x.to_js()).unwrap_or(JsVal::Undef);
	let base = env.socket_palm(side, &w, if grasp == "support" { "palm" } else { &grasp }, fwd, &yaw);
	let measure = |st: &State| Pose3 { pos: effector(st), r: cols_of(&palm_axes(sk, st, side)) };
	let now = measure(s);
	let planned = {
		let s0: &State = s;
		// free to roll about its axis (no `from`): the roll the arm holds most easily, pulled lightly toward the fingers
		// on the forearm's line; then the knuckle line tilts on the bar up to TILT deg, priced
		let strain = |r: M3| -> f64 {
			let aim = aim_arm(sk, s0, side, &Pose3 { pos: ff, r }, &now, 1.0, Some("palm"));
			swivel(sk, s0, side, &aim.goal, aim.wrist_at(&aim.goal), aim.plane, ELBOW_REST, SwivelOpts::default()).cost
		};
		let turned = |th: f64| mul(&axis_rot(col(&base, 1), th * deg()), &base);
		let pick = || -> GraspPlan {
			let free = truthy(w.get("axis")) && !truthy(w.get("from")) && grasp != "palm";
			let roll = if free { softmin(&|th| strain(turned(th)) + PULL * (1.0 - jm::cos(th))) } else { 0.0 };
			let rolled = turned(roll);
			let tilted = |a: f64| mul(&axis_rot(col(&rolled, 2), a), &rolled);
			let tilt = if truthy(w.get("axis")) && grasp != "palm" { mean(&TILTS.iter().map(|&a| (a, strain(tilted(a)) + SLANT * jm::pow(a / TILT, 2.0))).collect::<Vec<_>>()) } else { 0.0 };
			GraspPlan { r: tilted(tilt), roll, tilt }
		};
		planned_grasp(out, &anchor, k, f, &pick)?
	};
	let (roll, tilt) = (planned.roll, planned.tilt);
	let mut r = planned.r;
	let mut aim = aim_arm(sk, s, side, &Pose3 { pos: ff, r }, &now, on_w, Some("palm"));
	let arm = swivel(sk, s, side, &aim.goal, aim.wrist_at(&aim.goal), aim.plane, ELBOW_REST, SwivelOpts { w: on_w, ..Default::default() });
	// a support hold: the elbow swivels as for that flat palm, then the fingers turn from the forearm's line down the
	// face only as far as the wrist turns comfortably (towardDown)
	if grasp == "support" {
		let wt = aim.wrist_at(&aim.goal);
		two_bone(sk, s, a, fa, h, wt, arm.pole, ELBOW_REST, Some(Stop::Elbow));
		r = toward_down(sk, s, side, &env.socket_palm(side, &w, &grasp, fwd, &yaw), ff, &measure);
		// the palm against the hand bone measured again on the arm just placed
		let mut again = aim_arm(sk, s, side, &Pose3 { pos: ff, r }, &measure(s), on_w, Some("palm"));
		again.plane = aim.plane;
		aim = again;
	}
	let mut need = Turns::default();
	for i in 0..ITER {
		let wt = aim.wrist_at(if i > 0 { &s.r[h] } else { &aim.goal });
		two_bone(sk, s, a, fa, h, wt, arm.pole, ELBOW_REST, Some(Stop::Elbow));
		need = orient(sk, s, side, h, fa, &aim.goal);
	}
	diag.set(
		&format!("grip_{k}"),
		JsVal::object(vec![
			("w".into(), JsVal::Num(on_w)),
			("socket".into(), JsVal::Bool(true)),
			("twist".into(), JsVal::Num(need.twist)),
			("flex".into(), JsVal::Num(need.flex)),
			("dev".into(), JsVal::Num(need.dev)),
			("roll".into(), JsVal::Num(roll * deg())),
			("tilt".into(), JsVal::Num(tilt)),
		]),
	);
	diag.set(&format!("socket_{k}"), JsVal::object(vec![("rel".into(), m3_js(&mul(&t(&plain), &s.r[h])))]));
	Ok(())
}

/// A support hold's palm frame R with its fingers turned from the forearm's line on the face toward straight down as far
/// as the wrist turns comfortably, by bisection on the turn.
fn toward_down(sk: &Skeleton, s: &State, side: &str, r: &M3, ff: V3, measure: &dyn Fn(&State) -> Pose3) -> M3 {
	let h = sk.i(&format!("{side}Hand"));
	let fa = sk.i(&format!("{side}ForeArm"));
	let d = col(r, 0);
	let n = col(r, 2);
	let ax_t = norm(sub(s.p[h], s.p[fa]));
	let f = sub(ax_t, scale(n, dot(ax_t, n)));
	let ax = cross(f, d);
	if len(f) < 1e-6 || len(ax) < 1e-6 {
		return *r;
	}
	let fp = norm(f);
	let full = jm::acos(jm::max(-1.0, jm::min(1.0, dot(fp, d)))) * deg();
	let axis = norm(ax);
	let frame = |dg: f64| {
		let d2 = norm(apply(&axis_rot(axis, dg), fp));
		cols(d2, cross(n, d2), n)
	};
	let now = measure(s);
	let neutral = mul(&s.r[fa], &mul(&t(&sk.rest_world_rot[fa]), &sk.rest_world_rot[h]));
	let l = apply(&mul(&neutral, &t(&s.r[h])), palm_axes(sk, s, side).l);
	let within = |v: f64, [lo, hi]: [f64; 2]| v >= lo && v <= hi;
	let ok = |dg: f64| {
		let need = wrist_need(&neutral, &aim_arm(sk, s, side, &Pose3 { pos: ff, r: frame(dg) }, &now, 1.0, Some("palm")).goal, ax_t, l);
		within(need.dev, WRIST_COMFORT.dev) && within(need.flex, WRIST_LIMITS.flex) && within(need.twist, WRIST_LIMITS.twist)
	};
	if ok(full) {
		return *r;
	}
	let (mut lo, mut hi) = (0.0, full);
	for _ in 0..10 {
		let mid = (lo + hi) / 2.0;
		if ok(mid) {
			lo = mid;
		} else {
			hi = mid;
		}
	}
	frame(lo)
}

/// The grasp frame a reach turns the hand into, chosen once on the reach's first full-weight frame and kept on the
/// approach to it (ctx.graspPlans, per bake).
fn planned_grasp(out: &Out, name: &str, k: &str, f: Option<f64>, pick: &dyn Fn() -> GraspPlan) -> Res<GraspPlan> {
	let ctx = &out.ctx;
	let ch = format!("w_{name}_{k}");
	let Some(f) = f.filter(|f| f.fract() == 0.0 && f.is_finite()) else { return Ok(pick()) };
	let at = |g: f64| out.weight_at(&ch, g).unwrap_or(0.0);
	let mut a = f;
	while a > 0.0 && at(a - 1.0) > 1e-3 {
		a -= 1.0;
	}
	let mut g = a;
	while g < ctx.frame_count as f64 - 1.0 && at(g) < 0.999 && at(g + 1.0) > 1e-3 {
		g += 1.0;
	}
	let key = format!("{ch}:{}", jm::num_str(a));
	// from the grasp on, the hand follows what it holds (carried, it moves): the plan covers the approach only
	if f >= g {
		let plan = pick();
		if f == g {
			ctx.grasp_plans.borrow_mut().insert(key, Some(plan));
		}
		return Ok(plan);
	}
	if !ctx.grasp_plans.borrow().contains_key(&key) {
		ctx.grasp_plans.borrow_mut().insert(key.clone(), None);
		plain_or_solved(out, g)?;
	}
	let got = ctx.grasp_plans.borrow().get(&key).cloned().flatten();
	Ok(got.unwrap_or_else(pick))
}

/// (ctx.hold?.plainFrame ?? ctx.solvedAt)(g)
fn plain_or_solved(out: &Out, g: f64) -> Res<Option<std::rc::Rc<super::compile::Solved>>> {
	let hook = out.ctx.hold.borrow().clone();
	match hook {
		Some(h) => h.plain_frame(out, g),
		None => out.solved_at(g),
	}
}

/// The hand of a socket carry after its grab keeps the grab frame's wrist turn against the forearm, read once per bake
/// off the grab frame solved without the keys.
pub fn keep_socket_turn(out: &Out, s: &mut State, side: &str, k: &str, carry: &SocketCarry) -> Res<()> {
	let ctx = &out.ctx;
	let sk = &ctx.sk;
	let key = format!("{k}:{}", jm::num_str(carry.grab));
	if !ctx.socket_turns.borrow().contains_key(&key) {
		ctx.socket_turns.borrow_mut().insert(key.clone(), None);
		let rel = plain_or_solved(out, carry.grab)?.and_then(|fr| m3_of(fr.diag.get(&format!("socket_{k}")).get("rel")));
		ctx.socket_turns.borrow_mut().insert(key.clone(), rel);
	}
	let rel = ctx.socket_turns.borrow().get(&key).cloned().flatten();
	let Some(rel) = rel else { return Ok(()) };
	let fa = sk.i(&format!("{side}ForeArm"));
	let h = sk.i(&format!("{side}Hand"));
	let goal = mul(&s.r[fa], &rel);
	orient(sk, s, side, h, fa, &goal);
	Ok(())
}

/// A JS { p, axis } socket for an implicit grasp.
pub fn implicit_socket(p: V3, axis: V3) -> JsVal {
	JsVal::object(vec![("p".into(), JsVal::from_v3(p)), ("axis".into(), JsVal::from_v3(axis))])
}
