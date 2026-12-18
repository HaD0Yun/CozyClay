//! engine-simple/prop-frame.js (23 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion prop_frame` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
pub const PAD: f64 = 0.03;

/// JS ToNumber of a value as arithmetic reads it: null is 0, a boolean 0 or 1, undefined and anything else NaN.
pub fn js_n(v: &JsVal) -> f64 {
	match v {
		JsVal::Num(n) => *n,
		JsVal::Null => 0.0,
		JsVal::Bool(b) => *b as u8 as f64,
		JsVal::Str(s) => s.trim().parse::<f64>().unwrap_or(if s.trim().is_empty() { 0.0 } else { f64::NAN }),
		_ => f64::NAN,
	}
}
/// Item i of a JS array value as a number (`a[i]`).
pub fn js_at(v: &JsVal, i: usize) -> f64 {
	match v {
		JsVal::Arr(a) => a.get(i).map(js_n).unwrap_or(f64::NAN),
		JsVal::Typed(_, a) => a.get(i).copied().unwrap_or(f64::NAN),
		_ => f64::NAN,
	}
}
/// The first three items of a JS array value (`[v[0], v[1], v[2]]`).
pub fn js_v3(v: &JsVal) -> V3 {
	[js_at(v, 0), js_at(v, 1), js_at(v, 2)]
}
/// The first four items of a JS array value.
pub fn js_q(v: &JsVal) -> Q {
	[js_at(v, 0), js_at(v, 1), js_at(v, 2), js_at(v, 3)]
}

/// JSON.stringify of a value (None: undefined, a function or a symbol at the top, which a template writes "undefined").
pub fn stringify(v: &JsVal) -> Option<String> {
	match v {
		JsVal::Undef | JsVal::Fn(..) | JsVal::Sym(_) => None,
		_ => Some(stringify_in(v)),
	}
}
fn quote(s: &str) -> String {
	let mut o = String::from("\"");
	for ch in s.chars() {
		match ch {
			'"' => o.push_str("\\\""),
			'\\' => o.push_str("\\\\"),
			'\n' => o.push_str("\\n"),
			'\r' => o.push_str("\\r"),
			'\t' => o.push_str("\\t"),
			'\u{8}' => o.push_str("\\b"),
			'\u{c}' => o.push_str("\\f"),
			c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
			c => o.push(c),
		}
	}
	o.push('"');
	o
}
fn stringify_in(v: &JsVal) -> String {
	match v {
		JsVal::Null | JsVal::Undef | JsVal::Fn(..) | JsVal::Sym(_) => "null".into(),
		JsVal::Bool(b) => b.to_string(),
		JsVal::Num(n) => {
			if n.is_finite() {
				num_str(*n)
			} else {
				"null".into()
			}
		}
		JsVal::Str(s) => quote(s),
		JsVal::Arr(a) => format!("[{}]", a.iter().map(stringify_in).collect::<Vec<_>>().join(",")),
		JsVal::Obj(f) => {
			let mut keys: Vec<&(String, JsVal)> = f.iter().filter(|(_, x)| !matches!(x, JsVal::Undef | JsVal::Fn(..) | JsVal::Sym(_))).collect();
			// integer-like keys first, ascending (JS key order)
			keys.sort_by_key(|(k, _)| crate::types::index_key(k).map(|n| (0, n)).unwrap_or((1, 0)));
			format!("{{{}}}", keys.iter().map(|(k, x)| format!("{}:{}", quote(k), stringify_in(x))).collect::<Vec<_>>().join(","))
		}
		JsVal::Typed(_, a) => format!("{{{}}}", a.iter().enumerate().map(|(i, x)| format!("\"{i}\":{}", if x.is_finite() { num_str(*x) } else { "null".into() })).collect::<Vec<_>>().join(",")),
		JsVal::Map(_) | JsVal::Set(_) => "{}".into(),
	}
}
/// String(v), as a template literal writes a value.
pub fn js_str(v: &JsVal) -> String {
	match v {
		JsVal::Undef => "undefined".into(),
		JsVal::Null => "null".into(),
		JsVal::Bool(b) => b.to_string(),
		JsVal::Num(n) => num_str(*n),
		JsVal::Str(s) => s.clone(),
		JsVal::Arr(a) => a.iter().map(|x| if x.is_nullish() { String::new() } else { js_str(x) }).collect::<Vec<_>>().join(","),
		JsVal::Typed(_, a) => a.iter().map(|x| num_str(*x)).collect::<Vec<_>>().join(","),
		JsVal::Obj(_) => "[object Object]".into(),
		JsVal::Map(_) => "[object Map]".into(),
		JsVal::Set(_) => "[object Set]".into(),
		JsVal::Fn(..) => "function".into(),
		JsVal::Sym(s) => s.clone(),
	}
}
/// JSON.stringify as a template literal writes it ("undefined" for undefined).
pub fn json_str(v: &JsVal) -> String {
	stringify(v).unwrap_or_else(|| "undefined".into())
}
/// JS truthiness.
pub fn truthy(v: &JsVal) -> bool {
	match v {
		JsVal::Undef | JsVal::Null => false,
		JsVal::Bool(b) => *b,
		JsVal::Num(n) => !(*n == 0.0 || n.is_nan()),
		JsVal::Str(s) => !s.is_empty(),
		_ => true,
	}
}
/// `a === b` for values a port compares (objects: never, the port holding copies).
pub fn strict_eq(a: &JsVal, b: &JsVal) -> bool {
	match (a, b) {
		(JsVal::Num(x), JsVal::Num(y)) => x == y,
		(JsVal::Str(x), JsVal::Str(y)) => x == y,
		(JsVal::Bool(x), JsVal::Bool(y)) => x == y,
		(JsVal::Undef, JsVal::Undef) | (JsVal::Null, JsVal::Null) => true,
		_ => false,
	}
}
/// Number.isFinite.
pub fn is_fin(v: &JsVal) -> bool {
	matches!(v, JsVal::Num(n) if n.is_finite())
}
/// Sets a key of an object value (made an object when it is none), as `o[k] = v`.
pub fn obj_set(o: &mut JsVal, k: &str, v: JsVal) {
	if !matches!(o, JsVal::Obj(_)) {
		*o = JsVal::object(Vec::new());
	}
	if let JsVal::Obj(f) = o {
		match f.iter_mut().find(|(x, _)| x == k) {
			Some(slot) => slot.1 = v,
			None => {
				let at = match crate::types::index_key(k) {
					Some(n) => f.iter().position(|(x, _)| crate::types::index_key(x).is_none_or(|m| m > n)).unwrap_or(f.len()),
					None => f.len(),
				};
				f.insert(at, (k.to_string(), v));
			}
		}
	}
}
/// A field of an object value, to change in place (made Undef when absent; the value made an object when it is none).
pub fn obj_mut<'a>(o: &'a mut JsVal, k: &str) -> &'a mut JsVal {
	if !matches!(o, JsVal::Obj(_)) {
		*o = JsVal::object(Vec::new());
	}
	let JsVal::Obj(f) = o else { unreachable!() };
	if !f.iter().any(|(x, _)| x == k) {
		f.push((k.to_string(), JsVal::Undef));
	}
	&mut f.iter_mut().find(|(x, _)| x == k).unwrap().1
}
/// Pushes onto an array value (made an array when it is none).
pub fn arr_push(a: &mut JsVal, v: JsVal) {
	if !matches!(a, JsVal::Arr(_)) {
		*a = JsVal::array(Vec::new());
	}
	if let JsVal::Arr(items) = a {
		items.push(v);
	}
}
/// The items of an array value, to change in place (made an array when it is none).
pub fn arr_mut(a: &mut JsVal) -> &mut Vec<JsVal> {
	if !matches!(a, JsVal::Arr(_)) {
		*a = JsVal::array(Vec::new());
	}
	match a {
		JsVal::Arr(items) => items,
		_ => unreachable!(),
	}
}
/// An object value from pairs.
pub fn obj(pairs: Vec<(&str, JsVal)>) -> JsVal {
	JsVal::object(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}
/// `a ?? b`.
pub fn or_else(a: &JsVal, b: JsVal) -> JsVal {
	if a.is_nullish() { b } else { a.clone() }
}

fn turn_of(p: &Prop) -> f64 {
	p.turn.unwrap_or(f64::NAN)
}
fn size_at(p: &Prop, a: usize) -> f64 {
	p.size.as_ref().map(|s| js_at(s, a)).unwrap_or(f64::NAN)
}

/// `toOwn(p, x, z)`: a floor-plane offset from the centre into the prop's own frame.
pub fn to_own(p: &Prop, x: f64, z: f64) -> Res<Vec<f64>> {
	Ok(own_xz(turn_of(p), x, z).to_vec())
}
fn own_xz(turn: f64, x: f64, z: f64) -> [f64; 2] {
	let (cs, sn) = (cos(turn), sin(turn));
	[x * cs - z * sn, x * sn + z * cs]
}
fn world_xz(turn: f64, x: f64, z: f64) -> [f64; 2] {
	let (cs, sn) = (cos(turn), sin(turn));
	[x * cs + z * sn, z * cs - x * sn]
}

/// `toWorld(p, x, z)`: back from the prop's own frame.
pub fn to_world(p: &Prop, x: f64, z: f64) -> Res<Vec<f64>> {
	Ok(world_xz(turn_of(p), x, z).to_vec())
}

/// `across(p)`: the prop's width along world X as it stands.
pub fn across(p: &Prop) -> Res<f64> {
	let t = turn_of(p);
	Ok(cos(t).abs() * size_at(p, 0) + sin(t).abs() * size_at(p, 2))
}

/// `offBox(o, pt)`: the point of a static prop's box nearest to a world point, as the world offset from it.
pub fn off_box(o: &JsVal, pt: V3) -> Res<V3> {
	let turn = js_n(o.get("turn"));
	let c = js_v3(o.get("c"));
	let size = o.get("size");
	let [x, z] = own_xz(turn, pt[0] - c[0], pt[2] - c[2]);
	let l = [x, pt[1] - c[1], z];
	let d: Vec<f64> = (0..3).map(|a| l[a] - clamp(l[a], -js_at(size, a) / 2.0, js_at(size, a) / 2.0)).collect();
	let [wx, wz] = world_xz(turn, d[0], d[2]);
	Ok([wx, d[1], wz])
}

/// `grab(c, p, B, s, k, toward = 0.07)`: where hand s (1 left, -1 right) of a body at B holds box p centred at c.
pub fn grab(c: V3, p: &Prop, b: &Body, s: f64, k: f64, toward: &JsVal) -> Res<V3> {
	let toward = if *toward == JsVal::Undef { 0.07 } else { js_n(toward) };
	Ok(grab_at(c, p, b.p.as_ref().map(js_v3).unwrap_or([f64::NAN; 3]), s, k, toward))
}
/// grab with the body's place given.
pub fn grab_at(c: V3, p: &Prop, bp: V3, s: f64, k: f64, toward: f64) -> V3 {
	let d = [bp[0] - c[0], bp[2] - c[2]];
	let l0 = hypot2(d[0], d[1]);
	let l = if l0 == 0.0 || l0.is_nan() { 1.0 } else { l0 };
	let (dx, dz) = (d[0] / l, d[1] / l);
	let half = across(p).unwrap_or(f64::NAN) / 2.0 + PAD * k;
	[c[0] - dz * s * half + dx * toward * k, c[1], c[2] + dx * s * half + dz * toward * k]
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("across", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let result_ = across(&p);
	call.done(result_)
	}),
	("grab", |call: &mut Call| {
	let mut c: V3 = call.arg(0);
	let mut p: Prop = call.arg(1);
	let mut b: Body = call.arg(2);
	let mut s: f64 = call.arg(3);
	let mut k: f64 = call.arg(4);
	let mut toward: JsVal = call.arg(5);
	let result_ = grab(c, &p, &b, s, k, &toward);
	call.done(result_)
	}),
	("offBox", |call: &mut Call| {
	let mut o: JsVal = call.arg(0);
	let mut pt: V3 = call.arg(1);
	let result_ = off_box(&o, pt);
	call.done(result_)
	}),
	("toOwn", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let mut x: f64 = call.arg(1);
	let mut z: f64 = call.arg(2);
	let result_ = to_own(&p, x, z);
	call.done(result_)
	}),
	("toWorld", |call: &mut Call| {
	let mut p: Prop = call.arg(0);
	let mut x: f64 = call.arg(1);
	let mut z: f64 = call.arg(2);
	let result_ = to_world(&p, x, z);
	call.done(result_)
	}),
	]
}
