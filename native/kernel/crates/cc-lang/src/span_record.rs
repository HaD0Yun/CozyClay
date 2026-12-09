//! The record a thing's `shown(from, to)` writes (crate::run::span_word): the frames it is shown on, as the Studio keeps
//! them, a `vis` track of the thing in a person's installed take (CONTRACT-HUMAN.md 2.2: `spec.raw.objects.<id>.vis`, F
//! bytes, 1 shown, 0 hidden; read by src/object-travel.js trackShown, the effect simulation and every picture).
//!
//! The page writes such a track in one place: the motion install (src/lowvis/studio/install.js) gives a clip prop that
//! the clip hides on some frames (`shown`, the writer's hide / show keys, src/lowvis/engine-simple/prop-keys.js
//! shownAt) a vis track in the take of the character that handles it, `{ pos, quat, vis }` when the take moves it,
//! `{ vis }` alone when it only shows or hides it, and none when it is shown on every frame; the take goes in by the
//! editor action `motion.v4.install`, whose saved source carries the take's scene as the install saw it
//! (src/domains/motion/take-source.js takeSource, src/motion3/scene.js motionScene). This module writes that record,
//! one to one, into the take that holds the thing:
//!
//! - the take whose track of it the Studio reads (the last row in scene order with a track of it: objectTracksOf lets
//!   a later row's track of an id replace an earlier one's), else the first person's (scene order) whose take is a
//!   raw track; a `{ vis }` track of it in any other take is removed, so one take says when it is shown (a moving
//!   track elsewhere is kept as it is);
//! - the track's bytes: 1 on every frame of the take inside a span, else 0; none when every frame is shown;
//! - the take's saved scene made again from the scene's objects, as `motion.v4.install` saves it.
//!
//! What it does not do as `motion.v4.install` would (changes listed in the lane's handoff): the take keeps its
//! `placement` (the install would set the row's place now, which moves the body of a person moved after its take) and
//! its `takeId` (the page writes a random one).
//!
//! The spans are written again at every eval while the script declares them, so a take a later motion installs (which
//! replaces the person's take whole) gets them back at the next eval; the eval says where they are kept (rule 7).

use cc_doc::json::fmt_number;
use cc_doc::math;
use cc_doc::model::Document;
use cc_doc::{ErrorCode, KernelError, KernelResult, Value};

use crate::run::span_word::spans_of;
use crate::run::{Run, State};
use crate::value::Rec;

const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// codec.js toBase64: standard alphabet, `=` padding.
pub fn to_base64(bytes: &[u8]) -> String {
	let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
	for chunk in bytes.chunks(3) {
		let t = (chunk[0] as u32) << 16 | (*chunk.get(1).unwrap_or(&0) as u32) << 8 | *chunk.get(2).unwrap_or(&0) as u32;
		out.push(ABC[(t >> 18) as usize] as char);
		out.push(ABC[((t >> 12) & 63) as usize] as char);
		out.push(if chunk.len() > 1 { ABC[((t >> 6) & 63) as usize] as char } else { '=' });
		out.push(if chunk.len() > 2 { ABC[(t & 63) as usize] as char } else { '=' });
	}
	out
}

/// codec.js fromBase64, None where the JS throws.
pub fn from_base64(text: &str) -> Option<Vec<u8>> {
	let b = text.as_bytes();
	if b.len() % 4 != 0 {
		return None;
	}
	let pad = if text.ends_with("==") { 2 } else if text.ends_with('=') { 1 } else { 0 };
	let len = b.len() / 4 * 3 - pad;
	let mut out = Vec::with_capacity(len);
	for (q, quad) in b.chunks(4).enumerate() {
		let mut t: u32 = 0;
		for (k, ch) in quad.iter().enumerate() {
			let at = q * 4 + k;
			let v = if at >= b.len() - pad { 0 } else { ABC.iter().position(|c| c == ch)? as u32 };
			t = (t << 6) | v;
		}
		for (i, byte) in [(t >> 16) as u8, (t >> 8) as u8, t as u8].into_iter().enumerate() {
			if i == 0 || out.len() < len {
				out.push(byte);
			}
		}
	}
	out.truncate(len);
	Some(out)
}

/// The bytes of a thing shown on `spans` (frames, both ends included) over a take of `frames` frames.
pub fn shown_bytes(spans: &[(f64, f64)], frames: usize) -> Vec<u8> {
	(0..frames).map(|f| spans.iter().any(|(a, b)| *a <= f as f64 && f as f64 <= *b) as u8).collect()
}

// ---------- the take's saved scene (src/motion3/scene.js motionScene, as normalizeTakeSource keeps it) ----------

type M3 = [[f64; 3]; 3];
/// motion3/compiler/math.js rx, ry, rz, mul.
fn rx(d: f64) -> M3 {
	let t = math::rad(d);
	let (c, s) = (math::cos(t), math::sin(t));
	[[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]]
}
fn ry(d: f64) -> M3 {
	let t = math::rad(d);
	let (c, s) = (math::cos(t), math::sin(t));
	[[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]]
}
fn rz(d: f64) -> M3 {
	let t = math::rad(d);
	let (c, s) = (math::cos(t), math::sin(t));
	[[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]]
}
fn mul(x: &M3, y: &M3) -> M3 {
	let mut c = [[0.0; 3]; 3];
	for i in 0..3 {
		for j in 0..3 {
			c[i][j] = x[i][0] * y[0][j] + x[i][1] * y[1][j] + x[i][2] * y[2][j];
		}
	}
	c
}
fn nums(v: &[f64]) -> Value {
	Value::Arr(v.iter().map(|x| Value::num(*x)).collect())
}
/// `o.k ?? d` of a number field (a field that is there and not null is taken as it is).
fn or_num(o: &Value, k: &str, d: f64) -> f64 {
	match o.get(k) {
		None | Some(Value::Null) => d,
		Some(v) => v.as_f64().unwrap_or(f64::NAN),
	}
}
fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}
fn pose_of(o: &Value) -> (Value, Value) {
	let r = mul(&rx(or_num(o, "rotX", 0.0)), &mul(&ry(or_num(o, "rot", 0.0)), &rz(or_num(o, "rotZ", 0.0))));
	(nums(&[or_num(o, "x", 0.0), or_num(o, "y", 0.0), or_num(o, "z", 0.0)]), Value::Arr(r.iter().map(|row| nums(row)).collect()))
}

/// `motionScene(objects)` as a saved take source keeps it: `{ objects, others }` (the groups are rebuilt on reading).
pub fn take_scene(objects: &[Value]) -> Value {
	const NO_BODY: [&str; 3] = ["empty", "plane", "cutout"];
	let id_of = |o: &Value| o.get("id").cloned().unwrap_or(Value::Null);
	// new Map(objects.filter(Boolean).map(o => [o.id, o])): a later record of the same id wins
	let by_id = |id: Option<&Value>| -> Option<&Value> {
		let id = id?;
		objects.iter().rev().find(|o| truthy(Some(o)) && o.get("id").unwrap_or(&Value::Null) == id)
	};
	let mut out: Vec<(String, Value)> = Vec::new();
	let mut others: Vec<(String, Value)> = Vec::new();
	for o in objects {
		if !truthy(Some(o)) || truthy(o.get("hidden")) {
			continue;
		}
		let size = [
			or_num(o.get("footprint").unwrap_or(&Value::Null), "width", 1.0) * or_num(o, "scaleX", 1.0),
			or_num(o, "height", 1.0) * or_num(o, "scaleY", 1.0),
			or_num(o.get("footprint").unwrap_or(&Value::Null), "depth", 1.0) * or_num(o, "scaleZ", 1.0),
		];
		let mut up: Vec<&Value> = Vec::new();
		let mut p = by_id(o.get("parent"));
		while let Some(x) = p {
			if up.iter().any(|y| std::ptr::eq(*y, x)) || truthy(x.get("attach")) {
				break;
			}
			up.push(x);
			p = by_id(x.get("parent"));
		}
		let ancestors = Value::Arr(up.iter().map(|x| id_of(x)).collect());
		let key = match o.get("id") {
			Some(Value::Str(s)) => s.clone(),
			Some(v) => v.to_json(),
			None => "undefined".to_string(),
		};
		let renderer = o.get("renderer").and_then(Value::as_str);
		let mut e: Vec<(&str, Value)> = Vec::new();
		if renderer.is_some_and(|r| NO_BODY.contains(&r)) || !(size[0] > 0.0 && size[1] > 0.0 && size[2] > 0.0) {
			if let Some(r) = o.get("renderer") {
				e.push(("renderer", r.clone()));
			}
			e.push(("ancestors", ancestors));
			if truthy(o.get("grasp")) {
				e.push(("grasp", o.get("grasp").cloned().unwrap_or(Value::Null)));
			}
			set_key(&mut others, key, Value::obj(e));
			continue;
		}
		let (pos, r) = pose_of(o);
		if let Some(n) = o.get("name") {
			e.push(("name", n.clone()));
		}
		if let Some(r) = o.get("renderer") {
			e.push(("renderer", r.clone()));
		}
		e.push(("pos", pos));
		e.push(("R", r));
		e.push(("half", nums(&[size[0] / 2.0, size[1] / 2.0, size[2] / 2.0])));
		e.push(("ancestors", ancestors));
		if !up.is_empty() {
			e.push(("ancestorPoses", Value::Arr(up.iter().map(|x| {
				let (p, r) = pose_of(x);
				Value::obj(vec![("pos", p), ("R", r)])
			}).collect())));
		}
		if truthy(o.get("glow")) {
			e.push(("glow", Value::Bool(true)));
		}
		if truthy(o.get("grasp")) {
			e.push(("grasp", o.get("grasp").cloned().unwrap_or(Value::Null)));
		}
		set_key(&mut out, key, Value::obj(e));
	}
	Value::obj(vec![("objects", Value::Obj(out)), ("others", Value::Obj(others))])
}

/// `out[key] = value` of a JS object: a key already there keeps its place; an integer-like key is ordered first, as
/// a JS object orders it.
fn set_key(fields: &mut Vec<(String, Value)>, key: String, value: Value) {
	match fields.iter_mut().find(|(k, _)| *k == key) {
		Some(slot) => slot.1 = value,
		None => {
			let index = |k: &str| k.parse::<u32>().ok().filter(|n| n.to_string() == k && *n < u32::MAX);
			match index(&key) {
				Some(n) => {
					let at = fields.iter().position(|(k, _)| index(k).is_none_or(|m| m > n)).unwrap_or(fields.len());
					fields.insert(at, (key, value));
				}
				None => fields.push((key, value)),
			}
		}
	}
}

// ---------- the eval's pass ----------

fn raw_of(row: &Value) -> Option<&Value> {
	row.path(&["motionTake", "spec", "raw"]).filter(|r| r.get("objects").map(|o| o.as_obj().is_some()).unwrap_or(true) && r.get("frames").and_then(Value::as_f64).is_some())
}

/// The track of `id` in a row's raw take.
fn track_of<'a>(row: &'a Value, id: &str) -> Option<&'a Value> {
	raw_of(row)?.get("objects")?.get(id)
}

/// Writes, for every declared thing whose declaration says spans now or said them at the earlier eval, the vis track
/// the spans give into the take that holds the thing (module doc), when the document does not hold it already. The
/// names written are added to `changed` (taken out of `same`); each says in `notes` where its spans are kept.
#[allow(clippy::too_many_arguments)]
pub fn apply(doc: &mut Document, bound: &[(String, String)], run: &Run, state: &State, changed: &mut Vec<String>, same: &mut Vec<String>, notes: &mut Vec<String>) -> KernelResult<()> {
	for (name, decl) in &run.decls.items {
		let Rec::Thing(t) = &*decl.value else { continue };
		let now = spans_of(&t.look);
		let before = match state.decls.get(name).map(|d| &*d.value) {
			Some(Rec::Thing(was)) => spans_of(&was.look),
			_ => Vec::new(),
		};
		if now.is_empty() && (before.is_empty() || !run.touched.contains(name)) {
			continue;
		}
		let Some(id) = bound.iter().find(|(n, _)| n == name).map(|(_, id)| id.clone()) else { continue };
		let rows: Vec<Value> = doc.scene().and_then(|s| s.path(&["stage", "characters"])).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
		// the track the Studio reads: objectTracksOf lets a later row's track of an id replace an earlier one's
		let read = rows.iter().rposition(|r| track_of(r, &id).is_some());
		let first = rows.iter().position(|r| raw_of(r).is_some());
		let Some(at) = read.or(first) else {
			if !now.is_empty() {
				notes.push(format!("{name}: shown({}) is not stored: the Studio keeps when a thing is shown in a person's take, and no person here has one yet; the first eval after a motion is installed writes it, and until then every picture shows {name} on every frame", spans_text(&now)));
			}
			continue;
		};
		let frames = raw_of(&rows[at]).and_then(|r| r.get("frames")).and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as usize;
		let bytes = (!now.is_empty()).then(|| shown_bytes(&now, frames)).filter(|b| b.iter().any(|v| *v == 0));
		let objects: Vec<Value> = doc.scene().and_then(|s| s.get("objects")).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
		let mut wrote = false;
		let chars = doc
			.scene_mut()
			.and_then(|s| s.get_mut("stage"))
			.and_then(|s| s.get_mut("characters"))
			.and_then(Value::as_arr_mut)
			.ok_or_else(|| KernelError::new(ErrorCode::InvalidDocument, "the stage has no characters list"))?;
		for (i, row) in chars.iter_mut().enumerate() {
			let Some(old) = track_of(row, &id).cloned().or_else(|| (i == at).then_some(Value::Null)) else { continue };
			let new = if i == at { track_with(&old, bytes.as_deref()) } else if old.get("pos").is_some() { Some(old.clone()) } else { None };
			if new.as_ref() == Some(&old) || (new.is_none() && old.is_null()) {
				continue;
			}
			let Some(take) = row.get_mut("motionTake") else { continue };
			if let Some(objects_of) = take.get_mut("spec").and_then(|s| s.get_mut("raw")).and_then(|r| {
				if r.get("objects").is_none() {
					r.set("objects", Value::obj(Vec::<(&str, Value)>::new()));
				}
				r.get_mut("objects")
			}) {
				match new {
					Some(track) => objects_of.set(&id, track),
					None => {
						objects_of.remove(&id);
					}
				}
			}
			take.set("scene", take_scene(&objects));
			wrote = true;
		}
		if wrote {
			if let Some(i) = same.iter().position(|n| n == name) {
				same.remove(i);
			}
			if !changed.contains(name) {
				changed.push(name.clone());
			}
		}
		if wrote || run.touched.contains(name) {
			let person = rows[at].get("id").and_then(Value::as_str).unwrap_or("");
			let who = bound.iter().find(|(_, i)| i == person).map(|(n, _)| n.clone()).unwrap_or_else(|| person.to_string());
			notes.push(match &bytes {
				None if now.is_empty() => format!("{name}: shown on every frame again (its spans are gone from {who}'s take)"),
				None => format!("{name}: shown({}) covers every frame of {who}'s take ({frames} frames): shown throughout", spans_text(&now)),
				Some(b) if !b.contains(&1) => format!(
					"{name}: shown({}) starts after the last frame ({}) of {who}'s take, which holds when it is shown: it is hidden on every frame; the Studio keeps this in the take, so a motion installed on {who} later replaces it, and the next eval writes it again",
					spans_text(&now),
					frames.saturating_sub(1)
				),
				Some(b) => format!(
					"{name}: shown on frames {} of {who}'s take ({frames} frames), hidden on the others{}; the Studio keeps this in the take, so a motion installed on {who} later replaces it, and the next eval writes it again",
					runs_text(b),
					if b.last() == Some(&0) { "; after the take's last frame it stays hidden" } else { "; after the take's last frame it stays shown" }
				),
			});
		}
	}
	Ok(())
}

/// The track a take holds of the thing with `vis` set to `bytes` (none: no vis); None when nothing is left.
fn track_with(old: &Value, bytes: Option<&[u8]>) -> Option<Value> {
	let mut fields: Vec<(String, Value)> = old.as_obj().map(<[(String, Value)]>::to_vec).unwrap_or_default();
	fields.retain(|(k, _)| k != "vis");
	if let Some(b) = bytes {
		fields.push(("vis".to_string(), Value::str(to_base64(b))));
	}
	(!fields.is_empty()).then_some(Value::Obj(fields))
}

fn spans_text(spans: &[(f64, f64)]) -> String {
	spans.iter().map(|(a, b)| format!("{}, {}", fmt_number(*a), fmt_number(*b))).collect::<Vec<_>>().join("), shown(")
}

/// "72-144, 200-210": the runs of shown frames.
fn runs_text(bytes: &[u8]) -> String {
	let mut runs: Vec<String> = Vec::new();
	let mut f = 0;
	while f < bytes.len() {
		if bytes[f] == 1 {
			let start = f;
			while f + 1 < bytes.len() && bytes[f + 1] == 1 {
				f += 1;
			}
			runs.push(if start == f { format!("{start}") } else { format!("{start}-{f}") });
		}
		f += 1;
	}
	if runs.is_empty() {
		"none".to_string()
	} else {
		runs.join(", ")
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn base64_as_the_codec() {
		for n in 0..10usize {
			let bytes: Vec<u8> = (0..n).map(|i| (i % 2) as u8).collect();
			assert_eq!(from_base64(&to_base64(&bytes)).unwrap(), bytes);
		}
		assert_eq!(to_base64(&[1, 1, 0]), "AQEA");
		assert_eq!(to_base64(&[1]), "AQ==");
	}

	#[test]
	fn bytes_of_spans() {
		assert_eq!(shown_bytes(&[(1.0, 2.0)], 5), vec![0, 1, 1, 0, 0]);
		assert_eq!(shown_bytes(&[(0.0, 0.0), (3.0, 99.0)], 5), vec![1, 0, 0, 1, 1]);
		assert_eq!(runs_text(&[0, 1, 1, 0, 1]), "1-2, 4");
	}
}
