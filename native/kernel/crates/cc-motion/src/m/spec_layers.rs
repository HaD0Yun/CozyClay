//! engine-simple/spec-layers.js (259 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion spec_layers` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

/// JS value helpers the motion-spec modules share: the JS's coercions, truthiness, key order and JSON.stringify on
/// `JsVal`, so a module whose values are the writer's own words (or objects the JS grows as it goes) is ported on the
/// same values the JS reads. `Fns` holds the functions an object carries (a ctx, a carrier, the frame loop's helpers).
pub mod jsv {
	use crate::js::JsVal;
	use crate::math::{num_str, Q, V3};
	use crate::types::{index_key, Res, Thrown};

	pub fn n(x: f64) -> JsVal {
		JsVal::Num(x)
	}
	pub fn s(x: &str) -> JsVal {
		JsVal::Str(x.to_string())
	}
	pub fn b(x: bool) -> JsVal {
		JsVal::Bool(x)
	}
	pub fn v3(v: V3) -> JsVal {
		JsVal::from_v3(v)
	}
	pub fn q4(v: Q) -> JsVal {
		JsVal::from_q4(v)
	}
	pub fn nums(v: &[f64]) -> JsVal {
		JsVal::array(v.iter().map(|x| JsVal::Num(*x)).collect())
	}
	pub fn arr(v: Vec<JsVal>) -> JsVal {
		JsVal::array(v)
	}
	/// An object literal (keys in the order given; an integer-like key goes to its JS place).
	pub fn obj(fields: Vec<(&str, JsVal)>) -> JsVal {
		let mut o = JsVal::object(Vec::new());
		for (k, v) in fields {
			set(&mut o, k, v);
		}
		o
	}
	/// A refusal the writer reads.
	pub fn refuse<T>(text: String) -> Res<T> {
		Err(Thrown::Refusal(text))
	}
	/// Any other JS throw (a TypeError and the like): words free.
	pub fn fail<T>(text: &str) -> Res<T> {
		Err(Thrown::Other(text.to_string()))
	}

	/// ToNumber, as arithmetic reads a value.
	pub fn num(v: &JsVal) -> f64 {
		match v {
			JsVal::Num(x) => *x,
			JsVal::Null => 0.0,
			JsVal::Bool(x) => (*x as u8) as f64,
			JsVal::Str(t) => {
				let t = t.trim();
				if t.is_empty() {
					0.0
				} else {
					t.parse::<f64>().unwrap_or(f64::NAN)
				}
			}
			JsVal::Arr(a) if a.is_empty() => 0.0,
			JsVal::Arr(a) if a.len() == 1 => num(&a[0]),
			_ => f64::NAN,
		}
	}
	/// JS truthiness.
	pub fn truthy(v: &JsVal) -> bool {
		match v {
			JsVal::Undef | JsVal::Null => false,
			JsVal::Bool(x) => *x,
			JsVal::Num(x) => *x != 0.0 && !x.is_nan(),
			JsVal::Str(t) => !t.is_empty(),
			_ => true,
		}
	}
	/// Number.isFinite.
	pub fn finite(v: &JsVal) -> bool {
		matches!(v, JsVal::Num(x) if x.is_finite())
	}
	/// Number.isInteger.
	pub fn integer(v: &JsVal) -> bool {
		matches!(v, JsVal::Num(x) if x.is_finite() && x.trunc() == *x)
	}
	pub fn is_num(v: &JsVal) -> bool {
		matches!(v, JsVal::Num(_))
	}
	pub fn is_str(v: &JsVal) -> bool {
		matches!(v, JsVal::Str(_))
	}
	pub fn is_arr(v: &JsVal) -> bool {
		matches!(v, JsVal::Arr(_))
	}
	/// typeof v === "object" && v !== null.
	pub fn is_obj(v: &JsVal) -> bool {
		matches!(v, JsVal::Obj(_) | JsVal::Arr(_) | JsVal::Typed(..) | JsVal::Map(_) | JsVal::Set(_))
	}
	/// A plain object (not an array).
	pub fn is_plain(v: &JsVal) -> bool {
		is_obj(v) && !is_arr(v)
	}
	/// `a === b` for primitives (objects: by value, the port has no identity).
	pub fn same(a: &JsVal, b: &JsVal) -> bool {
		match (a, b) {
			(JsVal::Num(x), JsVal::Num(y)) => x == y,
			_ => a == b,
		}
	}
	/// `v == null`.
	pub fn nullish(v: &JsVal) -> bool {
		v.is_nullish()
	}
	/// `a ?? b`.
	pub fn or<'a>(a: &'a JsVal, b: &'a JsVal) -> &'a JsVal {
		if a.is_nullish() {
			b
		} else {
			a
		}
	}

	/// `o[k]` (an array or typed array by index; a string's length; else undefined). The methods of a string or an array
	/// that share a name with a word the engine reads (at, with, shift) are functions there, as in the JS.
	pub fn get(v: &JsVal, k: &str) -> JsVal {
		match (v, k) {
			(JsVal::Str(_), "at") | (JsVal::Arr(_), "at" | "with" | "shift") | (JsVal::Typed(..), "at" | "with") => return JsVal::Fn(k.to_string(), None),
			(JsVal::Str(t), "length") => return JsVal::Num(t.encode_utf16().count() as f64),
			_ => {}
		}
		match v {
			JsVal::Typed(_, xs) => k.parse::<usize>().ok().and_then(|i| xs.get(i)).map(|x| JsVal::Num(*x)).unwrap_or(if k == "length" { JsVal::Num(xs.len() as f64) } else { JsVal::Undef }),
			JsVal::Arr(a) if k == "length" => JsVal::Num(a.len() as f64),
			_ => v.get(k).clone(),
		}
	}
	/// `o[i]`.
	pub fn at(v: &JsVal, i: usize) -> JsVal {
		match v {
			JsVal::Arr(a) => a.get(i).cloned().unwrap_or(JsVal::Undef),
			JsVal::Typed(_, xs) => xs.get(i).map(|x| JsVal::Num(*x)).unwrap_or(JsVal::Undef),
			_ => get(v, &i.to_string()),
		}
	}
	/// `a.at(-1)`.
	pub fn last(v: &JsVal) -> JsVal {
		let l = len(v);
		if l == 0 {
			JsVal::Undef
		} else {
			at(v, l - 1)
		}
	}
	pub fn len(v: &JsVal) -> usize {
		match v {
			JsVal::Arr(a) => a.len(),
			JsVal::Typed(_, xs) => xs.len(),
			_ => 0,
		}
	}
	/// An array's items (a typed array's as numbers).
	pub fn items(v: &JsVal) -> Vec<JsVal> {
		match v {
			JsVal::Arr(a) => a.to_vec(),
			JsVal::Typed(_, xs) => xs.iter().map(|x| JsVal::Num(*x)).collect(),
			JsVal::Set(a) => a.to_vec(),
			_ => Vec::new(),
		}
	}
	/// A JS array of numbers read as numbers (undefined items NaN).
	pub fn f64s(v: &JsVal) -> Vec<f64> {
		items(v).iter().map(num).collect()
	}
	/// [v[0], v[1], v[2]] (undefined: NaN).
	pub fn vec3(v: &JsVal) -> V3 {
		[num(&at(v, 0)), num(&at(v, 1)), num(&at(v, 2))]
	}
	pub fn quat(v: &JsVal) -> Q {
		[num(&at(v, 0)), num(&at(v, 1)), num(&at(v, 2)), num(&at(v, 3))]
	}
	/// Object.keys (an array's indices).
	pub fn keys(v: &JsVal) -> Vec<String> {
		match v {
			JsVal::Obj(f) => f.iter().filter(|(_, x)| *x != JsVal::Undef || true).map(|(k, _)| k.clone()).collect(),
			JsVal::Arr(a) => (0..a.len()).map(|i| i.to_string()).collect(),
			_ => Vec::new(),
		}
	}
	/// Object.entries.
	pub fn entries(v: &JsVal) -> Vec<(String, JsVal)> {
		match v {
			JsVal::Obj(f) => f.to_vec(),
			JsVal::Arr(a) => a.iter().enumerate().map(|(i, x)| (i.to_string(), x.clone())).collect(),
			_ => Vec::new(),
		}
	}
	/// Object.hasOwn.
	pub fn has(v: &JsVal, k: &str) -> bool {
		match v {
			JsVal::Obj(f) => f.iter().any(|(x, _)| x == k),
			_ => false,
		}
	}
	/// `o[k] = v` (JS key order: an integer-like key among the integer-like ones, ascending; an array by index).
	pub fn set(o: &mut JsVal, k: &str, v: JsVal) {
		match o {
			JsVal::Obj(f) => {
				if let Some(slot) = f.iter_mut().find(|(x, _)| x == k) {
					slot.1 = v;
					return;
				}
				let place = match index_key(k) {
					Some(n) => f.iter().position(|(x, _)| index_key(x).is_none_or(|m| m > n)).unwrap_or(f.len()),
					None => f.len(),
				};
				f.insert(place, (k.to_string(), v));
			}
			JsVal::Arr(a) => {
				if let Ok(i) = k.parse::<usize>() {
					while a.len() <= i {
						a.push(JsVal::Undef);
					}
					a[i] = v;
				}
			}
			JsVal::Typed(_, xs) => {
				if let Ok(i) = k.parse::<usize>() {
					if i < xs.len() {
						xs[i] = num(&v);
					}
				}
			}
			_ => {}
		}
	}
	pub fn set_at(o: &mut JsVal, i: usize, v: JsVal) {
		set(o, &i.to_string(), v)
	}
	/// `delete o[k]`.
	pub fn del(o: &mut JsVal, k: &str) {
		if let JsVal::Obj(f) = o {
			f.retain(|(x, _)| x != k);
		}
	}
	/// A field to change in place (made an object when it is not one).
	pub fn field<'a>(o: &'a mut JsVal, k: &str) -> &'a mut JsVal {
		if !has(o, k) {
			set(o, k, JsVal::Undef);
		}
		match o {
			JsVal::Obj(f) => &mut f.iter_mut().find(|(x, _)| x == k).unwrap().1,
			_ => unreachable!(),
		}
	}
	/// An item to change in place.
	pub fn item<'a>(o: &'a mut JsVal, i: usize) -> &'a mut JsVal {
		if let JsVal::Arr(a) = o {
			while a.len() <= i {
				a.push(JsVal::Undef);
			}
			&mut a[i]
		} else {
			field(o, &i.to_string())
		}
	}
	pub fn push(o: &mut JsVal, v: JsVal) {
		if let JsVal::Arr(a) = o {
			a.push(v);
		}
	}
	/// `{ ...a }` then the fields of b over it.
	pub fn spread(a: &JsVal, b: Vec<(&str, JsVal)>) -> JsVal {
		let mut o = match a {
			JsVal::Obj(f) => JsVal::Obj(f.clone()),
			JsVal::Arr(x) => JsVal::object(x.iter().enumerate().map(|(i, v)| (i.to_string(), v.clone())).collect()),
			_ => JsVal::object(Vec::new()),
		};
		for (k, v) in b {
			set(&mut o, k, v);
		}
		o
	}
	/// `{ ...a, ...b }`.
	pub fn merge(a: &JsVal, b: &JsVal) -> JsVal {
		let mut o = spread(a, vec![]);
		for (k, v) in entries(b) {
			set(&mut o, &k, v);
		}
		o
	}

	/// String(v), as a template literal writes a value.
	pub fn text(v: &JsVal) -> String {
		match v {
			JsVal::Undef => "undefined".into(),
			JsVal::Null => "null".into(),
			JsVal::Bool(x) => x.to_string(),
			JsVal::Num(x) => num_str(*x),
			JsVal::Str(t) => t.clone(),
			JsVal::Arr(a) => a.iter().map(|x| if x.is_nullish() { String::new() } else { text(x) }).collect::<Vec<_>>().join(","),
			JsVal::Typed(_, xs) => xs.iter().map(|x| num_str(*x)).collect::<Vec<_>>().join(","),
			JsVal::Fn(..) => "function".into(),
			JsVal::Sym(_) => String::new(),
			_ => "[object Object]".into(),
		}
	}
	fn quote(t: &str) -> String {
		let mut out = String::from("\"");
		for ch in t.chars() {
			match ch {
				'"' => out.push_str("\\\""),
				'\\' => out.push_str("\\\\"),
				'\u{8}' => out.push_str("\\b"),
				'\u{c}' => out.push_str("\\f"),
				'\n' => out.push_str("\\n"),
				'\r' => out.push_str("\\r"),
				'\t' => out.push_str("\\t"),
				c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
				c => out.push(c),
			}
		}
		out.push('"');
		out
	}
	/// JSON.stringify(v) (undefined at the top: "undefined", as a template literal shows it).
	pub fn stringify(v: &JsVal) -> String {
		json(v).unwrap_or_else(|| "undefined".into())
	}
	fn json(v: &JsVal) -> Option<String> {
		Some(match v {
			JsVal::Undef | JsVal::Fn(..) | JsVal::Sym(_) => return None,
			JsVal::Null => "null".into(),
			JsVal::Bool(x) => x.to_string(),
			JsVal::Num(x) => {
				if x.is_finite() {
					num_str(*x)
				} else {
					"null".into()
				}
			}
			JsVal::Str(t) => quote(t),
			JsVal::Arr(a) => format!("[{}]", a.iter().map(|x| json(x).unwrap_or_else(|| "null".into())).collect::<Vec<_>>().join(",")),
			JsVal::Typed(_, xs) => format!("{{{}}}", xs.iter().enumerate().map(|(i, x)| format!("\"{i}\":{}", json(&JsVal::Num(*x)).unwrap())).collect::<Vec<_>>().join(",")),
			JsVal::Map(_) | JsVal::Set(_) => "{}".into(),
			JsVal::Obj(f) => format!("{{{}}}", f.iter().filter_map(|(k, x)| json(x).map(|t| format!("{}:{t}", quote(k)))).collect::<Vec<_>>().join(",")),
		})
	}

	/// The functions an object carries, by name (a dotted path for a nested one: "carrier.at"): JS arguments in, a JS
	/// value out. A trace check answers each with its recorded results; the engine gives its own.
	#[derive(Default)]
	pub struct Fns<'a>(pub Vec<(String, Box<crate::trace::Callback<'a>>)>);
	impl<'a> Fns<'a> {
		pub fn new() -> Self {
			Fns(Vec::new())
		}
		pub fn with(mut self, name: &str, f: Box<crate::trace::Callback<'a>>) -> Self {
			self.0.push((name.to_string(), f));
			self
		}
		pub fn has(&self, name: &str) -> bool {
			self.0.iter().any(|(n, _)| n == name)
		}
		/// Calls `name` (a TypeError in the JS when the object has no such function).
		pub fn call(&mut self, name: &str, args: &[JsVal]) -> Res<JsVal> {
			match self.0.iter_mut().find(|(n, _)| n == name) {
				Some((_, f)) => Ok(f(args)),
				None => Err(Thrown::Other(format!("{name} is not a function"))),
			}
		}
		/// Calls `name` when there is one (JS `o.name?.(...)`): undefined when there is none.
		pub fn maybe(&mut self, name: &str, args: &[JsVal]) -> JsVal {
			match self.0.iter_mut().find(|(n, _)| n == name) {
				Some((_, f)) => f(args),
				None => JsVal::Undef,
			}
		}
		/// The trace's functions of a value: each { "$": "fn", slot } inside it (to depth 3), answered by its recorded calls.
		pub fn recorded(call: &crate::trace::Call, v: &JsVal, prefix: &str) -> Fns<'static> {
			let mut out = Fns::new();
			fn walk(call: &crate::trace::Call, v: &JsVal, path: String, depth: usize, out: &mut Fns<'static>) {
				match v {
					JsVal::Fn(_, Some(slot)) => out.0.push((path, call.recorded(*slot))),
					JsVal::Obj(f) if depth < 3 => {
						for (k, x) in f.iter() {
							walk(call, x, if path.is_empty() { k.clone() } else { format!("{path}.{k}") }, depth + 1, out)
						}
					}
					_ => {}
				}
			}
			walk(call, v, prefix.to_string(), 0, &mut out);
			out
		}
	}
}

// ---- the module's exported values, as the JS has them at load ----
/// A Set in the JS (membership is what it is read for).
pub const BODY: [&str; 10] = ["idle", "walk", "run", "push", "turn", "sit", "stand", "kneel", "lie", "launch"];

use self::jsv::Fns;
use std::cell::RefCell;

const ONWARD: [&str; 1] = ["launch"];
const POSTURE: [&str; 4] = ["sit", "stand", "kneel", "lie"];
fn body_verb(v: &JsVal) -> bool {
	v.str().is_some_and(|s| BODY.contains(&s))
}
fn verb_is(a: &JsVal, w: &str) -> bool {
	a.get("verb").str() == Some(w)
}
fn gait_of(st: &JsVal) -> Gait {
	Gait::from_js(st)
}

/// `bodyCarriers(spec, def)`: the ids of the props that move on which some body-layer action of a character is done (a Set).
pub fn body_carriers(spec: &Spec, def: &Def) -> Res<JsVal> {
	let moving: Vec<&str> = def.props.iter().filter(|p| p.moves == Some(true)).map(|p| p.id.as_str()).collect();
	let mut out: Vec<JsVal> = Vec::new();
	for c in &def.characters {
		for a in spec.tracks.get(&c.id).map(|v| v.as_slice()).unwrap_or(&[]) {
			let on = a.o.get("on");
			if body_verb(&a.verb) && on.str().is_some_and(|o| moving.contains(&o)) && !out.contains(on) {
				out.push(on.clone());
			}
		}
	}
	Ok(JsVal::set(out))
}

fn smooth_edge(k: f64, n: f64) -> f64 {
	clamp01(min(k, n - 1.0 - k) / 12.0)
}
/// Steps and a change that want more frames than their action has, played in its n frames.
fn squeezed(frames: &[JsVal], n: f64) -> Vec<JsVal> {
	let len_ = frames.len() as f64;
	(0..(if n > 0.0 { n as usize } else { 0 })).map(|i| {
		let k = round((i as f64 + 1.0) * len_ / n) - 1.0;
		if k >= 0.0 { frames.get(k as usize).cloned().unwrap_or(JsVal::Undef) } else { JsVal::Undef }
	}).collect()
}
/// For legs-told.js: feet = the floor spots `feet` wrote, set = where the body layer set those feet, on = the moving prop.
fn spots(asked: &JsVal, st: &JsVal, on: &JsVal) -> Vec<(&'static str, JsVal)> {
	let mut set = JsVal::object(vec![]);
	for k in jsv::keys(asked) {
		let ft = jsv::at(st.get("feet"), if k == "L" { 0 } else { 1 });
		jsv::set(&mut set, &k, ft.get("g").clone());
	}
	vec![("feet", asked.clone()), ("set", set), ("on", on.clone())]
}
/// The leg words of a posture row or idle: feet {L?, R?: [left, forward]}, lead "L" | "R", lag frames >= 0.
fn leg_words(cid: &str, a: &JsVal) -> Res<()> {
	let at = format!("engine-simple: {cid} {} at frame {}", jsv::text(a.get("verb")), jsv::text(a.get("f")));
	let o = a.get("o");
	let (feet, lead, lag) = (o.get("feet"), o.get("lead"), o.get("lag"));
	let spot = |v: &JsVal| jsv::is_arr(v) && jsv::len(v) == 2 && jsv::items(v).iter().all(jsv::finite);
	if !feet.is_nullish() && !(jsv::is_obj(feet) && !jsv::keys(feet).is_empty() && jsv::entries(feet).iter().all(|(k, v)| (k == "L" || k == "R") && spot(v))) {
		return jsv::refuse(format!("{at}: feet wants {{L?: [left, forward], R?: [left, forward]}} (metres), got {}", jsv::stringify(feet)));
	}
	if !lead.is_nullish() && lead.str() != Some("L") && lead.str() != Some("R") {
		return jsv::refuse(format!("{at}: lead wants \"L\" or \"R\", got {}", jsv::stringify(lead)));
	}
	if !lag.is_nullish() && !(jsv::finite(lag) && jsv::num(lag) >= 0.0) {
		return jsv::refuse(format!("{at}: lag wants a number of frames >= 0, got {}", jsv::stringify(lag)));
	}
	Ok(())
}
/// Floor-plane distance to a prop's footprint.
fn flat_to(p: &JsVal, x: f64, z: f64) -> Res<f64> {
	let c = jsv::vec3(p.get("c"));
	let d = crate::m::prop_frame::off_box(p, [x, c[1], z])?;
	Ok(hypot(&[d[0], d[2]]))
}
/// How high over the floor the drawn top of prop p is that a body at floor point [x, z] stands on; 0: none.
fn top_on(p: &JsVal, xz: &JsVal) -> Res<f64> {
	let (x, z) = (jsv::num(&jsv::at(xz, 0)), jsv::num(&jsv::at(xz, 1)));
	let c = jsv::vec3(p.get("c"));
	let turn = jsv::num(p.get("turn"));
	let (cs, sn) = (cos(turn), sin(turn));
	let y = crate::m::parts::top_under(p.get("parts"), (x - c[0]) * cs - (z - c[2]) * sn, (x - c[0]) * sn + (z - c[2]) * cs, &jsv::n(0.5 - c[1]))?;
	Ok(match y {
		None => 0.0,
		Some(y) => c[1] + y,
	})
}
fn own_to_world(p: &JsVal, v: V3) -> V3 {
	let c = jsv::vec3(p.get("c"));
	let turn = jsv::num(p.get("turn"));
	let (cs, sn) = (cos(turn), sin(turn));
	[c[0] + v[0] * cs + v[2] * sn, c[1] + v[1], c[2] - v[0] * sn + v[2] * cs]
}
/// The seat top (world y) of a sit on prop p with drawn parts.
fn drawn_seat(p: &JsVal, seat: &JsVal, st: &JsVal, back: f64) -> Res<f64> {
	let b = crate::m::gait::stand_b(&gait_of(st))?;
	let yaw = jsv::num(st.get("yaw"));
	let c = jsv::vec3(p.get("c"));
	let bp = jsv::vec3(b.get("p"));
	let x = bp[0] - sin(yaw) * back - c[0];
	let z = bp[2] - cos(yaw) * back - c[2];
	let turn = jsv::num(p.get("turn"));
	let (cs, sn) = (cos(turn), sin(turn));
	let (lx, lz) = (x * cs - z * sn, x * sn + z * cs);
	let y = if jsv::truthy(seat) {
		let sc = jsv::vec3(seat.get("c"));
		match crate::m::parts::top_at(seat, lx, lz)? {
			Some(y) => Some(y),
			None => match crate::m::parts::top_at(seat, sc[0], sc[2])? {
				Some(y) => Some(y),
				None => Some(sc[1] + jsv::num(&jsv::at(seat.get("h"), 1))),
			},
		}
	} else {
		crate::m::parts::top_under(p.get("parts"), lx, lz, &JsVal::Undef)?
	};
	Ok(c[1] + y.unwrap_or_else(|| jsv::num(&jsv::at(p.get("size"), 1)) / 2.0))
}

/// The functions buildBody's ctx carries, as the port reaches them: ground (possibly lowered by a level), note.
struct Pctx<'c, 'f, 'a> {
	fns: &'c RefCell<&'f mut Fns<'a>>,
	level: Option<f64>,
	notes: Option<&'c RefCell<Vec<JsVal>>>,
}
impl Pctx<'_, '_, '_> {
	fn ground(&self, args: &[JsVal]) -> JsVal {
		let g = self.fns.borrow_mut().maybe("ground", args);
		match self.level {
			Some(level) => jsv::n(max(0.0, jsv::num(&g) - level)),
			None => g,
		}
	}
	fn note(&self, e: JsVal) {
		match self.notes {
			Some(n) => n.borrow_mut().push(e),
			None => {
				self.fns.borrow_mut().maybe("note", &[e]);
			}
		}
	}
}

/// One posture change of n frames from state st (sit, stand, kneel, lie).
fn posture(cid: &str, heading: f64, a: &JsVal, st: &JsVal, n: f64, prop: &JsVal, pc: &Pctx, legs: &JsVal) -> Res<JsVal> {
	let o = a.get("o");
	let verb = a.get("verb").str().unwrap_or("");
	let fr = jsv::text(a.get("f"));
	let g = gait_of(st);
	if verb == "sit" {
		let height = o.get("height");
		if !jsv::truthy(prop) && !jsv::finite(height) {
			return jsv::refuse(format!("engine-simple: {cid} sit at frame {fr}: wants {{on: propId}} or {{height}}"));
		}
		let seat = if jsv::truthy(prop) && !o.get("part").is_nullish() { crate::m::parts::part_of_js(prop.get("parts"), o.get("part"), prop.get("id"), &format!("{cid} sit at frame {fr}"))? } else { JsVal::Null };
		let toward = if jsv::truthy(&seat) { jsv::v3(own_to_world(prop, jsv::vec3(seat.get("c")))) } else { prop.get("c").clone() };
		let sp = jsv::f64s(st.get("p"));
		let d = if jsv::truthy(prop) { hypot(&[jsv::num(&jsv::at(&toward, 0)) - sp.first().copied().unwrap_or(f64::NAN), jsv::num(&jsv::at(&toward, 2)) - sp.get(1).copied().unwrap_or(f64::NAN)]) } else { 0.33 };
		let back = min(0.35, d);
		let top = if jsv::finite(height) {
			jsv::num(height)
		} else if jsv::truthy(prop.get("parts")) {
			drawn_seat(prop, &seat, st, back)?
		} else {
			jsv::num(&jsv::at(prop.get("c"), 1)) + jsv::num(&jsv::at(prop.get("size"), 1)) / 2.0
		};
		let r = crate::m::posture::sit(&g, n, &jsv::obj(vec![("y", jsv::n(top - pc.level.unwrap_or(0.0))), ("back", jsv::n(back))]), legs)?;
		let h = jsv::last(r.get("frames")).get("p").clone();
		if jsv::truthy(prop) && jsv::truthy(&h) {
			let off = flat_to(prop, jsv::num(&jsv::at(&h, 0)), jsv::num(&jsv::at(&h, 2)))?;
			let mut feet_in = 0.0;
			for ft in jsv::items(st.get("feet")) {
				let gg = ft.get("g");
				if flat_to(prop, jsv::num(&jsv::at(gg, 0)), jsv::num(&jsv::at(gg, 1)))? == 0.0 {
					feet_in += 1.0;
				}
			}
			pc.note(jsv::obj(vec![("f", a.get("f").clone()), ("verb", jsv::s("sit")), ("prop", prop.get("id").clone()), ("off", jsv::n(off)), ("feetIn", jsv::n(feet_in))]));
		}
		return Ok(r);
	}
	let mut ground = |args: &[JsVal]| pc.ground(args);
	if verb == "stand" {
		let r = crate::m::posture::stand(&g, n, legs, &mut ground)?;
		if r.is_nullish() {
			return Ok(jsv::obj(vec![("frames", crate::m::gait::hold(&g, n)?), ("st", st.clone())]));
		}
		return Ok(r);
	}
	if verb == "kneel" {
		return crate::m::posture::kneel(&g, n, &mut ground, legs);
	}
	if !jsv::truthy(prop) && !jsv::is_arr(o.get("at")) {
		return jsv::refuse(format!("engine-simple: {cid} lie at frame {fr}: wants {{on: propId}} or {{at: [x, z]}}"));
	}
	let hd = o.get("head");
	let head = rad(if hd.is_nullish() { heading } else { jsv::num(hd) });
	let at = if jsv::truthy(prop) {
		let c = jsv::vec3(prop.get("c"));
		jsv::nums(&[c[0] + sin(head) * 0.1, c[2] + cos(head) * 0.1])
	} else {
		o.get("at").clone()
	};
	let floor = pc.ground(&[jsv::at(&at, 0), jsv::at(&at, 1)]);
	crate::m::posture::lie(&g, n, &jsv::obj(vec![("at", at), ("head", jsv::n(head)), ("floor", floor)]))
}

/// `buildBody(c, acts, F, ctx)` with ctx's functions not reachable (a ctx that carries none: see build_body_with).
pub fn build_body(c: &Char, acts: &JsVal, f: f64, ctx: &JsVal) -> Res<JsVal> {
	build_body_with(c, acts, f, ctx, &mut Fns::new())
}

/// `buildBody(c, acts, F, ctx)`: the body layer's frames of character c. ctx's values as a JS value (props, carrier's
/// ids, and which functions it has), its functions in fns by name: ground, note, walked, raised, legs, lift, lower,
/// carrier.scene, carrier.at.
pub fn build_body_with(c: &Char, acts: &JsVal, ff: f64, ctx: &JsVal, fns: &mut Fns) -> Res<JsVal> {
	let cid = c.id.clone().unwrap_or_else(|| "undefined".into());
	let heading = c.heading.unwrap_or(f64::NAN);
	let yaw = rad(heading);
	let mut list: Vec<JsVal> = Vec::new();
	for a in jsv::items(acts) {
		if !body_verb(&jsv::at(&a, 1)) {
			continue;
		}
		let o = jsv::at(&a, 2);
		list.push(jsv::obj(vec![("f", jsv::at(&a, 0)), ("verb", jsv::at(&a, 1)), ("o", if o == JsVal::Undef { JsVal::object(vec![]) } else { o })]));
	}
	if list.is_empty() || jsv::num(list[0].get("f")) > 0.0 {
		list.insert(0, jsv::obj(vec![("f", jsv::n(0.0)), ("verb", jsv::s("idle")), ("o", JsVal::object(vec![]))]));
	}
	let at = c.at.clone().unwrap_or_default();
	let mut feet0 = Vec::new();
	for s in [1.0, -1.0] {
		feet0.push(jsv::obj(vec![("g", jsv::nums(&crate::m::gait::home(&at, yaw, s)?)), ("yaw", jsv::n(yaw))]));
	}
	let mut st = jsv::obj(vec![("p", jsv::nums(&at)), ("yaw", jsv::n(yaw)), ("feet", jsv::arr(feet0))]);
	let mut out: Vec<JsVal> = Vec::new();
	let end = |list: &Vec<JsVal>, i: usize| list.get(i + 1).map(|x| x.get("f").clone()).filter(|x| !x.is_nullish()).map(|x| jsv::num(&x)).unwrap_or(ff);
	let moving = |a: Option<&JsVal>| a.is_some_and(|a| jsv::truthy(a) && (verb_is(a, "walk") || verb_is(a, "run") || verb_is(a, "push")));
	let seg = |a: &JsVal, n: f64| {
		let o = a.get("o");
		let r = |k: &str| if o.get(k).is_nullish() { JsVal::Null } else { jsv::n(rad(jsv::num(o.get(k)))) };
		jsv::obj(vec![("kind", a.get("verb").clone()), ("to", o.get("to").clone()), ("N", jsv::n(n)), ("steps", o.get("steps").clone()), ("burst", o.get("burst").clone()), ("first", o.get("first").clone()), ("end", o.get("end").clone()), ("stepFrames", o.get("stepFrames").clone()), ("ease", o.get("ease").clone()), ("heading", r("heading")), ("facing", r("facing"))])
	};
	if moving(list.first()) {
		jsv::set(&mut st, "full", JsVal::Bool(true));
	}
	let stops = |a: &JsVal| { let o = a.get("o"); !o.get("steps").is_nullish() || !o.get("facing").is_nullish() || !o.get("end").is_nullish() };
	let special = |a: &JsVal| stops(a) || !a.get("o").get("first").is_nullish();
	let carrier = ctx.get("carrier").clone();
	let has_carrier = jsv::truthy(&carrier);
	let on = |a: Option<&JsVal>| -> JsVal {
		let v = a.map(|a| a.get("o").get("on").clone()).unwrap_or(JsVal::Undef);
		match carrier.get("ids") {
			JsVal::Set(ids) if ids.iter().any(|x| jsv::same(x, &v)) => v,
			_ => JsVal::Null,
		}
	};
	let (mut frame, mut rest) = (JsVal::Null, JsVal::Null);
	let mut flights: Vec<JsVal> = Vec::new();
	let mut stands: Vec<JsVal> = Vec::new();
	let props_js = ctx.get("props").clone();
	let props: Obj<Prop> = FromJs::from_js(&props_js);
	// terrainOf's function (None: null; none for a body on a prop that moves)
	let mut terrain_cb: Option<Box<crate::trace::Callback<'static>>> = if has_carrier { None } else { crate::m::terrain::terrain_fn(&props) };
	let has_terrain = terrain_cb.is_some();
	let list_js = jsv::arr(list.clone());
	let skip = if has_terrain { crate::m::step_up::seat_ahead(&list_js, ff, &props)? } else { jsv::arr(vec![]) };
	let mut footed: Vec<JsVal> = Vec::new();
	let cell = RefCell::new(fns);
	let has_lift = cell.borrow().has("lift");
	let has_lower = cell.borrow().has("lower");
	// ctx.lift and `lower = ctx.lower && (f => (f < F ? ctx.lower(f) : 0))` as the callbacks the modules take
	let lift_call = |args: &[JsVal]| cell.borrow_mut().maybe("lift", args);
	let lower_call = |args: &[JsVal]| if jsv::num(&args.first().cloned().unwrap_or(JsVal::Undef)) < ff { cell.borrow_mut().maybe("lower", args) } else { jsv::n(0.0) };
	let mut i = 0;
	while i < list.len() {
		let a = list[i].clone();
		let o = a.get("o").clone();
		let af = jsv::num(a.get("f"));
		let n_frames = end(&list, i) - af;
		let on_id = o.get("on").clone();
		let prop = if on_id.is_nullish() && !jsv::is_str(&on_id) { props_js.get("undefined").clone() } else { props_js.get(&jsv::text(&on_id)).clone() };
		let first = out.len();
		let moved = has_carrier && !jsv::same(&on(Some(&a)), &frame);
		let last_b = st.get("lastB").clone();
		let all_up = !last_b.is_nullish() && jsv::items(last_b.get("feet")).iter().all(|ft| !jsv::truthy(ft.get("planted")));
		let verb = a.get("verb").str().unwrap_or("").to_string();
		let on_feet = !jsv::truthy(st.get("seat")) && !jsv::truthy(st.get("knelt")) && !all_up && crate::m::step_up::FOOTED.contains(&verb.as_str());
		let i0 = i;
		let level = if has_terrain && (!on_feet || jsv::truthy(prop.get("parts"))) {
			let mut lf = lift_call;
			let mut lift: Option<&mut crate::trace::Callback> = if has_lift { Some(&mut lf) } else { None };
			crate::m::step_up::level_now_with(&jsv::arr(out.clone()), &jsv::arr(footed.clone()), terrain_cb.as_mut().unwrap(), &mut lift, &skip)?
		} else {
			0.0
		};
		let below = if level != 0.0 && !level.is_nan() { Some(level) } else { None };
		if !on_id.is_nullish() && !jsv::truthy(&prop) {
			return jsv::refuse(format!("engine-simple: {cid} {verb} at frame {}: no prop \"{}\" in the scene", jsv::text(a.get("f")), jsv::text(&on_id)));
		}
		if moved {
			let to = on(Some(&a));
			let r = {
				let mut f = cell.borrow_mut();
				crate::m::carry::carry_state(&st, &mut f, "carrier.", &frame, &to, af, &rest)?
			};
			st = r.get("st").clone();
			rest = r.get("rest").clone();
			frame = to;
		}
		if jsv::truthy(st.get("owed")) && verb != "idle" && !POSTURE.contains(&verb.as_str()) {
			st = crate::m::legs::settled(&gait_of(&st))?;
		}
		let mut r: JsVal;
		if moving(Some(&a)) {
			let mut segs = vec![seg(&a, n_frames)];
			while moving(list.get(i + 1)) && jsv::same(&on(list.get(i + 1)), &frame) && !special(&list[i]) && !special(&list[i + 1]) {
				i += 1;
				segs.push(seg(&list[i], end(&list, i) - jsv::num(list[i].get("f"))));
			}
			let onward = list.get(i + 1).is_some_and(|x| x.get("verb").str().is_some_and(|v| ONWARD.contains(&v))) && !stops(&list[i]);
			let lastseg = segs.last_mut().unwrap();
			jsv::set(lastseg, "onward", JsVal::Bool(onward));
			let to = lastseg.get("to").clone();
			r = crate::m::gait::locomote(&gait_of(&st), &jsv::arr(segs))?;
			let told = r.get("told");
			if jsv::truthy(told) {
				let e = jsv::merge(&jsv::obj(vec![("f", a.get("f").clone()), ("verb", a.get("verb").clone()), ("to", to)]), told);
				cell.borrow_mut().maybe("walked", &[e]);
			}
		} else if verb == "launch" {
			let lo = flights.last().map(|f| f.get("f1").clone()).filter(|x| !x.is_nullish()).map(|x| jsv::num(&x)).unwrap_or(0.0);
			let from = if i > 0 { props_js.get(&jsv::text(list[i - 1].get("o").get("on"))).clone() } else { JsVal::Undef };
			let up = if jsv::truthy(from.get("parts")) && from != prop { top_on(&from, st.get("p"))? } else { 0.0 };
			let hd = o.get("heading");
			let lo_o = jsv::spread(&o, vec![("heading", if hd.is_nullish() { JsVal::Null } else { jsv::n(rad(jsv::num(hd))) })]);
			let leave = |st: &JsVal, more: f64| -> Res<JsVal> {
				let before = if moved { jsv::at(&crate::m::gait::hold(&gait_of(st), 1.0)?, 0) } else { JsVal::Null };
				let opts = jsv::obj(vec![
					("out", jsv::arr(out.clone())),
					("before", before),
					("s", jsv::n(c.scale.unwrap_or(1.0))),
					("f0", a.get("f").clone()),
					("lo", jsv::n(lo)),
					("was", flights.last().cloned().unwrap_or(JsVal::Undef)),
					("up", jsv::n(up + more)),
					("wait", jsv::n(if af == lo { 1.0 } else { 0.0 })),
				]);
				let (mut lf, mut wf) = (lift_call, lower_call);
				let mut lift: Option<&mut crate::trace::Callback> = if has_lift { Some(&mut lf) } else { None };
				let mut lower: Option<&mut crate::trace::Callback> = if has_lower { Some(&mut wf) } else { None };
				crate::m::air::launch_with(&gait_of(st).to_js(), n_frames, &lo_o, &crate::m::air::LaunchAt::from_js(&opts), &mut lift, &mut lower)
			};
			r = leave(&st, 0.0)?;
			let drop = if has_terrain {
				let p = jsv::f64s(r.get("st").get("p"));
				level - crate::m::step_up::level_at(terrain_cb.as_mut().unwrap(), &p, level, &jsv::at(&skip, af as usize))?
			} else {
				0.0
			};
			if drop != 0.0 && !drop.is_nan() {
				r = leave(&st, drop)?;
			}
			if jsv::truthy(r.get("flight")) {
				flights.push(r.get("flight").clone());
			}
		} else if verb == "turn" {
			r = crate::m::gait::shuffle(&gait_of(&st), n_frames, &jsv::obj(vec![("yaw", jsv::n(rad(jsv::num(o.get("heading")))))]))?;
		} else if POSTURE.contains(&verb.as_str()) {
			let over = o.get("over");
			if !over.is_nullish() && !(jsv::finite(over) && jsv::num(over) >= 0.0) {
				return jsv::refuse(format!("engine-simple: {cid} {verb} at frame {}: over wants a number of frames >= 0, got {}", jsv::text(a.get("f")), jsv::stringify(over)));
			}
			leg_words(&cid, &a)?;
			let t_ = if over.is_nullish() { n_frames } else { min(n_frames, round(jsv::num(over))) };
			let n0 = if over.is_nullish() { n_frames } else { max(1.0, t_) };
			let once = !over.is_nullish() && t_ == 0.0;
			let rise = verb == "stand" && jsv::truthy(st.get("knelt"));
			let feet = o.get("feet");
			let named = if jsv::truthy(feet) { ["L", "R"].iter().filter(|k| jsv::truthy(feet.get(k))).count() as f64 } else { 0.0 };
			let n = max_of(&[1.0, n0 - named * crate::m::legs::STEP, min(n0, 12.0)]);
			let mut first_t = crate::m::legs::leg_timing(&o, &gait_of(&st), n)?;
			if rise && o.get("lead").is_nullish() {
				let l = 1.0 - jsv::num(st.get("knelt").get("lead"));
				jsv::set(&mut first_t, "lead", jsv::n(l));
			}
			let mut pre;
			let mut legs = first_t.clone();
			let notes = RefCell::new(Vec::new());
			let mut k = 1.0;
			let mut tries = 0;
			loop {
				notes.borrow_mut().clear();
				pre = if named != 0.0 && !rise { crate::m::legs::step_feet(&gait_of(&st), feet, jsv::num(first_t.get("lead")), k)? } else { JsVal::Null };
				if jsv::truthy(&pre) {
					legs = crate::m::legs::leg_timing(&o, &gait_of(pre.get("st")), n)?;
				}
				let from = if jsv::truthy(&pre) { pre.get("st").clone() } else { st.clone() };
				let pc = Pctx { fns: &cell, level: below, notes: Some(&notes) };
				r = posture(&cid, heading, &a, &from, n, &prop, &pc, &legs)?;
				let lb = r.get("st").get("lastB");
				if !jsv::truthy(&pre) || !jsv::truthy(lb) || crate::m::legs::beyond(&Body::from_js(lb))? <= 0.0 || tries >= 12 {
					break;
				}
				k *= 0.85;
				tries += 1;
			}
			for e in notes.borrow().iter() {
				cell.borrow_mut().maybe("note", &[e.clone()]);
			}
			let post = if named != 0.0 && rise { crate::m::legs::step_feet(&gait_of(r.get("st")), feet, jsv::num(legs.get("lead")), 1.0)? } else { JsVal::Null };
			let mut all: Vec<JsVal> = Vec::new();
			if !once {
				all.extend(jsv::items(pre.get("frames")));
				all.extend(jsv::items(r.get("frames")));
				all.extend(jsv::items(post.get("frames")));
			}
			let e_ = min(all.len() as f64, if named != 0.0 { n_frames } else { t_ });
			if jsv::truthy(&post) {
				jsv::set(&mut r, "st", post.get("st").clone());
			}
			let mut frames = if all.len() as f64 > n_frames { squeezed(&all, n_frames) } else { all.iter().take(if e_ > 0.0 { e_ as usize } else { 0 }).cloned().collect() };
			frames.extend(jsv::items(&crate::m::gait::hold(&gait_of(r.get("st")), n_frames - e_)?));
			jsv::set(&mut r, "frames", jsv::arr(frames));
			if ctx_has(&cell, "legs") {
				let mut e = vec![("f", a.get("f").clone()), ("f1", jsv::n(af + e_)), ("verb", a.get("verb").clone()), ("lead", legs.get("lead").clone()), ("lag", jsv::n(round(jsv::num(legs.get("D")) * n)))];
				if named != 0.0 {
					let src = if jsv::truthy(&pre) { pre.clone() } else { post.clone() };
					e.extend(spots(src.get("asked"), r.get("st"), &frame));
				} else {
					e.push(("feet", JsVal::Null));
				}
				e.push(("cut", JsVal::Bool(all.len() as f64 > n_frames)));
				cell.borrow_mut().maybe("legs", &[jsv::obj(e)]);
			}
		} else {
			leg_words(&cid, &a)?;
			let feet = o.get("feet");
			let pre = if jsv::truthy(feet) {
				let lead = crate::m::legs::leg_timing(&o, &gait_of(&st), n_frames)?;
				crate::m::legs::step_feet(&gait_of(&st), feet, jsv::num(lead.get("lead")), 1.0)?
			} else {
				JsVal::Null
			};
			let pre_frames = jsv::items(pre.get("frames"));
			let steps: Vec<JsVal> = if !jsv::truthy(&pre) { vec![] } else if pre_frames.len() as f64 > n_frames { squeezed(&pre_frames, n_frames) } else { pre_frames.clone() };
			if jsv::truthy(&pre) {
				st = pre.get("st").clone();
				if ctx_has(&cell, "legs") {
					let mut e = vec![("f", a.get("f").clone()), ("f1", jsv::n(af + steps.len() as f64)), ("verb", a.get("verb").clone())];
					e.extend(spots(pre.get("asked"), &st, &frame));
					e.push(("cut", JsVal::Bool(pre_frames.len() as f64 > n_frames)));
					cell.borrow_mut().maybe("legs", &[jsv::obj(e)]);
				}
			}
			let ns = steps.len() as f64;
			let mut frames = steps.clone();
			frames.extend(jsv::items(&crate::m::gait::hold(&gait_of(&st), n_frames - ns)?));
			for (k, b) in frames.iter_mut().enumerate() {
				let k = k as f64;
				if k >= ns {
					let lean = jsv::num(b.get("lean")) + 0.012 * sin(2.0 * PI * (k - ns) / 84.0) * smooth_edge(k - ns, n_frames - ns);
					jsv::set(b, "lean", jsv::n(lean));
				}
			}
			r = jsv::obj(vec![("frames", jsv::arr(frames)), ("st", st.clone())]);
		}
		out.extend(jsv::items(r.get("frames")));
		st = r.get("st").clone();
		let verb_i = |j: usize| list[j].get("verb").str().unwrap_or("").to_string();
		if has_terrain && !(jsv::truthy(prop.get("parts")) && !(level != 0.0 && !level.is_nan())) {
			let mut j = i0;
			for f in first..out.len() {
				while j < i && f as f64 >= first as f64 + end(&list, j) - af {
					j += 1;
				}
				while footed.len() <= f {
					footed.push(JsVal::Null);
				}
				footed[f] = jsv::n(if verb == "launch" { 4.0 } else if !on_feet { 3.0 } else if verb_i(j) == "run" { 2.0 } else { 1.0 });
			}
		}
		if jsv::truthy(prop.get("parts")) && verb != "lie" {
			for f in first..out.len() {
				while stands.len() <= f {
					stands.push(JsVal::Null);
				}
				stands[f] = jsv::obj(vec![("prop", prop.clone()), ("seated", JsVal::Bool(verb == "sit" || jsv::truthy(st.get("seat"))))]);
			}
		}
		if has_carrier {
			for b in out.iter_mut().skip(first) {
				jsv::set(b, "on", frame.clone());
				jsv::set(b, "rest", rest.clone());
			}
		}
		i += 1;
	}
	let mut out_js = jsv::arr(out);
	let drawn = if !stands.is_empty() { crate::m::parts::stand_on_parts(&mut out_js, &jsv::arr(stands))? } else { JsVal::Null };
	let raised = {
		let mut lf = lift_call;
		let mut lift: Option<&mut crate::trace::Callback> = if has_lift { Some(&mut lf) } else { None };
		let terrain: Option<&mut crate::trace::Callback> = terrain_cb.as_mut().map(|t| &mut **t as &mut crate::trace::Callback);
		crate::m::step_up::stand_on_tops_with(&mut out_js, &jsv::arr(footed.clone()), terrain, &mut lift, &skip, &drawn)?
	};
	for e in jsv::items(&raised) {
		cell.borrow_mut().maybe("raised", &[e]);
	}
	let mut out = jsv::items(&out_js);
	let n_out = out.len();
	let air: Vec<bool> = (0..n_out).map(|f| flights.iter().any(|fl| f as f64 >= jsv::num(fl.get("f0")) && (f as f64) < jsv::num(fl.get("f1")))).collect();
	let beside = |f: usize, k: i64| -> usize { if k < 0 || k as f64 >= ff || air.get(k as usize).copied().unwrap_or(false) { f } else { k as usize } };
	let blur = |out: &mut Vec<JsVal>, get: &dyn Fn(&JsVal) -> JsVal, set: &dyn Fn(&mut JsVal, f64)| {
		for _ in 0..3 {
			let v: Vec<f64> = out.iter().map(|b| jsv::num(&get(b))).collect();
			let at = |k: usize| v.get(k).copied().unwrap_or(f64::NAN);
			for f in 0..out.len() {
				let x = 0.25 * at(beside(f, f as i64 - 1)) + 0.5 * at(f) + 0.25 * at(beside(f, f as i64 + 1));
				set(&mut out[f], x);
			}
		}
	};
	blur(&mut out, &|b| jsv::at(b.get("p"), 1), &|b, x| jsv::set_at(jsv::field(b, "p"), 1, jsv::n(x)));
	blur(&mut out, &|b| b.get("lean").clone(), &|b, x| jsv::set(b, "lean", jsv::n(x)));
	let mut world = if has_carrier {
		let mut f = cell.borrow_mut();
		jsv::items(&crate::m::carry::carried_frames(&jsv::arr(out), &mut f, "carrier.")?)
	} else {
		out
	};
	if flights.is_empty() {
		return Ok(jsv::arr(world));
	}
	let has_lift = ctx_has(&cell, "lift");
	let shift: Vec<JsVal> = (0..world.len()).map(|f| if has_lift { cell.borrow_mut().maybe("lift", &[jsv::n(f as f64)]) } else { JsVal::Undef }).collect();
	let mut held = shift.clone();
	for (k, fl) in flights.iter().enumerate() {
		let f1 = jsv::num(fl.get("f1"));
		let stop = flights.get(k + 1).map(|x| x.get("f0").clone()).filter(|x| !x.is_nullish()).map(|x| jsv::num(&x)).unwrap_or(ff);
		let mut f = f1;
		while f < stop {
			let v = if has_lift { cell.borrow_mut().maybe("lift", &[jsv::n(f), jsv::n(f1)]) } else { JsVal::Undef };
			if f >= 0.0 {
				let fu = f as usize;
				while held.len() <= fu {
					held.push(JsVal::Undef);
				}
				held[fu] = v;
			}
			f += 1.0;
		}
	}
	let lifted = |world: &mut Vec<JsVal>, by: &Vec<JsVal>, sign: f64| -> Res<()> {
		for f in 0..world.len() {
			let d = by.get(f).cloned().unwrap_or(JsVal::Undef);
			if jsv::items(&d).iter().any(jsv::truthy) {
				world[f] = crate::m::air::raised(&Body::from_js(&world[f]), jsv::vec3(&d), sign)?;
			}
		}
		Ok(())
	};
	lifted(&mut world, &held, 1.0)?;
	let mut world_js = jsv::arr(world);
	{
		let mut wf = lower_call;
		let mut lower: Option<&mut crate::trace::Callback> = if has_lower { Some(&mut wf) } else { None };
		crate::m::air::fly(&mut world_js, &mut jsv::arr(flights.clone()), c.scale.unwrap_or(1.0), &mut lower)?;
	}
	let mut world = jsv::items(&world_js);
	lifted(&mut world, &shift, -1.0)?;
	Ok(jsv::arr(world))
}
fn ctx_has(cell: &RefCell<&mut Fns>, name: &str) -> bool {
	cell.borrow().has(name)
}

/// `buildUpper(id, acts, props, s = 1)` with no lines in the scene.
pub fn build_upper(id: &String, acts: &JsVal, props: &Obj<Prop>, s: f64) -> Res<JsVal> {
	build_upper_with(id, acts, props, &JsVal::map(vec![]), s)
}

/// `buildUpper(id, acts, props, s = 1)`: the upper layer's keys and the prop events of a character's actions. lines: the
/// scene's lines (props[LINES] in the JS: a Map id -> line).
pub fn build_upper_with(id: &String, acts: &JsVal, props: &Obj<Prop>, lines: &JsVal, s: f64) -> Res<JsVal> {
	const FIELDS: [&str; 14] = ["L", "R", "footL", "footR", "elbowL", "elbowR", "lean", "twist", "hipTurn", "bow", "hip", "look", "aim", "tilt"];
	let mut keys = jsv::obj(FIELDS.iter().map(|f| (*f, jsv::arr(vec![]))).collect());
	let mut events = jsv::arr(vec![]);
	let mut line_events = jsv::arr(vec![]);
	let push = |keys: &mut JsVal, field: &str, v: JsVal| jsv::push(jsv::field(keys, field), v);
	for (n, a) in jsv::items(acts).iter().enumerate() {
		let (f, verb) = (jsv::at(a, 0), jsv::at(a, 1));
		let o = match jsv::at(a, 2) {
			JsVal::Undef => JsVal::object(vec![]),
			x => x,
		};
		if body_verb(&verb) {
			continue;
		}
		if o.is_nullish() {
			return jsv::fail("Cannot read properties of null");
		}
		let vb = verb.str().unwrap_or("");
		let at_undef = jsv::get(&o, "at") == JsVal::Undef;
		let over = if o.get("over").is_nullish() { jsv::n(if vb == "hold" && at_undef { 0.0 } else { 12.0 }) } else { o.get("over").clone() };
		let ease = if o.get("ease").is_nullish() { jsv::s("inout") } else { o.get("ease").clone() };
		let mut k = jsv::obj(vec![("f", f.clone()), ("over", over), ("ease", ease), ("fast", o.get("fast").clone())]);
		if !o.get("ease").is_nullish() {
			jsv::set(&mut k, "eased", JsVal::Bool(true));
		}
		let line = match lines {
			JsVal::Map(items) => items.iter().find(|(x, _)| jsv::same(x, o.get("prop"))).map(|(_, l)| l.clone()),
			_ => None,
		};
		let line = line.filter(jsv::truthy);
		if let Some(l) = &line {
			if vb == "hold" || vb == "release" {
				crate::m::line::line_hold(id, &vb.to_string(), &o, &Key::from_js(&k), &mut keys, &mut line_events, &Line::from_js(l))?;
				continue;
			}
			return jsv::refuse(format!("engine-simple: {id} {} at frame {}: {} is a line; a hand takes it with hold and lets go with release", jsv::text(&verb), jsv::text(&f), jsv::text(o.get("prop"))));
		}
		let fnum = jsv::num(&f);
		match vb {
			"carry" => {
				let p = props.get(&jsv::text(o.get("prop"))).cloned().unwrap_or_default();
				let half = crate::m::prop_frame::across(&p)? / 2.0 + crate::m::prop_frame::PAD * s;
				let at = &jsv::get(&o, "at");
				let side = |sg: f64| if jsv::truthy(at) { let v = jsv::vec3(at); jsv::v3([v[0] + sg * half, v[1], v[2]]) } else { jsv::s("keep") };
				push(&mut keys, "L", jsv::spread(&k, vec![("pair", JsVal::Bool(true)), ("to", side(1.0))]));
				push(&mut keys, "R", jsv::spread(&k, vec![("pair", JsVal::Bool(true)), ("to", side(-1.0))]));
				jsv::push(&mut events, jsv::obj(vec![("f", f.clone()), ("prop", o.get("prop").clone()), ("holder", jsv::s(id)), ("slide", JsVal::Bool(jsv::truthy(o.get("slide"))))]));
			}
			"hold" => hold_keys(id, &f, &k, &o, &mut keys, &mut events)?,
			"release" => {
				let lets = match o.get("hand").str() {
					Some("L") => jsv::n(0.0),
					Some("R") => jsv::n(1.0),
					_ => JsVal::Undef,
				};
				jsv::push(&mut events, jsv::obj(vec![("f", f.clone()), ("prop", o.get("prop").clone()), ("holder", JsVal::Null), ("roll", o.get("roll").clone()), ("lets", lets)]));
			}
			"place" => {
				let e = fnum + jsv::num(k.get("over"));
				for side in ["L", "R"] {
					push(&mut keys, side, jsv::spread(&k, vec![("pair", JsVal::Bool(true)), ("to", jsv::obj(vec![("at", jsv::get(&o, "at")), ("prop", o.get("prop").clone()), ("placing", JsVal::Bool(true)), ("end", jsv::n(e))]))]));
				}
				jsv::push(&mut events, jsv::obj(vec![("f", jsv::n(e)), ("prop", o.get("prop").clone()), ("holder", JsVal::Null), ("at", jsv::get(&o, "at"))]));
			}
			"pose" => {
				jsv::set(&mut k, "act", jsv::n(n as f64));
				let hands = o.get("hands");
				let l = if o.get("L").is_nullish() { hands.clone() } else { o.get("L").clone() };
				let r = if !o.get("R").is_nullish() {
					o.get("R").clone()
				} else if jsv::is_arr(hands) {
					jsv::arr(vec![jsv::n(-jsv::num(&jsv::at(hands, 0))), jsv::at(hands, 1), jsv::at(hands, 2)])
				} else {
					hands.clone()
				};
				if l != JsVal::Undef {
					push(&mut keys, "L", jsv::spread(&k, vec![("to", l), ("shake", o.get("shake").clone())]));
				}
				if r != JsVal::Undef {
					push(&mut keys, "R", jsv::spread(&k, vec![("to", r), ("shake", o.get("shake").clone())]));
				}
				for side in ["footL", "footR"] {
					let tv = o.get(side);
					if *tv == JsVal::Undef {
						continue;
					}
					if tv.is_nullish() {
						return jsv::fail("Cannot read properties of null (reading 'joint')");
					}
					let pitch = || jsv::n(rad(if tv.get("pitch").is_nullish() { 0.0 } else { jsv::num(tv.get("pitch")) }));
					let to = if tv.str() == Some("plant") {
						tv.clone()
					} else if jsv::truthy(tv.get("joint")) {
						jsv::obj(vec![("place", jsv::obj(vec![("joint", tv.get("joint").clone()), ("at", tv.get("at").clone()), ("of", tv.get("of").clone())])), ("pitch", pitch())])
					} else if !tv.get("on").is_nullish() {
						jsv::obj(vec![("place", jsv::obj(vec![("on", tv.get("on").clone()), ("at", tv.get("at").clone())])), ("pitch", pitch())])
					} else {
						jsv::obj(vec![("at", if jsv::is_arr(tv) { tv.clone() } else { jsv::get(tv, "at") }), ("world", tv.get("world").clone()), ("pitch", pitch())])
					};
					push(&mut keys, side, jsv::spread(&k, vec![("to", to)]));
				}
				for side in ["elbowL", "elbowR"] {
					if *o.get(side) != JsVal::Undef {
						push(&mut keys, side, jsv::spread(&k, vec![("to", o.get(side).clone())]));
					}
				}
				for w in ["lean", "twist", "hipTurn", "bow"] {
					if *o.get(w) != JsVal::Undef {
						push(&mut keys, w, jsv::spread(&k, vec![("to", jsv::n(rad(jsv::num(o.get(w)))))]));
					}
				}
				for w in ["aim", "hip"] {
					if *o.get(w) != JsVal::Undef {
						push(&mut keys, w, jsv::spread(&k, vec![("to", o.get(w).clone())]));
					}
				}
				let shift = &jsv::get(&o, "shift");
				let about = o.get("about");
				let spread_list = |v: &JsVal| -> Res<Vec<JsVal>> {
					match v {
						JsVal::Arr(_) | JsVal::Typed(..) => Ok(jsv::items(v)),
						JsVal::Str(t) => Ok(t.chars().map(|ch| jsv::s(&ch.to_string())).collect()),
						JsVal::Fn(..) | JsVal::Obj(_) | JsVal::Num(_) | JsVal::Bool(_) | JsVal::Null | JsVal::Undef | JsVal::Map(_) | JsVal::Set(_) | JsVal::Sym(_) => jsv::fail("o.shift is not iterable"),
					}
				};
				if *o.get("tilt") != JsVal::Undef {
					let tl = o.get("tilt");
					// o.tilt[0] of a null tilt throws in the JS
					if *tl == JsVal::Null {
						return jsv::fail("Cannot read properties of null (reading '0')");
					}
					let ang = |i: usize| { let v = jsv::get(tl, &i.to_string()); jsv::n(rad(if v.is_nullish() { 0.0 } else { jsv::num(&v) })) };
					let mut to = vec![ang(0), ang(1)];
					to.extend(if shift.is_nullish() { vec![jsv::n(0.0), jsv::n(0.0), jsv::n(0.0)] } else { spread_list(shift)? });
					push(&mut keys, "tilt", jsv::spread(&k, vec![("to", jsv::arr(to)), ("about", if about.is_nullish() { jsv::s("hips") } else { about.clone() })]));
				} else if *shift != JsVal::Undef {
					let was = jsv::items(keys.get("tilt")).into_iter().rev().find(|q| jsv::num(q.get("f")) <= fnum);
					let mut to = match &was {
						Some(w) => jsv::items(w.get("to")).into_iter().take(2).collect(),
						None => vec![jsv::n(0.0), jsv::n(0.0)],
					};
					to.extend(spread_list(shift)?);
					let ab = if !about.is_nullish() { about.clone() } else { was.as_ref().map(|w| w.get("about").clone()).filter(|x| !x.is_nullish()).unwrap_or(jsv::s("hips")) };
					push(&mut keys, "tilt", jsv::spread(&k, vec![("to", jsv::arr(to)), ("about", ab)]));
				}
				if *o.get("look") != JsVal::Undef || jsv::truthy(o.get("nod")) {
					let to = if !o.get("look").is_nullish() {
						o.get("look").clone()
					} else {
						let prev = jsv::last(keys.get("look")).get("to").clone();
						if prev.is_nullish() { jsv::s("fwd") } else { prev }
					};
					push(&mut keys, "look", jsv::spread(&k, vec![("to", to), ("nod", o.get("nod").clone())]));
				}
			}
			_ => return jsv::refuse(format!("engine-simple: unknown verb \"{}\"", jsv::text(&verb))),
		}
	}
	for field in jsv::keys(&keys) {
		let list = jsv::field(&mut keys, &field);
		if let JsVal::Arr(items) = list {
			let mut v = items.to_vec();
			v.sort_by(|a, b| {
				let d = jsv::num(a.get("f")) - jsv::num(b.get("f"));
				let auto = |x: &JsVal| if jsv::truthy(x.get("auto")) { 0.0 } else { 1.0 };
				crate::m::prop_keys::order(if d != 0.0 && !d.is_nan() { d } else { auto(a) - auto(b) })
			});
			*list = jsv::arr(v);
		}
	}
	let marks: Vec<f64> = jsv::items(acts).iter().filter(|a| jsv::at(a, 1).str() != Some("pose")).map(|a| jsv::num(&jsv::at(a, 0))).collect();
	let joined = crate::m::flow::join_keys(&mut keys, &marks)?;
	// wait.hands[].list is the hand's key list itself in the JS: as it ends
	if let JsVal::Arr(evs) = &mut events {
		for e in evs.iter_mut() {
			if !jsv::is_plain(e.get("wait")) {
				continue;
			}
			let w = jsv::field(e, "wait");
			if let JsVal::Arr(hs) = jsv::field(w, "hands") {
				for h in hs.iter_mut() {
					let side = if jsv::num(h.get("i")) == 0.0 { "L" } else { "R" };
					jsv::set(h, "list", keys.get(side).clone());
				}
			}
		}
	}
	let mut out = vec![("keys", keys), ("events", events)];
	if jsv::len(&line_events) > 0 {
		out.push(("lineEvents", line_events));
	}
	if jsv::len(&joined) > 0 {
		out.push(("joined", joined));
	}
	Ok(jsv::obj(out))
}

/// A hold: each hand's place on the prop, the take's blend and the keep key that holds the hand there.
fn hold_keys(id: &str, f: &JsVal, k: &JsVal, o: &JsVal, keys: &mut JsVal, events: &mut JsVal) -> Res<()> {
	let hand = o.get("hand");
	let hands: Vec<usize> = if hand.str() == Some("both") { vec![0, 1] } else { vec![if hand.str() == Some("L") { 0 } else { 1 }] };
	let name = ["L", "R"];
	let mut at = [JsVal::Null, JsVal::Null];
	let ov = jsv::num(k.get("over"));
	let wover = { let w = max(0.0, ceil(ov)); if w.is_nan() || w == 0.0 { 0.0 } else { w } };
	let point = |v: &JsVal| jsv::is_arr(v) && jsv::len(v) == 3 && jsv::items(v).iter().all(jsv::finite);
	let oat = &jsv::get(o, "at");
	for &i in &hands {
		at[i] = if *oat == JsVal::Undef { JsVal::Null } else if jsv::is_arr(oat) && hands.len() == 1 { oat.clone() } else if oat.is_nullish() { JsVal::Undef } else { jsv::get(oat, name[i]) };
		if *oat != JsVal::Undef && !point(&at[i]) {
			return jsv::refuse(format!("engine-simple: {id} hold at frame {}: at wants [x, y, z] for one hand or {{L: [x, y, z], R: [x, y, z]}} for the hands named, got {}", jsv::text(f), jsv::stringify(oat)));
		}
	}
	let with = &jsv::get(o, "with");
	let word = |i: usize| if !matches!(with, JsVal::Null) && jsv::is_obj(with) { jsv::get(with, name[i]) } else { with.clone() };
	let meets: Vec<JsVal> = (0..2).map(|i| { let w = word(i); if w.is_nullish() { jsv::s("palm") } else { w } }).collect();
	let points = crate::m::touch::POINTS;
	if hands.iter().any(|&i| !meets[i].str().is_some_and(|m| points.contains(&m))) {
		return jsv::refuse(format!("engine-simple: {id} hold at frame {}: with wants {} for one hand or {{L, R}} of them for the hands named, got {}", jsv::text(f), points.iter().map(|p| format!("\"{p}\"")).collect::<Vec<_>>().join(", "), jsv::stringify(with)));
	}
	let mut wait_hands = Vec::new();
	for &i in &hands {
		let place = jsv::obj(vec![("on", o.get("prop").clone()), ("at", if at[i].is_nullish() { JsVal::Undef } else { at[i].clone() }), ("with", meets[i].clone())]);
		let blend = if wover > 0.0 { jsv::spread(k, vec![("to", place.clone())]) } else { JsVal::Null };
		let keep = jsv::obj(vec![("f", jsv::n(jsv::num(f) + wover)), ("over", jsv::n(0.0)), ("ease", jsv::s("inout")), ("fast", k.get("fast").clone()), ("to", jsv::s("keep")), ("place", place.clone()), ("auto", JsVal::Bool(true)), ("by", f.clone()), ("prop", o.get("prop").clone())]);
		let list = jsv::field(keys, name[i]);
		if jsv::truthy(&blend) {
			jsv::push(list, blend.clone());
		}
		jsv::push(list, keep.clone());
		wait_hands.push(jsv::obj(vec![("i", jsv::n(i as f64)), ("place", place), ("list", JsVal::Null), ("blend", blend), ("keep", keep)]));
	}
	let wait = jsv::obj(vec![("over", jsv::n(wover)), ("hands", jsv::arr(wait_hands))]);
	let mut e = vec![("f", f.clone()), ("prop", o.get("prop").clone()), ("holder", jsv::s(id)), ("key", f.clone()), ("wait", wait), ("point", jsv::arr(meets))];
	if *oat == JsVal::Undef && hands.len() == 1 {
		e.push(("hand", jsv::n(hands[0] as f64)));
	} else {
		e.push(("hands", jsv::arr(hands.iter().map(|h| jsv::n(*h as f64)).collect())));
		e.push(("at", jsv::arr(at.to_vec())));
		e.push(("share", JsVal::Bool(true)));
	}
	jsv::push(events, jsv::obj(e));
	Ok(())
}

/// `expandRepeats(spec, frames)`: the spec with its repeat actions written out -> { spec, added, dropped }.
pub fn expand_repeats(spec: &Spec, frames: f64) -> Res<JsVal> {
	expand_repeats_js(&spec.to_js(), frames)
}

/// expandRepeats on the spec as a JS value.
pub fn expand_repeats_js(spec: &JsVal, frames: f64) -> Res<JsVal> {
	let mut out = JsVal::object(vec![]);
	let (mut added, mut dropped) = (0.0, 0.0);
	let is_repeat = |a: &JsVal| jsv::at(a, 1).str() == Some("repeat");
	for (id, acts) in jsv::entries(spec) {
		if !jsv::is_arr(&acts) || !jsv::items(&acts).iter().any(|a| is_repeat(a)) {
			jsv::set(&mut out, &id, acts);
			continue;
		}
		let all = jsv::items(&acts);
		if all.iter().any(|a| a.is_nullish()) {
			return jsv::fail("Cannot read properties of null (reading '1')");
		}
		let plain: Vec<JsVal> = all.iter().filter(|a| !is_repeat(a)).cloned().collect();
		let mut list = plain.clone();
		for r in all.iter().filter(|a| is_repeat(a)) {
			let f = jsv::num(&jsv::at(r, 0));
			let o = match jsv::at(r, 2) {
				JsVal::Undef => JsVal::object(vec![]),
				x => x,
			};
			if o.is_nullish() {
				return jsv::fail("Cannot read properties of null (reading 'len')");
			}
			let (l, times) = (o.get("len"), o.get("times"));
			if !jsv::integer(l) || jsv::num(l) < 1.0 || !jsv::integer(times) || jsv::num(times) < 1.0 {
				return jsv::refuse(format!("engine-simple: repeat wants {{ len: frames, times: count }}, got {}", jsv::stringify(&o)));
			}
			let (l, times) = (jsv::num(l), jsv::num(times));
			let span: Vec<&JsVal> = plain.iter().filter(|a| { let a0 = jsv::num(&jsv::at(a, 0)); a0 >= f && a0 < f + l }).collect();
			let mut k = 1.0;
			while k < times {
				for a in &span {
					let a0 = jsv::num(&jsv::at(a, 0));
					if a0 + k * l < frames {
						let mut copy = vec![jsv::n(a0 + k * l)];
						copy.extend(jsv::items(a).into_iter().skip(1));
						list.push(jsv::arr(copy));
						added += 1.0;
					} else {
						dropped += 1.0;
					}
				}
				k += 1.0;
			}
		}
		jsv::set(&mut out, &id, jsv::arr(list));
	}
	Ok(jsv::obj(vec![("spec", out), ("added", jsv::n(added)), ("dropped", jsv::n(dropped))]))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("bodyCarriers", |call: &mut Call| {
	let spec: Spec = call.arg(0);
	let def: Def = call.arg(1);
	let result_ = body_carriers(&spec, &def);
	call.done(result_)
	}),
	("buildBody", |call: &mut Call| {
	let c: Char = call.arg(0);
	let acts: JsVal = call.arg(1);
	let f: f64 = call.arg(2);
	let ctx: JsVal = call.arg(3);
	let mut fns = jsv::Fns::recorded(call, &ctx, "");
	let result_ = build_body_with(&c, &acts, f, &ctx, &mut fns);
	call.done(result_)
	}),
	("buildUpper", |call: &mut Call| {
	let id: String = call.arg(0);
	let acts: JsVal = call.arg(1);
	let raw = call.args.get(2).cloned().unwrap_or_default();
	let props: Obj<Prop> = match &raw {
		JsVal::Obj(f) => Obj(f.iter().filter(|(k, _)| !k.starts_with("@@")).map(|(k, v)| (k.clone(), Prop::from_js(v))).collect()),
		_ => Obj::new(),
	};
	let lines = raw.get("@@lines").clone();
	let s: f64 = if call.args.get(3).is_none_or(|v| *v == JsVal::Undef) { 1.0 } else { call.arg(3) };
	let result_ = build_upper_with(&id, &acts, &props, &lines, s);
	call.done(result_)
	}),
	("expandRepeats", |call: &mut Call| {
	let spec = call.args.first().cloned().unwrap_or_default();
	let frames: f64 = call.arg(1);
	let result_ = expand_repeats_js(&spec, frames);
	call.done(result_)
	}),
	]
}

/// The motion-spec modules on inputs of their own against the JS engine's answers to them (a JSONL file of { fn, args,
/// out | threw, after? }, made by running the JS modules): run with CC_MOTION_SPEC_CASES=<file>; without it the test
/// has nothing to read and passes.
#[cfg(test)]
mod own_cases {
	use super::jsv::{self, Fns};
	use crate::js::{self, FromJs, JsVal, ToJs};
	use crate::m;
	use crate::state::*;
	use crate::types::*;

	fn arg(a: &[JsVal], i: usize) -> JsVal {
		a.get(i).cloned().unwrap_or(JsVal::Undef)
	}
	fn opt_num(v: &JsVal, d: f64) -> f64 {
		if *v == JsVal::Undef {
			d
		} else {
			jsv::num(v)
		}
	}

	/// The port on one case: its result, and the arguments as it left them where the JS changes them.
	fn run(f: &str, a: &[JsVal], line: &JsVal) -> Option<(Res<JsVal>, Vec<(usize, JsVal)>)> {
		let mut changed = Vec::new();
		let r: Res<JsVal> = match f {
			"floor-place.resolveFloor" => m::floor_place::resolve_floor_js(&arg(a, 0), &Def::from_js(&arg(a, 1))),
			"parts.resolveParts" => m::parts::resolve_parts_js(&arg(a, 0), &Def::from_js(&arg(a, 1))),
			"spec-layers.expandRepeats" => super::expand_repeats_js(&arg(a, 0), jsv::num(&arg(a, 1))),
			"spec-layers.bodyCarriers" => super::body_carriers(&Spec::from_js(&arg(a, 0)), &Def::from_js(&arg(a, 1))),
			"spec-layers.buildUpper" => super::build_upper_with(&jsv::text(&arg(a, 0)), &arg(a, 1), &FromJs::from_js(&arg(a, 2)), &JsVal::map(vec![]), opt_num(&arg(a, 3), 1.0)),
			"spec-layers.legWords" => super::leg_words(&jsv::text(&arg(a, 0)), &arg(a, 1)).map(|_| JsVal::Null),
			"prop-keys.eased" => {
				let k = PropKey::from_js(&arg(a, 0));
				m::prop_keys::eased(&k, jsv::num(&arg(a, 1)), k.f.unwrap_or(f64::NAN)).map(jsv::n)
			}
			"prop-keys.propKeys" => m::prop_keys::prop_keys(&arg(a, 0)),
			"prop-keys.shownAt" => m::prop_keys::shown_at(&Prop::from_js(&arg(a, 0)), jsv::num(&arg(a, 1))).map(jsv::n),
			"prop-keys.keyPose" => {
				let (mut p, mut k) = (Prop::from_js(&arg(a, 0)), PropKey::from_js(&arg(a, 1)));
				let r = m::prop_keys::key_pose(&mut p, &mut k, jsv::num(&arg(a, 2)));
				changed.push((0, p.to_js()));
				changed.push((1, k.to_js()));
				r
			}
			"touch.distTo" => m::touch::dist_to(&arg(a, 0), jsv::vec3(&arg(a, 1))).map(jsv::n),
			"touch.nearestOn" => m::touch::nearest_on(&arg(a, 0), jsv::vec3(&arg(a, 1))).map(jsv::v3),
			"touch.inwardAt" => m::touch::inward_at(&arg(a, 0), jsv::vec3(&arg(a, 1))).map(jsv::v3),
			"touch.towardOn" => m::touch::toward_on(&arg(a, 0), jsv::vec3(&arg(a, 1)), jsv::vec3(&arg(a, 2))).map(jsv::v3),
			"touch.touchNow" => m::touch::touch_now(&arg(a, 0), &arg(a, 1), jsv::vec3(&arg(a, 2))),
			"touch.pointOf" => m::touch::point_of(jsv::num(&arg(a, 0)), &arg(a, 1).str().unwrap_or("").to_string()),
			"touch.meetPoint" => {
				let kind = if arg(a, 2) == JsVal::Undef { "wrist".to_string() } else { jsv::text(&arg(a, 2)) };
				m::touch::meet_point(&Pose::from_js(&arg(a, 0)), jsv::num(&arg(a, 1)), &kind, opt_num(&arg(a, 3), 1.0)).map(jsv::v3)
			}
			"touch.propShapes" => m::touch::prop_shapes(&Prop::from_js(&arg(a, 0)), jsv::num(&arg(a, 1)), jsv::truthy(&arg(a, 2))),
			"touch.partShape" => m::touch::part_shape_js(&arg(a, 0), jsv::num(&arg(a, 1)), &arg(a, 2), jsv::num(&arg(a, 3)), jsv::num(&arg(a, 4))),
			"flow.flowAdd" => m::flow::flow_add_js(&arg(a, 0), &arg(a, 1), jsv::num(&arg(a, 2)), jsv::num(&arg(a, 3)), opt_num(&arg(a, 4), 0.0)),
			"flow.joinKeys" => {
				let mut keys = arg(a, 0);
				let r = m::flow::join_keys(&mut keys, &FromJs::from_js(&arg(a, 1)));
				changed.push((0, keys));
				r
			}
			"flow.startScalar" => {
				let mut list = arg(a, 0);
				let r = m::flow::start_scalar_js(&mut list, jsv::num(&arg(a, 1)) as usize, jsv::num(&arg(a, 2)), &arg(a, 3), &arg(a, 4), &arg(a, 5), opt_num(&arg(a, 6), 1.0)).map(|_| JsVal::Null);
				changed.push((0, list));
				r
			}
			"held-swing.travelSpans" => m::held_swing::travel_spans(&arg(a, 0), jsv::num(&arg(a, 1))),
			"parts.spanAt" => m::parts::span_at(&arg(a, 0), jsv::num(&arg(a, 1)), jsv::num(&arg(a, 2))).map(|x| x.to_js()),
			"parts.topUnder" => m::parts::top_under(&arg(a, 0), jsv::num(&arg(a, 1)), jsv::num(&arg(a, 2)), &arg(a, 3)).map(|x| x.to_js()),
			"parts.partOf" => m::parts::part_of_js(&arg(a, 0), &arg(a, 1), &arg(a, 2), &jsv::text(&arg(a, 3))),
			"parts.partBoxes" => m::parts::part_boxes_js(arg(a, 0).get("parts")),
			"body-parts.bodyPartOf" => m::body_parts::body_part_of_js(&arg(a, 0), &arg(a, 1), &jsv::text(&arg(a, 2)), &jsv::text(&arg(a, 3))),
			"reach.reachEntry" => {
				let more = if arg(a, 4) == JsVal::Undef { JsVal::object(vec![]) } else { arg(a, 4) };
				m::reach::reach_entry_js(&Char::from_js(&arg(a, 0)), jsv::num(&arg(a, 1)), &arg(a, 2), &arg(a, 3), &more)
			}
			"checks.checkClip" => m::checks::check_clip(&arg(a, 0), &Aux::from_js(&arg(a, 1))),
			"line-told.lineLines" => m::line_told::line_lines(&arg(a, 0), &Aux::from_js(&arg(a, 1))).map(|v| v.to_js()),
			"carry.carryState" => {
				let data = line.get("carrier").clone();
				let (places, at) = (data.get("places").clone(), data.get("at").clone());
				let mut fns = Fns::new().with("scene", Box::new(move |x: &[JsVal]| places.get(&jsv::text(&x[0])).clone())).with("at", Box::new(move |x: &[JsVal]| at.get(&jsv::text(&x[0])).clone()));
				m::carry::carry_state(&arg(a, 0), &mut fns, "", &arg(a, 1), &arg(a, 2), jsv::num(&arg(a, 3)), &arg(a, 4))
			}
			"hand-hold.markHolds" => {
				let mut holds = arg(a, 0);
				let r = m::hand_hold::mark_holds(&mut holds, &arg(a, 1), &arg(a, 2), jsv::num(&arg(a, 3)), jsv::num(&arg(a, 4))).map(|_| JsVal::Null);
				changed.push((0, holds));
				r
			}
			"hand-hold.rampHand" => m::hand_hold::ramp_hand(jsv::quat(&arg(a, 0)), jsv::quat(&arg(a, 1)), &arg(a, 2)).map(jsv::q4),
			"hand-hold.turnsOf" => m::hand_hold::turns_of(&Char::from_js(&arg(a, 0))),
			"own-body.ownPoint" => m::own_body::own_point(&Char::from_js(&arg(a, 0)), &arg(a, 1), jsv::num(&arg(a, 2))).map(jsv::v3),
			_ => return None,
		};
		Some((r, changed))
	}

	#[test]
	fn own_inputs() {
		let Ok(path) = std::env::var("CC_MOTION_SPEC_CASES") else { return };
		let text = std::fs::read_to_string(&path).expect("cases file");
		let mut tally: Vec<(String, usize, usize, Vec<String>)> = Vec::new();
		for raw in text.lines() {
			let v = cc_doc::json::parse(raw).expect("case parses");
			let line = js::from_json(&v, &|_, _, _| Vec::new());
			let f = jsv::text(line.get("fn"));
			let args = jsv::items(line.get("args"));
			let raw_carrier = v.get("carrier").map(|c| js::from_json(c, &|_, _, _| Vec::new()));
			let line_for_run = match raw_carrier {
				Some(c) => jsv::spread(&line, vec![("carrier", c)]),
				None => line.clone(),
			};
			let Some((got, changed)) = run(&f, &args, &line_for_run) else { continue };
			let verdict: Result<(), String> = if f == "spec-layers.legWords" {
				let want = line.get("legs").clone();
				match (&got, &want) {
					(Ok(_), JsVal::Null) => Ok(()),
					(Err(Thrown::Refusal(m)), JsVal::Str(w)) if m == w => Ok(()),
					_ => Err(format!("JS {} / port {:?}", js::short(&want), got)),
				}
			} else if let Some(t) = v.get("threw") {
				let msg = t.get("message").and_then(|m| m.as_str()).unwrap_or("");
				match &got {
					Ok(x) => Err(format!("JS threw {msg:?}, the port gave {}", js::short(x))),
					Err(Thrown::Refusal(m)) if msg.starts_with("engine-simple:") && m != msg => Err(format!("refusal words: JS {msg:?} port {m:?}")),
					Err(Thrown::Other(m)) if msg.starts_with("engine-simple:") => Err(format!("JS refused {msg:?}, the port failed {m:?}")),
					Err(_) => Ok(()),
				}
			} else {
				let want = if jsv::truthy(line.get("undef")) { JsVal::Null } else { line.get("out").clone() };
				match &got {
					Err(e) => Err(format!("the port threw {e:?}")),
					Ok(x) => js::same(&want, x, 1e-5).map_err(|(p, w)| format!("result{p}: {w}")).and_then(|_| {
						for (i, after) in &changed {
							let mine = after.clone(); // the port's whole value (a field the JS replaced is replaced)
							let theirs = jsv::at(line.get("after"), *i);
							js::same(&theirs, &mine, 1e-5).map_err(|(p, w)| format!("args/{i}{p}: {w}"))?;
						}
						Ok(())
					}),
				}
			};
			let e = match tally.iter_mut().find(|t| t.0 == f) {
				Some(e) => e,
				None => {
					tally.push((f.clone(), 0, 0, Vec::new()));
					tally.last_mut().unwrap()
				}
			};
			e.1 += 1;
			match verdict {
				Ok(()) => e.2 += 1,
				Err(w) => {
					if e.3.len() < 3 {
						e.3.push(w)
					}
				}
			}
		}
		let mut differ = 0;
		for (f, n, same, why) in &tally {
			println!("{f}: {same} of {n} the same as the JS");
			for w in why {
				println!("    {w}");
			}
			differ += n - same;
		}
		assert_eq!(differ, 0, "{differ} cases differ from the JS");
	}
}
