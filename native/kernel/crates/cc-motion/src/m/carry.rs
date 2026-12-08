//! engine-simple/carry.js (96 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion carry` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;
use crate::m::spec_layers::jsv;

use crate::m::spec_layers::jsv::Fns;

/// Frames the rest of a getting on or off takes to go (half a second).
const BLEND: f64 = 12.0;

/// A rigid move { q, t }: x -> q x + t. None: the JS's ID itself (moveB leaves a frame as it is only for that one).
#[derive(Clone, Copy, Debug)]
struct Rigid {
	q: Q,
	t: V3,
}
const ID: Rigid = Rigid { q: [0.0, 0.0, 0.0, 1.0], t: [0.0, 0.0, 0.0] };
fn apply(m: &Rigid, x: V3) -> V3 {
	add(q_rotate(m.q, x), m.t)
}
fn then(a: &Rigid, b: &Rigid) -> Rigid {
	Rigid { q: q_mul(a.q, b.q), t: apply(a, b.t) }
}
fn inverse(m: &Rigid) -> Rigid {
	let q = q_conj(m.q);
	Rigid { q, t: q_rotate(q, mul(m.t, -1.0)) }
}
fn yaw_of(q: Q) -> f64 {
	let z = q_rotate(q, [0.0, 0.0, 1.0]);
	atan2(z[0], z[2])
}

/// The carrier's functions, by `pre` + "scene" and `pre` + "at" (carrier.scene(id), carrier.at(id, f): { c, q }).
fn motion_at(fns: &mut Fns, pre: &str, id: &JsVal, f: f64) -> Res<Rigid> {
	if id.is_nullish() {
		return Ok(ID);
	}
	let scene = fns.call(&format!("{pre}scene"), &[id.clone()])?;
	let at = fns.call(&format!("{pre}at"), &[id.clone(), jsv::n(f)])?;
	let q = q_mul(jsv::quat(at.get("q")), q_conj(jsv::quat(scene.get("q"))));
	Ok(Rigid { q, t: sub(jsv::vec3(at.get("c")), q_rotate(q, jsv::vec3(scene.get("c")))) })
}
fn rest_at(rest: &JsVal, f: f64, a: V3) -> Option<Rigid> {
	let u = if jsv::truthy(rest) { min(1.0, (f - jsv::num(rest.get("f0"))) / BLEND) } else { 1.0 };
	let w = 1.0 - u * u * (3.0 - 2.0 * u);
	if !(w > 0.0) {
		return None; // ID
	}
	let q = q_slerp(Q_IDENTITY, jsv::quat(rest.get("q")), w);
	Some(Rigid { q, t: add(sub(a, q_rotate(q, a)), mul(jsv::vec3(rest.get("d")), w)) })
}
/// worldOf: None is the JS's ID (on none and no rest).
fn world_of(fns: &mut Fns, pre: &str, on: &JsVal, rest: &JsVal, f: f64, a: V3) -> Res<Option<Rigid>> {
	if on.is_nullish() && !jsv::truthy(rest) {
		return Ok(None);
	}
	let m = motion_at(fns, pre, on, f)?;
	Ok(Some(then(&m, &rest_at(rest, f, a).unwrap_or(ID))))
}
/// moveB: body state B moved by T; the floor under each foot moves with it.
fn move_b(b: &JsVal, m: Option<&Rigid>) -> JsVal {
	let Some(m) = m else { return b.clone() };
	let feet: Vec<JsVal> = jsv::items(b.get("feet"))
		.iter()
		.map(|ft| {
			let a = jsv::vec3(ft.get("a"));
			let floor = ft.get("floor");
			let fl = if floor.is_nullish() { 0.0 } else { jsv::num(floor) };
			jsv::spread(ft, vec![("a", jsv::v3(apply(m, a))), ("q", jsv::q4(q_mul(m.q, jsv::quat(ft.get("q"))))), ("floor", jsv::n(apply(m, [a[0], fl, a[2]])[1]))])
		})
		.collect();
	jsv::spread(b, vec![("p", jsv::v3(apply(m, jsv::vec3(b.get("p"))))), ("q", jsv::q4(q_mul(m.q, jsv::quat(b.get("q"))))), ("yaw", jsv::n(jsv::num(b.get("yaw")) + yaw_of(m.q))), ("feet", jsv::arr(feet))])
}

/// `carryState(st, carrier, from, to, f, rest)`: the body layer's state between actions as the body goes from being on
/// prop `from` to being on prop `to` (null: the world) on frame f -> { st, rest }. The carrier's functions are fns'
/// `pre`scene and `pre`at.
pub fn carry_state(st: &JsVal, fns: &mut Fns, pre: &str, from: &JsVal, to: &JsVal, f: f64, rest: &JsVal) -> Res<JsVal> {
	let p = jsv::f64s(st.get("p"));
	let a = [p.first().copied().unwrap_or(f64::NAN), 0.0, p.get(1).copied().unwrap_or(f64::NAN)];
	let into = motion_at(fns, pre, to, f)?;
	let was = world_of(fns, pre, from, rest, f, a)?.unwrap_or(ID);
	let m = then(&inverse(&into), &was);
	let turn = yaw_of(m.q);
	let at = apply(&m, a);
	let q = q_y(turn);
	let level = Rigid { q, t: sub([at[0], 0.0, at[2]], q_rotate(q, a)) };
	let flat = |g: &JsVal| {
		let g = jsv::f64s(g);
		let p = apply(&level, [g.first().copied().unwrap_or(f64::NAN), 0.0, g.get(1).copied().unwrap_or(f64::NAN)]);
		jsv::nums(&[p[0], p[2]])
	};
	let tilt = q_mul(m.q, q_conj(q));
	let none = at[1].abs() < 1e-9 && hypot(&[tilt[0], tilt[1], tilt[2]]) < 1e-9;
	let feet: Vec<JsVal> = jsv::items(st.get("feet")).iter().map(|ft| jsv::spread(ft, vec![("g", flat(ft.get("g"))), ("yaw", jsv::n(jsv::num(ft.get("yaw")) + turn))])).collect();
	let mut next = jsv::spread(st, vec![("p", flat(st.get("p"))), ("yaw", jsv::n(jsv::num(st.get("yaw")) + turn)), ("feet", jsv::arr(feet))]);
	if jsv::truthy(st.get("lastB")) {
		jsv::set(&mut next, "lastB", move_b(st.get("lastB"), Some(&level)));
	}
	let rest = if none { JsVal::Null } else { jsv::obj(vec![("q", jsv::q4(tilt)), ("d", jsv::v3([0.0, at[1], 0.0])), ("f0", jsv::n(f))]) };
	Ok(jsv::obj(vec![("st", next), ("rest", rest)]))
}

/// `carriedFrames(out, carrier)`: the body layer's frames (B.on: the prop whose frame it is in; B.rest) carried to the world.
pub fn carried_frames(out: &JsVal, fns: &mut Fns, pre: &str) -> Res<JsVal> {
	let mut list = Vec::new();
	for (f, b) in jsv::items(out).iter().enumerate() {
		let p = jsv::vec3(b.get("p"));
		let w = world_of(fns, pre, b.get("on"), b.get("rest"), f as f64, [p[0], 0.0, p[2]])?;
		list.push(move_b(b, w.as_ref()));
	}
	Ok(jsv::arr(list))
}

/// carrierOf: the carrier of the props `ids` from a built clip: each one's scene place (def.props) and its place on a
/// frame, from its track. `fns()` gives its scene and at functions (named "scene" and "at").
#[derive(Clone, Debug)]
pub struct CarrierOf {
	pub ids: Vec<String>,
	scene: Vec<(String, V3, Q)>,
	tracks: Vec<(String, Vec<f32>, Vec<f32>)>,
}
impl CarrierOf {
	pub fn new(clip: &Clip, def: &Def, ids: &[String]) -> CarrierOf {
		let mut scene: Vec<(String, V3, Q)> = Vec::new();
		for p in &def.props {
			let e = (p.id.clone(), p.at, q_y(p.turn.unwrap_or(0.0) * PI / 180.0));
			match scene.iter_mut().find(|x| x.0 == p.id) {
				Some(slot) => *slot = e,
				None => scene.push(e),
			}
		}
		let mut tracks: Vec<(String, Vec<f32>, Vec<f32>)> = Vec::new();
		for p in clip.props.iter().filter(|p| ids.contains(&p.id)) {
			let e = (p.id.clone(), p.pos.clone(), p.quat.clone());
			match tracks.iter_mut().find(|x| x.0 == p.id) {
				Some(slot) => *slot = e,
				None => tracks.push(e),
			}
		}
		CarrierOf { ids: ids.to_vec(), scene, tracks }
	}
	/// The carrier as buildBody's ctx holds it: { ids } (a Set).
	pub fn to_js(&self) -> JsVal {
		jsv::obj(vec![("ids", JsVal::set(self.ids.iter().map(|i| jsv::s(i)).collect()))])
	}
	/// carrier.scene and carrier.at under `pre` ("carrier." in buildBody's ctx).
	pub fn fns(&self, pre: &str) -> Fns<'static> {
		let (sc, tr) = (self.scene.clone(), self.tracks.clone());
		Fns::new()
			.with(&format!("{pre}scene"), Box::new(move |args: &[JsVal]| {
				let id = args.first().and_then(|a| a.str()).unwrap_or("");
				sc.iter().find(|x| x.0 == id).map(|(_, c, q)| jsv::obj(vec![("c", jsv::v3(*c)), ("q", jsv::q4(*q))])).unwrap_or(JsVal::Undef)
			}))
			.with(&format!("{pre}at"), Box::new(move |args: &[JsVal]| {
				let id = args.first().and_then(|a| a.str()).unwrap_or("");
				let f = args.get(1).map(jsv::num).unwrap_or(0.0) as usize;
				let Some((_, pos, quat)) = tr.iter().find(|x| x.0 == id) else { return JsVal::Undef };
				let k = if pos.len() == 3 { 0 } else { f };
				let c: Vec<f64> = pos.iter().skip(k * 3).take(3).map(|x| *x as f64).collect();
				let q: Vec<f64> = quat.iter().skip(k * 4).take(4).map(|x| *x as f64).collect();
				jsv::obj(vec![("c", jsv::nums(&c)), ("q", jsv::nums(&q))])
			}))
	}
}

/// `carriedBuild(written, def, build, ids)`: build(carrier) built again with the props in ids carrying the bodies on
/// them: up to 3 builds, until each prop's track is what the bodies followed (aux.carried: { <prop id>: the most, in
/// metres, any frame of its track differs from the one the bodies followed, only where over 0.1 mm }).
pub fn carried_build(def: &Def, build: &mut dyn FnMut(Option<&CarrierOf>) -> Res<Built>, ids: &[String]) -> Res<Built> {
	let mut built = build(None)?;
	if ids.is_empty() {
		return Ok(built);
	}
	for _ in 0..2 {
		let carrier = CarrierOf::new(&built.clip, def, ids);
		let next = build(Some(&carrier))?;
		let mut off: Obj<f64> = Obj::new();
		for id in ids {
			let find = |b: &Built| b.clip.props.iter().find(|p| &p.id == id).map(|p| p.pos.clone());
			let (Some(a), Some(b)) = (find(&built), find(&next)) else { return jsv::fail("p is undefined") };
			let mut d = 0.0;
			let mut i = 0;
			while i < a.len() {
				let g = |v: &Vec<f32>, k: usize| v.get(k).map(|x| *x as f64).unwrap_or(f64::NAN);
				d = max(d, hypot(&[g(&a, i) - g(&b, i), g(&a, i + 1) - g(&b, i + 1), g(&a, i + 2) - g(&b, i + 2)]));
				i += 3;
			}
			if d > 1e-4 {
				off.set(id, d);
			}
		}
		built = next;
		if off.0.is_empty() {
			return Ok(built);
		}
		built.aux.carried = Some(off);
	}
	Ok(built)
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("carriedFrames", |call: &mut Call| {
	let mut out: JsVal = call.arg(0);
	let mut fns = jsv::Fns::recorded(call, &call.args.get(1).cloned().unwrap_or_default(), "");
	let result_ = carried_frames(&out, &mut fns, "");
	call.done(result_)
	}),
	("carryState", |call: &mut Call| {
	let st: JsVal = call.arg(0);
	let mut fns = jsv::Fns::recorded(call, &call.args.get(1).cloned().unwrap_or_default(), "");
	let from: JsVal = call.arg(2);
	let to: JsVal = call.arg(3);
	let mut f: f64 = call.arg(4);
	let mut rest: JsVal = call.arg(5);
	let result_ = carry_state(&st, &mut fns, "", &from, &to, f, &rest);
	call.done(result_)
	}),
	]
}
