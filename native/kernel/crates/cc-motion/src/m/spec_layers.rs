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

	/// `o[k]` (an array or typed array by index; a string's length; else undefined).
	pub fn get(v: &JsVal, k: &str) -> JsVal {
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

/// `bodyCarriers(spec, def)`. Traces: 16 calls reaching 8 of the 8 blocks the corpus reaches (9 in all).
pub fn body_carriers(spec: &Spec, def: &Def) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("spec-layers.bodyCarriers").unwrap_or_else(|| todo!("spec-layers.bodyCarriers"))
}

/// `buildBody(c, acts, F, ctx)`. Traces: 16 calls reaching 182 of the 196 blocks the corpus reaches (201 in all).
pub fn build_body(c: &Char, acts: &JsVal, f: f64, ctx: &JsVal) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("spec-layers.buildBody").unwrap_or_else(|| todo!("spec-layers.buildBody"))
}

/// `buildUpper(id, acts, props, s)`. Traces: 16 calls reaching 89 of the 89 blocks the corpus reaches (91 in all).
pub fn build_upper(id: &String, acts: &JsVal, props: &Obj<Prop>, s: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("spec-layers.buildUpper").unwrap_or_else(|| todo!("spec-layers.buildUpper"))
}

/// `expandRepeats(spec, frames)`. Traces: 16 calls reaching 16 of the 16 blocks the corpus reaches (17 in all).
pub fn expand_repeats(spec: &Spec, frames: f64) -> Res<JsVal> {
	// stub: in a trace check of another module, the recorded result (trace.rs answer); the port replaces this body
	crate::trace::answer("spec-layers.expandRepeats").unwrap_or_else(|| todo!("spec-layers.expandRepeats"))
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("bodyCarriers", |call: &mut Call| {
	let mut spec: Spec = call.arg(0);
	let mut def: Def = call.arg(1);
	let result_ = body_carriers(&spec, &def);
	call.done(result_)
	}),
	("buildBody", |call: &mut Call| {
	let mut c: Char = call.arg(0);
	let mut acts: JsVal = call.arg(1);
	let mut f: f64 = call.arg(2);
	let mut ctx: JsVal = call.arg(3);
	let result_ = build_body(&c, &acts, f, &ctx);
	call.done(result_)
	}),
	("buildUpper", |call: &mut Call| {
	let mut id: String = call.arg(0);
	let mut acts: JsVal = call.arg(1);
	let mut props: Obj<Prop> = call.arg(2);
	let mut s: f64 = call.arg(3);
	let result_ = build_upper(&id, &acts, &props, s);
	call.done(result_)
	}),
	("expandRepeats", |call: &mut Call| {
	let mut spec: Spec = call.arg(0);
	let mut frames: f64 = call.arg(1);
	let result_ = expand_repeats(&spec, frames);
	call.done(result_)
	}),
	]
}
