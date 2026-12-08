//! Port of `src/motion3/take-edit.js` (155 lines at 7ce50923), lane pose-take: timing edits on an installed take v3.
//! The take is cut into segments, each playing a SOURCE frame range at its own speed (0.1x..4x); segments can be
//! removed or the take trimmed. The edit never touches the compiled take: `render_take_edit` resamples the source
//! arrays onto the timeline. Values are the JS values as the motion domain holds them (`TVal`), so a saved edit comes
//! out as the JS writes it (key order included).
//!
//! `js` below holds the small JS-value helpers the lane's modules share (object spread, `Number.isInteger`,
//! `JSON.stringify` equality, conversion to and from the document's JSON).
use crate::trace::{self, Call, Res, Thrown, TVal};
use cc_doc::math;
use std::sync::Arc as Rc;

/// JS-value helpers of the lane (objects as ordered key lists, as the JS spreads and writes them).
pub mod js {
	use crate::trace::TVal;
	use cc_doc::json::Value;

	/// `{ a: x, b: y }`.
	pub fn obj(fields: Vec<(&str, TVal)>) -> TVal {
		TVal::Obj(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
	}
	/// `o[key] = value` on a plain object: an existing key keeps its place, a new one goes last.
	pub fn set(o: &mut TVal, key: &str, value: TVal) {
		if let TVal::Obj(f) | TVal::Inst(_, f) = o {
			if let Some(e) = f.iter_mut().find(|(k, _)| k == key) {
				e.1 = value;
			} else {
				f.push((key.to_string(), value));
			}
		}
	}
	/// `delete o[key]`.
	pub fn del(o: &mut TVal, key: &str) {
		if let TVal::Obj(f) | TVal::Inst(_, f) = o {
			f.retain(|(k, _)| k != key);
		}
	}
	/// `{ ...a, ...b }` for two plain objects.
	pub fn spread(a: &TVal, b: &TVal) -> TVal {
		let mut out = match a {
			TVal::Obj(f) => TVal::Obj(f.clone()),
			_ => TVal::Obj(Vec::new()),
		};
		if let TVal::Obj(f) = b {
			for (k, v) in f {
				set(&mut out, k, v.clone());
			}
		}
		out
	}
	/// A plain object's own copy (`{ ...o }`); anything else as an empty object.
	pub fn copy(o: &TVal) -> TVal {
		spread(o, &TVal::Undef)
	}
	/// `list.sort((a, b) => diff(a, b))` as the JS engine sorts a list shorter than 64 (one run counted, a descending
	/// run reversed, then binary insertion; a longer list is sorted the same way, where the engine would merge runs):
	/// stable, and a NaN difference reads as "not less", so an inconsistent comparator leaves the engine's order
	/// instead of a panic.
	pub fn sort_by<T>(list: &mut Vec<T>, diff: impl Fn(&T, &T) -> f64) {
		let n = list.len();
		if n < 2 {
			return;
		}
		let mut run = 2;
		let descending = diff(&list[1], &list[0]) < 0.0;
		while run < n {
			let order = diff(&list[run], &list[run - 1]);
			if (descending && order >= 0.0) || (!descending && order < 0.0) {
				break;
			}
			run += 1;
		}
		if descending {
			list[..run].reverse();
		}
		for i in run..n {
			let (mut lo, mut hi) = (0, i);
			while lo < hi {
				let mid = lo + ((hi - lo) >> 1);
				if diff(&list[i], &list[mid]) < 0.0 {
					hi = mid;
				} else {
					lo = mid + 1;
				}
			}
			let item = list.remove(i);
			list.insert(lo, item);
		}
	}
	/// `Number(v)` (what `a - b` reads of each side): a string as its number text ("" and blanks 0), true 1, false
	/// and null 0, a one-item list as its item, everything else NaN.
	pub fn to_number(v: &TVal) -> f64 {
		match v {
			TVal::Num(n) => *n,
			TVal::Bool(b) => f64::from(u8::from(*b)),
			TVal::Null => 0.0,
			TVal::Str(s) => {
				let t = s.trim();
				let (sign, body) = match t.strip_prefix('-') {
					Some(r) => (-1.0, r),
					None => (1.0, t.strip_prefix('+').unwrap_or(t)),
				};
				if t.is_empty() {
					0.0
				} else if body == "Infinity" {
					sign * f64::INFINITY
				} else if let Some(radix) = [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)].iter().find(|(p, _)| t.starts_with(p)) {
					u64::from_str_radix(&t[2..], radix.1).map(|n| n as f64).unwrap_or(f64::NAN)
				} else if body.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-')) {
					t.parse::<f64>().unwrap_or(f64::NAN)
				} else {
					f64::NAN
				}
			}
			TVal::Arr(a) if a.is_empty() => 0.0,
			TVal::Arr(a) if a.len() == 1 => match &a[0] {
				TVal::Null | TVal::Undef => 0.0,
				x @ (TVal::Num(_) | TVal::Str(_) | TVal::Arr(_)) => to_number(x),
				_ => f64::NAN,
			},
			_ => f64::NAN,
		}
	}
	/// `Number.isInteger(v)`.
	pub fn is_int(v: &TVal) -> bool {
		matches!(v, TVal::Num(n) if n.is_finite() && n.fract() == 0.0)
	}
	/// `Number.isFinite(v)`.
	pub fn finite(v: &TVal) -> bool {
		matches!(v, TVal::Num(n) if n.is_finite())
	}
	/// `Boolean(v) && typeof v === "object" && !Array.isArray(v)`.
	pub fn plain(v: &TVal) -> bool {
		!matches!(v, TVal::Undef | TVal::Null | TVal::Bool(_) | TVal::Num(_) | TVal::Str(_) | TVal::Arr(_) | TVal::Fn(_))
	}
	/// `v !== null && typeof v === "object"` (arrays included).
	pub fn object(v: &TVal) -> bool {
		!matches!(v, TVal::Undef | TVal::Null | TVal::Bool(_) | TVal::Num(_) | TVal::Str(_) | TVal::Fn(_))
	}
	/// `typeof v === "string"`.
	pub fn is_str(v: &TVal) -> bool {
		matches!(v, TVal::Str(_))
	}
	pub fn arr(v: &TVal) -> &[TVal] {
		match v {
			TVal::Arr(a) => a,
			_ => &[],
		}
	}
	/// A JS number as `String(n)` writes it.
	pub fn num_text(n: f64) -> String {
		if n.is_nan() {
			"NaN".into()
		} else if n.is_infinite() {
			if n > 0.0 { "Infinity".into() } else { "-Infinity".into() }
		} else {
			cc_doc::json::fmt_number(n)
		}
	}
	/// `String(v)` of a value a message names (a number, a string, undefined or null).
	pub fn text(v: &TVal) -> String {
		match v {
			TVal::Num(n) => num_text(*n),
			TVal::Str(s) => s.clone(),
			TVal::Undef => "undefined".into(),
			TVal::Null => "null".into(),
			TVal::Bool(b) => b.to_string(),
			_ => "[object Object]".into(),
		}
	}

	/// What `JSON.stringify` writes of `v`, as a comparable value: None where it writes nothing (undefined, a function),
	/// a number as its text ("null" when not finite), an object's keys in order without its unwritten fields, a Map or
	/// a Set as `{}`, a typed array as an object of its indices. A part past the trace hook's cap stays `Cut`.
	fn json_form(v: &TVal) -> Option<TVal> {
		use TVal::*;
		Some(match v {
			Undef | Fn(_) => return None,
			Null => Null,
			Bool(b) => Bool(*b),
			Num(n) => Str(if n.is_finite() { num_text(*n) } else { "null".into() }),
			Str(s) => Str(format!("\"{s}")),
			Arr(a) => Arr(a.iter().map(|x| json_form(x).unwrap_or(Null)).collect()),
			Obj(f) | Inst(_, f) => Obj(f.iter().filter_map(|(k, x)| json_form(x).map(|x| (k.clone(), x))).collect()),
			V2(a) => xyz(&["x", "y"], a),
			V3(a) => xyz(&["x", "y", "z"], a),
			V4(a) => xyz(&["x", "y", "z", "w"], a),
			Quat(a) => xyz(&["x", "y", "z", "w"], a),
			Color(a) => xyz(&["r", "g", "b"], a),
			Map(_) | Set(_) => Obj(Vec::new()),
			Typed(_, d) => Obj(d.iter().enumerate().map(|(i, x)| (i.to_string(), Str(if x.is_finite() { num_text(*x) } else { "null".into() }))).collect()),
			Cut => Cut,
			other => Opaque(format!("{other:?}")),
		})
	}
	fn xyz(names: &[&str], a: &[f64]) -> TVal {
		TVal::Obj(names.iter().zip(a).map(|(k, x)| (k.to_string(), TVal::Str(if x.is_finite() { num_text(*x) } else { "null".into() }))).collect())
	}
	fn same_form(a: &TVal, b: &TVal) -> bool {
		match (a, b) {
			(TVal::Cut, _) | (_, TVal::Cut) => true,
			(TVal::Arr(x), TVal::Arr(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_form(p, q)),
			(TVal::Obj(x), TVal::Obj(y)) => x.len() == y.len() && x.iter().zip(y).all(|((k, p), (l, q))| k == l && same_form(p, q)),
			_ => a == b,
		}
	}
	/// `JSON.stringify(a) === JSON.stringify(b)`. (A part the trace hook cut matches anything: it was the same value.)
	pub fn json_same(a: &TVal, b: &TVal) -> bool {
		match (json_form(a), json_form(b)) {
			(None, None) => true,
			(Some(x), Some(y)) => same_form(&x, &y),
			_ => false,
		}
	}

	/// A JSON-shaped value as the document's JSON (undefined fields left out, typed arrays as arrays).
	pub fn to_value(v: &TVal) -> Value {
		match v {
			TVal::Null | TVal::Undef => Value::Null,
			TVal::Bool(b) => Value::Bool(*b),
			TVal::Num(n) => Value::Num(*n),
			TVal::Str(s) => Value::Str(s.clone()),
			TVal::Arr(a) | TVal::Set(a) => Value::Arr(a.iter().map(to_value).collect()),
			TVal::Obj(f) | TVal::Inst(_, f) => Value::Obj(f.iter().filter(|(_, x)| !matches!(x, TVal::Undef | TVal::Fn(_))).map(|(k, x)| (k.clone(), to_value(x))).collect()),
			TVal::Typed(_, d) => Value::Arr(d.iter().map(|x| Value::Num(*x)).collect()),
			TVal::V3(a) => Value::Arr(a.iter().map(|x| Value::Num(*x)).collect()),
			_ => Value::Null,
		}
	}
	/// The document's JSON as a JS value.
	pub fn from_value(v: &Value) -> TVal {
		match v {
			Value::Null => TVal::Null,
			Value::Bool(b) => TVal::Bool(*b),
			Value::Num(n) => TVal::Num(*n),
			Value::Str(s) => TVal::Str(s.clone()),
			Value::Arr(a) => TVal::Arr(a.iter().map(from_value).collect()),
			Value::Obj(f) => TVal::Obj(f.iter().map(|(k, x)| (k.clone(), from_value(x))).collect()),
		}
	}
	/// A generated case's JSON as a JS value: `{ $num: "NaN" }` and the infinities as numbers, `{ $undef: 1 }` as
	/// undefined (how the review's case generators write what JSON cannot).
	#[cfg(test)]
	pub fn from_case(v: &Value) -> TVal {
		match v {
			Value::Obj(_) if v.get("$num").is_some() => TVal::Num(match v.get("$num").and_then(Value::as_str) {
				Some("Infinity") => f64::INFINITY,
				Some("-Infinity") => f64::NEG_INFINITY,
				_ => f64::NAN,
			}),
			Value::Obj(_) if v.get("$undef").is_some() => TVal::Undef,
			Value::Obj(f) => TVal::Obj(f.iter().map(|(k, x)| (k.clone(), from_case(x))).collect()),
			Value::Arr(a) => TVal::Arr(a.iter().map(from_case).collect()),
			other => from_value(other),
		}
	}
	/// A thrown `Error(message)`.
	pub fn error(message: impl Into<String>) -> crate::trace::Thrown {
		crate::trace::Thrown { name: "Error".into(), message: message.into(), code: None }
	}
	/// An engine error (a JS TypeError: a property read on undefined and the like).
	pub fn type_error(message: impl Into<String>) -> crate::trace::Thrown {
		crate::trace::Thrown { name: "TypeError".into(), message: message.into(), code: None }
	}
}

use js::{is_int, obj, set};

const SPEED_MIN: f64 = 0.1;
const SPEED_MAX: f64 = 4.0;
const SPEED_STEP: f64 = 0.1;
pub const TRIM_MIN_FRAMES: f64 = 12.0;

/// `Number((Math.round(Number(speed) / 0.1) * 0.1).toFixed(1))`.
fn normalize_speed(speed: f64) -> f64 {
	cc_view::handles::object_patch::to_fixed(math::round(speed / SPEED_STEP) * SPEED_STEP, 1)
}
fn f(seg: &TVal, key: &str) -> f64 {
	seg.get(key).num()
}
fn source_frames(seg: &TVal) -> f64 {
	f(seg, "sourceEnd") - f(seg, "sourceStart") + 1.0
}
fn timeline_frames(seg: &TVal) -> f64 {
	math::round(source_frames(seg) / f(seg, "speed")).max(1.0)
}

/// `createTakeEdit(frames)`.
pub fn create_take_edit(frames: f64) -> Res<TVal> {
	if !(frames.is_finite() && frames.fract() == 0.0) || frames < 1.0 {
		return Err(js::error("createTakeEdit: frames must be a positive integer"));
	}
	Ok(TVal::Arr(vec![obj(vec![("id", TVal::Str("motion-0".into())), ("sourceStart", TVal::Num(0.0)), ("sourceEnd", TVal::Num(frames - 1.0)), ("speed", TVal::Num(1.0))])]))
}

/// `takeEditDuration(edit)`: 0 for anything not an array.
pub fn take_edit_duration(edit: &TVal) -> f64 {
	match edit {
		TVal::Arr(a) => a.iter().fold(0.0, |total, seg| total + timeline_frames(seg)),
		_ => 0.0,
	}
}

/// `takeEditLayout(edit)`: each segment with where it sits on the timeline (inclusive frames).
pub fn take_edit_layout(edit: &TVal) -> TVal {
	let mut cursor = 0.0;
	TVal::Arr(
		js::arr(edit)
			.iter()
			.map(|seg| {
				let frames = timeline_frames(seg);
				let mut item = js::copy(seg);
				set(&mut item, "timelineStart", TVal::Num(cursor));
				set(&mut item, "timelineEnd", TVal::Num(cursor + frames - 1.0));
				set(&mut item, "timelineFrames", TVal::Num(frames));
				cursor += frames;
				item
			})
			.collect(),
	)
}

/// A segment where it sits: source start, source end, timeline start, timeline end, timeline frames (takeEditLayout's
/// numbers).
#[derive(Clone, Copy)]
struct Placed {
	ss: f64,
	se: f64,
	ts: f64,
	te: f64,
	tf: f64,
}
fn placed(edit: &TVal) -> Vec<Placed> {
	let mut cursor = 0.0;
	js::arr(edit)
		.iter()
		.map(|seg| {
			let tf = timeline_frames(seg);
			let p = Placed { ss: f(seg, "sourceStart"), se: f(seg, "sourceEnd"), ts: cursor, te: cursor + tf - 1.0, tf };
			cursor += tf;
			p
		})
		.collect()
}
fn to_source(layout: &[Placed], frame: f64) -> Option<f64> {
	let last = layout.last()?;
	let at = (if frame.is_finite() { frame } else { 0.0 }).min(last.te).max(0.0);
	let seg = layout.iter().find(|item| at <= item.te).unwrap_or(last);
	if seg.tf <= 1.0 {
		return Some(seg.ss);
	}
	Some(seg.ss + ((at - seg.ts) / (seg.tf - 1.0)) * (seg.se - seg.ss))
}

/// `timelineToSource(edit, frame)`: the (fractional) source frame a timeline frame shows. None where the JS throws
/// (an empty edit).
pub fn timeline_to_source(edit: &TVal, frame: f64) -> Option<f64> {
	to_source(&placed(edit), frame)
}

/// `sourceToTimeline(edit, source)`: the timeline frame that shows a source frame; None when no segment covers it.
pub fn source_to_timeline(edit: &TVal, source: f64) -> Option<f64> {
	let layout = placed(edit);
	let seg = layout.iter().find(|item| source >= item.ss && source <= item.se)?;
	if seg.se == seg.ss {
		return Some(seg.ts);
	}
	Some(math::round(seg.ts + ((source - seg.ss) / (seg.se - seg.ss)) * (seg.tf - 1.0)))
}

/// `remapFrameKeys(keys, previous, next)`: encoded frame keys ([{ frame, ... }]) through an edit change; the earlier
/// old frame wins a shared new frame, and keys whose source frames were cut away drop out.
pub fn remap_frame_keys(keys: &TVal, previous: &TVal, next: &TVal) -> Res<TVal> {
	let mut sorted: Vec<&TVal> = js::arr(keys).iter().collect();
	js::sort_by(&mut sorted, |a, b| js::to_number(a.get("frame")) - js::to_number(b.get("frame")));
	let mut out: Vec<(f64, TVal)> = Vec::new();
	for key in sorted {
		let source = timeline_to_source(previous, f(key, "frame")).ok_or_else(|| js::type_error("Cannot read properties of undefined (reading 'timelineEnd')"))?;
		let Some(frame) = source_to_timeline(next, source) else { continue };
		if out.iter().any(|(k, _)| *k == frame) {
			continue;
		}
		let mut item = js::copy(key);
		set(&mut item, "frame", TVal::Num(frame));
		out.push((frame, item));
	}
	Ok(TVal::Arr(out.into_iter().map(|(_, v)| v).collect()))
}

/// `splitTakeEdit(edit, frame)`: the segment under timeline frame `frame` split there; None where the JS hands the
/// same edit back.
pub fn split_take_edit(edit: &TVal, frame: f64) -> Option<TVal> {
	let layout = take_edit_layout(edit);
	let layout = js::arr(&layout);
	let cut = math::round(frame);
	if cut <= 0.0 || cut >= take_edit_duration(edit) {
		return None;
	}
	let index = layout.iter().position(|seg| cut > f(seg, "timelineStart") && cut <= f(seg, "timelineEnd"))?;
	let seg = &layout[index];
	let source_cut = (f(seg, "sourceStart") + 1.0).max(f(seg, "sourceEnd").min(math::round(timeline_to_source(edit, cut)?)));
	if source_cut > f(seg, "sourceEnd") {
		return None;
	}
	let id = js::text(seg.get("id"));
	let mut next = js::arr(edit).to_vec();
	let part = |suffix: &str, start: f64, end: f64| obj(vec![("id", TVal::Str(format!("{id}-{suffix}"))), ("sourceStart", TVal::Num(start)), ("sourceEnd", TVal::Num(end)), ("speed", seg.get("speed").clone())]);
	let (a, b) = (part("a", f(seg, "sourceStart"), source_cut - 1.0), part("b", source_cut, f(seg, "sourceEnd")));
	next.splice(index..index + 1, [a, b]);
	Some(TVal::Arr(next))
}

/// `setSegmentSpeed(edit, id, speed)`.
pub fn set_segment_speed(edit: &TVal, id: &TVal, speed: f64) -> Res<TVal> {
	let normalized = normalize_speed(speed);
	if !normalized.is_finite() || normalized < SPEED_MIN || normalized > SPEED_MAX {
		return Err(js::error(format!("speed must be between {} and {} in {} steps", js::num_text(SPEED_MIN), js::num_text(SPEED_MAX), js::num_text(SPEED_STEP))));
	}
	Ok(TVal::Arr(
		js::arr(edit)
			.iter()
			.map(|seg| {
				if seg.get("id") == id {
					let mut s = js::copy(seg);
					set(&mut s, "speed", TVal::Num(normalized));
					s
				} else {
					seg.clone()
				}
			})
			.collect(),
	))
}

/// `removeSegment(edit, id)`: one segment dropped (the last one stays); None where the JS hands the same edit back.
pub fn remove_segment(edit: &TVal, id: &TVal) -> Option<TVal> {
	let all = js::arr(edit);
	if all.len() < 2 {
		return None;
	}
	let next: Vec<TVal> = all.iter().filter(|seg| seg.get("id") != id).cloned().collect();
	(next.len() != all.len()).then_some(TVal::Arr(next))
}

/// `segmentSpeedForFrames(segment, frames)`: the speed that plays a segment across `frames` timeline frames.
pub fn segment_speed_for_frames(segment: &TVal, frames: f64) -> f64 {
	let n = if frames.is_nan() || frames == 0.0 { 1.0 } else { frames };
	let raw = source_frames(segment) / math::round(n).max(1.0);
	normalize_speed(SPEED_MAX.min(SPEED_MIN.max(raw)))
}

/// `trimTakeEdit(edit, start, end)`: keep timeline frames start..end (inclusive) of the edited take.
pub fn trim_take_edit(edit: &TVal, start: &TVal, end: &TVal) -> Res<TVal> {
	let duration = take_edit_duration(edit);
	let (s, e) = (start.num(), end.num());
	if !is_int(start) || !is_int(end) || s < 0.0 || e >= duration || s > e {
		return Err(js::error(format!("trim range {}..{} is outside 0..{}", js::text(start), js::text(end), js::num_text(duration - 1.0))));
	}
	let mut out = Vec::new();
	for seg in js::arr(&take_edit_layout(edit)) {
		let from = s.max(f(seg, "timelineStart"));
		let to = e.min(f(seg, "timelineEnd"));
		if from > to {
			continue;
		}
		let source_start = f(seg, "sourceStart").max(math::ceil(timeline_to_source(edit, from).unwrap_or(f64::NAN) - 1e-9));
		let source_end = f(seg, "sourceEnd").min(math::floor(timeline_to_source(edit, to).unwrap_or(f64::NAN) + 1e-9));
		if source_start <= source_end {
			out.push(obj(vec![
				("id", TVal::Str(format!("{}-t{}", js::text(seg.get("id")), js::num_text(source_start)))),
				("sourceStart", TVal::Num(source_start)),
				("sourceEnd", TVal::Num(source_end)),
				("speed", seg.get("speed").clone()),
			]));
		}
	}
	Ok(TVal::Arr(out))
}

/// `isIdentityEdit(edit, frames)`: no edit, or one segment playing every source frame at speed 1.
pub fn is_identity_edit(edit: &TVal, frames: f64) -> bool {
	if !edit.truthy() {
		return true;
	}
	match edit {
		TVal::Arr(a) => a.len() == 1 && a[0].get("sourceStart") == &TVal::Num(0.0) && a[0].get("sourceEnd").num() == frames - 1.0 && a[0].get("speed") == &TVal::Num(1.0),
		_ => false,
	}
}

/// `normalizeTakeEdit(value, frames)`: a saved edit checked against a take of `frames` source frames; Null when it is
/// not one.
pub fn normalize_take_edit(value: &TVal, frames: f64) -> TVal {
	let TVal::Arr(segs) = value else { return TVal::Null };
	if segs.is_empty() {
		return TVal::Null;
	}
	let ok = segs.iter().all(|seg| {
		let (ss, se, sp) = (seg.get("sourceStart"), seg.get("sourceEnd"), seg.get("speed"));
		seg.truthy()
			&& js::is_str(seg.get("id"))
			&& is_int(ss)
			&& is_int(se)
			&& ss.num() >= 0.0
			&& ss.num() <= se.num()
			&& (!frames.is_finite() || se.num() < frames)
			&& js::finite(sp)
			&& sp.num() >= SPEED_MIN
			&& sp.num() <= SPEED_MAX
	});
	if !ok {
		return TVal::Null;
	}
	TVal::Arr(segs.iter().map(|seg| obj(vec![("id", seg.get("id").clone()), ("sourceStart", seg.get("sourceStart").clone()), ("sourceEnd", seg.get("sourceEnd").clone()), ("speed", seg.get("speed").clone())])).collect())
}

/// nlerp into a Float32Array (each written value rounded to f32 and read back as written).
/// A read past the source array's end is undefined in the JS (NaN in the sum), as `lerp` reads.
fn nlerp(out: &mut [f64], o: usize, a: &[f64], ia: usize, b: &[f64], ib: usize, t: f64) {
	let (a, b) = (|k: usize| a.get(ia + k).copied().unwrap_or(f64::NAN), |k: usize| b.get(ib + k).copied().unwrap_or(f64::NAN));
	let sign = if a(0) * b(0) + a(1) * b(1) + a(2) * b(2) + a(3) * b(3) < 0.0 { -1.0 } else { 1.0 };
	let mut n = 0.0;
	for k in 0..4 {
		out[o + k] = (a(k) * (1.0 - t) + b(k) * sign * t) as f32 as f64;
		n += out[o + k] * out[o + k];
	}
	let n = math::sqrt(n);
	let n = if n == 0.0 || n.is_nan() { 1.0 } else { n };
	for k in 0..4 {
		out[o + k] = (out[o + k] / n) as f32 as f64;
	}
}

fn lerp(out: &mut [f64], o: usize, a: &[f64], ia: usize, b: &[f64], ib: usize, t: f64, width: usize) {
	for k in 0..width {
		let (x, y) = (a.get(ia + k).copied().unwrap_or(f64::NAN), b.get(ib + k).copied().unwrap_or(f64::NAN));
		out[o + k] = (x + (y - x) * t) as f32 as f64;
	}
}

fn typed(v: &TVal) -> &[f64] {
	match v {
		TVal::Typed(_, d) => d,
		_ => &[],
	}
}

/// `renderTakeEdit(take)`: the take as its edit plays it; the same take when there is no edit.
pub fn render_take_edit(take: &TVal) -> TVal {
	let frames_of = take.get("frameCount").num();
	let edit = if take.truthy() && !take.get("editRendered").truthy() { normalize_take_edit(take.get("edit"), frames_of) } else { TVal::Null };
	if !edit.truthy() || is_identity_edit(&edit, frames_of) {
		return take.clone();
	}
	let d = take_edit_duration(&edit) as usize;
	let b = js::arr(take.get("bones")).len();
	let fc = frames_of;
	let layout = placed(&edit);
	let at: Vec<(usize, usize, f64, usize)> = (0..d)
		.map(|fr| {
			let s = to_source(&layout, fr as f64).unwrap_or(0.0);
			let i0 = (fc - 1.0).min(math::floor(s));
			(i0 as usize, (fc - 1.0).min(i0 + 1.0) as usize, s - i0, (fc - 1.0).min(math::round(s)) as usize)
		})
		.collect();
	let (src_rot, src_hips) = (typed(take.get("rot")), typed(take.get("hips")));
	let mut rot = vec![0.0; d * b * 4];
	let mut hips = vec![0.0; d * 3];
	for (fr, &(i0, i1, t, _)) in at.iter().enumerate() {
		for bi in 0..b {
			nlerp(&mut rot, (fr * b + bi) * 4, src_rot, (i0 * b + bi) * 4, src_rot, (i1 * b + bi) * 4, t);
		}
		lerp(&mut hips, fr * 3, src_hips, i0 * 3, src_hips, i1 * 3, t, 3);
	}
	let f32a = |v: Vec<f64>| TVal::Typed("Float32Array".into(), Rc::new(v));
	let objects = match take.get("objects") {
		TVal::Obj(tracks) => TVal::Obj(
			tracks
				.iter()
				.map(|(id, track)| {
					let mut next = TVal::Obj(Vec::new());
					if track.get("pos").truthy() {
						let (src, mut out) = (typed(track.get("pos")), vec![0.0; d * 3]);
						for (fr, &(i0, i1, t, _)) in at.iter().enumerate() {
							lerp(&mut out, fr * 3, src, i0 * 3, src, i1 * 3, t, 3);
						}
						set(&mut next, "pos", f32a(out));
					}
					if track.get("quat").truthy() {
						let (src, mut out) = (typed(track.get("quat")), vec![0.0; d * 4]);
						for (fr, &(i0, i1, t, _)) in at.iter().enumerate() {
							nlerp(&mut out, fr * 4, src, i0 * 4, src, i1 * 4, t);
						}
						set(&mut next, "quat", f32a(out));
					}
					if track.get("lvl").truthy() {
						let (src, mut out) = (typed(track.get("lvl")), vec![0.0; d]);
						for (fr, &(i0, i1, t, _)) in at.iter().enumerate() {
							lerp(&mut out, fr, src, i0, src, i1, t, 1);
						}
						set(&mut next, "lvl", f32a(out));
					}
					for key in ["vis", "hold", "world"] {
						if track.get(key).truthy() {
							let src = typed(track.get(key));
							let out: Vec<f64> = at.iter().map(|&(_, _, _, near)| src.get(near).map(|x| (*x as i64 & 255) as f64).unwrap_or(0.0)).collect();
							set(&mut next, key, TVal::Typed("Uint8Array".into(), Rc::new(out)));
						}
					}
					(id.clone(), next)
				})
				.collect(),
		),
		_ => TVal::Obj(Vec::new()),
	};
	let mut out = js::copy(take);
	set(&mut out, "frameCount", TVal::Num(d as f64));
	set(&mut out, "frames", TVal::Num(d as f64));
	set(&mut out, "rot", f32a(rot));
	set(&mut out, "hips", f32a(hips));
	set(&mut out, "objects", objects);
	set(&mut out, "edit", edit);
	set(&mut out, "editRendered", TVal::Bool(true));
	out
}

fn engine(what: &str) -> Thrown {
	js::type_error(format!("Cannot read properties of undefined ({what})"))
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("createTakeEdit", |c: &mut Call| -> Res<TVal> { create_take_edit(trace::num(c.arg(0))) }),
	("takeEditLayout", |c: &mut Call| -> Res<TVal> { Ok(take_edit_layout(c.arg(0))) }),
	("timelineToSource", |c: &mut Call| -> Res<TVal> { timeline_to_source(c.arg(0), trace::num(c.arg(1))).map(TVal::Num).ok_or_else(|| engine("reading 'timelineEnd'")) }),
	("sourceToTimeline", |c: &mut Call| -> Res<TVal> { Ok(source_to_timeline(c.arg(0), trace::num(c.arg(1))).map(TVal::Num).unwrap_or(TVal::Null)) }),
	("remapFrameKeys", |c: &mut Call| -> Res<TVal> { remap_frame_keys(c.arg(0), c.arg(1), c.arg(2)) }),
	("splitTakeEdit", |c: &mut Call| -> Res<TVal> { Ok(split_take_edit(c.arg(0), trace::num(c.arg(1))).unwrap_or_else(|| c.arg(0).clone())) }),
	("setSegmentSpeed", |c: &mut Call| -> Res<TVal> { set_segment_speed(c.arg(0), c.arg(1), trace::num(c.arg(2))) }),
	("trimTakeEdit", |c: &mut Call| -> Res<TVal> { trim_take_edit(c.arg(0), c.arg(1), c.arg(2)) }),
	("normalizeTakeEdit", |c: &mut Call| -> Res<TVal> { Ok(normalize_take_edit(c.arg(0), trace::num(c.arg(1)))) }),
	("renderTakeEdit", |c: &mut Call| -> Res<TVal> { Ok(render_take_edit(c.arg(0))) }),
	("takeEditDuration", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(take_edit_duration(c.arg(0)))) }),
	("isIdentityEdit", |c: &mut Call| -> Res<TVal> { Ok(trace::to_tval(is_identity_edit(c.arg(0), trace::num(c.arg(1))))) }),
];

/// The paths no recorded run reached (every traced take had no edit and no merged fix): renderTakeEdit on an edit,
/// sourcePatch and applyBaked on a patch, against the JS's answers on generated cases:
///   CC_POSE_TAKE_CASES=<cases.json> cargo test -j 2 -p cc-pose --lib generated_edit_cases -- --nocapture
#[cfg(test)]
mod tests {
	use super::*;
	use crate::m::motion3_take_baked::{apply_baked, source_patch};
	use cc_doc::json::{self, Value};

	fn tval(v: &Value) -> TVal {
		match v {
			Value::Obj(_) if v.get("$typed").is_some() => {
				let kind = v.get("$typed").and_then(Value::as_str).unwrap_or("").to_string();
				TVal::Typed(kind, Rc::new(v.get("v").and_then(Value::as_arr).unwrap_or(&[]).iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()))
			}
			Value::Obj(f) => TVal::Obj(f.iter().map(|(k, x)| (k.clone(), tval(x))).collect()),
			Value::Arr(a) => TVal::Arr(a.iter().map(tval).collect()),
			other => js::from_value(other),
		}
	}

	#[test]
	fn generated_edit_cases() {
		let Some(path) = std::env::var_os("CC_POSE_TAKE_CASES") else { return };
		let cases = json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
		let (mut same, mut differ) = (0, Vec::new());
		for (i, c) in cases.as_arr().unwrap().iter().enumerate() {
			let take = tval(c.get("take").unwrap());
			let edit = take.get("edit").clone();
			let frame = c.get("frame").and_then(Value::as_f64).unwrap();
			let frames = take.get("frameCount").num();
			let patch = tval(c.get("patch").unwrap());
			let keys = tval(c.get("keys").unwrap());
			let want = |k: &str| tval(c.get(k).unwrap().get("ret").unwrap_or(&Value::Null));
			let got: Vec<(&str, TVal)> = vec![
				("layout", take_edit_layout(&edit)),
				("toSource", timeline_to_source(&edit, frame).map(TVal::Num).unwrap_or(TVal::Null)),
				("toTimeline", source_to_timeline(&edit, cc_doc::math::floor(frame)).map(TVal::Num).unwrap_or(TVal::Null)),
				("remap", remap_frame_keys(&keys, &create_take_edit(frames).unwrap(), &edit).unwrap()),
				("speedFor", TVal::Num(segment_speed_for_frames(edit.at(0), c.get("speedFrames").and_then(Value::as_f64).unwrap()))),
				("render", render_take_edit(&take)),
				("sourcePatch", source_patch(&patch, &edit, frames)),
				("baked", {
					let mut t = take.clone();
					js::set(&mut t, "baked", TVal::Arr(vec![source_patch(&patch, &edit, frames)]));
					apply_baked(&t)
				}),
			];
			for (k, v) in got {
				match crate::trace::same(&want(k), &v) {
					None => same += 1,
					Some((p, w)) => differ.push(format!("case {i} {k} {p}: {w}")),
				}
			}
		}
		println!("generated edit cases: {same} same, {} differ", differ.len());
		for d in differ.iter().take(10) {
			println!("  {d}");
		}
		assert!(differ.is_empty());
	}
	/// Every edit operation on random edits with arguments at and past the ends of their ranges, against the JS's
	/// answers (made by the review's edit-ops.mjs):
	///   CC_POSE_TAKE_OPS=<edit-ops.json> cargo test -j 2 -p cc-pose --lib widened_edit_ops -- --nocapture
	#[test]
	fn widened_edit_ops() {
		let Some(path) = std::env::var_os("CC_POSE_TAKE_OPS") else { return };
		let val = js::from_case;
		let cases = json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
		let (mut same, mut differ) = (0, Vec::new());
		for (i, c) in cases.as_arr().unwrap().iter().enumerate() {
			let g = |k: &str| val(c.get(k).unwrap());
			let (a, b, seg, keys, id) = (g("a"), g("b"), g("seg"), g("keys"), g("id"));
			let (frames, sp, fr, sf) = (g("F").num(), g("sp").num(), g("fr").num(), g("sf").num());
			let toward = if fr.is_finite() { cc_doc::math::floor(fr) } else { fr };
			let got: Vec<(&str, Res<TVal>)> = vec![
				("speed", set_segment_speed(&a, &id, sp)),
				("speedFor", Ok(TVal::Num(segment_speed_for_frames(&seg, sf)))),
				("split", Ok(split_take_edit(&a, fr).unwrap_or_else(|| a.clone()))),
				("trim", trim_take_edit(&a, &g("ts"), &g("te"))),
				("toSource", timeline_to_source(&a, fr).map(TVal::Num).ok_or_else(|| engine("reading 'timelineEnd'"))),
				("toTimeline", Ok(source_to_timeline(&a, toward).map(TVal::Num).unwrap_or(TVal::Null))),
				("remap", remap_frame_keys(&keys, &a, &b)),
				("remove", Ok(remove_segment(&a, &id).unwrap_or_else(|| a.clone()))),
				("duration", Ok(TVal::Num(take_edit_duration(&a)))),
				("identity", Ok(TVal::Bool(is_identity_edit(&a, frames)))),
				("normalize", Ok(normalize_take_edit(&a, frames))),
			];
			for (k, v) in got {
				let want = c.get(k).unwrap();
				let ok = match (want.get("thrown").and_then(Value::as_str), &v) {
					(Some(m), Err(e)) => e.message == m,
					(None, Ok(v)) => crate::trace::same(&val(want.get("ret").unwrap_or(&Value::Null)), v).is_none(),
					_ => false,
				};
				if ok {
					same += 1;
				} else {
					differ.push(format!("case {i} {k}: want {want:?} got {v:?}"));
				}
			}
		}
		println!("widened edit ops: {same} same, {} differ", differ.len());
		for d in differ.iter().take(12) {
			println!("  {d}");
		}
		assert!(differ.is_empty());
	}
	/// The port's time on the inputs tools/time-js.mjs times the JS on (lane notes): the generated edit cases and the
	/// traced authoredChannels inputs.
	#[test]
	fn timing() {
		let (Some(cases), Some(traces)) = (std::env::var_os("CC_POSE_TAKE_CASES"), std::env::var_os("CC_POSE_TRACES")) else { return };
		let cases = json::parse(&std::fs::read_to_string(cases).unwrap()).unwrap();
		let cases: Vec<(TVal, TVal)> = cases.as_arr().unwrap().iter().map(|c| (tval(c.get("take").unwrap()), tval(c.get("patch").unwrap()))).collect();
		let file = std::path::Path::new(&traces).join("motion3/bricks/authored-keys.js/authoredChannels.json");
		let doc = json::parse(&std::fs::read_to_string(file).unwrap()).unwrap();
		let bins = crate::trace::Bins(doc.get("bins").and_then(Value::as_obj).unwrap_or(&[]).iter().cloned().collect());
		let inputs: Vec<(TVal, (Vec<[f64; 3]>, Vec<[[f64; 3]; 3]>))> = doc
			.get("samples")
			.and_then(Value::as_arr)
			.unwrap()
			.iter()
			.map(|s| {
				let args = crate::trace::decode(s.get("args").unwrap(), &bins);
				(args.at(0).clone(), crate::m::motion3_bricks_reverse::state_of(args.at(1)))
			})
			.collect();
		let time = |label: &str, reps: usize, f: &dyn Fn()| {
			for _ in 0..3 {
				f();
			}
			let t0 = std::time::Instant::now();
			for _ in 0..reps {
				f();
			}
			println!("{label}: {:.3} ms per pass", t0.elapsed().as_secs_f64() * 1e3 / reps as f64);
		};
		time("edit cases (300 renderTakeEdit + sourcePatch + applyBaked)", 20, &|| {
			for (take, patch) in &cases {
				std::hint::black_box(render_take_edit(take));
				let p = source_patch(patch, take.get("edit"), take.get("frameCount").num());
				let mut t = take.clone();
				js::set(&mut t, "baked", TVal::Arr(vec![p]));
				std::hint::black_box(apply_baked(&t));
			}
		});
		time(&format!("authoredChannels ({} traced inputs)", inputs.len()), 200, &|| {
			for (sk, (p, r)) in &inputs {
				let index = crate::m::motion3_bricks_reverse::index_of(sk);
				std::hint::black_box(crate::m::motion3_bricks_authored_keys::authored_channels(&index, p, r));
			}
		});
	}
}

