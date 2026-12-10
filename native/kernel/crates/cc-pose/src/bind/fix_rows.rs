//! The fix rows and the key bar's Fill on the kernel (tr-ik): what the page ran on the JS motion owner for the
//! timeline's part rows (motion/TimelineFixIslands.jsx), the Fix tools (shell/FixTools.jsx) and the key bar's Fill
//! (shell/PoseKeyBar.jsx).
//!
//! - A part's dot dragged, copied, removed, or a rest key added: domains/motion/fix-islands.js `moveFixKey`,
//!   `removeFixKey`, `addRestKey` (ported in `m::domains_motion_fix_islands`), each one undo entry of the motion owner.
//! - Merge: fix-islands.js `mergeFixKeys(owner, characterId, part)`, ported here: the fix keys of one part (or all)
//!   written into the take itself as a baked patch (motion3/take-baked.js sourcePatch) and cleared from the row.
//! - Fill's hand-over: motion/pose-fill.js `poseKeysSpec` on the character's live rig posed at each keyed frame
//!   (`m::motion_pose_fill`); the spec goes back to the page, which runs `motion.fill` with it.
//!
//! Each is a press in the `pose` method's drag form (`drag.after`), run on the Editor of `super::session` like the
//! other panel presses (`super::rest::Control`). What a press answers (Merge's counts, Fill's spec) comes back in the
//! receipt's output (`merged`, `fillSpec`).
use super::rigs::{hold, restore, with_live};
use crate::m::domains_motion::{js, Motion, PResult, ProtocolError};
use crate::m::domains_motion_fix_islands::{add_rest_key, move_fix_key, remove_fix_key};
use crate::m::motion_fix_keys::{is_fix_key, is_rest_key};
use crate::m::motion_fix_weight::part_of;
use crate::m::motion_pose_fill::{channels_of_rig, pose_keys_spec, PoseFillHost};
use crate::trace::{Res, TVal, Thrown};
use cc_doc::json::Value;
use std::cell::RefCell;
use std::sync::Arc as Rc;

thread_local! {
	/// What the presses of the running drag answered, for the receipt's output.
	static OUTPUT: RefCell<Vec<(&'static str, Value)>> = const { RefCell::new(Vec::new()) };
}

/// What the presses answered since the last take (Merge: `merged`, Fill: `fillSpec`), emptied.
pub fn take_output() -> Vec<(&'static str, Value)> {
	OUTPUT.with(|o| std::mem::take(&mut *o.borrow_mut()))
}

fn answer(key: &'static str, value: Value) {
	OUTPUT.with(|o| {
		let mut o = o.borrow_mut();
		o.retain(|(k, _)| *k != key);
		o.push((key, value));
	});
}

/// A press on a fix row, the Fix tools' Merge or the key bar's Fill.
#[derive(Clone, Debug, PartialEq)]
pub enum FixPress {
	/// `{ fixKey: { op: "move" | "copy", part, from, to } }`: moveFixKey(owner, id, part, from, to, copy).
	Move { part: String, from: f64, to: f64, copy: bool },
	/// `{ fixKey: { op: "remove", part, frame } }`: removeFixKey.
	Remove { part: String, frame: f64 },
	/// `{ fixKey: { op: "rest", part, frame } }`: addRestKey.
	Rest { part: String, frame: f64 },
	/// `{ mergeFix: { part } }` (part null: every part): mergeFixKeys; the receipt's `merged` is { merged, left }.
	Merge { part: Option<String> },
	/// `{ fillSpec: { frameCount } }`: poseKeysSpec of the active character; the receipt's `fillSpec` is
	/// { spec, frames, keyed }.
	Fill { frame_count: f64 },
}

impl FixPress {
	pub fn from_value(v: &Value) -> Option<FixPress> {
		if let Some(k) = v.get("fixKey") {
			let part = k.get("part")?.as_str()?.to_string();
			let num = |n: &str| k.get(n).and_then(Value::as_f64);
			return match k.get("op")?.as_str()? {
				"move" => Some(FixPress::Move { part, from: num("from")?, to: num("to")?, copy: false }),
				"copy" => Some(FixPress::Move { part, from: num("from")?, to: num("to")?, copy: true }),
				"remove" => Some(FixPress::Remove { part, frame: num("frame")? }),
				"rest" => Some(FixPress::Rest { part, frame: num("frame")? }),
				_ => None,
			};
		}
		if let Some(m) = v.get("mergeFix") {
			return Some(FixPress::Merge { part: m.get("part").and_then(Value::as_str).map(str::to_string) });
		}
		let f = v.get("fillSpec")?;
		Some(FixPress::Fill { frame_count: f.get("frameCount").and_then(Value::as_f64)? })
	}
	pub fn to_value(&self) -> Value {
		let key = |op: &str, part: &str, rest: Vec<(&'static str, f64)>| {
			let mut f = vec![("op", Value::str(op)), ("part", Value::str(part))];
			f.extend(rest.into_iter().map(|(k, x)| (k, Value::Num(x))));
			Value::obj(vec![("fixKey", Value::obj(f))])
		};
		match self {
			FixPress::Move { part, from, to, copy } => key(if *copy { "copy" } else { "move" }, part, vec![("from", *from), ("to", *to)]),
			FixPress::Remove { part, frame } => key("remove", part, vec![("frame", *frame)]),
			FixPress::Rest { part, frame } => key("rest", part, vec![("frame", *frame)]),
			FixPress::Merge { part } => Value::obj(vec![("mergeFix", Value::obj(vec![("part", part.as_deref().map(Value::str).unwrap_or(Value::Null))]))]),
			FixPress::Fill { frame_count } => Value::obj(vec![("fillSpec", Value::obj(vec![("frameCount", Value::Num(*frame_count))]))]),
		}
	}
	/// Merge and Fill pose the live rig Pose mode resolves; a dot's edit is a key edit alone.
	pub fn needs_pose_mode(&self) -> bool {
		matches!(self, FixPress::Merge { .. } | FixPress::Fill { .. })
	}
	/// Runs the press on the motion domain's controller.
	pub fn run(&self, m: &mut Motion) -> PResult<()> {
		let id = TVal::Str(m.domain.host.active_char_id().unwrap_or_default());
		match self {
			FixPress::Move { part, from, to, copy } => super::drag::with_fix_host(m, |h| move_fix_key(h, &id, &js::s(part), *from, *to, *copy)).map(|_| ()).map_err(thrown),
			FixPress::Remove { part, frame } => super::drag::with_fix_host(m, |h| remove_fix_key(h, &id, &js::s(part), *frame)).map(|_| ()).map_err(thrown),
			FixPress::Rest { part, frame } => super::drag::with_fix_host(m, |h| add_rest_key(h, &id, &js::s(part), *frame)).map(|_| ()).map_err(thrown),
			FixPress::Merge { part } => {
				let (merged, left) = merge_fix_keys(m, id.str(), part.as_deref())?;
				answer("merged", Value::obj(vec![("merged", Value::Num(merged)), ("left", Value::Num(left))]));
				Ok(())
			}
			FixPress::Fill { frame_count } => {
				let spec = fill_spec(m, id.str(), *frame_count)?;
				answer("fillSpec", js::to_json(&spec));
				Ok(())
			}
		}
	}
}

fn thrown(t: Thrown) -> ProtocolError {
	ProtocolError::new(t.code.as_deref().unwrap_or(&t.name), t.message)
}

// ---- Merge (fix-islands.js mergeFixKeys) ----

/// The decoded keys' entries: frame -> Map(track -> key).
fn entries(keys: &TVal) -> &[(TVal, TVal)] {
	js::map_entries(keys)
}

/// `setAt(keys, frame, track, key)`.
fn set_at(keys: &mut TVal, frame: &TVal, track: &TVal, key: TVal) {
	if !js::map_has(keys, frame) {
		js::map_set(keys, frame.clone(), TVal::Map(Vec::new()));
	}
	if let Some(entry) = js::map_get_mut(keys, frame) {
		js::map_set(entry, track.clone(), key);
	}
}

/// `framesOf(keys, track)`: the frames `track` has a key on, in order.
fn frames_of(keys: &TVal, track: &str) -> Vec<f64> {
	let t = js::s(track);
	let mut out: Vec<f64> = entries(keys).iter().filter(|(_, e)| js::map_has(e, &t)).map(|(f, _)| f.num()).collect();
	out.sort_by(|a, b| (a - b).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	out
}

fn key_at<'a>(keys: &'a TVal, frame: f64, track: &str) -> Option<&'a TVal> {
	js::map_get(keys, &TVal::Num(frame)).and_then(|e| js::map_get(e, &js::s(track)))
}

/// `poses(map)`: per frame, how many parts have a pose fix key there (of `part`, or of any part), summed.
fn pose_count(keys: &TVal, part: Option<&str>) -> f64 {
	entries(keys)
		.iter()
		.map(|(_, entry)| {
			let mut parts: Vec<&str> = Vec::new();
			for (track, key) in entries(entry) {
				let p = part_of(track.str());
				if is_fix_key(key) && !is_rest_key(key) && part.is_none_or(|w| p == w) && !parts.contains(&p) {
					parts.push(p);
				}
			}
			parts.len() as f64
		})
		.sum()
}

/// motion3/playback.js `controlBones(rig, names).bones`: per take bone name, the rig's first bone of that normalized
/// name (or one whose normalized name ends with it), in traverse order; None where the rig has none.
fn control_bones(rig: &crate::types::Rig, names: &[String]) -> Vec<Option<usize>> {
	use crate::m::poses::{normalize_bone_name, traverse};
	let mut first: Vec<(String, usize)> = Vec::new();
	for i in traverse(rig, 0) {
		if rig.nodes[i].kind != crate::types::NodeKind::Bone {
			continue;
		}
		let n = normalize_bone_name(&rig.nodes[i].name).str().to_string();
		if !first.iter().any(|(k, _)| *k == n) {
			first.push((n, i));
		}
	}
	names
		.iter()
		.map(|name| {
			let target = normalize_bone_name(name).str().to_string();
			first.iter().find(|(n, _)| *n == target || n.ends_with(&target)).map(|(_, b)| *b)
		})
		.collect()
}

fn floats(v: &TVal) -> Vec<f64> {
	match v {
		TVal::Typed(_, d) => d.to_vec(),
		TVal::Arr(a) => a.iter().map(TVal::num).collect(),
		_ => Vec::new(),
	}
}

/// A Float32Array of `v` (every number stored as the JS stores it: rounded to f32).
fn f32_array(v: &[f64]) -> TVal {
	TVal::Typed("Float32Array".into(), Rc::new(v.iter().map(|x| *x as f32 as f64).collect()))
}

/// `mergeFixKeys(owner, characterId, part)`: the fix keys of `part` (None: every part) written into the take itself;
/// answers (merged, left): how many pose keys went in / stayed. One undo entry.
pub fn merge_fix_keys(m: &mut Motion, id: &str, part: Option<&str>) -> PResult<(f64, f64)> {
	let state = m.domain.host.ik_states().iter().find(|(k, _)| k == id).map(|(_, s)| s.clone()).unwrap_or(TVal::Undef);
	let take = m.domain.motion_for(id);
	let layer = m.domain.layer(id);
	let keys = m.domain.lanes.decode_motion_keys(layer.get("ikKeys"));
	let total = pose_count(&keys, part);
	let take = match take {
		Some(t) if t.get("schema").str() == "cozyclay.take.v3" => t,
		_ => return Ok((0.0, total)),
	};
	if !state.get("rig").truthy() || !state.get("chains").truthy() || total == 0.0 {
		return Ok((0.0, total));
	}
	let names: Vec<String> = js::arr(take.get("bones")).iter().map(|n| n.str().to_string()).collect();
	let Some((bones, ik)) = with_live(id, |l| (control_bones(&l.rig, &names), l.ik.clone())) else { return Ok((0.0, total)) };
	let hips = names.iter().position(|n| n == "Hips");
	let carried: Vec<usize> = bones.iter().flatten().copied().collect();
	let last = take.get("frames").num() - 1.0;
	// bonesOf(track): a chain's three bones, else an FK joint's bone
	let bones_of = |track: &str| -> Option<Vec<usize>> {
		let ik = ik.as_ref()?;
		if let Some(c) = ik.chains.iter().find(|c| c.track == track) {
			return Some(c.bones.to_vec());
		}
		ik.fk_joints.iter().find(|j| j.track == track).map(|j| vec![j.bone])
	};
	let mut all: Vec<String> = Vec::new();
	for (_, entry) in entries(&keys) {
		for (track, _) in entries(entry) {
			if !all.iter().any(|t| t == track.str()) {
				all.push(track.str().to_string());
			}
		}
	}
	let tracks: Vec<String> = all
		.into_iter()
		.filter(|t| {
			part.is_none_or(|w| part_of(t) == w)
				&& frames_of(&keys, t).iter().all(|f| key_at(&keys, *f, t).is_some_and(is_fix_key))
				&& bones_of(t).is_some_and(|b| b.iter().all(|x| carried.contains(x)))
		})
		.collect();
	// the keys that merge, alone in a scratch key map: the pose they give is what gets written
	let (mut only, mut rest) = (TVal::Map(Vec::new()), TVal::Map(Vec::new()));
	for (at, entry) in entries(&keys) {
		for (track, key) in entries(entry) {
			let into = if tracks.iter().any(|t| t == track.str()) { &mut only } else { &mut rest };
			set_at(into, at, track, key.clone());
		}
	}
	let merged = pose_count(&only, part);
	let left = total - merged;
	if merged == 0.0 {
		return Ok((merged, left));
	}
	// a track whose first (last) key is a pose key holds that pose back to the take's first (on to its last) frame
	let (mut start, mut end) = (f64::INFINITY, f64::NEG_INFINITY);
	for t in &tracks {
		let frames = frames_of(&only, t);
		let (Some(&a), Some(&z)) = (frames.first(), frames.last()) else { continue };
		start = start.min(if key_at(&only, a, t).is_some_and(is_rest_key) { a } else { 0.0 });
		end = end.max(if key_at(&only, z, t).is_some_and(is_rest_key) { z } else { last });
	}
	start = start.max(0.0);
	end = end.min(last);
	let b_count = bones.len();
	let count = (end - start + 1.0).max(0.0) as usize;
	let (take_rot, take_hips) = (floats(take.get("rot")), floats(take.get("hips")));
	let (mut rot, mut pos) = (vec![0.0f64; count * b_count * 4], vec![0.0f64; count * 3]);
	let held = hold(id);
	let saved = ["keys", "tracked", "fixView"].map(|k| (k, state.get(k).clone()));
	let set_state = |m: &mut Motion, fields: &[(&str, TVal)]| {
		if let Some((_, s)) = m.domain.host.ik_states().iter_mut().find(|(k, _)| k == id) {
			for (k, v) in fields {
				js::set(s, k, v.clone());
			}
		}
	};
	let tracked = TVal::Set(tracks.iter().map(|t| js::s(t)).collect());
	set_state(m, &[("keys", only.clone()), ("tracked", tracked), ("fixView", js::s("fixed"))]);
	let mut f = start;
	while f <= end {
		crate::m::domains_motion_pose_keys::pose_rig_at(&mut m.domain, id, f);
		let (fi, ri) = (f as usize, (f - start) as usize);
		with_live(id, |l| {
			for (b, bone) in bones.iter().enumerate() {
				let i = (ri * b_count + b) * 4;
				match bone {
					Some(n) => rot[i..i + 4].copy_from_slice(&l.rig.nodes[*n].quaternion),
					None => {
						let j = (fi * b_count + b) * 4;
						for k in 0..4 {
							rot[i + k] = take_rot.get(j + k).copied().unwrap_or(f64::NAN);
						}
					}
				}
			}
			match hips.and_then(|h| bones[h]) {
				Some(n) => {
					for k in 0..3 {
						pos[ri * 3 + k] = l.rig.nodes[n].position[k] / 100.0;
					}
				}
				None => {
					for k in 0..3 {
						pos[ri * 3 + k] = take_hips.get(fi * 3 + k).copied().unwrap_or(f64::NAN);
					}
				}
			}
		});
		f += 1.0;
	}
	set_state(m, &saved);
	restore(id, held);
	// the Float32Arrays the JS writes into
	for x in rot.iter_mut().chain(pos.iter_mut()) {
		*x = *x as f32 as f64;
	}
	let s = start as usize;
	// only the bones (and the hips) the keys moved go into the patch
	let moved = |b: usize| {
		(0..count).any(|r| {
			let (i, j) = ((r * b_count + b) * 4, ((r + s) * b_count + b) * 4);
			let tr = |k: usize| take_rot.get(j + k).copied().unwrap_or(f64::NAN);
			1.0 - (rot[i] * tr(0) + rot[i + 1] * tr(1) + rot[i + 2] * tr(2) + rot[i + 3] * tr(3)).abs() > 1e-10
		})
	};
	let changed: Vec<usize> = (0..b_count).filter(|b| moved(*b)).collect();
	let hips_moved = (0..count * 3).any(|i| (pos[i] - take_hips.get(s * 3 + i).copied().unwrap_or(f64::NAN)).abs() > 1e-6);
	let mut picked = vec![0.0f64; count * changed.len() * 4];
	for r in 0..count {
		for (j, b) in changed.iter().enumerate() {
			let (from, to) = ((r * b_count + b) * 4, (r * changed.len() + j) * 4);
			picked[to..to + 4].copy_from_slice(&rot[from..from + 4]);
		}
	}
	// the patch lives in the take's source frames, before its timing edit (cut, speed), so a later edit carries it along
	let patch = if !changed.is_empty() || hips_moved {
		let source = js::obj(vec![
			("bones", TVal::Arr(changed.iter().map(|b| js::s(&names[*b])).collect())),
			("start", js::n(start)),
			("end", js::n(end)),
			("rot", f32_array(&picked)),
			("hips", if hips_moved { f32_array(&pos) } else { TVal::Null }),
		]);
		let edit = layer.get("take").get("edit");
		let edit = if edit.is_nullish() { TVal::Null } else { edit.clone() };
		let frames = m.domain.full_motion_for(id).map(|t| t.get("frameCount").clone()).filter(|v| !v.is_nullish()).unwrap_or_else(|| take.get("frameCount").clone());
		Some(crate::m::motion3_take_baked::source_patch(&source, &edit, frames.num()))
	} else {
		None
	};
	let with_patch = |d: &TVal| -> TVal {
		match (&patch, d.truthy()) {
			(Some(p), true) => {
				let mut baked: Vec<TVal> = js::arr(d.get("baked")).to_vec();
				baked.push(p.clone());
				js::with(d, vec![("baked", TVal::Arr(baked))])
			}
			_ => d.clone(),
		}
	};
	let encoded = m.domain.lanes.encode_motion_keys(&rest);
	let (take_d, full_d) = (with_patch(layer.get("take")), with_patch(layer.get("fullTake")));
	let session = m.domain.begin_action(None)?;
	match m.domain.run_in(session, |d| d.write_layer(id, vec![("ikKeys", encoded), ("take", take_d), ("fullTake", full_d)]).map(|_| ())) {
		Ok(()) => {
			m.domain.commit_action(session)?;
		}
		Err(e) => {
			m.domain.cancel_action(session);
			return Err(e);
		}
	}
	Ok((merged, left))
}

// ---- Fill's hand-over (motion/pose-fill.js poseKeysSpec) ----

/// poseKeysSpec's Studio: the compiler skeleton, and each keyed frame read off the live rig posed there (poseRigAt).
struct FillOver<'a> {
	m: &'a mut Motion,
	id: String,
}

impl PoseFillHost for FillOver<'_> {
	fn skeleton_for(&mut self, model: &TVal) -> TVal {
		crate::m::motion3_rigs_index::skeleton_for(model.str())
	}
	fn channels_at(&mut self, f: f64, sk: &TVal, place: Option<[f64; 3]>) -> Res<TVal> {
		let posed = crate::m::domains_motion_pose_keys::pose_rig_at(&mut self.m.domain, &self.id, f).is_some();
		if !posed {
			return channels_of_rig(None, sk, place);
		}
		with_live(&self.id, |l| channels_of_rig(Some(&l.rig), sk, place)).unwrap_or_else(|| channels_of_rig(None, sk, place))
	}
}

/// PoseKeyBar's fill: poseKeysSpec({ entry, ikKeys, take, frameCount, poseRigAt }) of character `id`; the live rig is
/// put back as it stood (the JS's owner.project()).
pub fn fill_spec(m: &mut Motion, id: &str, frame_count: f64) -> PResult<TVal> {
	let rows = m.domain.host.cast_rows();
	let entry = js::arr(&rows).iter().find(|r| r.get("id").str() == id).cloned().unwrap_or(TVal::Undef);
	let ik_keys = m.domain.layer(id).get("ikKeys").clone();
	let take = m.domain.motion_for(id).map(|t| (*t).clone()).unwrap_or(TVal::Undef);
	let held = hold(id);
	let out = pose_keys_spec(&mut FillOver { m, id: id.to_string() }, &entry, &ik_keys, &take, frame_count);
	restore(id, held);
	out.map_err(thrown)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn v(s: &str) -> Value {
		cc_doc::json::parse(s).unwrap()
	}

	#[test]
	fn presses_read_as_the_page_sends_them() {
		let cases = [
			(r#"{"fixKey":{"op":"move","part":"leftArm","from":10,"to":14}}"#, FixPress::Move { part: "leftArm".into(), from: 10.0, to: 14.0, copy: false }),
			(r#"{"fixKey":{"op":"copy","part":"head","from":3,"to":1}}"#, FixPress::Move { part: "head".into(), from: 3.0, to: 1.0, copy: true }),
			(r#"{"fixKey":{"op":"remove","part":"torso","frame":7}}"#, FixPress::Remove { part: "torso".into(), frame: 7.0 }),
			(r#"{"fixKey":{"op":"rest","part":"rightLeg","frame":2}}"#, FixPress::Rest { part: "rightLeg".into(), frame: 2.0 }),
			(r#"{"mergeFix":{"part":null}}"#, FixPress::Merge { part: None }),
			(r#"{"mergeFix":{"part":"leftLeg"}}"#, FixPress::Merge { part: Some("leftLeg".into()) }),
			(r#"{"fillSpec":{"frameCount":96}}"#, FixPress::Fill { frame_count: 96.0 }),
		];
		for (text, press) in cases {
			assert_eq!(FixPress::from_value(&v(text)), Some(press.clone()), "{text}");
			assert_eq!(FixPress::from_value(&press.to_value()), Some(press));
		}
		assert_eq!(FixPress::from_value(&v(r#"{"fixKey":{"op":"spin","part":"head","frame":1}}"#)), None);
		assert_eq!(FixPress::from_value(&v(r#"{"moveKey":[1,2]}"#)), None);
		assert!(FixPress::Merge { part: None }.needs_pose_mode());
		assert!(!FixPress::Remove { part: "head".into(), frame: 1.0 }.needs_pose_mode());
	}

	fn key(fix: &str) -> TVal {
		js::from_json(&v(&format!(r#"{{"q":null,"p":null,"fix":{fix}}}"#)))
	}

	#[test]
	fn pose_count_counts_parts_with_a_pose_key_per_frame() {
		// fix-islands.js poses(): frame 4 has two left-arm tracks (one part) and the head; frame 9 a rest key only
		let entry = |tracks: Vec<(&str, TVal)>| TVal::Map(tracks.into_iter().map(|(t, k)| (js::s(t), k)).collect());
		let keys = TVal::Map(vec![
			(TVal::Num(4.0), entry(vec![("leftHand", key(r#"{"id":"fix-a","kf":true}"#)), ("leftShoulder", key(r#"{"id":"fix-a","kf":true}"#)), ("head", key(r#"{"id":"fix-a","kf":true}"#))])),
			(TVal::Num(9.0), entry(vec![("leftHand", key(r#"{"id":"fix-a","kf":true,"rest":true}"#))])),
		]);
		assert_eq!(pose_count(&keys, None), 2.0);
		assert_eq!(pose_count(&keys, Some("leftArm")), 1.0);
		assert_eq!(pose_count(&keys, Some("torso")), 0.0);
		assert_eq!(frames_of(&keys, "leftHand"), vec![4.0, 9.0]);
		assert!(key_at(&keys, 9.0, "leftHand").is_some_and(is_rest_key));
	}
}
