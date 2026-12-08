//! Port of `src/cuts.js` (235 lines at 251d40bb): the optional Shot overlay (shots are camera ownership cards on the
//! timeline; gaps are free camera time, overlaps are refused) and its editors. Started by lane screen-camera (the
//! frame lookups), finished by lane bind-camera (the editors, `view.camera`). The JS is the specification: same
//! inputs, same outputs, over the document's own JSON values so an edited shot keeps every field and key order.
//!
//! Generated ids: the JS takes `<collection>-<Date.now base 36>-<n>` (stable-items.js `createStableItemId`). The port
//! takes the ids the caller hands it for the call (`set_given_ids`: the page makes them with its own
//! `createStableItemId`, so an id the kernel gives and an id the page gives never meet), and past those
//! `<collection>-<stamp>-<n>`, where the stamp is the caller's (the page passes its clock in base 36, so the form is the
//! same) and `n` counts per kernel module.
//! A JS throw (an unknown id) is an `Err` with the JS's words.
#![allow(dead_code, unused_imports)]

use super::camera_block::{clone_camera_block_value, create_camera_block_value, truthy};
use super::camera_move::{camera_move_at_value, ease_named};
use cc_doc::json::Value;
use cc_doc::math;
use std::cell::RefCell;

pub const DEFAULT_SHOT_FRAMES: f64 = 40.0;

thread_local! {
	/// stable-items.js `generatedSequence` and the clock stamp the caller gave last.
	static IDS: RefCell<(String, u64)> = RefCell::new(("kernel0".to_string(), 1));
}

/// The stamp the next generated ids carry (the page's `Date.now().toString(36)`).
pub fn set_id_stamp(stamp: &str) {
	if !stamp.is_empty() {
		IDS.with(|ids| ids.borrow_mut().0 = stamp.to_string());
	}
}

thread_local! {
	/// The ids the caller gave for the current call, by collection, taken in order.
	static GIVEN: RefCell<Vec<(String, std::collections::VecDeque<String>)>> = const { RefCell::new(Vec::new()) };
}

/// The ids the next generated ids are taken from (`{ <collection>: [id, ...] }`); `None` clears them.
pub fn set_given_ids(ids: Option<&Value>) {
	let given = match ids {
		Some(Value::Obj(fields)) => fields
			.iter()
			.map(|(collection, list)| (collection.clone(), list.as_arr().unwrap_or(&[]).iter().filter_map(Value::as_str).map(str::to_string).collect()))
			.collect(),
		_ => Vec::new(),
	};
	GIVEN.with(|g| *g.borrow_mut() = given);
}

/// JS `createStableItemId(collection)`: a given id first, then the kernel's own.
pub fn create_stable_item_id(collection: &str) -> String {
	let given = GIVEN.with(|g| g.borrow_mut().iter_mut().find(|(c, _)| c == collection).and_then(|(_, list)| list.pop_front()));
	if let Some(id) = given {
		return id;
	}
	IDS.with(|ids| {
		let mut ids = ids.borrow_mut();
		let id = format!("{collection}-{}-{}", ids.0, ids.1);
		ids.1 += 1;
		id
	})
}

// ---- JS value helpers

/// A field as JS arithmetic reads it (`+value`): a number, null as 0, a boolean as 0 or 1, otherwise NaN.
pub(crate) fn js_num(v: Option<&Value>) -> f64 {
	match v {
		Some(Value::Num(n)) => *n,
		Some(Value::Null) => 0.0,
		Some(Value::Bool(b)) => f64::from(u8::from(*b)),
		Some(Value::Str(s)) => {
			let t = s.trim();
			if t.is_empty() {
				0.0
			} else {
				t.parse().unwrap_or(f64::NAN)
			}
		}
		_ => f64::NAN,
	}
}

fn field(v: &Value, k: &str) -> f64 {
	js_num(v.get(k))
}

/// `String(value)` for a template literal (`undefined` is None).
pub(crate) fn js_string(v: Option<&Value>) -> String {
	match v {
		None => "undefined".into(),
		Some(Value::Null) => "null".into(),
		Some(Value::Bool(b)) => b.to_string(),
		Some(Value::Num(n)) => js_number_text(*n),
		Some(Value::Str(s)) => s.clone(),
		Some(Value::Arr(items)) => items.iter().map(|i| if i.is_null() { String::new() } else { js_string(Some(i)) }).collect::<Vec<_>>().join(","),
		Some(Value::Obj(_)) => "[object Object]".into(),
	}
}

/// `String(number)`: a non-finite number as JS writes it ("NaN", "Infinity", "-Infinity").
pub(crate) fn js_number_text(n: f64) -> String {
	if n.is_nan() {
		"NaN".into()
	} else if n.is_infinite() {
		if n > 0.0 { "Infinity" } else { "-Infinity" }.into()
	} else {
		cc_doc::json::fmt_number(n)
	}
}

/// `a === b` over JSON values (objects and arrays: never equal, as two parsed objects are distinct).
fn strict_eq(a: Option<&Value>, b: Option<&Value>) -> bool {
	match (a, b) {
		(None, None) => true,
		(Some(Value::Null), Some(Value::Null)) => true,
		(Some(Value::Bool(x)), Some(Value::Bool(y))) => x == y,
		(Some(Value::Num(x)), Some(Value::Num(y))) => x == y,
		(Some(Value::Str(x)), Some(Value::Str(y))) => x == y,
		_ => false,
	}
}

fn jmax(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a == b {
		if a.is_sign_negative() { b } else { a }
	} else {
		a.max(b)
	}
}

fn jmin(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a == b {
		if a.is_sign_negative() { a } else { b }
	} else {
		a.min(b)
	}
}

/// JS `frameNumber(value, fallback = 0)`: `Number.isFinite(value) ? Math.round(value) : fallback`.
fn frame_of(value: Option<&Value>, fallback: f64) -> f64 {
	match value {
		Some(Value::Num(v)) if v.is_finite() => math::round(*v),
		_ => fallback,
	}
}

/// JS `frameNumber(value, fallback)`.
pub fn frame_number(value: Option<f64>, fallback: f64) -> f64 {
	match value {
		Some(v) if v.is_finite() => cc_doc::math::round(v),
		_ => fallback,
	}
}

/// `arr.sort((a, b) => a[key] - b[key])`: stable, a NaN difference counts as equal.
fn sort_by_number(items: &mut [Value], key: &str) {
	items.sort_by(|a, b| {
		let d = field(a, key) - field(b, key);
		if d < 0.0 {
			std::cmp::Ordering::Less
		} else if d > 0.0 {
			std::cmp::Ordering::Greater
		} else {
			std::cmp::Ordering::Equal
		}
	});
}

// ---- stable-items.js (the parts cuts.js calls)

fn canonical(value: &Value) -> String {
	match value {
		Value::Arr(items) => format!("[{}]", items.iter().map(canonical).collect::<Vec<_>>().join(",")),
		Value::Obj(fields) => {
			let mut keys: Vec<&(String, Value)> = fields.iter().filter(|(k, _)| k != "id").collect();
			// Object.keys(...).sort(): UTF-16 code unit order
			keys.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
			format!("{{{}}}", keys.iter().map(|(k, v)| format!("{}:{}", Value::Str(k.clone()).to_json(), canonical(v))).collect::<Vec<_>>().join(","))
		}
		other => other.to_json(),
	}
}

fn hash36(text: &str) -> String {
	let mut result: u32 = 2166136261;
	for unit in text.encode_utf16() {
		result ^= u32::from(unit);
		result = result.wrapping_mul(16777619);
	}
	to_base36(u64::from(result))
}

fn to_base36(mut n: u64) -> String {
	if n == 0 {
		return "0".into();
	}
	let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
	let mut out = Vec::new();
	while n > 0 {
		out.push(digits[(n % 36) as usize]);
		n /= 36;
	}
	out.reverse();
	String::from_utf8(out).unwrap()
}

fn usable_id(v: Option<&Value>) -> Option<&str> {
	v.and_then(Value::as_str).filter(|s| !s.trim().is_empty())
}

/// JS `normalizeStableItems(entries, collection)`: the id each entry keeps or is given (content-derived).
fn normalize_ids(entries: &[Value], collection: &str) -> Vec<(Value, String)> {
	let mut seen: std::collections::HashSet<String> = Default::default();
	let mut duplicates: std::collections::HashMap<String, u64> = Default::default();
	entries
		.iter()
		.map(|entry| {
			let source = if matches!(entry, Value::Obj(_)) { entry.clone() } else { Value::obj::<&str>(vec![]) };
			if let Some(stored) = usable_id(source.get("id")) {
				if !seen.contains(stored) {
					let id = stored.to_string();
					seen.insert(id.clone());
					return (source, id);
				}
			}
			let base = format!("{collection}-{}", hash36(&canonical(&source)));
			let occurrence = *duplicates.get(&base).unwrap_or(&0);
			duplicates.insert(base.clone(), occurrence + 1);
			let mut id = if occurrence == 0 { base.clone() } else { format!("{base}-{}", occurrence + 1) };
			while seen.contains(&id) {
				let next = *duplicates.get(&base).unwrap_or(&0);
				duplicates.insert(base.clone(), next + 1);
				id = format!("{base}-{}", next + 1);
			}
			seen.insert(id.clone());
			(source, id)
		})
		.collect()
}

/// JS `requireStableItem(items, id, collection)`: the index of the first item with the id, or the JS's error.
fn require_index(items: &[Value], id: Option<&Value>, collection: &str) -> Result<usize, String> {
	items
		.iter()
		.position(|item| strict_eq(item.get("id"), id))
		.ok_or_else(|| format!("Unknown {collection} ID: {}", js_string(id)))
}

fn as_list(v: Option<&Value>) -> Option<&[Value]> {
	v.and_then(Value::as_arr)
}

fn require_list<'a>(items: Option<&'a Value>, id: Option<&Value>, collection: &str) -> Result<(&'a [Value], usize), String> {
	let list = as_list(items).ok_or_else(|| format!("Unknown {collection} ID: {}", js_string(id)))?;
	let at = require_index(list, id, collection)?;
	Ok((list, at))
}

/// JS `updateStableItem(items, id, update)`: every item with the id is updated (a duplicate id too).
fn update_items(items: &[Value], id: Option<&Value>, update: impl Fn(&Value) -> Value) -> Vec<Value> {
	items.iter().map(|item| if strict_eq(item.get("id"), id) { update(item) } else { item.clone() }).collect()
}

fn remove_items(items: &[Value], id: Option<&Value>) -> Vec<Value> {
	items.iter().filter(|item| !strict_eq(item.get("id"), id)).cloned().collect()
}

// ---- cuts.js

/// JS `cloneFraming(framing)`.
fn clone_framing(framing: &Value) -> Value {
	if !truthy(Some(framing)) {
		return framing.clone();
	}
	let mut out = if matches!(framing, Value::Obj(_)) { framing.clone() } else { Value::obj::<&str>(vec![]) };
	match framing.get("pos") {
		Some(p) if truthy(Some(p)) => {
			let pos = if matches!(p, Value::Obj(_)) { p.clone() } else { Value::obj::<&str>(vec![]) };
			out.set("pos", pos);
		}
		_ => {}
	}
	out
}

/// JS `uniqueKeys(keys, min, max)`.
fn unique_keys(keys: Option<&Value>, min: f64, max: f64) -> Value {
	let entries = as_list(keys).unwrap_or(&[]);
	// Map: a frame keeps the place of its first key and takes its last key's record
	let mut by_frame: Vec<(f64, Value)> = Vec::new();
	for (key, id) in normalize_ids(entries, "camera-key") {
		let raw = match key.get("frame") {
			Some(Value::Num(f)) if f.is_finite() => *f,
			_ => continue,
		};
		if !truthy(key.get("framing")) {
			continue;
		}
		let frame = jmax(min, jmin(max, math::round(raw))) + 0.0;
		let mut record = Value::obj(vec![("id", Value::Str(id)), ("frame", Value::Num(frame)), ("framing", clone_framing(key.get("framing").unwrap()))]);
		if let Some(ease) = key.get("ease") {
			record.set("ease", ease.clone());
		}
		match by_frame.iter_mut().find(|(f, _)| *f == frame) {
			Some(slot) => slot.1 = record,
			None => by_frame.push((frame, record)),
		}
	}
	let mut out: Vec<Value> = by_frame.into_iter().map(|(_, r)| r).collect();
	sort_by_number(&mut out, "frame");
	Value::Arr(out)
}

/// JS `shotExtras(shot)`, set onto `out` in its order.
fn put_extras(out: &mut Value, shot: &Value) {
	if let Some(ids) = shot.get("subjectIds") {
		if let Some(list) = ids.as_arr() {
			if !list.is_empty() {
				out.set("subjectIds", Value::Arr(list.to_vec()));
			}
		} else if let Some(s) = ids.as_str().filter(|s| !s.is_empty()) {
			out.set("subjectIds", Value::Arr(s.chars().map(|c| Value::str(c.to_string())).collect()));
		}
	}
	for k in ["optics", "review"] {
		if truthy(shot.get(k)) {
			out.set(k, shot.get(k).unwrap().clone());
		}
	}
}

/// JS `rebaseRecordedAim(camera, delta)`: None is `undefined`.
fn rebase_recorded_aim(camera: Option<&Value>, delta: f64) -> Option<Value> {
	let take = camera.and_then(|c| c.get("aimTake"));
	if !truthy(take) || delta == 0.0 {
		return camera.cloned();
	}
	let camera = camera.unwrap();
	let take = take.unwrap();
	let start = field(take, "startFrame") - delta;
	let samples = take.get("samples").and_then(Value::as_arr).unwrap_or(&[]);
	let skip = jmax(0.0, -start);
	let from = if skip.is_nan() { 0 } else { (skip as usize).min(samples.len()) };
	let mut input = camera.clone();
	input.set("aimTake", Value::obj(vec![("startFrame", Value::Num(jmax(0.0, start))), ("samples", Value::Arr(samples[from..].to_vec()))]));
	let rail_follow = camera.get("railFollow");
	let next = match rail_follow {
		Some(rf) if rf.get("mode").and_then(Value::as_str) == Some("range") => {
			let mut o = rf.clone();
			o.set("startFrame", Value::Num(jmax(0.0, field(rf, "startFrame") - delta)));
			o.set("endFrame", Value::Num(jmax(0.0, field(rf, "endFrame") - delta)));
			Some(o)
		}
		other => other.cloned(),
	};
	match next {
		Some(v) => input.set("railFollow", v),
		None => {
			input.remove("railFollow");
		}
	}
	Some(create_camera_block_value(Some(&input)))
}

/// JS `createShot(name, startFrame, endFrame, cameraKeys, camera)`; `None` arguments take the JS defaults.
pub fn create_shot_value(name: Option<&Value>, start_frame: Option<&Value>, end_frame: Option<&Value>, camera_keys: Option<&Value>, camera: Option<&Value>) -> Value {
	let start_raw = start_frame.cloned().unwrap_or(Value::Num(0.0));
	let start = jmax(0.0, frame_of(Some(&start_raw), 0.0));
	let end_default = Value::Num(js_num(Some(&start_raw)) + DEFAULT_SHOT_FRAMES - 1.0);
	let end_raw = end_frame.cloned().unwrap_or(end_default);
	let end = jmax(start, frame_of(Some(&end_raw), start));
	let name = match name {
		None => "Shot".to_string(),
		Some(Value::Str(s)) if !s.trim().is_empty() => s.trim().to_string(),
		_ => "Shot".to_string(),
	};
	let empty = Value::Arr(vec![]);
	Value::obj(vec![
		("id", Value::Str(create_stable_item_id("shot"))),
		("name", Value::Str(name)),
		("startFrame", Value::Num(start + 0.0)),
		("endFrame", Value::Num(end + 0.0)),
		("cameraKeys", unique_keys(Some(camera_keys.unwrap_or(&empty)), start, end)),
		("camera", create_camera_block_value(camera)),
	])
}

/// JS `initialShots()`.
pub fn initial_shots() -> Value {
	Value::Arr(vec![])
}

/// JS `shotIndexAtFrame(shots, frame)`: the shot holding the frame (binary search over sorted shots), or -1.
pub fn shot_index_at_frame(shots: &[Value], frame: f64) -> i64 {
	if shots.is_empty() {
		return -1;
	}
	let target = 0f64.max(frame_number(Some(frame).filter(|f| f.is_finite()), 0.0));
	let (mut low, mut high) = (0i64, shots.len() as i64 - 1);
	while low <= high {
		let middle = (low + high).div_euclid(2);
		let shot = &shots[middle as usize];
		let start = field(shot, "startFrame");
		let end = field(shot, "endFrame");
		if target < start {
			high = middle - 1;
		} else if target > end {
			low = middle + 1;
		} else {
			return middle;
		}
	}
	-1
}

/// `shotIndexAtFrame` over JS values (a frame that is no finite number reads as 0).
pub fn shot_index_at_frame_value(shots: Option<&Value>, frame: Option<&Value>) -> i64 {
	match as_list(shots) {
		Some(list) if !list.is_empty() => shot_index_at_frame(list, frame_of(frame, 0.0)),
		_ => -1,
	}
}

/// JS `shotAtFrame(shots, frame)`.
pub fn shot_at_frame(shots: &[Value], frame: f64) -> Option<&Value> {
	let index = shot_index_at_frame(shots, frame);
	if index < 0 {
		None
	} else {
		shots.get(index as usize)
	}
}

fn overlaps(shots: &[Value], start: f64, end: f64, ignored: Option<&Value>) -> bool {
	let ignored = ignored.cloned().unwrap_or(Value::Null);
	shots.iter().any(|shot| !strict_eq(shot.get("id"), Some(&ignored)) && start <= field(shot, "endFrame") && end >= field(shot, "startFrame"))
}

/// `<name>.cameraKeys.<method>(...)`: the keys, or the JS's TypeError when there is no list to call it on.
fn keys_called<'a>(shot: &'a Value, name: &str, method: &str) -> Result<&'a [Value], String> {
	match shot.get("cameraKeys") {
		Some(Value::Arr(keys)) => Ok(keys),
		None => Err(format!("Cannot read properties of undefined (reading '{method}')")),
		Some(Value::Null) => Err(format!("Cannot read properties of null (reading '{method}')")),
		Some(_) => Err(format!("{name}.cameraKeys.{method} is not a function")),
	}
}

/// JS `cutAtFrame(shots, shotId, frame, currentFraming)`: split the named shot at the frame.
pub fn cut_at_frame(shots: Option<&Value>, shot_id: Option<&Value>, frame: Option<&Value>, current: Option<&Value>) -> Result<Value, String> {
	let unchanged = || Ok(shots.cloned().unwrap_or(Value::Null));
	if as_list(shots).is_none() || !truthy(current) {
		return unchanged();
	}
	let (list, index) = require_list(shots, shot_id, "shots")?;
	let source = &list[index];
	let cut = frame_of(frame, 0.0);
	let (s_start, s_end) = (field(source, "startFrame"), field(source, "endFrame"));
	if cut <= s_start || cut > s_end {
		return unchanged();
	}
	let mut upstream = source.clone();
	upstream.set("endFrame", Value::Num(cut - 1.0));
	upstream.set("cameraKeys", unique_keys(source.get("cameraKeys"), s_start, cut - 1.0));
	upstream.set("camera", clone_camera_block_value(source.get("camera")));
	let keys = keys_called(source, "source", "filter")?;
	let outgoing = keys.iter().filter(|k| field(k, "frame") <= cut).last().and_then(|k| k.get("ease")).cloned();
	let mut downstream_keys: Vec<Value> = keys.iter().filter(|k| field(k, "frame") >= cut).cloned().collect();
	let mut cut_key = Value::obj(vec![("id", Value::Str(create_stable_item_id("camera-key"))), ("frame", Value::Num(cut)), ("framing", current.unwrap().clone())]);
	if let Some(ease) = outgoing {
		cut_key.set("ease", ease);
	}
	downstream_keys.push(cut_key);
	let camera = rebase_recorded_aim(source.get("camera"), cut - s_start);
	let mut downstream = create_shot_value(
		Some(&Value::Str(format!("Shot {}", list.len() + 1))),
		Some(&Value::Num(cut)),
		source.get("endFrame"),
		Some(&Value::Arr(downstream_keys)),
		Some(camera.as_ref().unwrap_or(&Value::Null)),
	);
	put_extras(&mut downstream, source);
	let mut out: Vec<Value> = list[..index].to_vec();
	out.push(upstream);
	out.push(downstream);
	out.extend_from_slice(&list[index + 1..]);
	Ok(Value::Arr(out))
}

fn free_start(shots: &[Value], duration: f64, frame_count: f64, preferred: f64) -> Option<f64> {
	let mut candidates = vec![preferred, 0.0];
	candidates.extend(shots.iter().map(|s| field(s, "endFrame") + 1.0));
	candidates.into_iter().find(|&start| start >= 0.0 && start + duration <= frame_count && !overlaps(shots, start, start + duration - 1.0, None))
}

fn sorted_with(list: &[Value], shot: Value) -> Value {
	let mut out = list.to_vec();
	out.push(shot);
	sort_by_number(&mut out, "startFrame");
	Value::Arr(out)
}

/// JS `addShotAtFrame(shots, frame, frameCount, currentFraming, duration = 40)`.
pub fn add_shot_at_frame(shots: Option<&Value>, frame: Option<&Value>, frame_count: Option<&Value>, current: Option<&Value>, duration: Option<&Value>) -> Value {
	let list = as_list(shots).unwrap_or(&[]);
	let count = jmax(1.0, frame_of(frame_count, 1.0));
	let target = jmax(0.0, jmin(count - 1.0, frame_of(frame, 0.0)));
	let length_of = || jmax(1.0, match duration {
		None => DEFAULT_SHOT_FRAMES,
		d => frame_of(d, DEFAULT_SHOT_FRAMES),
	});
	let key_at = |f: f64| if truthy(current) { vec![Value::obj(vec![("id", Value::Str(create_stable_item_id("camera-key"))), ("frame", Value::Num(f)), ("framing", current.unwrap().clone())])] } else { vec![] };
	let inside = shot_index_at_frame(list, target);
	if !list.is_empty() && inside >= 0 {
		let source = &list[inside as usize];
		let length = length_of();
		let Some(start) = free_start(list, length, count, field(source, "endFrame") + 1.0) else { return Value::Arr(list.to_vec()) };
		let keys = key_at(start);
		let shot = create_shot_value(Some(&Value::Str(format!("Shot {}", list.len() + 1))), Some(&Value::Num(start)), Some(&Value::Num(start + length - 1.0)), Some(&Value::Arr(keys)), None);
		return sorted_with(list, shot);
	}
	let next_start = match list.iter().find(|s| field(s, "startFrame") > target).and_then(|s| s.get("startFrame")) {
		Some(v) if !v.is_null() => js_num(Some(v)),
		_ => count,
	};
	let end = jmin(jmin(count - 1.0, next_start - 1.0), target + length_of() - 1.0);
	if end < target || overlaps(list, target, end, None) {
		return Value::Arr(list.to_vec());
	}
	let keys = key_at(target);
	let shot = create_shot_value(Some(&Value::Str(format!("Shot {}", list.len() + 1))), Some(&Value::Num(target)), Some(&Value::Num(end)), Some(&Value::Arr(keys)), None);
	sorted_with(list, shot)
}

/// JS `appendShotGrowingTake(shots, frameCount, currentFraming, maxFrameCount)`: `{ shots, frameCount }`, or null.
pub fn append_shot_growing_take(shots: Option<&Value>, frame_count: Option<&Value>, current: Option<&Value>, max_frame_count: Option<&Value>) -> Value {
	let list = as_list(shots).unwrap_or(&[]);
	let start = list.iter().fold(frame_of(frame_count, 1.0), |m, s| jmax(m, field(s, "endFrame") + 1.0));
	let grown = start + DEFAULT_SHOT_FRAMES;
	let max = match max_frame_count {
		None => f64::NAN,
		v => js_num(v),
	};
	if grown > max {
		return Value::Null;
	}
	let empty = Value::Arr(list.to_vec());
	let placed = add_shot_at_frame(Some(&empty), Some(&Value::Num(start)), Some(&Value::Num(grown)), current, None);
	Value::obj(vec![("shots", placed), ("frameCount", Value::Num(grown))])
}

/// JS `resizeShot(shots, shotId, edge, rawFrame, frameCount)`.
pub fn resize_shot(shots: Option<&Value>, shot_id: Option<&Value>, edge: Option<&Value>, raw_frame: Option<&Value>, frame_count: Option<&Value>) -> Result<Value, String> {
	let (list, index) = require_list(shots, shot_id, "shots")?;
	let shot = &list[index];
	let edge = edge.and_then(Value::as_str);
	if edge != Some("start") && edge != Some("end") {
		return Ok(shots.cloned().unwrap());
	}
	let is_start = edge == Some("start");
	let count = jmax(1.0, frame_of(frame_count, 1.0));
	let (s0, e0) = (field(shot, "startFrame"), field(shot, "endFrame"));
	let fallback = if is_start { s0 } else { e0 };
	let frame = jmax(0.0, jmin(count - 1.0, frame_of(raw_frame, fallback)));
	let start = if is_start { jmin(frame, e0) } else { s0 };
	let end = if !is_start { jmax(frame, s0) } else { e0 };
	// the edge that is not moved keeps the shot's own value (`shot.startFrame` / `shot.endFrame`), whatever it is
	let raw = |k: &str| shot.get(k).cloned();
	let start_value = if is_start { Some(Value::Num(start)) } else { raw("startFrame") };
	let end_value = if is_start { raw("endFrame") } else { Some(Value::Num(end)) };
	if (strict_eq(start_value.as_ref(), shot.get("startFrame")) && strict_eq(end_value.as_ref(), shot.get("endFrame"))) || overlaps(list, start, end, shot_id) {
		return Ok(shots.cloned().unwrap());
	}
	let mut out = update_items(list, shot_id, |entry| {
		let mut next = entry.clone();
		for (k, v) in [("startFrame", &start_value), ("endFrame", &end_value)] {
			match v {
				Some(v) => next.set(k, v.clone()),
				None => {
					next.remove(k);
				}
			}
		}
		match rebase_recorded_aim(entry.get("camera"), start - field(entry, "startFrame")) {
			Some(c) => next.set("camera", c),
			None => {}
		}
		next.set("cameraKeys", unique_keys(entry.get("cameraKeys"), start, end));
		next
	});
	sort_by_number(&mut out, "startFrame");
	Ok(Value::Arr(out))
}

/// JS `removeShot(shots, shotId)`.
pub fn remove_shot(shots: Option<&Value>, shot_id: Option<&Value>) -> Result<Value, String> {
	let (list, _) = require_list(shots, shot_id, "shots")?;
	Ok(Value::Arr(remove_items(list, shot_id)))
}

/// JS `renameShot(shots, shotId, name)`.
pub fn rename_shot(shots: Option<&Value>, shot_id: Option<&Value>, name: Option<&Value>) -> Result<Value, String> {
	let (list, _) = require_list(shots, shot_id, "shots")?;
	let Some(name) = name.and_then(Value::as_str).map(str::trim).filter(|n| !n.is_empty()) else { return Ok(shots.cloned().unwrap()) };
	Ok(Value::Arr(update_items(list, shot_id, |shot| {
		let mut next = shot.clone();
		next.set("name", Value::str(name));
		next
	})))
}

/// JS `reorderShot(shots, shotId, rawStartFrame, frameCount)`: move a card in absolute time with its keys.
pub fn reorder_shot(shots: Option<&Value>, shot_id: Option<&Value>, raw_start: Option<&Value>, frame_count: Option<&Value>) -> Result<Value, String> {
	let (list, index) = require_list(shots, shot_id, "shots")?;
	let shot = &list[index];
	let count = jmax(1.0, frame_of(frame_count, 1.0));
	let (s0, e0) = (field(shot, "startFrame"), field(shot, "endFrame"));
	let duration = e0 - s0 + 1.0;
	let start = jmax(0.0, jmin(count - duration, frame_of(raw_start, s0)));
	let end = start + duration - 1.0;
	if start == s0 || overlaps(list, start, end, shot_id) {
		return Ok(shots.cloned().unwrap());
	}
	// updateStableItem edits every item with the id: the first without a key list throws
	for entry in list.iter().filter(|item| strict_eq(item.get("id"), shot_id)) {
		keys_called(entry, "entry", "map")?;
	}
	let mut out = update_items(list, shot_id, |entry| {
		let mut next = entry.clone();
		next.set("startFrame", Value::Num(start));
		next.set("endFrame", Value::Num(end));
		let shift = start - field(entry, "startFrame");
		let moved: Vec<Value> = keys_called(entry, "entry", "map")
			.unwrap_or(&[])
			.iter()
			.map(|key| {
				let mut k = if matches!(key, Value::Obj(_)) { key.clone() } else { Value::obj::<&str>(vec![]) };
				k.set("frame", Value::Num(field(key, "frame") + shift));
				k
			})
			.collect();
		next.set("cameraKeys", unique_keys(Some(&Value::Arr(moved)), start, end));
		next
	});
	sort_by_number(&mut out, "startFrame");
	Ok(Value::Arr(out))
}

/// JS `duplicateShot(shots, shotId, frameCount)`.
pub fn duplicate_shot(shots: Option<&Value>, shot_id: Option<&Value>, frame_count: Option<&Value>) -> Result<Value, String> {
	let (list, index) = require_list(shots, shot_id, "shots")?;
	let source = &list[index];
	let (s0, e0) = (field(source, "startFrame"), field(source, "endFrame"));
	let duration = e0 - s0 + 1.0;
	let Some(start) = free_start(list, duration, jmax(1.0, frame_of(frame_count, 1.0)), e0 + 1.0) else { return Ok(shots.cloned().unwrap()) };
	let delta = start - s0;
	let keys: Vec<Value> = keys_called(source, "source", "map")?
		.iter()
		.map(|key| {
			let mut k = if matches!(key, Value::Obj(_)) { key.clone() } else { Value::obj::<&str>(vec![]) };
			k.set("id", Value::Str(create_stable_item_id("camera-key")));
			k.set("frame", Value::Num(field(key, "frame") + delta));
			k
		})
		.collect();
	let mut duplicate = create_shot_value(
		Some(&Value::Str(format!("{} copy", js_string(source.get("name"))))),
		Some(&Value::Num(start)),
		Some(&Value::Num(start + duration - 1.0)),
		Some(&Value::Arr(keys)),
		Some(source.get("camera").unwrap_or(&Value::Null)),
	);
	put_extras(&mut duplicate, source);
	Ok(sorted_with(list, duplicate))
}

/// JS `moveCameraKey(keys, keyId, frame)`.
pub fn move_camera_key(keys: Option<&Value>, key_id: Option<&Value>, frame: Option<&Value>) -> Result<Value, String> {
	let (list, _) = require_list(keys, key_id, "cameraKeys")?;
	if list.iter().any(|k| !strict_eq(k.get("id"), key_id) && strict_eq(k.get("frame"), frame)) {
		return Ok(keys.cloned().unwrap());
	}
	let mut out = update_items(list, key_id, |key| {
		let mut next = key.clone();
		match frame {
			Some(f) => next.set("frame", f.clone()),
			None => {
				next.remove("frame");
			}
		}
		next
	});
	sort_by_number(&mut out, "frame");
	Ok(Value::Arr(out))
}

/// JS `removeCameraKey(keys, keyId)`.
pub fn remove_camera_key(keys: Option<&Value>, key_id: Option<&Value>) -> Result<Value, String> {
	let (list, _) = require_list(keys, key_id, "cameraKeys")?;
	Ok(Value::Arr(remove_items(list, key_id)))
}

/// JS `cameraAtFrame(shots, anchor, frame, filmback)`: gaps answer null (free camera).
pub fn camera_at_frame(shots: Option<&Value>, anchor: Option<&Value>, frame: Option<&Value>, filmback: Option<&Value>) -> Result<Value, String> {
	let index = shot_index_at_frame_value(shots, frame);
	if index < 0 {
		return Ok(Value::Null);
	}
	let shot = &as_list(shots).unwrap()[index as usize];
	camera_move_at_value(shot.get("cameraKeys"), anchor, frame, filmback)
}
