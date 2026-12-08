//! engine-simple/line-point.js (17 lines), ported one to one. The JS is the specification: for the same input the
//! same output (numbers within 1e-5, words exact); a behaviour that looks wrong is ported as it is and listed in
//! native/kernel/PORT-MOTION.md. Checked by `cargo test -p cc-motion line_point` against the module's traces
//! (each adapter below runs its function on a trace sample). Written as stubs by tools/oracle/stubs.mjs.
#![allow(unused_variables, unused_mut, unused_imports, clippy::all)]
use crate::js::JsVal;
use crate::math::*;
use crate::state::*;
use crate::js::{FromJs, ToJs};
use crate::trace::{Adapter, Call, Callback};
use crate::types::*;

// ---- the module's exported values, as the JS has them at load ----
// LINES: a symbol (the key the JS keeps a scene's lines under in props); the port keeps lines in its own field.

/// A scene's lines by id, in the order the JS's Map holds them (props[LINES] of the JS: the port keeps them apart from
/// the box props).
pub type Lines = Vec<(String, Line)>;

/// The trace form of props[LINES]: the key the traces write the symbol under.
pub const LINES_KEY: &str = "@@lines";

/// A field of a struct's `more` (Undef when absent).
pub fn more_get<'a>(more: &'a [(String, JsVal)], k: &str) -> &'a JsVal {
	static UNDEF: JsVal = JsVal::Undef;
	more.iter().find(|(x, _)| x == k).map(|(_, v)| v).unwrap_or(&UNDEF)
}
/// Sets a field of a struct's `more` (in place when there, else at the end).
pub fn more_set(more: &mut Vec<(String, JsVal)>, k: &str, v: JsVal) {
	match more.iter_mut().find(|(x, _)| x == k) {
		Some(slot) => slot.1 = v,
		None => more.push((k.to_string(), v)),
	}
}
/// A mutable field of a struct's `more`, made Undef when absent.
pub fn more_mut<'a>(more: &'a mut Vec<(String, JsVal)>, k: &str) -> &'a mut JsVal {
	if !more.iter().any(|(x, _)| x == k) {
		more.push((k.to_string(), JsVal::Undef));
	}
	&mut more.iter_mut().find(|(x, _)| x == k).unwrap().1
}

/// A line from its JS value: the fields whose items are objects (anchors, events, shownKeys) kept as written, in `more`.
pub fn line_from_js(v: &JsVal) -> Line {
	let mut l = Line::from_js(v);
	l.anchors = None;
	l.events = None;
	l.shown_keys = None;
	for k in ["anchors", "events", "shownKeys"] {
		let x = v.get(k);
		if *x != JsVal::Undef {
			more_set(&mut l.more, k, x.clone());
		}
	}
	l
}
/// The lines of a props value of the traces (its "@@lines" map), or None when it has none.
pub fn lines_in(props: &JsVal) -> Option<Lines> {
	match props.get(LINES_KEY) {
		JsVal::Map(items) => Some(items.iter().map(|(k, v)| (k.str().unwrap_or("").to_string(), line_from_js(v))).collect()),
		_ => None,
	}
}
/// The lines as the JS's Map value.
pub fn lines_js(lines: &Lines) -> JsVal {
	JsVal::map(lines.iter().map(|(k, l)| (JsVal::Str(k.clone()), l.to_js())).collect())
}
/// The box props of a props value of the traces (Object.values of the JS: its lines' symbol key left out).
pub fn props_in(v: &JsVal) -> Obj<Prop> {
	match v {
		JsVal::Obj(fields) => Obj(fields.iter().filter(|(k, _)| k != LINES_KEY).map(|(k, x)| (k.clone(), Prop::from_js(x))).collect()),
		_ => Obj::new(),
	}
}
/// A line's points (`l.x`).
pub fn xs(l: &Line) -> &[f64] {
	match &l.x {
		Some(JsVal::Typed(_, v)) => v,
		_ => &[],
	}
}
/// A line's points, to change in place.
pub fn xs_mut(l: &mut Line) -> &mut Vec<f64> {
	if !matches!(l.x, Some(JsVal::Typed(..))) {
		l.x = Some(JsVal::Typed("f64".into(), Vec::new()));
	}
	match &mut l.x {
		Some(JsVal::Typed(_, v)) => v,
		_ => unreachable!(),
	}
}
/// A line's speeds (`l.v`), to change in place.
pub fn vs_mut(l: &mut Line) -> &mut Vec<f64> {
	if !matches!(l.v, Some(JsVal::Typed(..))) {
		l.v = Some(JsVal::Typed("f64".into(), Vec::new()));
	}
	match &mut l.v {
		Some(JsVal::Typed(_, v)) => v,
		_ => unreachable!(),
	}
}

/// `lineMiddle(props, id)`: the middle of line `id` as it ended the last frame solved, or None when no line has it.
pub fn line_middle(lines: Option<&Lines>, id: &JsVal) -> Res<Option<V3>> {
	let Some(lines) = lines else { return Ok(None) };
	let Some(id) = id.str() else { return Ok(None) };
	match lines.iter().find(|(k, _)| k == id) {
		Some((_, l)) => Ok(Some(line_point(l, l.l.unwrap_or(f64::NAN) / 2.0)?)),
		None => Ok(None),
	}
}

/// `linePoint(l, s = 0)`: a world point of line l at s metres along it.
pub fn line_point(l: &Line, s: f64) -> Res<V3> {
	let n = l.n.unwrap_or(f64::NAN);
	let seg = l.seg.unwrap_or(f64::NAN);
	let u = max(0.0, min(n, (if s.is_finite() { s } else { 0.0 }) / seg));
	let i = min(n - 1.0, floor(u));
	let x = xs(l);
	let at = |k: f64| -> V3 {
		let b = k * 3.0;
		let g = |o: f64| if b + o >= 0.0 && ((b + o) as usize) < x.len() && (b + o).fract() == 0.0 { x[(b + o) as usize] } else { f64::NAN };
		[g(0.0), g(1.0), g(2.0)]
	};
	Ok(mix_v(at(i), at(i + 1.0), u - i))
}

/// `point3(x, i)`.
pub fn point3(x: &JsVal, i: f64) -> Res<V3> {
	let b = i * 3.0;
	Ok([js_idx(x, b), js_idx(x, b + 1.0), js_idx(x, b + 2.0)])
}
fn js_idx(x: &JsVal, i: f64) -> f64 {
	if i >= 0.0 && i.fract() == 0.0 {
		super::prop_frame::js_at(x, i as usize)
	} else {
		f64::NAN
	}
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
	("lineMiddle", |call: &mut Call| {
	let lines = lines_in(&call.args[0]);
	let mut id: JsVal = call.arg(1);
	let result_ = line_middle(lines.as_ref(), &id);
	call.done(result_)
	}),
	("linePoint", |call: &mut Call| {
	let mut l: Line = call.arg(0);
	let mut s: f64 = call.arg(1);
	let result_ = line_point(&l, s);
	call.done(result_)
	}),
	("point3", |call: &mut Call| {
	let mut x: JsVal = call.arg(0);
	let mut i: f64 = call.arg(1);
	let result_ = point3(&x, i);
	call.done(result_)
	}),
	]
}
