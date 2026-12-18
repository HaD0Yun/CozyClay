//! engine-simple/terrain.js (27 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion terrain` against the module's traces
//! (each adapter below runs its function on a trace sample; the function it gives is checked through step-up's).
#![allow(clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

use super::gait::jv;

/// A fixed prop of terrainOf: its id, centre, size, turn and drawn parts.
#[derive(Clone, Debug)]
struct Fixed {
	id: JsVal,
	c: [f64; 3],
	size: [f64; 3],
	turn: f64,
	parts: JsVal,
}

/// terrainOf's function: (x, z, most, { skip, solid }) -> the highest top { y, id } or None.
#[derive(Clone, Debug)]
pub struct Terrain {
	fixed: Vec<Fixed>,
}

impl Terrain {
	/// skip: a prop id left out (JS `p.id === skip`, so a JsVal); solid: None for null.
	pub fn top(&self, x: f64, z: f64, most: f64, skip: &JsVal, solid: Option<f64>) -> Res<Option<(f64, JsVal)>> {
		let mut best: Option<(f64, JsVal)> = None;
		for p in &self.fixed {
			if p.id == *skip {
				continue;
			}
			let (cs, sn) = (cos(p.turn), sin(p.turn));
			let (dx, dz) = (x - p.c[0], z - p.c[2]);
			let (lx, lz) = (dx * cs - dz * sn, dx * sn + dz * cs);
			let spans: Vec<[f64; 2]> = if jv::truthy(&p.parts) {
				let mut v = Vec::new();
				for b in jv::list(&p.parts) {
					if let Some(s) = super::parts::span_at(b, lx, lz)? {
						if s.len() >= 2 {
							v.push([s[0], s[1]]);
						}
					}
				}
				v
			} else if lx.abs() <= p.size[0] / 2.0 && lz.abs() <= p.size[2] / 2.0 {
				vec![[-p.size[1] / 2.0, p.size[1] / 2.0]]
			} else {
				vec![]
			};
			for [lo, hi] in spans {
				let y = p.c[1] + hi;
				if y > 1e-6 && y <= most + 1e-9 && (solid.map_or(true, |s| p.c[1] + lo <= s + 1e-9)) && best.as_ref().map_or(true, |b| y > b.0) {
					best = Some((y, p.id.clone()));
				}
			}
		}
		Ok(best)
	}
	/// The function as the JS calls it: (x, z, most?, { skip?, solid? }?) -> { y, id } or null.
	pub fn call(&self, args: &[JsVal]) -> JsVal {
		let a = |i: usize| args.get(i).cloned().unwrap_or(JsVal::Undef);
		let most = match a(2) {
			JsVal::Undef => f64::INFINITY,
			v => jv::num(&v),
		};
		let o = a(3);
		let skip = match o.get("skip") {
			JsVal::Undef => JsVal::Null,
			v => v.clone(),
		};
		let solid = match o.get("solid") {
			JsVal::Undef | JsVal::Null => None,
			v => Some(jv::num(v)),
		};
		match self.top(jv::num(&a(0)), jv::num(&a(1)), most, &skip, solid) {
			Ok(Some((y, id))) => jv::obj(vec![("y", jv::n(y)), ("id", id)]),
			_ => JsVal::Null,
		}
	}
	/// As a callback (what the modules that take a terrain function call).
	pub fn callback(self) -> Box<Callback<'static>> {
		Box::new(move |args: &[JsVal]| self.call(args))
	}
}

/// terrainOf's function itself (None where the JS gives null): the port's way to the function terrainOf makes.
pub fn terrain_t(props: &Obj<Prop>) -> Option<Terrain> {
	let fixed: Vec<Fixed> = props
		.0
		.iter()
		.map(|(_, p)| p)
		.filter(|p| matches!(p.size, Some(JsVal::Arr(_))) && p.c.is_some() && !p.moves.unwrap_or(false) && !p.hollow.unwrap_or(false))
		.map(|p| Fixed {
			id: p.id.as_ref().map(|s| JsVal::Str(s.clone())).unwrap_or(JsVal::Undef),
			c: p.c.unwrap(),
			size: jv::v3(p.size.as_ref().unwrap()),
			turn: p.turn.unwrap_or(0.0),
			parts: p.parts.clone().unwrap_or(JsVal::Undef),
		})
		.collect();
	if fixed.is_empty() {
		None
	} else {
		Some(Terrain { fixed })
	}
}

/// terrainOf's function as a callback (None: null).
pub fn terrain_fn(props: &Obj<Prop>) -> Option<Box<Callback<'static>>> {
	terrain_t(props).map(|t| t.callback())
}

/// `terrainOf(props)` -> null, or a function (here its JS function value; `terrain_fn` gives the callable one).
pub fn terrain_of(props: &Obj<Prop>) -> Res<JsVal> {
	Ok(match terrain_t(props) {
		None => JsVal::Null,
		Some(_) => jv::func(""),
	})
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("terrainOf", |call: &mut Call| {
			// props may be null or undefined (`props ?? {}`): no prop
			let props: Obj<Prop> = call.arg(0);
			call.done(terrain_of(&props))
		}),
		("terrainCall", |call: &mut Call| {
			// the function terrainOf gives, called (the lane's own differential inputs: terrainOf(props)(x, z, most, o))
			let props: Obj<Prop> = call.arg(0);
			let rest: Vec<JsVal> = call.args.iter().skip(1).cloned().collect();
			call.done(Ok(terrain_t(&props).map(|t| t.call(&rest)).unwrap_or(JsVal::Null)))
		}),
	]
}
