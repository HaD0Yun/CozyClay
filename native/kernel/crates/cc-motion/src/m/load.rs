//! engine-simple/load.js (191 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion load` against the module's traces.
//!
//! A prop's mass and what the engine does with it (the JS header has the rules). The JS changes the key it is given in
//! place, and that key is one of the character's own (c.keys); here a key is a value, so the functions that change it
//! take it `&mut` and write the same change into the equal key of c.keys (the first, L then R).
#![allow(clippy::all)]
use crate::js::{JsVal, ToJs};
use crate::m::prop_frame::PAD;
use crate::m::solve::jx;
use crate::math::*;
use crate::rig::{j, rig};
use crate::state::*;
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
pub const BODY_MASS: f64 = 70.0;
pub const LIMIT: f64 = 5.75;

/// kg and m: the NIOSH lifting equation's load constant and the horizontal distance it holds at.
const LOAD: f64 = 23.0;
const AT: f64 = 0.25;
const GRIP: f64 = 0.176;
const SPAN: f64 = 12.0;
const MIN_LIFT: f64 = 4.0;
const LEAN_MAX: f64 = 0.17;
/// The chest's front and half width, either look (load.js FRONT, HALF: from body-parts.js bodyParts of the block and
/// cube looks' Spine2 part, as the JS works them out at load; the values node gives for them).
const FRONT: f64 = 0.0844568434357643;
const HALF: f64 = 0.23362822491644264;

fn shoulders() -> V3 {
	let r = &rig().rest;
	[0.0, r[j::LEFT_ARM][1] - r[j::HIPS][1], r[j::LEFT_ARM][2] - r[j::HIPS][2]]
}
fn hc() -> f64 {
	rig().rest[j::HIPS][1]
}
fn elbow() -> f64 {
	rig().rest[j::LEFT_ARM][1] - rig().rest[j::HIPS][1] - len(rig().offset[j::LEFT_FORE_ARM])
}
fn fore() -> f64 {
	rig().rest[j::LEFT_ARM][2] - rig().rest[j::HIPS][2] + len(rig().offset[j::LEFT_HAND])
}

/// 0..1: how much of the load's balance a body takes while the reach assist hinges its hips by `bend`.
pub fn free(bend: f64) -> Res<f64> {
	Ok(free_of(bend))
}
pub fn free_of(bend: f64) -> f64 {
	clamp01(1.0 - bend / 0.15)
}
/// Half of prop p's extent along world direction d (its box, as it is turned now).
fn half_along(p: &Prop, d: V3) -> f64 {
	let q = p.q.unwrap_or([f64::NAN; 4]);
	let size = p.size.as_ref().map(|s| [0, 1, 2].map(|k| jx::num(jx::at(s, k)))).unwrap_or([f64::NAN; 3]);
	let mut sum = 0.0;
	for a in 0..3 {
		let unit = [0, 1, 2].map(|b| if a == b { 1.0 } else { 0.0 });
		sum = sum + dot(q_rotate(q, unit), d).abs() * size[a] / 2.0;
	}
	sum
}

pub fn mass_of(p: &Prop) -> Res<f64> {
	Ok(mass_of_p(Some(p)))
}
fn mass_of_p(p: Option<&Prop>) -> f64 {
	match p.and_then(|p| p.mass) {
		Some(m) if m.is_finite() && m > 0.0 => m,
		_ => 0.0,
	}
}
/// kg a body of scale s carries at horizontal distance d (m) from its Hips line.
pub fn carries_of(s: f64, d: f64) -> f64 {
	LIMIT * pow(s, 4.0) / max(d, AT * s)
}
pub fn carries(s: &JsVal, d: &JsVal) -> Res<f64> {
	Ok(carries_of(jx::num(s), jx::num(d)))
}
/// 0..1: the mass against the most a body of scale s carries at all.
fn share(m: f64, s: f64) -> f64 {
	clamp01(m / (LOAD * pow(s, 3.0)))
}
/// Frames from contact to lift-off of mass m for a body of scale s at fps.
pub fn dwell_of_n(m: f64, s: f64, fps: f64) -> f64 {
	round(fps * GRIP * (1.0 + share(m, s)))
}
pub fn dwell_of(m: &JsVal, s: &JsVal, fps: &JsVal) -> Res<f64> {
	Ok(dwell_of_n(jx::num(m), jx::num(s), if matches!(fps, JsVal::Undef) { 24.0 } else { jx::num(fps) }))
}
fn body_p(b: &Body) -> V3 {
	b.p.as_ref().map(jx::v3).unwrap_or([f64::NAN; 3])
}
/// A point in the yaw frame of body state B (from its Hips), and back.
fn local(p: V3, b: &Body) -> V3 {
	q_rotate(q_y(-b.yaw.unwrap_or(f64::NAN)), sub(p, body_p(b)))
}
fn world(v: V3, b: &Body) -> V3 {
	q_rotate(q_y(b.yaw.unwrap_or(f64::NAN)), v)
}
fn inout(t: f64) -> f64 {
	pose_ease(Ease::Inout, 1.0, t)
}

// ---- a key's fields the shared state does not name (more) ----
fn kget<'a>(k: &'a Key, name: &str) -> &'a JsVal {
	static UNDEF: JsVal = JsVal::Undef;
	k.more.iter().find(|(n, _)| n == name).map(|(_, v)| v).unwrap_or(&UNDEF)
}
fn kset(k: &mut Key, name: &str, v: JsVal) {
	match k.more.iter_mut().find(|(n, _)| n == name) {
		Some(slot) => slot.1 = v,
		None => k.more.push((name.to_string(), v)),
	}
}
fn chars_key<'a>(c: &'a mut Char, k: &Key) -> Option<&'a mut Key> {
	let keys = c.keys.as_mut()?;
	let side = ["L", "R"].into_iter().find(|side| keys.get(side).is_some_and(|list| list.iter().any(|q| *q == *k)))?;
	keys.get_mut(side)?.iter_mut().find(|q| **q == *k)
}
/// Runs `f` on a copy of k and writes the copy into k and into the equal key of c.keys.
fn on_key<R>(c: &mut Char, k: &mut Key, f: impl FnOnce(&mut Char, &mut Key) -> R) -> R {
	let was = k.clone();
	let mut kk = k.clone();
	let r = f(c, &mut kk);
	if let Some(slot) = chars_key(c, &was) {
		*slot = kk.clone();
	}
	*k = kk;
	r
}
fn keys_of<'a>(c: &'a Char, side: &str) -> &'a [Key] {
	c.keys.as_ref().and_then(|k| k.get(side)).map(|v| v.as_slice()).unwrap_or(&[])
}
fn by_eq(a: &Option<f64>, b: &Option<f64>) -> bool {
	match (a, b) {
		(Some(x), Some(y)) => x == y,
		(None, None) => true,
		_ => false,
	}
}

/// How many hands of character c hold prop p now, of how many in all.
fn hands_on(c: &Char, p: &Prop) -> (f64, f64) {
	if let Some(g) = p.grips.as_ref().filter(|g| jx::truthy(g)) {
		let list = jx::items(g);
		let mine = list.iter().filter(|x| x.get("c").get("id").str() == c.id.as_deref()).count();
		return (mine as f64, list.len() as f64);
	}
	// p.holder !== c.id (undefined, null and a word are three values)
	let same = match (&p.holder, &c.id) {
		(None, None) => true,
		(Some(Some(h)), Some(id)) => h == id,
		_ => false,
	};
	if !same {
		return (0.0, 1.0);
	}
	if p.hand.flatten().is_some() {
		(1.0, 1.0)
	} else {
		(2.0, 2.0)
	}
}
/// The part of the default carry's move done on frame f of a keep key k (0 before the dwell).
fn ramp(k: &Key, f: f64) -> f64 {
	let near = k.near.clone().unwrap_or(JsVal::Undef);
	pow(inout(clamp01((f - k.f.unwrap_or(f64::NAN) - jx::num(near.get("dwell"))) / SPAN)), 1.0 + jx::num(near.get("q")))
}

/// The default carry of a hold's keep key k of hand i, for character c at body state B on frame f.
pub fn carry_near(c: &mut Char, i: f64, k: &mut Key, f: f64, b: &Body, h: &mut HandU, props: &Obj<Prop>, keep_of: &mut Callback, u: &Upper) -> Res<()> {
	on_key(c, k, |c, k| carry_near_k(c, i, k, f, b, h, props, keep_of, u))
}
fn carry_near_k(c: &mut Char, _i: f64, k: &mut Key, f: f64, b: &Body, h: &mut HandU, props: &Obj<Prop>, keep_of: &mut Callback, u: &Upper) -> Res<()> {
	let p = k.prop.as_deref().and_then(|id| props.get(id));
	let m = mass_of_p(p);
	lift_of(c, k, u);
	let Some(p) = p else { return Ok(()) };
	let to = h.to.flatten();
	if !jx::tn(m) || to.is_none() || !jx::tn(hands_on(c, p).0) {
		return Ok(());
	}
	if !k.near.as_ref().is_some_and(jx::truthy) {
		let by = k.by.map(num_str).unwrap_or_else(|| "undefined".into());
		let tag = format!("{}|{}", by, k.prop.clone().unwrap_or_else(|| "undefined".into()));
		if !c.near_by.as_ref().is_some_and(|x| !x.is_nullish()) {
			c.near_by = Some(jx::obj(vec![]));
		}
		let mine = c.near_by.as_ref().unwrap().get(&tag).clone();
		if !mine.is_nullish() && jx::num(mine.get("f")) == k.f.unwrap_or(f64::NAN) && !matches!(mine.get("f"), JsVal::Undef) {
			k.near = Some(mine);
		} else {
			let mut keeps: Vec<V3> = Vec::new();
			for jj in 0..2 {
				let list: Vec<Key> = keys_of(c, if jj == 1 { "R" } else { "L" }).to_vec();
				for q in list.iter().filter(|q| q.auto == Some(true) && by_eq(&q.by, &k.by) && q.prop == k.prop && by_eq(&q.f, &k.f)) {
					keeps.push(jx::v3(&keep_of(&[q.to_js(), jx::n(jj as f64)])));
				}
			}
			let s = c.s.unwrap_or(f64::NAN);
			let lift = k.lift.clone().unwrap_or(JsVal::Undef);
			let up = if jx::truthy(&lift) { sub(mul(shoulders(), s), jx::v3(lift.get("s0"))) } else { [0.0; 3] };
			let mut sum = [0.0; 3];
			for x in &keeps {
				sum = add(sum, *x);
			}
			let mm = add(mul(sum, 1.0 / keeps.len() as f64), up);
			let pp = add(local(p.c.unwrap_or([f64::NAN; 3]), b), up);
			let half = half_along(p, world([0.0, 0.0, 1.0], b));
			let mut dz = min(0.0, fore() * s - mm[2]);
			dz = max(dz, (FRONT + PAD) * s + half - pp[2]);
			let beside = pp[0].abs() - half_along(p, world([1.0, 0.0, 0.0], b)) >= HALF * s;
			let far = if jx::truthy(&lift) && !beside { max(pp[2], (FRONT + PAD) * s + half) } else { pp[2] };
			let w = clamp01(m * max(0.0, far) / (LIMIT * pow(s, 4.0)));
			let near = jx::obj(vec![
				("f", k.f.map(jx::n).unwrap_or(JsVal::Undef)),
				("d", jx::arr(vec![jx::n(0.0), jx::n((elbow() * s - mm[1]) * w), jx::n(dz * w)])),
				("dwell", jx::n(dwell_of_n(m, s, 24.0))),
				("q", jx::n(share(m, s))),
			]);
			jx::set(c.near_by.as_mut().unwrap(), &tag, near.clone());
			k.near = Some(near);
		}
	}
	let uu = ramp(k, f);
	if uu <= 0.0 {
		return Ok(());
	}
	let d = jx::v3(k.near.as_ref().unwrap().get("d"));
	h.to = Some(Some(add(to.unwrap(), world(mul(d, uu), b))));
	kset(k, "moved", JsVal::Bool(true));
	Ok(())
}

/// A pose key k of a holding hand that follows the keep key `prev` of a hold of a prop with a mass.
pub fn lift_key(c: &mut Char, k: &mut Key, prev: &JsVal, props: &Obj<Prop>, aux: &mut Aux) -> Res<()> {
	on_key(c, k, |c, k| {
		if !jx::truthy(prev.get("auto")) || !jx::truthy(prev.get("prop")) || k.auto == Some(true) || k.to.as_ref().and_then(|t| t.str()) == Some("keep") {
			return Ok(());
		}
		let pid = prev.get("prop").str().unwrap_or("").to_string();
		let p = props.get(&pid);
		let m = mass_of_p(p);
		if !jx::tn(m) {
			return Ok(());
		}
		let s = c.s.unwrap_or(f64::NAN);
		let kf = k.f.unwrap_or(f64::NAN);
		let over = k.over.unwrap_or(f64::NAN);
		let want = max(0.0, dwell_of_n(m, s, 24.0) - (kf - jx::num(prev.get("f"))));
		let got = max(0.0, min(want, round(over) - MIN_LIFT));
		if want > got {
			let row = jx::obj(vec![
				("prop", p.and_then(|p| p.id.clone()).map(JsVal::Str).unwrap_or(JsVal::Undef)),
				("who", c.id.clone().map(JsVal::Str).unwrap_or(JsVal::Undef)),
				("f", jx::n(kf)),
				("over", k.over.map(jx::n).unwrap_or(JsVal::Undef)),
				("want", jx::n(want)),
				("got", jx::n(got)),
			]);
			match aux.more.iter_mut().find(|(n, _)| n == "lifts") {
				Some((_, v)) => {
					if let JsVal::Arr(a) = v {
						a.push(row);
					}
				}
				None => aux.more.push(("lifts".into(), jx::arr(vec![row]))),
			}
		}
		kset(k, "dwell", jx::n(got));
		kset(k, "slow", jx::n(1.0 + share(m, s)));
		Ok(())
	})
}
/// The blend of hand key k on frame f (prog: the plain one): after its dwell, slower at its start.
pub fn lift_u(k: &Key, f: f64, prog: &mut Callback) -> Res<f64> {
	let slow = kget(k, "slow").clone();
	if jx::truthy(&slow) {
		let dwell = jx::num(kget(k, "dwell"));
		let kf = k.f.unwrap_or(f64::NAN);
		let over = k.over.unwrap_or(f64::NAN);
		return Ok(pow(clamp01((f - kf - dwell) / max(1.0, over - dwell)), jx::num(&slow)));
	}
	Ok(clamp01(jx::num(&prog(&[k.to_js(), jx::n(f)]))))
}

/// The balance of character c at body state B on frame f against every prop with a mass it holds.
pub fn balance(c: &mut Char, f: f64, b: &Body, u: &mut Upper, props: &Obj<Prop>, aux: &mut Aux) -> Res<()> {
	let (mut m, mut mx, mut mz) = (0.0, 0.0, 0.0);
	let mut at = [0.0; 3];
	let s = c.s.unwrap_or(f64::NAN);
	for p in props.values() {
		let kg = mass_of_p(Some(p));
		if !jx::tn(kg) {
			continue;
		}
		let (mine, all) = hands_on(c, p);
		if !jx::tn(mine) {
			continue;
		}
		let taken = p.taken_at.unwrap_or(f);
		let lift = inout(clamp01((f - taken - dwell_of_n(kg, s, 24.0)) / SPAN));
		let w = kg * mine / all * lift;
		let pc = p.c.unwrap_or([f64::NAN; 3]);
		let pp = local(pc, b);
		m += w;
		mx += w * pp[0];
		mz += w * pp[2];
		for k in 0..3 {
			at[k] += w * pc[k];
		}
	}
	if !aux.mass.as_ref().is_some_and(|_| true) {
		return Ok(());
	}
	let id = c.id.clone().unwrap_or_else(|| "undefined".into());
	let mut load = aux.load.clone().unwrap_or_else(|| jx::obj(vec![]));
	let mut rows = load.get(&id).clone();
	if rows.is_nullish() {
		rows = jx::arr(vec![]);
	}
	let row = if jx::tn(m) { jx::arr(vec![jx::n(m), jx::n(hypot2(mx, mz) / m)]) } else { JsVal::Null };
	// rows[f] = row: the frames before with no row are holes, which the JS's JSON (and the oracle's) writes as null
	if let JsVal::Arr(a) = &mut rows {
		let i = f as usize;
		while a.len() <= i {
			a.push(JsVal::Null);
		}
		a[i] = row;
	}
	if !jx::tn(m) {
		jx::set(&mut load, &id, rows);
		aux.load = Some(load);
		return Ok(());
	}
	let most = min(1.0, LOAD * pow(s, 3.0) / m);
	let mb = BODY_MASS * pow(s, 3.0);
	let hcs = hc() * s;
	let bend = c.pose.as_ref().and_then(|p| p.assist.as_ref()).map(|a| jx::or(a.get("bend"), 0.0)).unwrap_or(0.0);
	let k = free_of(bend);
	let lean = k * clamp(atan2(mz * most, mb * hcs), -LEAN_MAX, LEAN_MAX);
	let roll = k * clamp(atan2(mx * most, mb * hcs), -LEAN_MAX, LEAN_MAX);
	u.lean = Some(u.lean.unwrap_or(0.0) - lean);
	u.roll = Some(roll);
	let mut row = jx::at(&rows, f as usize).clone();
	if let JsVal::Arr(a) = &mut row {
		a.push(jx::n(-lean * 180.0 / PI));
		a.push(jx::n(roll * 180.0 / PI));
	}
	jx::set(&mut rows, &num_str(f), row.clone());
	jx::set(&mut load, &id, rows);
	aux.load = Some(load);
	let travel = moving(c, f) || low(c, f);
	c.held = Some(jx::obj(vec![
		("f", jx::n(f)),
		("m", jx::n(m * most)),
		("all", jx::n(m)),
		("at", jx::p3([at[0] / m, at[1] / m, at[2] / m])),
		("travel", JsVal::Bool(travel)),
		("row", row),
	]));
	Ok(())
}

/// k.lift: the reach assist's hinge and drop, the hip shift and s0 on the first frame of a hold's keep key k.
fn lift_of(c: &Char, k: &mut Key, u: &Upper) {
	if k.lift.is_some() {
		return;
	}
	let a = c.pose.as_ref().and_then(|p| p.assist.clone()).unwrap_or(JsVal::Undef);
	let on = jx::truthy(&a) && (jx::num(a.get("bend")) > 0.02 || jx::num(a.get("drop")) > 0.01);
	k.lift = Some(if on {
		let pos = c.pose.as_ref().and_then(|p| p.pos.clone()).unwrap_or(JsVal::Undef);
		let mid = mul(add(jx::v3(jx::at(&pos, j::LEFT_ARM)), jx::v3(jx::at(&pos, j::RIGHT_ARM))), 0.5);
		let prev = c.prev_b.clone().unwrap_or_default();
		jx::obj(vec![
			("bend0", a.get("bend").clone()),
			("d0", a.get("drop").clone()),
			("hip0", u.hip.map(jx::p3).unwrap_or(JsVal::Undef)),
			("s0", jx::p3(local(mid, &prev))),
		])
	} else {
		JsVal::Null
	});
}

/// A hold's keep key k of hand i after a take the reach assist bent the body for: its place goes with the Hips.
pub fn lift_off(c: &mut Char, k: &mut Key, f: f64, h: &mut HandU, u: &Upper, extra: Option<V3>, props: &Obj<Prop>) -> Res<()> {
	on_key(c, k, |c, k| {
		lift_of(c, k, u);
		let lift = k.lift.clone().unwrap_or(JsVal::Undef);
		let to_arr = matches!(k.to, Some(JsVal::Arr(_)));
		if !jx::truthy(&lift) || !to_arr || h.to.flatten().is_none() {
			return Ok(());
		}
		let p = k.prop.as_deref().and_then(|id| props.get(id));
		let go = jx::truthy(kget(k, "lifting")) || {
			let held = p.is_some_and(|p| jx::tn(hands_on(c, p).0));
			held && p.is_some_and(|p| both_kept(c, k, f, p)) && ((travelling(c, f) && !travelling(c, k.f.unwrap_or(f64::NAN))) || {
				let near = k.near.clone().unwrap_or(JsVal::Undef);
				jx::truthy(&near) && f >= k.f.unwrap_or(f64::NAN) + jx::num(near.get("dwell"))
			})
		};
		if !go {
			return Ok(());
		}
		let kto = jx::v3(k.to.as_ref().unwrap());
		if matches!(kget(k, "clear"), JsVal::Undef) {
			let p = p.unwrap();
			let bf = c.body.as_ref().and_then(|bs| bs.get(f as usize)).cloned().unwrap_or_default();
			let pp = local(p.c.unwrap_or([f64::NAN; 3]), &bf);
			let s = c.s.unwrap_or(f64::NAN);
			let clear = if pp[0].abs() - half_along(p, world([1.0, 0.0, 0.0], &bf)) < HALF * s {
				jx::obj(vec![("need", jx::n((FRONT + PAD) * s + half_along(p, world([0.0, 0.0, 1.0], &bf)))), ("dz", jx::n(pp[2] - kto[2]))])
			} else {
				JsVal::Null
			};
			kset(k, "clear", clear);
			kset(k, "liftAt", jx::n(f));
		}
		let mut fields: Vec<(String, JsVal)> = vec![("at".into(), k.to.clone().unwrap()), ("extra".into(), extra.map(jx::p3).unwrap_or(JsVal::Null))];
		if let JsVal::Obj(o) = &lift {
			for (key, v) in o.iter() {
				match fields.iter_mut().find(|(x, _)| x == key) {
					Some(slot) => slot.1 = v.clone(),
					None => fields.push((key.clone(), v.clone())),
				}
			}
		}
		let n = f - jx::num(kget(k, "liftAt"));
		for (key, v) in [("n", jx::n(n)), ("clear", kget(k, "clear").clone())] {
			match fields.iter_mut().find(|(x, _)| x == key) {
				Some(slot) => slot.1 = v,
				None => fields.push((key.to_string(), v)),
			}
		}
		h.lift = Some(JsVal::object(fields));
		kset(k, "lifting", JsVal::Bool(true));
		kset(k, "moved", JsVal::Bool(true));
		Ok(())
	})
}

/// Whether character c's body layer steps on frame f.
fn moving(c: &Char, f: f64) -> bool {
	let body: &[Body] = c.body.as_ref().map(|b| b.as_slice()).unwrap_or(&[]);
	let at = |i: f64| -> Option<&Body> { if i >= 0.0 { body.get(i as usize).filter(|b| b.p.is_some()) } else { None } };
	let sig = |b: &Body| -> Vec<f64> {
		let p = body_p(b);
		let mut v = vec![p[0], p[2], b.yaw.unwrap_or(f64::NAN)];
		for ft in b.feet.as_deref().unwrap_or(&[]) {
			let a = ft.a.as_ref().map(jx::v3).unwrap_or([f64::NAN; 3]);
			v.push(a[0]);
			v.push(a[2]);
		}
		v
	};
	let a = match at(f) {
		Some(b) => sig(b),
		None => vec![f64::NAN; 7],
	};
	[at(f - 1.0), at(f + 1.0)].iter().any(|b| b.is_some_and(|b| sig(b).iter().enumerate().any(|(k, v)| (v - a.get(k).copied().unwrap_or(f64::NAN)).abs() > 1e-6)))
}
/// Whether every hand of character c on the prop of keep key k still has a keep key of that hold on frame f.
fn both_kept(c: &Char, k: &Key, f: f64, p: &Prop) -> bool {
	let hands: Vec<usize> = if let Some(g) = p.grips.as_ref().filter(|g| jx::truthy(g)) {
		jx::items(g).iter().filter(|x| x.get("c").get("id").str() == c.id.as_deref()).map(|x| jx::num(x.get("i")) as usize).collect()
	} else if let Some(hd) = p.hand.flatten() {
		vec![hd as usize]
	} else {
		vec![0, 1]
	};
	hands.iter().all(|&i| {
		let list = keys_of(c, if i != 0 { "R" } else { "L" });
		match list.iter().rev().find(|x| x.f.is_some_and(|xf| xf <= f)) {
			Some(q) => q.auto == Some(true) && by_eq(&q.by, &k.by) && q.prop == k.prop,
			None => false,
		}
	})
}
/// Whether character c travels on frame f.
fn travelling(c: &Char, f: f64) -> bool {
	if !(f > 0.0) {
		return false;
	}
	let tr = c.travels.clone().unwrap_or(JsVal::Undef);
	let inside = jx::items(&tr).iter().any(|r| f >= jx::num(jx::at(r, 0)) && f < jx::num(jx::at(r, 1)));
	if !inside {
		return false;
	}
	let body: &[Body] = c.body.as_ref().map(|b| b.as_slice()).unwrap_or(&[]);
	let (b, a) = (body.get(f as usize).map(body_p).unwrap_or([f64::NAN; 3]), body.get(f as usize - 1).map(body_p).unwrap_or([f64::NAN; 3]));
	hypot2(b[0] - a[0], b[2] - a[2]) > 1e-5 * c.s.unwrap_or(f64::NAN)
}
/// Whether character c's body layer sits, kneels or lies on frame f.
fn low(c: &Char, f: f64) -> bool {
	let b = c.body.as_deref().and_then(|bs| bs.get(f as usize)).map(body_p).unwrap_or([f64::NAN; 3]);
	b[1] < 0.85 * rig().rest[j::HIPS][1] * c.s.unwrap_or(f64::NAN)
}

/// The engine's notes of a clip with a prop with a mass: the weight note says that a mass changes it.
pub fn mass_notes(notes: &Vec<String>) -> Res<Vec<String>> {
	Ok(notes
		.iter()
		.map(|n| if n.starts_with("a held prop has no weight and pulls no body") { "a held prop has no weight and pulls no body unless it has a mass (scene): it goes where the hands that hold it put it".to_string() } else { n.clone() })
		.collect())
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("balance", |call: &mut Call| {
			let mut c: Char = call.arg(0);
			let f: f64 = call.arg(1);
			let b: Body = call.arg(2);
			let mut u: Upper = call.arg(3);
			let props: Obj<Prop> = call.arg(4);
			let mut aux: Aux = call.arg(5);
			let result_ = balance(&mut c, f, &b, &mut u, &props, &mut aux);
			call.put(0, &c);
			call.put(3, &u);
			call.put(5, &aux);
			call.done(result_)
		}),
		("carryNear", |call: &mut Call| {
			let mut c: Char = call.arg(0);
			let i: f64 = call.arg(1);
			let mut k: Key = call.arg(2);
			let f: f64 = call.arg(3);
			let b: Body = call.arg(4);
			let mut h: HandU = call.arg(5);
			let props: Obj<Prop> = call.arg(6);
			let mut keep_of = call.callback(7);
			let u: Upper = call.arg(8);
			let result_ = carry_near(&mut c, i, &mut k, f, &b, &mut h, &props, &mut keep_of, &u);
			call.put(0, &c);
			call.put(5, &h);
			call.done(result_)
		}),
		("free", |call: &mut Call| {
			let bend: f64 = call.arg(0);
			call.done(free(bend))
		}),
		("liftKey", |call: &mut Call| {
			let mut c: Char = call.arg(0);
			let mut k: Key = call.arg(1);
			let prev: JsVal = call.arg(2);
			let props: Obj<Prop> = call.arg(3);
			let mut aux: Aux = call.arg(4);
			let result_ = lift_key(&mut c, &mut k, &prev, &props, &mut aux);
			call.put(0, &c);
			call.put(4, &aux);
			call.done(result_)
		}),
		("liftOff", |call: &mut Call| {
			let mut c: Char = call.arg(0);
			let mut k: Key = call.arg(1);
			let f: f64 = call.arg(2);
			let mut h: HandU = call.arg(3);
			let u: Upper = call.arg(4);
			let extra: Option<V3> = call.arg(5);
			let props: Obj<Prop> = call.arg(6);
			let result_ = lift_off(&mut c, &mut k, f, &mut h, &u, extra, &props);
			call.put(0, &c);
			call.put(3, &h);
			call.done(result_)
		}),
		("liftU", |call: &mut Call| {
			let k: Key = call.arg(0);
			let f: f64 = call.arg(1);
			let mut prog = call.callback(2);
			call.done(lift_u(&k, f, &mut prog))
		}),
		("massNotes", |call: &mut Call| {
			let notes: Vec<String> = call.arg(0);
			call.done(mass_notes(&notes))
		}),
		("massOf", |call: &mut Call| {
			let p: Prop = call.arg(0);
			call.done(mass_of(&p))
		}),
	]
}
