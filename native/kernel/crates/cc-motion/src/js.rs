//! JavaScript values as the oracle and the module traces write them (native/kernel/tools/oracle/js-value.mjs): the
//! medium in which a ported function is checked against the JS original. The engine's own code works on the typed
//! structs of `types` and `state`; this is only what crosses into and out of the traces.
//!
//! An object whose key `$` names a form is one of: inf, -inf, nan, -0, undef, a typed array (f32 f64 u8 i8 u16 i16 u32
//! i32 u8c, with `v` its values or `bin` an offset into a side file), map, set, fn (a function the call was given, by
//! its `slot`), ref (`to`: the same object as at that path of the same tree; `in`: a part of the call's inputs), sym.
//! A ref is resolved to a copy of what it names: Rust compares by value, so two names of one JS object become two
//! equal values.

use std::sync::Arc;

use cc_doc::json::{self, Value};

/// A shared container: cloning a value shares it (the JS's objects are shared by reference: a trace names one object
/// from many places, and a copy per place would not fit in memory); a write copies it first where it is shared.
#[derive(Clone, Debug, PartialEq)]
pub struct Shared<T: Clone>(pub Arc<T>);
impl<T: Clone> std::ops::Deref for Shared<T> {
	type Target = T;
	fn deref(&self) -> &T {
		&self.0
	}
}
impl<T: Clone> std::ops::DerefMut for Shared<T> {
	fn deref_mut(&mut self) -> &mut T {
		Arc::make_mut(&mut self.0)
	}
}
impl<'a, T: Clone> IntoIterator for &'a Shared<Vec<T>> {
	type Item = &'a T;
	type IntoIter = std::slice::Iter<'a, T>;
	fn into_iter(self) -> Self::IntoIter {
		self.0.iter()
	}
}
impl<'a, T: Clone> IntoIterator for &'a mut Shared<Vec<T>> {
	type Item = &'a mut T;
	type IntoIter = std::slice::IterMut<'a, T>;
	fn into_iter(self) -> Self::IntoIter {
		Arc::make_mut(&mut self.0).iter_mut()
	}
}
impl<T: Clone> From<T> for Shared<T> {
	fn from(v: T) -> Self {
		Shared(Arc::new(v))
	}
}

#[derive(Clone, Debug, PartialEq)]
pub enum JsVal {
	Undef,
	Null,
	Bool(bool),
	Num(f64),
	Str(String),
	Arr(Shared<Vec<JsVal>>),
	/// An object: its keys in the order the JS object holds them.
	Obj(Shared<Vec<(String, JsVal)>>),
	/// A typed array: its kind ("f32", "u8" ...) and values (a float32's exact double).
	Typed(String, Vec<f64>),
	Map(Shared<Vec<(JsVal, JsVal)>>),
	Set(Shared<Vec<JsVal>>),
	/// A function given to the call: its name and slot (the recorded calls of it in the sample).
	Fn(String, Option<usize>),
	Sym(String),
}

impl Default for JsVal {
	fn default() -> Self {
		JsVal::Undef
	}
}

impl JsVal {
	pub fn array(v: Vec<JsVal>) -> JsVal {
		JsVal::Arr(v.into())
	}
	pub fn object(v: Vec<(String, JsVal)>) -> JsVal {
		JsVal::Obj(v.into())
	}
	pub fn map(v: Vec<(JsVal, JsVal)>) -> JsVal {
		JsVal::Map(v.into())
	}
	pub fn set(v: Vec<JsVal>) -> JsVal {
		JsVal::Set(v.into())
	}
	pub fn num(&self) -> Option<f64> {
		match self {
			JsVal::Num(n) => Some(*n),
			_ => None,
		}
	}
	pub fn str(&self) -> Option<&str> {
		match self {
			JsVal::Str(s) => Some(s),
			_ => None,
		}
	}
	pub fn bool(&self) -> Option<bool> {
		match self {
			JsVal::Bool(b) => Some(*b),
			_ => None,
		}
	}
	pub fn arr(&self) -> Option<&[JsVal]> {
		match self {
			JsVal::Arr(a) => Some(a),
			_ => None,
		}
	}
	/// A field of an object (Undef when there is none or this is no object), as JS reads `o.key`.
	pub fn get(&self, key: &str) -> &JsVal {
		static UNDEF: JsVal = JsVal::Undef;
		match self {
			JsVal::Obj(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v).unwrap_or(&UNDEF),
			JsVal::Arr(items) => key.parse::<usize>().ok().and_then(|i| items.get(i)).unwrap_or(&UNDEF),
			_ => &UNDEF,
		}
	}
	/// `undefined` or `null`, as JS `v == null`.
	pub fn is_nullish(&self) -> bool {
		matches!(self, JsVal::Undef | JsVal::Null)
	}
	/// A JS array of three numbers.
	pub fn v3(&self) -> Option<[f64; 3]> {
		match self {
			JsVal::Arr(a) if a.len() == 3 => Some([a[0].num()?, a[1].num()?, a[2].num()?]),
			_ => None,
		}
	}
	/// A JS array of four numbers.
	pub fn q4(&self) -> Option<[f64; 4]> {
		match self {
			JsVal::Arr(a) if a.len() == 4 => Some([a[0].num()?, a[1].num()?, a[2].num()?, a[3].num()?]),
			_ => None,
		}
	}
	pub fn from_v3(v: [f64; 3]) -> JsVal {
		JsVal::array(v.iter().map(|x| JsVal::Num(*x)).collect())
	}
	pub fn from_q4(q: [f64; 4]) -> JsVal {
		JsVal::array(q.iter().map(|x| JsVal::Num(*x)).collect())
	}
	/// The node at a trace path ("" this value, then "/key" or "/index" steps), as js-value.mjs paths name it.
	pub fn at(&self, path: &str) -> Option<&JsVal> {
		let mut v = self;
		if path.is_empty() {
			return Some(v);
		}
		for k in path[1..].split('/') {
			v = match v {
				JsVal::Obj(fields) => &fields.iter().find(|(f, _)| f == k)?.1,
				JsVal::Arr(items) | JsVal::Set(items) => items.get(k.parse::<usize>().ok()?)?,
				JsVal::Map(items) => match k.strip_prefix('k') {
					Some(i) => &items.get(i.parse::<usize>().ok()?)?.0,
					None => &items.get(k.parse::<usize>().ok()?)?.1,
				},
				_ => return None,
			};
		}
		Some(v)
	}
	pub fn at_mut(&mut self, path: &str) -> Option<&mut JsVal> {
		let mut v = self;
		if path.is_empty() {
			return Some(v);
		}
		for k in path[1..].split('/') {
			v = match v {
				JsVal::Obj(fields) => &mut fields.iter_mut().find(|(f, _)| f == k)?.1,
				JsVal::Arr(items) | JsVal::Set(items) => items.get_mut(k.parse::<usize>().ok()?)?,
				JsVal::Map(items) => match k.strip_prefix('k') {
					Some(i) => &mut items.get_mut(i.parse::<usize>().ok()?)?.0,
					None => &mut items.get_mut(k.parse::<usize>().ok()?)?.1,
				},
				_ => return None,
			};
		}
		Some(v)
	}
}

const SPECIAL: [&str; 5] = ["inf", "-inf", "nan", "-0", "undef"];
const TYPED: [&str; 9] = ["f32", "f64", "u8", "i8", "u16", "i16", "u32", "i32", "u8c"];

/// Reads a js-value.mjs tree. `bin(kind, offset, count)` gives the values of a typed array written to a side file.
/// Refs are resolved against `root` (the tree they were written in; `in` refs against `inputs`), by copy.
pub fn from_json(v: &Value, bin: &dyn Fn(&str, usize, usize) -> Vec<f64>) -> JsVal {
	let raw = read(v, bin);
	let mut out = raw.clone();
	resolve(&mut out, &raw, None, 0);
	out
}

/// As from_json, with `in` refs resolved against an inputs tree (a recorded call's result that is part of its inputs).
pub fn from_json_in(v: &Value, inputs: &JsVal) -> JsVal {
	let raw = read(v, &|_, _, _| Vec::new());
	let mut out = raw.clone();
	resolve(&mut out, &raw, Some(inputs), 0);
	out
}

/// A ref, before it is resolved: kept as an object { "$ref": path } or { "$in": path }.
pub(crate) fn read(v: &Value, bin: &dyn Fn(&str, usize, usize) -> Vec<f64>) -> JsVal {
	match v {
		Value::Null => JsVal::Null,
		Value::Bool(b) => JsVal::Bool(*b),
		Value::Num(n) => JsVal::Num(*n),
		Value::Str(s) => JsVal::Str(s.clone()),
		Value::Arr(items) => JsVal::array(items.iter().map(|x| read(x, bin)).collect()),
		Value::Obj(fields) => {
			if let Some(Value::Str(tag)) = v.get("$") {
				let tag = tag.as_str();
				if fields.len() == 1 && SPECIAL.contains(&tag) {
					return match tag {
						"inf" => JsVal::Num(f64::INFINITY),
						"-inf" => JsVal::Num(f64::NEG_INFINITY),
						"nan" => JsVal::Num(f64::NAN),
						"-0" => JsVal::Num(-0.0),
						_ => JsVal::Undef,
					};
				}
				if TYPED.contains(&tag) {
					let values = match (v.get("v"), v.get("bin")) {
						(Some(Value::Arr(items)), _) => items.iter().map(|x| read(x, bin).num().unwrap_or(f64::NAN)).collect(),
						(_, Some(Value::Arr(at))) if at.len() == 2 => bin(tag, at[0].as_f64().unwrap_or(0.0) as usize, at[1].as_f64().unwrap_or(0.0) as usize),
						_ => Vec::new(),
					};
					return JsVal::Typed(tag.to_string(), values);
				}
				match tag {
					"map" => {
						let items = v.get("v").and_then(|x| x.as_arr()).unwrap_or(&[]);
						return JsVal::map(items.iter().filter_map(|kv| kv.as_arr().filter(|p| p.len() == 2).map(|p| (read(&p[0], bin), read(&p[1], bin)))).collect());
					}
					"set" => return JsVal::set(v.get("v").and_then(|x| x.as_arr()).unwrap_or(&[]).iter().map(|x| read(x, bin)).collect()),
					"fn" => return JsVal::Fn(v.get("n").and_then(|x| x.as_str()).unwrap_or("").to_string(), v.get("slot").and_then(|x| x.as_f64()).map(|x| x as usize)),
					"sym" => return JsVal::Sym(v.get("n").and_then(|x| x.as_str()).unwrap_or("").to_string()),
					"ref" => {
						if let Some(p) = v.get("to").and_then(|x| x.as_str()) {
							return JsVal::object(vec![("$ref".into(), JsVal::Str(p.into()))]);
						}
						if let Some(p) = v.get("in").and_then(|x| x.as_str()) {
							return JsVal::object(vec![("$in".into(), JsVal::Str(p.into()))]);
						}
					}
					"big" | "?" => return JsVal::Undef,
					_ => {}
				}
			}
			JsVal::object(fields.iter().map(|(k, x)| (k.clone(), read(x, bin))).collect())
		}
	}
}

fn ref_of(v: &JsVal) -> Option<(bool, &str)> {
	if let JsVal::Obj(f) = v {
		if f.len() == 1 {
			if let JsVal::Str(p) = &f[0].1 {
				if f[0].0 == "$ref" {
					return Some((false, p));
				}
				if f[0].0 == "$in" {
					return Some((true, p));
				}
			}
		}
	}
	None
}

pub(crate) fn resolve(v: &mut JsVal, root: &JsVal, inputs: Option<&JsVal>, depth: usize) {
	let mut done = std::collections::HashMap::new();
	resolve_in(v, root, inputs, depth, &mut done);
}

/// Replaces each ref by a copy of what it names, that copy resolved once per path (`done`: a path named many times,
/// as the JS's shared objects are, is resolved once).
fn resolve_in(v: &mut JsVal, root: &JsVal, inputs: Option<&JsVal>, depth: usize, done: &mut std::collections::HashMap<(bool, String), JsVal>) {
	if depth > 64 {
		return; // a ref cycle: left as it is
	}
	if let Some((inp, p)) = ref_of(v) {
		let key = (inp, p.to_string());
		if let Some(r) = done.get(&key) {
			*v = r.clone();
			return;
		}
		let target = if inp { inputs.and_then(|t| t.at(p)) } else { root.at(p) };
		let mut r = target.cloned().unwrap_or(JsVal::Undef);
		if !inp {
			// the inputs are resolved already (a shared copy, no refs inside): only this tree's own targets are
			resolve_in(&mut r, root, inputs, depth + 1, done);
		}
		done.insert(key, r.clone());
		*v = r;
		return;
	}
	match v {
		JsVal::Arr(items) | JsVal::Set(items) => items.iter_mut().for_each(|x| resolve_in(x, root, inputs, depth + 1, done)),
		// Empty reach marks carry object identity. Mutating their shared storage just to visit zero fields
		// would detach the original from every ref to it.
		JsVal::Obj(fields) if !fields.is_empty() => {
			let travel = fields.iter().any(|(k, _)| k == "over") && fields.iter().any(|(k, _)| k == "high");
			for (k, x) in fields.iter_mut() {
				// The JS mark points to its set, whose frames point back to the mark. Match the finite
				// representation used by leg_reach::reach_together. Keep every frame and all outer marks.
				if travel && k == "frames" {
					if let JsVal::Arr(frames) = x {
						for b in frames.iter_mut() {
							if let Some((false, path)) = ref_of(b) {
								if let Some(frame) = root.at(path) {
									*b = frame.clone();
								}
							}
							if let JsVal::Obj(f) = b {
								f.retain(|(k, _)| k != "reach");
							}
						}
					}
				}
				resolve_in(x, root, inputs, depth + 1, done);
			}
		}
		JsVal::Map(items) => items.iter_mut().for_each(|(k, x)| {
			resolve_in(k, root, inputs, depth + 1, done);
			resolve_in(x, root, inputs, depth + 1, done)
		}),
		_ => {}
	}
}

/// Writes a value in js-value.mjs forms (typed arrays inline), for a runner whose output compare.mjs reads.
pub fn to_json(v: &JsVal) -> Value {
	let tag = |t: &str| ("$".to_string(), Value::str(t));
	match v {
		JsVal::Undef => Value::Obj(vec![tag("undef")]),
		JsVal::Null => Value::Null,
		JsVal::Bool(b) => Value::Bool(*b),
		JsVal::Num(n) => num_json(*n),
		JsVal::Str(s) => Value::str(s.clone()),
		JsVal::Arr(items) => Value::Arr(items.iter().map(to_json).collect()),
		JsVal::Obj(fields) => Value::Obj(fields.iter().filter(|(_, x)| *x != JsVal::Undef).map(|(k, x)| (k.clone(), to_json(x))).collect()),
		JsVal::Typed(kind, values) => Value::Obj(vec![tag(kind), ("v".into(), Value::Arr(values.iter().map(|x| num_json(*x)).collect()))]),
		JsVal::Map(items) => Value::Obj(vec![tag("map"), ("v".into(), Value::Arr(items.iter().map(|(k, x)| Value::Arr(vec![to_json(k), to_json(x)])).collect()))]),
		JsVal::Set(items) => Value::Obj(vec![tag("set"), ("v".into(), Value::Arr(items.iter().map(to_json).collect()))]),
		JsVal::Fn(name, slot) => {
			let mut f = vec![tag("fn"), ("n".into(), Value::str(name.clone()))];
			if let Some(s) = slot {
				f.push(("slot".into(), Value::num(*s as f64)));
			}
			Value::Obj(f)
		}
		JsVal::Sym(n) => Value::Obj(vec![tag("sym"), ("n".into(), Value::str(n.clone()))]),
	}
}

fn num_json(n: f64) -> Value {
	let tag = |t: &str| Value::Obj(vec![("$".to_string(), Value::str(t))]);
	if n.is_nan() {
		tag("nan")
	} else if n == f64::INFINITY {
		tag("inf")
	} else if n == f64::NEG_INFINITY {
		tag("-inf")
	} else if n == 0.0 && n.is_sign_negative() {
		tag("-0")
	} else {
		Value::Num(n)
	}
}

/// The oracle's rule for one number: within tol of each other (|a - b| <= tol * max(1, |a|, |b|)), NaN only with NaN.
pub fn near(a: f64, b: f64, tol: f64) -> bool {
	if a.is_nan() || b.is_nan() {
		return a.is_nan() && b.is_nan();
	}
	a == b || (a - b).abs() <= tol * 1f64.max(a.abs()).max(b.abs())
}

/// Compares two values as compare.mjs does: numbers within tol, words exact, objects by their set of keys (an
/// undefined field counts as absent), arrays item by item; a function compares equal to any function. -> the first
/// difference: (path, what).
pub fn same(a: &JsVal, b: &JsVal, tol: f64) -> Result<(), (String, String)> {
	same_at(a, b, tol, String::new())
}

fn same_at(a: &JsVal, b: &JsVal, tol: f64, path: String) -> Result<(), (String, String)> {
	let differ = |what: String| Err((path.clone(), what));
	match (a, b) {
		(JsVal::Num(x), JsVal::Num(y)) => {
			if near(*x, *y, tol) {
				Ok(())
			} else {
				differ(format!("{x} != {y}"))
			}
		}
		(JsVal::Typed(k1, v1), JsVal::Typed(k2, v2)) => {
			if k1 != k2 || v1.len() != v2.len() {
				return differ(format!("{k1}[{}] != {k2}[{}]", v1.len(), v2.len()));
			}
			for (i, (x, y)) in v1.iter().zip(v2).enumerate() {
				if !near(*x, *y, tol) {
					return Err((format!("{path}/{i}"), format!("{x} != {y}")));
				}
			}
			Ok(())
		}
		(JsVal::Arr(x), JsVal::Arr(y)) | (JsVal::Set(x), JsVal::Set(y)) => {
			if x.len() != y.len() {
				return differ(format!("length {} != {}", x.len(), y.len()));
			}
			for (i, (p, q)) in x.iter().zip(y).enumerate() {
				same_at(p, q, tol, format!("{path}/{i}"))?;
			}
			Ok(())
		}
		(JsVal::Map(x), JsVal::Map(y)) => {
			if x.len() != y.len() {
				return differ(format!("map size {} != {}", x.len(), y.len()));
			}
			for (i, ((k1, v1), (k2, v2))) in x.iter().zip(y).enumerate() {
				same_at(k1, k2, tol, format!("{path}/k{i}"))?;
				same_at(v1, v2, tol, format!("{path}/{i}"))?;
			}
			Ok(())
		}
		(JsVal::Obj(x), JsVal::Obj(y)) => {
			let keys = |f: &Vec<(String, JsVal)>| f.iter().filter(|(_, v)| *v != JsVal::Undef).map(|(k, _)| k.clone()).collect::<Vec<_>>();
			let (kx, ky) = (keys(x), keys(y));
			if let Some(k) = kx.iter().find(|k| !ky.contains(k)) {
				return differ(format!("key {k} only in the first"));
			}
			if let Some(k) = ky.iter().find(|k| !kx.contains(k)) {
				return differ(format!("key {k} only in the second"));
			}
			for k in &kx {
				same_at(a.get(k), b.get(k), tol, format!("{path}/{k}"))?;
			}
			Ok(())
		}
		(JsVal::Fn(..), JsVal::Fn(..)) => Ok(()),
		_ => {
			if a == b {
				Ok(())
			} else {
				differ(format!("{} != {}", short(a), short(b)))
			}
		}
	}
}

/// A value's JSON text, cut to 120 characters (for messages).
pub fn short(v: &JsVal) -> String {
	let t = to_json(v).to_json();
	if t.len() > 120 {
		format!("{}...", &t[..t.char_indices().take_while(|(i, _)| *i < 120).last().map(|(i, c)| i + c.len_utf8()).unwrap_or(0)])
	} else {
		t
	}
}

/// Parses JSON text (cc_doc's parser) into a JsVal.
pub fn parse(text: &str) -> Result<JsVal, String> {
	json::parse(text).map(|v| from_json(&v, &|_, _, _| Vec::new())).map_err(|e| e.message)
}

// ---- conversions between JS values and Rust values (the traces' arguments and results) ----

/// A Rust value from a JS value (a missing or mistyped value gives NaN, false, "" or empty: the check then differs).
pub trait FromJs: Sized {
	fn from_js(v: &JsVal) -> Self;
}
/// A Rust value as the JS value the engine would hold.
pub trait ToJs {
	fn to_js(&self) -> JsVal;
}
macro_rules! scalar {
	($t:ty, $from:expr, $to:expr) => {
		impl FromJs for $t {
			fn from_js(v: &JsVal) -> Self {
				$from(v)
			}
		}
		impl ToJs for $t {
			fn to_js(&self) -> JsVal {
				$to(self)
			}
		}
	};
}
scalar!(f64, |v: &JsVal| v.num().unwrap_or(f64::NAN), |x: &f64| JsVal::Num(*x));
scalar!(bool, |v: &JsVal| v.bool().unwrap_or(false), |x: &bool| JsVal::Bool(*x));
scalar!(String, |v: &JsVal| v.str().unwrap_or("").to_string(), |x: &String| JsVal::Str(x.clone()));
scalar!([f64; 3], |v: &JsVal| v.v3().unwrap_or([f64::NAN; 3]), |x: &[f64; 3]| JsVal::from_v3(*x));
scalar!([f64; 4], |v: &JsVal| v.q4().unwrap_or([f64::NAN; 4]), |x: &[f64; 4]| JsVal::from_q4(*x));
scalar!(JsVal, |v: &JsVal| v.clone(), |x: &JsVal| x.clone());
scalar!(f32, |v: &JsVal| v.num().unwrap_or(f64::NAN) as f32, |x: &f32| JsVal::Num(*x as f64));
scalar!(u8, |v: &JsVal| v.num().unwrap_or(0.0) as u8, |x: &u8| JsVal::Num(*x as f64));
scalar!(usize, |v: &JsVal| v.num().unwrap_or(0.0) as usize, |x: &usize| JsVal::Num(*x as f64));
impl ToJs for () {
	fn to_js(&self) -> JsVal {
		JsVal::Undef
	}
}
impl FromJs for () {
	fn from_js(_: &JsVal) -> Self {}
}
impl<T: FromJs> FromJs for Vec<T> {
	fn from_js(v: &JsVal) -> Self {
		match v {
			JsVal::Arr(items) | JsVal::Set(items) => items.iter().map(T::from_js).collect(),
			JsVal::Typed(_, values) => values.iter().map(|x| T::from_js(&JsVal::Num(*x))).collect(),
			_ => Vec::new(),
		}
	}
}
impl<T: ToJs> ToJs for Vec<T> {
	fn to_js(&self) -> JsVal {
		JsVal::array(self.iter().map(|x| x.to_js()).collect())
	}
}
impl<T: FromJs> FromJs for Option<T> {
	fn from_js(v: &JsVal) -> Self {
		if v.is_nullish() {
			None
		} else {
			Some(T::from_js(v))
		}
	}
}
impl<T: ToJs> ToJs for Option<T> {
	fn to_js(&self) -> JsVal {
		match self {
			Some(x) => x.to_js(),
			None => JsVal::Null,
		}
	}
}
impl<T: FromJs> FromJs for crate::types::Obj<T> {
	fn from_js(v: &JsVal) -> Self {
		match v {
			JsVal::Obj(fields) => crate::types::Obj(fields.iter().map(|(k, x)| (k.clone(), T::from_js(x))).collect()),
			_ => crate::types::Obj::new(),
		}
	}
}
impl<T: ToJs> ToJs for crate::types::Obj<T> {
	fn to_js(&self) -> JsVal {
		JsVal::object(self.0.iter().map(|(k, x)| (k.clone(), x.to_js())).collect())
	}
}
impl<T: FromJs + Clone> FromJs for Shared<T> {
	fn from_js(v: &JsVal) -> Self {
		Shared(Arc::new(T::from_js(v)))
	}
}
impl<T: ToJs + Clone> ToJs for Shared<T> {
	fn to_js(&self) -> JsVal {
		self.0.to_js()
	}
}
impl<T: Default + Clone> Default for Shared<T> {
	fn default() -> Self {
		Shared(Arc::new(T::default()))
	}
}

#[test]
fn collection_paths_address_keys_values_and_members() {
	let mut m = JsVal::map(vec![(JsVal::Str("line".into()), JsVal::set(vec![JsVal::Num(3.0)]))]);
	assert_eq!(m.at("/k0"), Some(&JsVal::Str("line".into())));
	*m.at_mut("/0/0").unwrap() = JsVal::Num(4.0);
	assert_eq!(m.at("/0/0"), Some(&JsVal::Num(4.0)));
	assert!(m.at("/k1").is_none());
}
