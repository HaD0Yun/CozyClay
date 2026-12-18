//! src/motion3/compiler/grip.js: the hand a fit puts on a scene body takes a grip on it. While a fit's weight is on and
//! its anchor is on a body (an object anchor's body, or any body within NEAR m of the anchor): the fingers stay on the
//! forearm's line; the hand rolls about it (a thin body's long axis across the palm, else the end-state-comfort thumb),
//! stopping where the forearm's twist leaves its comfortable range; the fingers' point stays where the fit put it. The
//! spec wins (its own wrist keys, orient: false); a carrying hand keeps its carry's grip; a grasp anchor turns the hand
//! by its socket (socket_grip.rs).
use super::anchors::resolve_anchor;
use super::arm_orient::{wrist_need, Turns, ELBOW_REST, WRIST_COMFORT};
use super::compile::{entries, m3_of, truthy, v3_of, Out};
use super::hold::{aim_arm, orient, Pose3};
use super::limbs::{palm_axes, two_bone, Stop};
use super::math::{add, apply, axis_rot, cols, cross, dot, len, mul, norm, ry, scale, sub, t, M3, V3};
use super::overlap::prop_key;
use super::pose::{Chans, Diag, Res};
use super::seam::{self, Now};
use super::skeleton::{Skeleton, State};
use super::socket_grip::{grasp_anchor, implicit_socket, keep_socket_turn, own_wrist, socket_carry, socket_hand, Implicit};
use crate::js::JsVal;
use crate::math as jm;

const NEAR: f64 = 0.06;
const UPRIGHT: f64 = 0.8;
const THIN: f64 = 0.045;
const ALIGN: f64 = 0.3;
const PREFER: f64 = 30.0;
fn deg() -> f64 {
	180.0 / jm::PI
}
const ITER: usize = 2;
const UP: V3 = [0.0, 1.0, 0.0];
fn flat(v: V3, n: V3) -> V3 {
	sub(v, scale(n, dot(v, n)))
}

/// The fit of side k whose weight is on most at channels c, its weight times the arm's IK weight.
fn active_fit(spec: &JsVal, c: &Chans, k: &str) -> Option<(JsVal, f64)> {
	let mut best: Option<(JsVal, f64)> = None;
	for fit in spec.get("fits").arr().unwrap_or(&[]) {
		let w = c.or(&format!("w_{}_{}", prop_key(fit.get("anchor")), prop_key(fit.get("side"))), 0.0);
		if fit.get("side").str() == Some(k) && !matches!(fit.get("orient"), JsVal::Bool(false)) && w > 1e-4 && best.as_ref().map(|b| w > b.1).unwrap_or(true) {
			best = Some((fit.clone(), w));
		}
	}
	best.map(|(fit, w)| (fit, w * jm::min(1.0, jm::max(0.0, c.or(&format!("armw_{k}"), 0.0)))))
}

/// The fit's effector point on pose s (anchors.rs measureProps' rule for a prop point; the joints' mean otherwise).
fn effector_at(sk: &Skeleton, spec: &JsVal, s: &State, side: &str, eff: &JsVal) -> Option<V3> {
	if truthy(eff.get("prop")) {
		let prop = spec.get("props").get(&prop_key(eff.get("prop")));
		if !truthy(prop) {
			return None;
		}
		let ax = palm_axes(sk, s, side);
		let origin = prop.get("origin").arr().unwrap_or(&[]);
		let o = scale(origin.iter().fold([0.0, 0.0, 0.0], |a, b| add(a, sk.idx(&prop_key(b)).map(|j| s.p[j]).unwrap_or([f64::NAN; 3]))), 1.0 / origin.len() as f64);
		let point = prop_key(eff.get("point"));
		let [d, l, n] = if point == "origin" { [0.0, 0.0, 0.0] } else { v3_of(prop.get("points").get(&point)).unwrap_or([0.0, 0.0, 0.0]) };
		return Some(add(o, add(scale(ax.d, d), add(scale(ax.l, l), scale(ax.n, n)))));
	}
	let js: Vec<String> = match eff.get("joints").arr() {
		Some(a) => a.iter().map(prop_key).collect(),
		None => vec![format!("{side}HandIndex2"), format!("{side}HandMiddle2")],
	};
	Some(scale(js.iter().fold([0.0, 0.0, 0.0], |a, j| add(a, sk.idx(j).map(|i| s.p[i]).unwrap_or([f64::NAN; 3]))), 1.0 / js.len() as f64))
}

/// The carry entry over body id (its own or a group's) and the side whose prop carries it.
struct CarryOf {
	key: String,
	side: Option<String>,
}
fn carry_of(out: &Out, id: &str) -> Option<CarryOf> {
	let spec = &out.ctx.spec;
	let o = out.ctx.scene.get("objects").get(id);
	let mut chain = vec![id.to_string()];
	if let Some(a) = o.get("ancestors").arr() {
		chain.extend(a.iter().map(prop_key));
	}
	for k in chain {
		let e = spec.get("objects").get(&k);
		if truthy(e.get("prop")) {
			let side = spec.get("props").get(&prop_key(e.get("prop"))).get("hand").str().map(String::from);
			return Some(CarryOf { key: k, side });
		}
	}
	None
}

/// Whether hand k takes the grip on keyed carry `key` at frame f although it carries it: answers the frame to read the
/// carried body at (before the grab), or None.
fn own_grip(out: &Out, key: Option<&str>, k: &str, f: f64) -> Res<Option<f64>> {
	let ctx = &out.ctx;
	let hook = ctx.hold.borrow().clone();
	let Some(hook) = hook else { return Ok(None) };
	let Some(key) = key else { return Ok(None) };
	let o = ctx.spec.get("objects").get(key);
	let half = v3_of(ctx.scene.get("objects").get(key).get("half"));
	if !truthy(o.get("prop"))
		|| ctx.spec.get("props").get(&prop_key(o.get("prop"))).get("hand").str() != Some(k)
		|| !o.get("keys").arr().is_some_and(|a| !a.is_empty())
		|| matches!(o.get("grab"), JsVal::Undef)
		|| !matches!(o.get("at"), JsVal::Undef)
		|| !matches!(o.get("along"), JsVal::Undef)
		|| half.is_some_and(|h| thin_axis(h) >= 0)
	{
		return Ok(None);
	}
	let (grab, _) = hook.span(out, key)?;
	Ok(if grab >= 1.0 && f <= jm::max(grab, hook.first_key(out, key)? - 1.0) { Some(jm::min(f, grab - 1.0)) } else { None })
}

/// A body box the grip is on.
struct BoxAt {
	r: M3,
	half: V3,
	id: String,
}

/// The body box the grip is on: the anchor's object (its nearest part) or the nearest body within NEAR m; None when none.
fn body_at(out: &Out, f: f64, k: &str, pa: V3, anchor: &JsVal, now: &Now) -> Res<Option<BoxAt>> {
	let ctx = &out.ctx;
	let env = seam::env();
	let scene = ctx.scene.get("objects");
	let ids: Vec<String> = if anchor.get("kind").str() == Some("object") { env.parts_of(&ctx.scene, &prop_key(anchor.get("object"))) } else { entries(scene).into_iter().map(|(k, _)| k).collect() };
	let mut best: Option<(BoxAt, f64)> = None;
	for id in ids {
		let Some(half) = v3_of(scene.get(&id).get("half")).filter(|_| truthy(scene.get(&id).get("half"))) else { continue };
		let carry = carry_of(out, &id);
		let own = own_grip(out, carry.as_ref().map(|c| c.key.as_str()), k, f)?;
		let pose = out.object_pose(&id, own.unwrap_or(f), if own.is_none() { Some(now) } else { None })?;
		let pose = if pose.is_nullish() { scene.get(&id).clone() } else { pose };
		let Some(r) = m3_of(pose.get("R")) else { continue };
		let pos = v3_of(pose.get("pos")).unwrap_or([f64::NAN; 3]);
		let d = env.sd_box(pa, pos, &r, half);
		if best.as_ref().map(|b| d < b.1).unwrap_or(true) {
			best = Some((BoxAt { r, half, id }, d));
		}
	}
	// a body this hand carries keeps the carry's own grip, and no other body takes its place
	let Some((b, d)) = best else { return Ok(None) };
	if let Some(carry) = carry_of(out, &b.id) {
		if carry.side.as_deref() == Some(k) && own_grip(out, Some(&carry.key), k, f)?.is_none() {
			return Ok(None);
		}
	}
	Ok(if anchor.get("kind").str() == Some("object") || d <= NEAR { Some(b) } else { None })
}

/// The long axis of a thin body (two half sizes under THIN m), else -1.
fn thin_axis(half: V3) -> i32 {
	let long = (0..3).fold(0, |a, i| if half[i] > half[a] { i } else { a });
	if (0..3).filter(|i| *i != long).all(|i| half[i] < THIN) {
		long as i32
	} else {
		-1
	}
}

/// The hand's palm frame (columns d, l, n) for the grip.
fn grip_frame(side: &str, d: V3, now: V3, yaw_deg: f64, axis: Option<V3>) -> M3 {
	let right = side == "Right";
	let medial = apply(&ry(yaw_deg), [if right { 1.0 } else { -1.0 }, 0.0, 0.0]);
	let vy = d[1].abs();
	let thumb = flat(add(scale(UP, 1.0 - vy), scale(medial, vy)), d);
	let want = norm(if len(thumb) > 1e-3 { thumb } else { flat(medial, d) });
	// a thin body lies across the palm: of its two ends the thumb takes the one the forearm turns to least
	let Some(across) = axis.map(|a| flat(a, d)) else { return cols(d, want, cross(d, want)) };
	if len(across) <= ALIGN {
		return cols(d, want, cross(d, want));
	}
	let turn = |l: V3| jm::acos(jm::max(-1.0, jm::min(1.0, dot(l, now)))) * deg() - if dot(l, want) > 0.0 { PREFER } else { 0.0 };
	let a = norm(across);
	let l = if turn(a) <= turn(scale(a, -1.0)) { a } else { scale(a, -1.0) };
	cols(d, l, cross(d, l))
}

/// Frame F turned about its own d so the forearm's whole twist stays within the comfortable range.
fn comfortable(fm: M3, now: V3, twist: f64) -> M3 {
	let d = [fm[0][0], fm[1][0], fm[2][0]];
	let l = [fm[0][1], fm[1][1], fm[2][1]];
	let want = jm::atan2(dot(cross(now, l), d), dot(now, l)) * deg();
	let [lo, hi] = WRIST_COMFORT.twist;
	let got = jm::min(hi, jm::max(lo, twist + want)) - twist;
	if (got - want).abs() < 1e-6 {
		return fm;
	}
	let r = apply(&axis_rot(d, got), now);
	cols(d, r, cross(d, r))
}

/// gripHand: turn the hand of a fit onto the body under its anchor; a no-op when nothing asks for it.
#[allow(clippy::too_many_arguments)]
pub fn grip_hand(out: &Out, s: &mut State, side: &str, k: &str, c: &Chans, f: f64, diag: &mut Diag) -> Res<()> {
	let ctx = &out.ctx;
	let sk: &Skeleton = &ctx.sk;
	let spec = &ctx.spec;
	let on = active_fit(spec, c, k);
	let carry = socket_carry(out, k, f)?;
	let grasp = on.as_ref().is_some_and(|(fit, w)| *w >= 1e-3 && grasp_anchor(spec, &prop_key(fit.get("anchor"))));
	let wrist_keyed = if carry.is_some() || grasp { own_wrist(spec, k) } else { c.or(&format!("wtwist_{k}"), 0.0).abs() > 1e-3 || c.or(&format!("wflex_{k}"), 0.0).abs() > 1e-3 };
	if wrist_keyed {
		return Ok(());
	}
	// a hand that holds what it carries by a socket keeps the grasp it took on the grab frame
	if let Some(carry) = &carry {
		if f > carry.grab {
			return if carry.keyed { Ok(()) } else { keep_socket_turn(out, s, side, k, carry) };
		}
	}
	let Some((fit, on_w)) = on else { return Ok(()) };
	if on_w < 1e-3 {
		return Ok(());
	}
	let eff_of = fit.get("effector").clone();
	let eff_of = if eff_of.is_nullish() { JsVal::object(vec![]) } else { eff_of };
	let effector = |st: &State| effector_at(sk, spec, st, side, &eff_of).unwrap_or([f64::NAN; 3]);
	if grasp {
		return socket_hand(out, s, side, k, c, diag, &fit, on_w, &effector, None, Some(f));
	}
	// a hand that carries something on this frame holds that (its carry's grip), whatever its fit's anchor
	for (id, o) in entries(spec.get("objects")) {
		if truthy(o.get("prop")) && out.object_hand(&id, f)?.as_deref() == Some(k) && own_grip(out, Some(&id), k, f)?.is_none() {
			return Ok(());
		}
	}
	let anchor_name = prop_key(fit.get("anchor"));
	let anchor = spec.get("anchors").get(&anchor_name).clone();
	// a point of a prop another hand holds is the second-hand grip's (second-hand.js)
	if anchor.get("kind").str() == Some("prop") {
		return Ok(());
	}
	let pa = add(resolve_anchor(out, &anchor_name, s, diag, c, Some(k))?, v3_of(fit.get("offset")).unwrap_or([0.0, 0.0, 0.0]));
	let bx = {
		let now = Now { s: &*s, diag: Some(&*diag), c: Some(c) };
		body_at(out, f, k, pa, &anchor, &now)?
	};
	let Some(bx) = bx else { return Ok(()) };
	let Some(eff) = effector_at(sk, spec, s, side, &eff_of) else { return Ok(()) };
	let measure = |st: &State| {
		let ax = palm_axes(sk, st, side);
		Pose3 { pos: effector(st), r: cols(ax.d, ax.l, ax.n) }
	};
	let a = sk.i(&format!("{side}Arm"));
	let fa = sk.i(&format!("{side}ForeArm"));
	let h = sk.i(&format!("{side}Hand"));
	let long = thin_axis(bx.half);
	let axis = if long >= 0 {
		let mut u = [0.0; 3];
		u[long as usize] = 1.0;
		Some(apply(&bx.r, u))
	} else {
		None
	};
	// an upright thin body (a cup, a can) under a plain anchor that nothing carries is held the way a grasp holds it
	if let Some(axis) = axis {
		if axis[1].abs() > UPRIGHT && carry_of(out, &bx.id).is_none() {
			return socket_hand(out, s, side, k, c, diag, &fit, on_w, &effector, Some(Implicit { w: implicit_socket(pa, axis), grasp: "power".into() }), Some(f));
		}
	}
	let ax = palm_axes(sk, s, side);
	let roll = norm(flat(ax.l, ax.d));
	let ax_t = norm(sub(s.p[h], s.p[fa]));
	let neutral = mul(&s.r[fa], &mul(&t(&sk.rest_world_rot[fa]), &sk.rest_world_rot[h]));
	let twist = wrist_need(&neutral, &s.r[h], ax_t, apply(&mul(&neutral, &t(&s.r[h])), ax.l)).twist;
	let palm = Pose3 { pos: eff, r: comfortable(grip_frame(side, ax.d, roll, c.or("yaw", 0.0), axis), roll, twist) };
	let aim = aim_arm(sk, s, side, &palm, &measure(s), on_w, Some("palm"));
	let mut need = Turns::default();
	for i in 0..ITER {
		// the elbow keeps the plane the arm had (bendPlane), the fingers' point goes back where the fit put it
		let wt = aim.wrist_at(if i > 0 { &s.r[h] } else { &aim.goal });
		two_bone(sk, s, a, fa, h, wt, aim.plane, ELBOW_REST, Some(Stop::Elbow));
		need = orient(sk, s, side, h, fa, &aim.goal);
	}
	diag.set(&format!("grip_{k}"), JsVal::object(vec![("w".into(), JsVal::Num(on_w)), ("twist".into(), JsVal::Num(need.twist)), ("flex".into(), JsVal::Num(need.flex)), ("dev".into(), JsVal::Num(need.dev))]));
	Ok(())
}
