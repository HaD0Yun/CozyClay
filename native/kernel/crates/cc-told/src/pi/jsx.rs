//! What the told-compile modules share to read and write JS values as the JS does: a stable sort with a JS comparator,
//! the default sort (by String), strict equality, JSON text, regular expressions the modules use as plain string work.
//! Declared from pi/instances.rs (the crate's module lists are the map's).
#![allow(dead_code)]
pub use cc_motion::js::JsVal;
pub use cc_motion::m::spec_layers::jsv;
pub use cc_motion::math::{num_str, to_fixed};
pub use cc_motion::types::{Res, Thrown};

/// A string value.
pub fn s<T: Into<String>>(x: T) -> JsVal {
	JsVal::Str(x.into())
}
/// A number value.
pub fn n(x: f64) -> JsVal {
	JsVal::Num(x)
}
pub fn b(x: bool) -> JsVal {
	JsVal::Bool(x)
}
/// An object literal, keys in the order given.
pub fn obj(fields: Vec<(&str, JsVal)>) -> JsVal {
	jsv::obj(fields)
}
pub fn arr(v: Vec<JsVal>) -> JsVal {
	JsVal::array(v)
}
pub fn strs(v: &[String]) -> JsVal {
	JsVal::array(v.iter().map(|x| JsVal::Str(x.clone())).collect())
}
pub fn nums(v: &[f64]) -> JsVal {
	jsv::nums(v)
}
/// ToNumber.
pub fn num(v: &JsVal) -> f64 {
	jsv::num(v)
}
pub fn truthy(v: &JsVal) -> bool {
	jsv::truthy(v)
}
/// String(v).
pub fn text(v: &JsVal) -> String {
	jsv::text(v)
}
/// JSON.stringify(v).
pub fn json(v: &JsVal) -> String {
	jsv::stringify(v)
}
/// `v !== null && typeof v === "object" && !Array.isArray(v)`.
pub fn is_object(v: &JsVal) -> bool {
	matches!(v, JsVal::Obj(_) | JsVal::Map(_) | JsVal::Set(_) | JsVal::Typed(..))
}
/// An array's items (a set's, a typed array's as numbers); none for anything else.
pub fn items(v: &JsVal) -> Vec<JsVal> {
	jsv::items(v)
}
/// `a === b` (objects: by value, the port has no identity).
pub fn same(a: &JsVal, b: &JsVal) -> bool {
	match (a, b) {
		(JsVal::Num(x), JsVal::Num(y)) => x == y,
		_ => a == b,
	}
}
/// `list.includes(v)` (SameValueZero: NaN finds NaN).
pub fn includes(list: &[JsVal], v: &JsVal) -> bool {
	list.iter().any(|x| match (x, v) {
		(JsVal::Num(a), JsVal::Num(b)) => a == b || (a.is_nan() && b.is_nan()),
		_ => x == v,
	})
}
/// The UTF-16 length of a string (JS `.length`).
pub fn len16(t: &str) -> usize {
	t.encode_utf16().count()
}
/// Number.isInteger.
pub fn is_int(v: &JsVal) -> bool {
	jsv::integer(v)
}
/// Number.isFinite.
pub fn is_finite(v: &JsVal) -> bool {
	jsv::finite(v)
}
/// `x.toFixed(d)` (a number value).
pub fn fixed(x: f64, d: usize) -> String {
	to_fixed(x, d)
}
/// String(x) of a number.
pub fn ns(x: f64) -> String {
	num_str(x)
}

/// Array.prototype.sort with a comparator: stable (a merge sort; the same order as the JS engine's for any comparator
/// that is a consistent order), the comparator's value read as JS does (NaN as 0).
pub fn sort_by<T: Clone>(v: &mut Vec<T>, mut cmp: impl FnMut(&T, &T) -> f64) {
	let n = v.len();
	if n < 2 {
		return;
	}
	let mut src: Vec<T> = v.clone();
	let mut dst: Vec<T> = v.clone();
	let mut width = 1;
	while width < n {
		let mut i = 0;
		while i < n {
			let mid = (i + width).min(n);
			let end = (i + 2 * width).min(n);
			let (mut a, mut b, mut k) = (i, mid, i);
			while a < mid && b < end {
				if cmp(&src[b], &src[a]) < 0.0 {
					dst[k] = src[b].clone();
					b += 1;
				} else {
					dst[k] = src[a].clone();
					a += 1;
				}
				k += 1;
			}
			while a < mid {
				dst[k] = src[a].clone();
				a += 1;
				k += 1;
			}
			while b < end {
				dst[k] = src[b].clone();
				b += 1;
				k += 1;
			}
			i = end;
		}
		std::mem::swap(&mut src, &mut dst);
		width *= 2;
	}
	*v = src;
}
/// Sorting numbers ascending by `(a, b) => a - b`.
pub fn sort_nums(v: &mut Vec<f64>) {
	sort_by(v, |a, b| a - b);
}
/// Array.prototype.sort with no comparator: by String(x), UTF-16 code unit order; undefined last.
pub fn sort_default(v: &mut Vec<JsVal>) {
	let mut keyed: Vec<(Option<Vec<u16>>, JsVal)> = v.iter().map(|x| (if *x == JsVal::Undef { None } else { Some(text(x).encode_utf16().collect()) }, x.clone())).collect();
	sort_by(&mut keyed, |a, b| match (&a.0, &b.0) {
		(None, None) => 0.0,
		(None, _) => 1.0,
		(_, None) => -1.0,
		(Some(x), Some(y)) => match x.cmp(y) {
			std::cmp::Ordering::Less => -1.0,
			std::cmp::Ordering::Equal => 0.0,
			std::cmp::Ordering::Greater => 1.0,
		},
	});
	*v = keyed.into_iter().map(|x| x.1).collect();
}
/// Compares two strings by UTF-16 code units (JS `<`).
pub fn str_lt(a: &str, b: &str) -> bool {
	a.encode_utf16().lt(b.encode_utf16())
}
/// `a.localeCompare(b)` is not used; `a < b ? -1 : a > b ? 1 : 0` on strings.
pub fn str_cmp(a: &str, b: &str) -> f64 {
	match a.encode_utf16().cmp(b.encode_utf16()) {
		std::cmp::Ordering::Less => -1.0,
		std::cmp::Ordering::Equal => 0.0,
		std::cmp::Ordering::Greater => 1.0,
	}
}

/// Math.max over numbers (-Infinity for none; NaN if any).
pub fn max_of(v: &[f64]) -> f64 {
	cc_motion::math::max_of(v)
}
pub fn min_of(v: &[f64]) -> f64 {
	cc_motion::math::min_of(v)
}
pub fn round(x: f64) -> f64 {
	cc_motion::math::round(x)
}
pub fn hypot(v: &[f64]) -> f64 {
	cc_motion::math::hypot(v)
}

/// JS `\s` (whitespace and line terminators).
pub fn is_space(c: char) -> bool {
	matches!(c, '\u{9}' | '\u{a}' | '\u{b}' | '\u{c}' | '\u{d}' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}
/// String.prototype.trim.
pub fn trim(t: &str) -> &str {
	t.trim_matches(is_space)
}
/// `t.split(/\s+/)`.
pub fn split_ws(t: &str) -> Vec<String> {
	let mut out = Vec::new();
	let mut cur = String::new();
	let mut in_ws = false;
	for c in t.chars() {
		if is_space(c) {
			if !in_ws {
				out.push(std::mem::take(&mut cur));
				in_ws = true;
			}
		} else {
			cur.push(c);
			in_ws = false;
		}
	}
	out.push(cur);
	out
}

/// A value's field, as `o?.k` (undefined when there is none).
pub fn get(v: &JsVal, k: &str) -> JsVal {
	jsv::get(v, k)
}
/// `a ?? b`.
pub fn or(a: &JsVal, b: JsVal) -> JsVal {
	if a.is_nullish() {
		b
	} else {
		a.clone()
	}
}
/// A number field or a default when it is nullish (`v ?? d` read as a number).
pub fn num_or(v: &JsVal, d: f64) -> f64 {
	if v.is_nullish() {
		d
	} else {
		num(v)
	}
}
/// Object.entries of an object value.
pub fn entries(v: &JsVal) -> Vec<(String, JsVal)> {
	match v {
		JsVal::Obj(f) => f.iter().filter(|(_, x)| *x != JsVal::Undef || true).cloned().collect(),
		JsVal::Arr(a) => a.iter().enumerate().map(|(i, x)| (i.to_string(), x.clone())).collect(),
		JsVal::Str(t) => t.encode_utf16().enumerate().map(|(i, c)| (i.to_string(), JsVal::Str(String::from_utf16_lossy(&[c])))).collect(),
		_ => Vec::new(),
	}
}
pub fn keys(v: &JsVal) -> Vec<String> {
	entries(v).into_iter().map(|(k, _)| k).collect()
}
/// `o[k] = v`.
pub fn set(o: &mut JsVal, k: &str, v: JsVal) {
	jsv::set(o, k, v)
}
/// `delete o[k]`.
pub fn del(o: &mut JsVal, k: &str) {
	jsv::del(o, k)
}
/// `{ ...a, ...b }`.
pub fn merge(a: &JsVal, b: &JsVal) -> JsVal {
	jsv::merge(a, b)
}
/// `{ ...a, k: v, ... }`.
pub fn spread(a: &JsVal, b: Vec<(&str, JsVal)>) -> JsVal {
	jsv::spread(a, b)
}
/// A JS Error throw (not an engine refusal).
pub fn throw<T>(msg: String) -> Res<T> {
	Err(Thrown::Other(msg))
}
/// `[...a].at(-1)` of a Rust vector.
pub fn last<T>(v: &[T]) -> Option<&T> {
	v.last()
}
/// Number.prototype.toString of an integer index.
pub fn idx(i: usize) -> String {
	i.to_string()
}
/// A JS Map kept as pairs in insertion order (keys compared by SameValueZero on primitives).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct JsMap<V: Clone>(pub Vec<(JsVal, V)>);
impl<V: Clone> JsMap<V> {
	pub fn new() -> Self {
		JsMap(Vec::new())
	}
	fn pos(&self, k: &JsVal) -> Option<usize> {
		self.0.iter().position(|(x, _)| includes(std::slice::from_ref(x), k))
	}
	pub fn get(&self, k: &JsVal) -> Option<&V> {
		self.pos(k).map(|i| &self.0[i].1)
	}
	pub fn get_mut(&mut self, k: &JsVal) -> Option<&mut V> {
		self.pos(k).map(move |i| &mut self.0[i].1)
	}
	pub fn has(&self, k: &JsVal) -> bool {
		self.pos(k).is_some()
	}
	pub fn set(&mut self, k: JsVal, v: V) {
		match self.pos(&k) {
			Some(i) => self.0[i].1 = v,
			None => self.0.push((k, v)),
		}
	}
	pub fn delete(&mut self, k: &JsVal) {
		if let Some(i) = self.pos(k) {
			self.0.remove(i);
		}
	}
	pub fn len(&self) -> usize {
		self.0.len()
	}
	pub fn is_empty(&self) -> bool {
		self.0.is_empty()
	}
	pub fn keys(&self) -> Vec<JsVal> {
		self.0.iter().map(|(k, _)| k.clone()).collect()
	}
	pub fn values(&self) -> Vec<V> {
		self.0.iter().map(|(_, v)| v.clone()).collect()
	}
}

/// `v[i]` read as a number of arithmetic (undefined NaN, null 0), with no copy of the array.
pub fn at_n(v: &JsVal, i: usize) -> f64 {
	match v {
		JsVal::Arr(a) => a.get(i).map(num).unwrap_or(f64::NAN),
		JsVal::Typed(_, x) => x.get(i).copied().unwrap_or(f64::NAN),
		_ => f64::NAN,
	}
}
/// A field read as a number of arithmetic.
pub fn fnum(v: &JsVal, k: &str) -> f64 {
	num(v.get(k))
}
/// `v.k > x` (undefined is NaN: false).
pub fn gt(v: &JsVal, x: f64) -> bool {
	num(v) > x
}
/// The array length of a value (0 for none).
pub fn alen(v: &JsVal) -> usize {
	match v {
		JsVal::Arr(a) => a.len(),
		JsVal::Typed(_, x) => x.len(),
		_ => 0,
	}
}
/// `v.toFixed(d)` of a value read as a number (a TypeError where it is undefined or null in the JS).
pub fn tf(v: &JsVal, d: usize) -> Res<String> {
	match v {
		JsVal::Num(x) => Ok(to_fixed(*x, d)),
		JsVal::Undef | JsVal::Null => throw(format!("Cannot read properties of {} (reading 'toFixed')", text(v))),
		_ => throw("toFixed is not a function".into()),
	}
}

/// A clip body's joint place on a frame (clip pos, 17 joints a frame).
pub fn joint_at(c: &JsVal, f: usize, j: usize) -> [f64; 3] {
	let p = c.get("pos");
	let i = (f * 17 + j) * 3;
	[at_n(p, i), at_n(p, i + 1), at_n(p, i + 2)]
}
/// A clip body's joint turn on a frame.
pub fn joint_rot(c: &JsVal, f: usize, j: usize) -> [f64; 4] {
	let q = c.get("quat");
	let i = (f * 17 + j) * 4;
	[at_n(q, i), at_n(q, i + 1), at_n(q, i + 2), at_n(q, i + 3)]
}
/// A tip of the rig from its joint, in the joint's rest frame (TIPS[name] - REST[INDEX[name]]).
pub fn tip_of(name: &str) -> [f64; 3] {
	let r = cc_motion::rig::rig();
	let t = r.tip(name);
	let j = r.index(name).unwrap_or(0);
	[t[0] - r.rest[j][0], t[1] - r.rest[j][1], t[2] - r.rest[j][2]]
}
/// The frame count of a clip as a loop bound.
pub fn frames_of(clip: &JsVal) -> (f64, usize) {
	let ff = num(clip.get("frameCount"));
	(ff, if ff > 0.0 { ff as usize } else { 0 })
}
