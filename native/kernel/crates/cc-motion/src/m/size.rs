//! engine-simple/size.js (42 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion size` against the module's traces.
//!
//! A body of another size (the scene's `scale` of a character), by similarity: lengths go in divided by s and come out
//! multiplied by s; angles, frames and flags pass through. At scale 1 they are called as they are.
//! buildBodySized wraps the functions of its ctx so that what they are given and give back is scaled too (note,
//! walked, raised, legs, carrier, lift, lower, ground). A JS value cannot hold a function, so the port passes ctx's
//! own functions on in the ctx it gives buildBody and states the scaling each wrapper does as the `scale_*` functions
//! below, for the caller that holds those functions (engine.js) to apply.
#![allow(clippy::all)]
use crate::js::{JsVal, ToJs};
use crate::m::leg_reach::reach_together;
use crate::m::solve::{arc_of, jx, solve_x, Bx, Hand, Ux};
use crate::m::spec_layers::BODY;
use crate::math::*;
use crate::state::*;
use crate::trace::{Adapter, Call};
use crate::types::*;

/// `v && v.map(x => x * k)`.
fn by(v: &JsVal, k: f64) -> JsVal {
	match v {
		JsVal::Arr(a) => JsVal::array(a.iter().map(|x| jx::n(jx::num(x) * k)).collect()),
		JsVal::Typed(kind, a) => JsVal::Typed(kind.clone(), a.iter().map(|x| x * k).collect()),
		_ => v.clone(),
	}
}
/// A body state B with its lengths multiplied by k.
pub fn sized_b(b: &JsVal, k: f64) -> JsVal {
	let feet = JsVal::array(
		jx::items(b.get("feet"))
			.iter()
			.map(|f| {
				let mut fields = vec![("a", by(f.get("a"), k))];
				if !f.get("floor").is_nullish() {
					fields.push(("floor", jx::n(jx::num(f.get("floor")) * k)));
				}
				jx::with(f, fields)
			})
			.collect(),
	);
	let hands = JsVal::array(jx::items(b.get("hands")).iter().map(|h| by(h, k)).collect());
	jx::with(b, vec![("p", by(b.get("p"), k)), ("feet", feet), ("hands", hands)])
}
/// The options of a body-layer action with their lengths multiplied by k.
fn sized_options(o: &JsVal, k: f64) -> JsVal {
	let mut f: Vec<(&str, JsVal)> = Vec::new();
	if matches!(o.get("to"), JsVal::Arr(_)) {
		f.push(("to", by(o.get("to"), k)));
	}
	if matches!(o.get("at"), JsVal::Arr(_)) {
		f.push(("at", by(o.get("at"), k)));
	}
	if let JsVal::Num(h) = o.get("height") {
		if h.is_finite() {
			f.push(("height", jx::n(h * k)));
		}
	}
	if jx::truthy(o.get("end")) {
		let e = match o.get("end") {
			JsVal::Obj(fields) => JsVal::object(fields.iter().map(|(side, v)| (side.clone(), by(v, k))).collect()),
			_ => jx::obj(vec![]),
		};
		f.push(("end", e));
	}
	if jx::truthy(o.get("feet")) && matches!(o.get("feet"), JsVal::Obj(_) | JsVal::Arr(_)) {
		let e = match o.get("feet") {
			JsVal::Obj(fields) => JsVal::object(fields.iter().map(|(side, v)| (side.clone(), if matches!(v, JsVal::Arr(_)) { by(v, k) } else { v.clone() })).collect()),
			JsVal::Arr(items) => JsVal::object(items.iter().enumerate().map(|(i, v)| (i.to_string(), if matches!(v, JsVal::Arr(_)) { by(v, k) } else { v.clone() })).collect()),
			_ => jx::obj(vec![]),
		};
		f.push(("feet", e));
	}
	jx::with(o, f)
}

// ---- what buildBodySized's wrappers of ctx's functions do, for the caller that holds the functions ----

/// note(e): the event as the caller's note gets it (off * s).
pub fn scale_note(e: &JsVal, s: f64) -> JsVal {
	jx::with(e, vec![("off", jx::n(jx::num(e.get("off")) * s))])
}
/// walked(e): the event as the caller's walked gets it.
pub fn scale_walked(e: &JsVal, s: f64) -> JsVal {
	let t = |v: &JsVal| if jx::truthy(v) { jx::n(jx::num(v) * s) } else { v.clone() };
	let num = |v: &JsVal| jx::n(jx::num(v) * s);
	let split = e.get("split");
	let split_v = if jx::truthy(split) {
		jx::with(split, vec![("step", num(split.get("step"))), ("far", num(split.get("far"))), ("longest", num(split.get("longest"))), ("reach", num(split.get("reach"))), ("own", t(split.get("own"))), ("was", t(split.get("was")))])
	} else {
		split.clone()
	};
	let a = e.get("as");
	let as_v = if jx::truthy(a) { jx::with(a, vec![("under", t(a.get("under")))]) } else { a.clone() };
	jx::with(
		e,
		vec![("to", by(e.get("to"), s)), ("distance", num(e.get("distance"))), ("step", num(e.get("step"))), ("stepPlan", num(e.get("stepPlan"))), ("longest", num(e.get("longest"))), ("far", t(e.get("far"))), ("reach", num(e.get("reach"))), ("split", split_v), ("as", as_v)],
	)
}
/// raised(e): the event as the caller's raised gets it.
pub fn scale_raised(e: &JsVal, s: f64) -> JsVal {
	let mut f = vec![("y", jx::n(jx::num(e.get("y")) * s)), ("from", jx::n(jx::num(e.get("from")) * s))];
	if !e.get("high").is_nullish() {
		f.push(("high", jx::n(jx::num(e.get("high")) * s)));
	}
	if jx::truthy(e.get("moved")) {
		f.push(("moved", jx::n(jx::num(e.get("moved")) * s)));
	}
	jx::with(e, f)
}
/// legs(e): the event as the caller's legs gets it (its feet and set spots multiplied by s).
pub fn scale_legs(e: &JsVal, s: f64) -> JsVal {
	let spots = |o: &JsVal| match o {
		JsVal::Obj(fields) => JsVal::object(fields.iter().map(|(side, g)| (side.clone(), by(g, s))).collect()),
		_ => o.clone(),
	};
	let mut f = vec![("feet", spots(e.get("feet")))];
	if jx::truthy(e.get("set")) {
		f.push(("set", spots(e.get("set"))));
	}
	jx::with(e, f)
}
/// carrier.scene(id) / carrier.at(id, f): the pose { c, q } in the rig's size (c * k, k = 1 / s).
pub fn scale_carrier_pose(p: &JsVal, k: f64) -> JsVal {
	jx::obj(vec![("c", by(p.get("c"), k)), ("q", p.get("q").clone())])
}
/// lift(f, b) -> v * k; lower(f) -> x * k; ground(x, z): asked at (x * s, z * s), its answer * k.
pub fn scale_lift(v: &JsVal, k: f64) -> JsVal {
	by(v, k)
}
pub fn scale_lower(x: f64, k: f64) -> f64 {
	x * k
}

/// buildBody (spec-layers.js) for a character of scale s: the frames of its body layer, in world metres.
pub fn build_body_sized(c: &Char, acts: &JsVal, f: f64, ctx: &JsVal, s: f64) -> Res<JsVal> {
	build_body_sized_with(c, acts, f, ctx, &mut crate::m::spec_layers::jsv::Fns::new(), s)
}

/// buildBodySized with ctx's functions as callbacks by name (spec_layers::build_body_with): ground, note, walked,
/// raised, legs, lift, lower, carrier.scene, carrier.at; each wrapped as the JS wraps it for a body of scale s.
pub fn build_body_sized_with(c: &Char, acts: &JsVal, f: f64, ctx: &JsVal, fns: &mut crate::m::spec_layers::jsv::Fns, s: f64) -> Res<JsVal> {
	use crate::m::spec_layers::jsv::Fns;
	use std::cell::RefCell;
	if s == 1.0 {
		let mut frames = crate::m::spec_layers::build_body_with(c, acts, f, ctx, fns)?;
		return reach_together(&mut frames);
	}
	fn arg(a: &[JsVal], i: usize) -> JsVal {
		a.get(i).cloned().unwrap_or(JsVal::Undef)
	}
	let outer = RefCell::new(fns);
	let k0 = 1.0 / s;
	let mut inner = Fns::new();
	let has = |n: &str| outer.borrow().has(n);
	if has("ground") {
		inner = inner.with("ground", Box::new(|a: &[JsVal]| {
			let g = outer.borrow_mut().maybe("ground", &[jx::n(jx::num(&arg(a, 0)) * s), jx::n(jx::num(&arg(a, 1)) * s)]);
			jx::n(jx::num(&g) * k0)
		}));
	}
	if has("note") {
		inner = inner.with("note", Box::new(|a: &[JsVal]| outer.borrow_mut().maybe("note", &[scale_note(&arg(a, 0), s)])));
	}
	if has("walked") {
		inner = inner.with("walked", Box::new(|a: &[JsVal]| outer.borrow_mut().maybe("walked", &[scale_walked(&arg(a, 0), s)])));
	}
	if has("raised") {
		inner = inner.with("raised", Box::new(|a: &[JsVal]| outer.borrow_mut().maybe("raised", &[scale_raised(&arg(a, 0), s)])));
	}
	if has("legs") {
		inner = inner.with("legs", Box::new(|a: &[JsVal]| outer.borrow_mut().maybe("legs", &[scale_legs(&arg(a, 0), s)])));
	}
	if has("lift") {
		inner = inner.with("lift", Box::new(|a: &[JsVal]| by(&outer.borrow_mut().maybe("lift", a), k0)));
	}
	if has("lower") {
		inner = inner.with("lower", Box::new(|a: &[JsVal]| jx::n(jx::num(&outer.borrow_mut().maybe("lower", a)) * k0)));
	}
	let o = &outer;
	for name in ["carrier.scene", "carrier.at"] {
		if has(name) {
			inner = inner.with(name, Box::new(move |a: &[JsVal]| scale_carrier_pose(&o.borrow_mut().maybe(name, a), k0)));
		}
	}
	build_body_sized_rest(c, acts, f, ctx, &mut inner, s)
}

fn build_body_sized_rest(c: &Char, acts: &JsVal, f: f64, ctx: &JsVal, inner: &mut crate::m::spec_layers::jsv::Fns, s: f64) -> Res<JsVal> {
	let k = 1.0 / s;
	let props = match ctx.get("props") {
		JsVal::Obj(fields) => JsVal::object(
			fields
				.iter()
				.map(|(id, p)| {
					let parts = p.get("parts");
					let parts = if jx::truthy(parts) {
						JsVal::array(jx::items(parts).iter().map(|b| jx::with(b, vec![("c", by(b.get("c"), k)), ("h", by(b.get("h"), k))])).collect())
					} else {
						parts.clone()
					};
					(id.clone(), jx::with(p, vec![("c", by(p.get("c"), k)), ("size", by(p.get("size"), k)), ("parts", parts)]))
				})
				.collect(),
		),
		other => other.clone(),
	};
	let unit = JsVal::array(
		jx::items(acts)
			.iter()
			.map(|a| {
				let name = jx::at(a, 1).str().unwrap_or("");
				if BODY.contains(&name) && jx::truthy(jx::at(a, 2)) {
					jx::arr(vec![jx::at(a, 0).clone(), jx::at(a, 1).clone(), sized_options(jx::at(a, 2), k)])
				} else {
					a.clone()
				}
			})
			.collect(),
	);
	// the functions of ctx are passed on as they are (see the module's head: scale_* says what each wrapper does)
	let pass = |key: &str| ctx.get(key).clone();
	let ctx2 = jx::obj(vec![
		("props", props),
		("ground", pass("ground")),
		("note", pass("note")),
		("walked", pass("walked")),
		("raised", pass("raised")),
		("legs", pass("legs")),
		("carrier", pass("carrier")),
		("lift", pass("lift")),
		("lower", pass("lower")),
	]);
	let mut c2 = c.clone();
	c2.at = c.at.as_ref().map(|a| a.iter().map(|x| x * k).collect());
	let mut frames = crate::m::spec_layers::build_body_with(&c2, &unit, f, &ctx2, inner)?;
	let frames = reach_together(&mut frames)?;
	Ok(JsVal::array(jx::items(&frames).iter().map(|b| sized_b(b, s)).collect()))
}

/// solve (solve.js) for a body of scale s, on the parsed B and U (U's hands keep their palms).
pub fn solve_sized_x(b: &Bx, u: &Ux, s: f64) -> Res<JsVal> {
	if s == 1.0 {
		return solve_x(b, u);
	}
	let k = 1.0 / s;
	let hands: Vec<Option<Hand>> = u
		.hands
		.iter()
		.map(|h| {
			h.as_ref().map(|h| {
				let r = &h.raw;
				let mut f: Vec<(&str, JsVal)> = vec![
					("from", by(r.get("from"), k)),
					("fromAt", by(r.get("fromAt"), k)),
					("to", by(r.get("to"), k)),
					("prev", by(r.get("prev"), k)),
					("offset", by(r.get("offset"), k)),
					("swing", by(r.get("swing"), k)),
					("led", by(r.get("led"), k)),
					("flow", by(r.get("flow"), k)),
					("lead", by(r.get("lead"), k)),
				];
				if jx::truthy(r.get("elbow")) {
					let e = r.get("elbow");
					f.push(("elbow", jx::with(e, vec![("from", by(e.get("from"), k)), ("to", by(e.get("to"), k))])));
				}
				if jx::truthy(r.get("lift")) {
					let l = r.get("lift");
					let c = l.get("clear");
					let clear = if jx::truthy(c) { jx::obj(vec![("need", jx::n(jx::num(c.get("need")) * k)), ("dz", jx::n(jx::num(c.get("dz")) * k))]) } else { c.clone() };
					f.push((
						"lift",
						jx::with(
							l,
							vec![("at", by(l.get("at"), k)), ("hip0", by(l.get("hip0"), k)), ("s0", by(l.get("s0"), k)), ("d0", jx::n(jx::num(l.get("d0")) * k)), ("extra", by(l.get("extra"), k)), ("clear", clear)],
						),
					));
				}
				h.with(f)
			})
		})
		.collect();
	let assist = u.get("assist");
	let assist2 = if jx::truthy(assist) {
		let mut f = vec![("drop", jx::n(jx::num(assist.get("drop")) * k))];
		if jx::truthy(assist.get("back")) {
			f.push(("back", jx::n(jx::num(assist.get("back")) * k)));
		}
		jx::with(assist, f)
	} else {
		assist.clone()
	};
	let mut f: Vec<(&str, JsVal)> = vec![("hip", by(u.get("hip"), k)), ("assist", assist2)];
	if jx::truthy(u.get("load")) {
		let l = u.get("load");
		f.push(("load", jx::obj(vec![("kg", jx::n(jx::num(l.get("kg")) * pow(k, 3.0))), ("at", by(l.get("at"), k))])));
	}
	let mut u2 = u.with(f);
	if !u.get("hands").is_nullish() {
		u2.hands = hands;
	}
	let r = solve_x(&Bx::from_js(&sized_b(&b.v, k)), &u2)?;
	let rl = r.get("low");
	let low = if jx::truthy(rl.get("open")) {
		let o = rl.get("open");
		let oo = if o.get("out").is_nullish() { JsVal::Null } else { jx::n(jx::num(o.get("out")) * s) };
		Some(jx::with(
			rl,
			vec![
				("out", jx::n(jx::num(rl.get("out")) * s)),
				("open", jx::with(o, vec![("drop", jx::n(jx::num(o.get("drop")) * s)), ("back", jx::n(jx::num(o.get("back")) * s)), ("out", oo)])),
			],
		))
	} else if jx::truthy(rl) {
		Some(jx::obj(vec![("out", if rl.get("out").is_nullish() { JsVal::Null } else { jx::n(jx::num(rl.get("out")) * s) })]))
	} else {
		None
	};
	let ra = r.get("assist");
	let mut af = vec![("drop", jx::n(jx::num(ra.get("drop")) * s))];
	if jx::truthy(ra.get("back")) {
		af.push(("back", jx::n(jx::num(ra.get("back")) * s)));
	}
	if jx::truthy(ra.get("sunk")) {
		af.push(("sunk", jx::n(jx::num(ra.get("sunk")) * s)));
	}
	let mut out: Vec<(&str, JsVal)> = vec![("pos", JsVal::array(jx::items(r.get("pos")).iter().map(|p| by(p, s)).collect())), ("assist", jx::with(ra, af))];
	if let Some(l) = low {
		out.push(("low", l));
	}
	out.push(("lift", by(r.get("lift"), s)));
	out.push(("slow", by(r.get("slow"), s)));
	out.push(("late", by(r.get("late"), s)));
	out.push(("lead", JsVal::array(jx::items(r.get("lead")).iter().map(|p| by(p, s)).collect())));
	Ok(jx::with(&r, out))
}

/// solve (solve.js) for a body of scale s: B, the points of U and the result are in world metres. U's palms come back
/// as the solve left them (hand-hold.js writes there).
pub fn solve_sized(b: &Body, u: &mut Upper, s: f64) -> Res<JsVal> {
	let ux = Ux::from_js(&u.to_js());
	let r = solve_sized_x(&Bx::from_js(&b.to_js()), &ux, s);
	palms_back(u, &ux);
	r
}
/// Writes the palms of the parsed U back into U's hands.
pub fn palms_back(u: &mut Upper, ux: &Ux) {
	if let Some(hands) = u.hands.as_mut() {
		for (i, h) in hands.iter_mut().enumerate() {
			if let Some(Some(x)) = ux.hands.get(i) {
				if let Some(p) = &x.palm {
					h.palm = Some(p.borrow().clone());
				}
			}
		}
	}
}

/// arc (solve.js) for a limb of a body of scale s.
pub fn arc_sized(a: V3, b: V3, w: f64, sh: V3, s: f64) -> Res<V3> {
	if s == 1.0 {
		return Ok(arc_of(a, b, w, sh));
	}
	let k = 1.0 / s;
	Ok(mul(arc_of(mul(a, k), mul(b, k), w, mul(sh, k)), s))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("arcSized", |call: &mut Call| {
			let a: V3 = call.arg(0);
			let b: V3 = call.arg(1);
			let w: f64 = call.arg(2);
			let sh: V3 = call.arg(3);
			let s = if call.args.get(4).is_none_or(|x| matches!(x, JsVal::Undef)) { 1.0 } else { call.arg(4) };
			call.done(arc_sized(a, b, w, sh, s))
		}),
		("buildBodySized", |call: &mut Call| {
			let c: Char = call.arg(0);
			let acts: JsVal = call.arg(1);
			let f: f64 = call.arg(2);
			let ctx: JsVal = call.arg(3);
			let s = if call.args.get(4).is_none_or(|x| matches!(x, JsVal::Undef)) { 1.0 } else { call.arg(4) };
			let mut fns = crate::m::spec_layers::jsv::Fns::recorded(call, &ctx, "");
			call.done(build_body_sized_with(&c, &acts, f, &ctx, &mut fns, s))
		}),
		("solveSized", |call: &mut Call| {
			let b: JsVal = call.arg(0);
			let u0: JsVal = if call.args.get(1).is_none_or(|x| matches!(x, JsVal::Undef)) { jx::obj(vec![]) } else { call.arg(1) };
			let s = if call.args.get(2).is_none_or(|x| matches!(x, JsVal::Undef)) { 1.0 } else { call.arg(2) };
			let ux = Ux::from_js(&u0);
			let r = solve_sized_x(&Bx::from_js(&b), &ux, s);
			if call.args.len() > 1 {
				call.put(1, &ux.to_js());
			}
			call.done(r)
		}),
	]
}
