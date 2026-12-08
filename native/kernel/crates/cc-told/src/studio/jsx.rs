//! The JS operations the told-answer lane's ports are written with, over `cc_motion::js::JsVal`: building objects in
//! JS key order, `??`, `Number.isFinite`, truthiness, `String(x)`, `JSON.stringify`, the run's stamp mask, and the
//! call into a module of the other told lane (told-compile) while it is a stub. Declared from studio/scene.rs (the
//! lane writes no mod.rs): `crate::studio::scene::jsx`.
use std::cell::Cell;
use std::panic::{catch_unwind, AssertUnwindSafe};

pub use cc_motion::js::JsVal;
use cc_motion::types::{index_key, Res, Thrown};

pub const U: JsVal = JsVal::Undef;
pub const NULL: JsVal = JsVal::Null;

pub fn n(x: f64) -> JsVal {
	JsVal::Num(x)
}
pub fn s(x: impl Into<String>) -> JsVal {
	JsVal::Str(x.into())
}
pub fn b(x: bool) -> JsVal {
	JsVal::Bool(x)
}
pub fn a(v: Vec<JsVal>) -> JsVal {
	JsVal::array(v)
}
pub fn nums(v: &[f64]) -> JsVal {
	JsVal::array(v.iter().map(|x| JsVal::Num(*x)).collect())
}
pub fn strs<S: AsRef<str>>(v: &[S]) -> JsVal {
	JsVal::array(v.iter().map(|x| JsVal::Str(x.as_ref().to_string())).collect())
}

/// An object literal: its fields put in order, as `{ a, b, ...c }` puts them (an integer-like key goes to its JS place).
#[derive(Clone, Debug, Default)]
pub struct Ob(pub Vec<(String, JsVal)>);
impl Ob {
	pub fn new() -> Ob {
		Ob(Vec::new())
	}
	/// `o[k] = v`.
	pub fn set(&mut self, k: &str, v: JsVal) -> &mut Ob {
		put(&mut self.0, k, v);
		self
	}
	pub fn with(mut self, k: &str, v: JsVal) -> Ob {
		put(&mut self.0, k, v);
		self
	}
	/// `{ ...o }`: every own field of an object (undefined ones too, as a spread copies them).
	pub fn spread(mut self, o: &JsVal) -> Ob {
		if let JsVal::Obj(f) = o {
			for (k, v) in f.iter() {
				put(&mut self.0, k, v.clone());
			}
		}
		self
	}
	pub fn done(self) -> JsVal {
		JsVal::Obj(self.0.into())
	}
}
fn put(f: &mut Vec<(String, JsVal)>, k: &str, v: JsVal) {
	if let Some(slot) = f.iter_mut().find(|(x, _)| x == k) {
		slot.1 = v;
		return;
	}
	let at = match index_key(k) {
		Some(nk) => f.iter().position(|(x, _)| index_key(x).is_none_or(|m| m > nk)).unwrap_or(f.len()),
		None => f.len(),
	};
	f.insert(at, (k.to_string(), v));
}
/// An object of fields in this order.
pub fn o(v: Vec<(&str, JsVal)>) -> JsVal {
	let mut ob = Ob::new();
	for (k, x) in v {
		ob.set(k, x);
	}
	ob.done()
}
/// `obj[k] = v` on an object value (a non-object becomes one).
pub fn set(obj: &mut JsVal, k: &str, v: JsVal) {
	if !matches!(obj, JsVal::Obj(_)) {
		*obj = JsVal::object(Vec::new());
	}
	if let JsVal::Obj(f) = obj {
		put(f, k, v);
	}
}
/// `delete obj[k]`.
pub fn del(obj: &mut JsVal, k: &str) {
	if let JsVal::Obj(f) = obj {
		if f.iter().any(|(x, _)| x == k) {
			f.retain(|(x, _)| x != k);
		}
	}
}
/// `k in obj` / Object.hasOwn.
pub fn has(obj: &JsVal, k: &str) -> bool {
	matches!(obj, JsVal::Obj(f) if f.iter().any(|(x, _)| x == k))
}
/// Object.keys (an undefined field is a key too, as in JS).
pub fn keys(v: &JsVal) -> Vec<String> {
	match v {
		JsVal::Obj(f) => f.iter().map(|(k, _)| k.clone()).collect(),
		JsVal::Arr(x) => (0..x.len()).map(|i| i.to_string()).collect(),
		_ => Vec::new(),
	}
}
/// Object.entries.
pub fn entries(v: &JsVal) -> Vec<(String, JsVal)> {
	match v {
		JsVal::Obj(f) => f.to_vec(),
		JsVal::Arr(x) => x.iter().enumerate().map(|(i, v)| (i.to_string(), v.clone())).collect(),
		_ => Vec::new(),
	}
}
/// The items of an array (none for anything else).
pub fn arr(v: &JsVal) -> &[JsVal] {
	match v {
		JsVal::Arr(x) => x,
		JsVal::Set(x) => x,
		_ => &[],
	}
}
pub fn is_arr(v: &JsVal) -> bool {
	matches!(v, JsVal::Arr(_))
}
/// A plain object (not null, not an array).
pub fn plain(v: &JsVal) -> bool {
	matches!(v, JsVal::Obj(_))
}
/// The numbers of an array or typed array (NaN for an item that is no number).
pub fn fl(v: &JsVal) -> Vec<f64> {
	match v {
		JsVal::Arr(x) => x.iter().map(|i| i.num().unwrap_or(f64::NAN)).collect(),
		JsVal::Typed(_, x) => x.clone(),
		_ => Vec::new(),
	}
}
/// `Number.isFinite(v) ? v : fallback`.
pub fn fin(v: &JsVal, fallback: f64) -> f64 {
	match v {
		JsVal::Num(x) if x.is_finite() => *x,
		_ => fallback,
	}
}
pub fn is_fin(v: &JsVal) -> bool {
	matches!(v, JsVal::Num(x) if x.is_finite())
}
/// `v ?? fallback` read as a number (a number that is no number reads NaN, as JS arithmetic would on most values).
pub fn or_n(v: &JsVal, fallback: f64) -> f64 {
	match v {
		JsVal::Undef | JsVal::Null => fallback,
		other => to_number(other),
	}
}
/// `v ?? fallback`.
pub fn or<'a>(v: &'a JsVal, fallback: &'a JsVal) -> &'a JsVal {
	if v.is_nullish() {
		fallback
	} else {
		v
	}
}
/// Number(v) of the values the ported code meets.
pub fn to_number(v: &JsVal) -> f64 {
	match v {
		JsVal::Num(x) => *x,
		JsVal::Bool(t) => {
			if *t {
				1.0
			} else {
				0.0
			}
		}
		JsVal::Null => 0.0,
		JsVal::Str(t) => {
			let t = t.trim();
			if t.is_empty() {
				0.0
			} else {
				t.parse::<f64>().ok().filter(|_| !t.contains("inf") && !t.contains("nan") && !t.contains("NaN")).unwrap_or(f64::NAN)
			}
		}
		_ => f64::NAN,
	}
}
/// JS truthiness.
pub fn truthy(v: &JsVal) -> bool {
	match v {
		JsVal::Undef | JsVal::Null => false,
		JsVal::Bool(t) => *t,
		JsVal::Num(x) => !(*x == 0.0 || x.is_nan()),
		JsVal::Str(t) => !t.is_empty(),
		_ => true,
	}
}
/// String(v) of the values the ported code meets.
pub fn js_string(v: &JsVal) -> String {
	match v {
		JsVal::Undef => "undefined".into(),
		JsVal::Null => "null".into(),
		JsVal::Bool(t) => t.to_string(),
		JsVal::Num(x) => ns(*x),
		JsVal::Str(t) => t.clone(),
		JsVal::Arr(x) => x.iter().map(|i| if i.is_nullish() { String::new() } else { js_string(i) }).collect::<Vec<_>>().join(","),
		_ => "[object Object]".into(),
	}
}
pub fn str_of(v: &JsVal) -> Option<&str> {
	v.str()
}
/// A number as a template literal writes it (String(x)).
pub fn ns(x: f64) -> String {
	if x.is_finite() { js_num(x) } else { cc_motion::math::num_str(x) }
}
/// ECMAScript Number::toString of a finite number: cc_doc::json::fmt_number, except where two shortest digit strings
/// that read back are as near (an exact tie: an f32 value written as a double), where the spec takes the even one
/// (fmt_number takes the one the shortest search meets; measured: 0.0011835098266601562, 0.09000015258789062).
pub fn js_num(x: f64) -> String {
	let text = cc_doc::json::fmt_number(x);
	if !x.is_finite() || x == 0.0 {
		return text;
	}
	// the shortest count of digits that reads back (Rust's shortest search), then the nearest such digits, ties to even
	let short = format!("{:e}", x.abs());
	let (m, _) = short.split_once('e').unwrap_or((&short, "0"));
	let count = m.chars().filter(|c| c.is_ascii_digit()).count().max(1);
	let even = format!("{:.*e}", count - 1, x.abs());
	if even.parse::<f64>().ok() != Some(x.abs()) || even == short {
		return text;
	}
	let (m, e) = even.split_once('e').unwrap_or((&even, "0"));
	let digits: String = m.chars().filter(|c| *c != '.').collect();
	let digits = digits.trim_end_matches('0').to_string();
	let digits = if digits.is_empty() { "0".to_string() } else { digits };
	let nn: i32 = e.parse::<i32>().unwrap_or(0) + 1;
	let k = digits.len() as i32;
	let mut out = String::new();
	if x < 0.0 {
		out.push('-');
	}
	if k <= nn && nn <= 21 {
		out.push_str(&digits);
		for _ in 0..(nn - k) {
			out.push('0');
		}
	} else if 0 < nn && nn <= 21 {
		out.push_str(&digits[..nn as usize]);
		out.push('.');
		out.push_str(&digits[nn as usize..]);
	} else if -6 < nn && nn <= 0 {
		out.push_str("0.");
		for _ in 0..(-nn) {
			out.push('0');
		}
		out.push_str(&digits);
	} else {
		out.push_str(&digits[..1]);
		if k > 1 {
			out.push('.');
			out.push_str(&digits[1..]);
		}
		out.push('e');
		out.push(if nn - 1 < 0 { '-' } else { '+' });
		out.push_str(&(nn - 1).abs().to_string());
	}
	out
}
/// `Math.round`.
pub fn round(x: f64) -> f64 {
	cc_motion::math::round(x)
}
pub fn hypot(v: &[f64]) -> f64 {
	cc_motion::math::hypot(v)
}
/// Math.min / Math.max of any count.
pub fn min_of(v: &[f64]) -> f64 {
	cc_motion::math::min_of(v)
}
pub fn max_of(v: &[f64]) -> f64 {
	cc_motion::math::max_of(v)
}
/// Math.min(a, b) / Math.max(a, b): NaN if either is.
pub fn min2(x: f64, y: f64) -> f64 {
	cc_motion::math::min(x, y)
}
pub fn max2(x: f64, y: f64) -> f64 {
	cc_motion::math::max(x, y)
}
/// `a % b` (JS remainder).
pub fn rem(x: f64, y: f64) -> f64 {
	cc_motion::math::rem(x, y)
}
/// Math.sign.
pub fn sign(x: f64) -> f64 {
	cc_motion::math::sign(x)
}

/// JSON.stringify(v): undefined fields left out, undefined in an array as null, -0 as 0, a number that is not
/// finite as null, a typed array as an object of its indices, a Map or Set as {}.
pub fn stringify(v: &JsVal) -> String {
	let mut out = String::new();
	write(&mut out, v);
	out
}
fn write(out: &mut String, v: &JsVal) {
	match v {
		JsVal::Undef | JsVal::Fn(..) | JsVal::Sym(_) => out.push_str("null"),
		JsVal::Null => out.push_str("null"),
		JsVal::Bool(t) => out.push_str(if *t { "true" } else { "false" }),
		JsVal::Num(x) => out.push_str(&if x.is_finite() { js_num(*x) } else { "null".to_string() }),
		JsVal::Str(t) => out.push_str(&cc_doc::json::Value::str(t.clone()).to_json()),
		JsVal::Arr(x) => {
			out.push('[');
			for (i, item) in x.iter().enumerate() {
				if i > 0 {
					out.push(',');
				}
				write(out, item);
			}
			out.push(']');
		}
		JsVal::Obj(f) => {
			out.push('{');
			let mut first = true;
			for (k, x) in f.iter() {
				if matches!(x, JsVal::Undef | JsVal::Fn(..) | JsVal::Sym(_)) {
					continue;
				}
				if !first {
					out.push(',');
				}
				first = false;
				out.push_str(&cc_doc::json::Value::str(k.clone()).to_json());
				out.push(':');
				write(out, x);
			}
			out.push('}');
		}
		JsVal::Typed(_, x) => {
			out.push('{');
			for (i, item) in x.iter().enumerate() {
				if i > 0 {
					out.push(',');
				}
				out.push_str(&format!("\"{i}\":"));
				out.push_str(&if item.is_finite() { js_num(*item) } else { "null".to_string() });
			}
			out.push('}');
		}
		JsVal::Map(_) | JsVal::Set(_) => out.push_str("{}"),
	}
}
/// JSON.parse(JSON.stringify(v)): what a clone through JSON keeps.
pub fn json_clone(v: &JsVal) -> JsVal {
	match v {
		JsVal::Num(x) => {
			if x.is_finite() {
				if *x == 0.0 {
					JsVal::Num(0.0)
				} else {
					JsVal::Num(*x)
				}
			} else {
				JsVal::Null
			}
		}
		JsVal::Arr(x) => JsVal::array(x.iter().map(|i| if matches!(i, JsVal::Undef | JsVal::Fn(..) | JsVal::Sym(_)) { JsVal::Null } else { json_clone(i) }).collect()),
		JsVal::Obj(f) => JsVal::object(f.iter().filter(|(_, x)| !matches!(x, JsVal::Undef | JsVal::Fn(..) | JsVal::Sym(_))).map(|(k, x)| (k.clone(), json_clone(x))).collect()),
		JsVal::Typed(_, x) => JsVal::object(x.iter().enumerate().map(|(i, y)| (i.to_string(), json_clone(&JsVal::Num(*y)))).collect()),
		JsVal::Map(_) | JsVal::Set(_) => JsVal::object(Vec::new()),
		JsVal::Fn(..) | JsVal::Sym(_) | JsVal::Undef => JsVal::Undef,
		other => other.clone(),
	}
}
/// Two values as `JSON.stringify(a) === JSON.stringify(b)` compares them.
pub fn same_json(x: &JsVal, y: &JsVal) -> bool {
	stringify(x) == stringify(y)
}

/// The run's wall times and stamps as the answer oracle writes them (oracle-answer.mjs timeless): `tookSeconds` "#",
/// and every stamp YYYYMMDD-HHMMSS(-xxxx) in a string "#".
pub fn timeless(v: &JsVal) -> JsVal {
	match v {
		JsVal::Str(t) => JsVal::Str(mask_stamps(t)),
		JsVal::Arr(x) => JsVal::array(x.iter().map(timeless).collect()),
		JsVal::Obj(f) => JsVal::object(f.iter().map(|(k, x)| (k.clone(), if k == "tookSeconds" && !matches!(x, JsVal::Undef) { JsVal::Str("#".into()) } else { timeless(x) })).collect()),
		other => other.clone(),
	}
}
/// `/\b(\d{8}-\d{6}(?:-[0-9a-f]{4})?)\b/g` replaced by "#".
pub fn mask_stamps(t: &str) -> String {
	let c: Vec<char> = t.chars().collect();
	let word = |ch: char| ch.is_ascii_alphanumeric() || ch == '_';
	let digits = |from: usize, count: usize| from + count <= c.len() && c[from..from + count].iter().all(|x| x.is_ascii_digit());
	let mut out = String::new();
	let mut i = 0;
	while i < c.len() {
		let boundary_before = i == 0 || !word(c[i - 1]);
		if boundary_before && digits(i, 8) && c.get(i + 8) == Some(&'-') && digits(i + 9, 6) {
			let mut end = i + 15;
			let hex = |ch: &char| ch.is_ascii_digit() || ('a'..='f').contains(ch);
			let long = c.get(end) == Some(&'-') && end + 5 <= c.len() && c[end + 1..end + 5].iter().all(hex) && (end + 5 == c.len() || !word(c[end + 5]));
			if long {
				end += 5;
			}
			if long || end == c.len() || !word(c[end]) {
				out.push('#');
				i = end;
				continue;
			}
		}
		out.push(c[i]);
		i += 1;
	}
	out
}

/// A thrown JS error as the ported code throws it: its code (Object.assign(new Error(m), { code })) and its message.
#[derive(Clone, Debug, PartialEq)]
pub struct JsErr {
	pub code: Option<String>,
	pub message: String,
}
impl JsErr {
	pub fn new(message: impl Into<String>) -> JsErr {
		JsErr { code: None, message: message.into() }
	}
	pub fn coded(code: &str, message: impl Into<String>) -> JsErr {
		JsErr { code: Some(code.to_string()), message: message.into() }
	}
}
impl From<Thrown> for JsErr {
	fn from(t: Thrown) -> JsErr {
		match t {
			Thrown::Refusal(m) | Thrown::Other(m) => JsErr::new(m),
		}
	}
}
impl From<JsErr> for Thrown {
	fn from(e: JsErr) -> Thrown {
		Thrown::Other(e.message)
	}
}
pub fn thrown(m: impl Into<String>) -> Thrown {
	Thrown::Other(m.into())
}

thread_local! {
	static PROBING: Cell<bool> = const { Cell::new(false) };
}
static HOOK: std::sync::Once = std::sync::Once::new();
/// A function of the other told lane (told-compile): its port, or while that is still a stub (`todo!`), the result the
/// JS call recorded inside a trace check (cc_motion::trace::answer), else this lane's stand-in of it (`local`, the same
/// JS ported for this lane's own runs until the other lane's lands; PORT-told.md "Interface needs").
pub fn other_lane(name: &str, real: impl FnOnce() -> Res<JsVal>, local: impl FnOnce() -> Res<JsVal>) -> Res<JsVal> {
	HOOK.call_once(|| {
		let was = std::panic::take_hook();
		std::panic::set_hook(Box::new(move |info| {
			if !PROBING.with(|p| p.get()) {
				was(info)
			}
		}));
	});
	PROBING.with(|p| p.set(true));
	let r = catch_unwind(AssertUnwindSafe(real));
	PROBING.with(|p| p.set(false));
	match r {
		Ok(v) => v,
		Err(_) => cc_motion::trace::answer::<JsVal>(name).unwrap_or_else(local),
	}
}
