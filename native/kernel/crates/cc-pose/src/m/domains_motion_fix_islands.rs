//! Port of `src/domains/motion/fix-islands.js` (166 lines at 7ce50923), lane pose-take: fix keys on an installed take,
//! for the motion owner and the timeline's part rows. A pose drag at a frame (Fix mode on) keys only the parts it moved,
//! as fix keys (motion/fix-keys.js); the first key on a track gets a rest key KEY_EASE frames each side, so one drag is
//! one correction that eases in and out; after that every edit is one key: move it, copy it, remove it. Each edit is
//! one undo entry of the motion owner, which the host (`FixHost`) holds.
//!
//! Changed (PORT-pose.md, the owner's policy): a fix id is `fix-` and six base-36 characters as in the JS, drawn by the
//! port's own generator (`seed_fix_ids`) instead of Math.random, and never one the character's keys already use. A fix
//! id only names its fix within the project; the trace check compares ids by the order they first appear in.
//!
//! Not ported: mergeFixKeys (Merge: poses the live rig at every frame the keys reach through the motion owner, the
//! fix weights' holdBones and the playback's controlBones of other lanes; no run reached it).
use super::domains_motion_motion_intent_codec::try_encode_motion_keys;
use super::domains_motion_motion_range_pin_rules::ko;
use super::motion3_take_edit::js;
use crate::trace::{self, Call, Res, TVal};
use std::cell::Cell;

/// motion/fix-keys.js KEY_EASE: the frames a first fix key eases in and out over.
pub const KEY_EASE: f64 = 6.0;

/// fix-keys.js `isFixKey(key)` (lane pose-ik; the same one line).
fn is_fix_key(key: Option<&TVal>) -> bool {
	key.is_some_and(|k| k.get("fix").get("kf").truthy())
}
/// fix-keys.js `isRestKey(key)`.
fn is_rest_key(key: Option<&TVal>) -> bool {
	key.is_some_and(|k| k.get("fix").get("kf").truthy() && k.get("fix").get("rest").truthy())
}
/// fix-weight.js `partOf(track)` (lane pose-ik, a stub on this branch): the recorded answer under a trace check, else
/// this small copy of its one line (the join routes it to the pose-ik port).
fn part_of(track: &str) -> TVal {
	trace::answer("motion/fix-weight.js#partOf").unwrap_or_else(|| {
		let part = match track {
			"neck" | "head" => "head",
			"hips" | "spine" | "chest" => "torso",
			"leftFoot" | "leftKnee" => "leftLeg",
			"rightFoot" | "rightKnee" => "rightLeg",
			t if t.starts_with("left") => "leftArm",
			t if t.starts_with("right") => "rightArm",
			_ => "other",
		};
		TVal::Str(part.into())
	})
}

thread_local! {
	static RNG: Cell<u64> = const { Cell::new(0x9e37_79b9_7f4a_7c15) };
}

/// Seeds the fix id generator (the binding hands it entropy of the page or the process).
pub fn seed_fix_ids(seed: u64) {
	RNG.with(|r| r.set(if seed == 0 { 0x9e37_79b9_7f4a_7c15 } else { seed }));
}

fn draw() -> u64 {
	RNG.with(|r| {
		// xorshift64*
		let mut x = r.get();
		x ^= x >> 12;
		x ^= x << 25;
		x ^= x >> 27;
		r.set(x);
		x.wrapping_mul(0x2545_f491_4f6c_dd1d)
	})
}

/// Every fix id the keys hold.
fn fix_ids(keys: &TVal) -> Vec<String> {
	let mut out = Vec::new();
	for (_, entry) in map_entries(keys) {
		for (_, key) in map_entries(entry) {
			if let TVal::Str(id) = key.get("fix").get("id") {
				out.push(id.clone());
			}
		}
	}
	out
}

/// `newId()`: `fix-` and six base-36 characters, not among `taken`.
fn new_id(taken: &[String]) -> String {
	const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
	loop {
		let mut n = draw();
		let mut id = String::from("fix-");
		for _ in 0..6 {
			id.push(DIGITS[(n % 36) as usize] as char);
			n /= 36;
		}
		if !taken.contains(&id) {
			return id;
		}
	}
}

// ---- the decoded keys: Map(frame -> Map(track -> key)) ----

fn map_entries(m: &TVal) -> &[(TVal, TVal)] {
	match m {
		TVal::Map(e) => e,
		_ => &[],
	}
}
fn map_get<'a>(m: &'a TVal, k: &TVal) -> Option<&'a TVal> {
	map_entries(m).iter().find(|(x, _)| x == k).map(|(_, v)| v)
}
fn map_get_mut<'a>(m: &'a mut TVal, k: &TVal) -> Option<&'a mut TVal> {
	match m {
		TVal::Map(e) => e.iter_mut().find(|(x, _)| x == k).map(|(_, v)| v),
		_ => None,
	}
}
fn map_set(m: &mut TVal, k: TVal, v: TVal) {
	if let TVal::Map(e) = m {
		match e.iter_mut().find(|(x, _)| *x == k) {
			Some(slot) => slot.1 = v,
			None => e.push((k, v)),
		}
	}
}
fn key_at<'a>(keys: &'a TVal, frame: f64, track: &str) -> Option<&'a TVal> {
	map_get(keys, &TVal::Num(frame)).and_then(|e| map_get(e, &TVal::Str(track.into())))
}
fn has(keys: &TVal, frame: f64, track: &str) -> bool {
	key_at(keys, frame, track).is_some()
}
/// `setAt(keys, frame, track, key)`.
fn set_at(keys: &mut TVal, frame: f64, track: &str, key: TVal) {
	let f = TVal::Num(frame);
	if map_get(keys, &f).is_none() {
		map_set(keys, f.clone(), TVal::Map(Vec::new()));
	}
	if let Some(entry) = map_get_mut(keys, &f) {
		map_set(entry, TVal::Str(track.into()), key);
	}
}
/// `dropAt(keys, frame, track)`.
fn drop_at(keys: &mut TVal, frame: f64, track: &str) {
	let f = TVal::Num(frame);
	let Some(TVal::Map(entry)) = map_get_mut(keys, &f) else { return };
	let before = entry.len();
	entry.retain(|(k, _)| k != &TVal::Str(track.into()));
	if entry.len() == before {
		return;
	}
	if entry.is_empty() {
		if let TVal::Map(e) = keys {
			e.retain(|(k, _)| k != &f);
		}
	}
}
/// `framesOf(keys, track)`: the frames `track` has a key on, in order.
fn frames_of(keys: &TVal, track: &str) -> Vec<f64> {
	let mut out: Vec<f64> = map_entries(keys).iter().filter(|(_, e)| map_get(e, &TVal::Str(track.into())).is_some()).map(|(f, _)| f.num()).collect();
	js::sort_by(&mut out, |a, b| a - b);
	out
}
/// `partTracks(keys, part, at)`: the fix-keyed tracks of `part` (every one when `at` is None, else those keyed there).
fn part_tracks(keys: &TVal, part: &TVal, at: Option<f64>) -> Vec<String> {
	let entries: Vec<&TVal> = match at {
		None => map_entries(keys).iter().map(|(_, e)| e).collect(),
		Some(f) => map_get(keys, &TVal::Num(f)).into_iter().collect(),
	};
	let mut out: Vec<String> = Vec::new();
	for entry in entries {
		for (track, key) in map_entries(entry) {
			let t = track.str();
			if is_fix_key(Some(key)) && part_of(t) == *part && !out.iter().any(|x| x == t) {
				out.push(t.to_string());
			}
		}
	}
	out
}
/// `dropEmptyTracks(keys, tracks)`: a track left with rest keys only says nothing: its keys go.
fn drop_empty_tracks(keys: &mut TVal, tracks: &[String]) {
	for track in tracks {
		let frames = frames_of(keys, track);
		if !frames.is_empty() && frames.iter().all(|f| is_rest_key(key_at(keys, *f, track))) {
			for f in frames {
				drop_at(keys, f, track);
			}
		}
	}
}
/// `restKey(fix)`.
fn rest_key(fix: &TVal) -> TVal {
	let take_id = if fix.get("takeId").is_nullish() { TVal::Null } else { fix.get("takeId").clone() };
	js::obj(vec![("q", TVal::Null), ("p", TVal::Null), ("fix", js::obj(vec![("id", fix.get("id").clone()), ("takeId", take_id), ("kf", TVal::Bool(true)), ("rest", TVal::Bool(true))]))])
}

/// What the fix edits read and write of the Studio: the motion owner, the editor's IK state and Fix mode.
pub trait FixHost {
	/// fix-door.js `fixModeOn()`.
	fn fix_mode_on(&mut self) -> bool;
	/// The active character's id (appContext.shared.activeChar.id).
	fn active_character(&mut self) -> TVal;
	/// ik-drag.js `bakeIkDragKey(state.chains, state.fkJoints, frame, ids, poseMemberAtFrame)` on the live IK state:
	/// track -> key (a Map), or Null.
	fn bake_ik_drag_key(&mut self, frame: f64, ids: &TVal) -> TVal;
	/// The motion owner's layer of the character ({ take, ikKeys, ... }).
	fn layer(&mut self, character_id: &TVal) -> TVal;
	/// `decodeMotionKeys(owner.layer(characterId).ikKeys)`.
	fn keys(&mut self, character_id: &TVal) -> TVal;
	/// `owner.motionFor(characterId)?.frames`.
	fn motion_frames(&mut self, character_id: &TVal) -> Option<f64>;
	/// One undo entry (`owner.beginAction(preimage)`, `setKeys(characterId, keys)`, commit; cancel on a throw).
	fn set_keys(&mut self, character_id: &TVal, keys: TVal, preimage: &TVal) -> Res<()>;
	/// `appContext.notify(text)`.
	fn notify(&mut self, text: String);
}

/// `editKeys(owner, characterId, mutate, preimage)`: false where `mutate` says nothing changed.
fn edit_keys(host: &mut dyn FixHost, character_id: &TVal, preimage: &TVal, mutate: &mut dyn FnMut(&mut TVal) -> bool) -> Res<bool> {
	let mut keys = host.keys(character_id);
	if !mutate(&mut keys) {
		return Ok(false);
	}
	host.set_keys(character_id, keys, preimage)?;
	Ok(true)
}

/// `bakeFixIsland({ appContext, owner, motion, drag, preimage })`: Pose drag end over a take; true when Fix mode took
/// the drag.
pub fn bake_fix_island_with(host: &mut dyn FixHost, motion: &TVal, drag: &TVal, preimage: &TVal) -> Res<bool> {
	if !motion.truthy() || !host.fix_mode_on() {
		return Ok(false);
	}
	let character_id = host.active_character();
	let at = drag.get("frame").num();
	let keyed = host.bake_ik_drag_key(at, drag.get("ids"));
	if map_entries(&keyed).is_empty() {
		return Ok(true);
	}
	let layer = host.layer(&character_id);
	let frames = if motion.get("frames").is_nullish() { 1.0 } else { motion.get("frames").num() };
	let last = 0f64.max(frames - 1.0);
	let take = layer.get("take");
	let take_id = [take.get("studioTakeId"), take.get("resourceId")].into_iter().find(|v| !v.is_nullish()).cloned().unwrap_or(TVal::Null);
	let mut mutate = |keys: &mut TVal| -> bool {
		let fresh = js::obj(vec![("id", TVal::Str(new_id(&fix_ids(keys)))), ("takeId", take_id.clone()), ("kf", TVal::Bool(true))]);
		for (track, key) in map_entries(&keyed) {
			let track = track.str();
			let frames: Vec<f64> = frames_of(keys, track).into_iter().filter(|f| *f != at).collect();
			// a track that already holds other kinds of keys keeps them: the drag adds one more of those
			if frames.iter().any(|f| !is_fix_key(key_at(keys, *f, track))) {
				set_at(keys, at, track, key.clone());
				continue;
			}
			let had = key_at(keys, at, track);
			let fix = if is_fix_key(had) { js::obj(vec![("id", had.unwrap().get("fix").get("id").clone()), ("takeId", take_id.clone()), ("kf", TVal::Bool(true))]) } else { js::copy(&fresh) };
			let mut k = js::copy(key);
			js::set(&mut k, "fix", fix.clone());
			set_at(keys, at, track, k);
			// A side with no key yet, or whose neighbour is a far rest key, gets its own rest key: the new pose eases in
			// (and out) over KEY_EASE frames instead of across the whole gap. A neighbouring pose key is left to interpolate.
			let rest = |keys: &mut TVal, frame: f64| {
				if frame >= 0.0 && frame <= last && frame != at && !has(keys, frame, track) {
					set_at(keys, frame, track, rest_key(&fix));
				}
			};
			let prev = frames.iter().copied().filter(|f| *f < at).last();
			let next = frames.iter().copied().find(|f| *f > at);
			match prev {
				None => {
					if at > 0.0 {
						rest(keys, 0f64.max(at - KEY_EASE));
					}
				}
				Some(p) => {
					if is_rest_key(key_at(keys, p, track)) && p < at - KEY_EASE {
						rest(keys, at - KEY_EASE);
					}
				}
			}
			match next {
				None => {
					if at < last {
						rest(keys, last.min(at + KEY_EASE));
					}
				}
				Some(n) => {
					if is_rest_key(key_at(keys, n, track)) && n > at + KEY_EASE {
						rest(keys, at + KEY_EASE);
					}
				}
			}
		}
		true
	};
	edit_keys(host, &character_id, preimage, &mut mutate)?;
	// short: the toast sits over the timeline, and the dots it announces are right under it
	let f = js::num_text(at);
	host.notify(ko(&format!("Key at frame {f}"), &format!("{f}프레임에 키"), &format!("第 {f} 帧关键帧")));
	Ok(true)
}

/// `lastFrame(owner, characterId)`.
fn last_frame(host: &mut dyn FixHost, character_id: &TVal) -> f64 {
	0f64.max(host.motion_frames(character_id).unwrap_or(f64::INFINITY) - 1.0)
}

/// `moveFixKey(owner, characterId, part, from, to, copy)`: every fix key the part has at `from` moves toward `to` (or
/// is copied there). A pose key carries the rest keys right beside it; nothing crosses another key or leaves the take.
pub fn move_fix_key(host: &mut dyn FixHost, character_id: &TVal, part: &TVal, from: f64, to: f64, copy: bool) -> Res<bool> {
	let last = last_frame(host, character_id);
	let dir = (cc_doc::math::round(to) - from).signum();
	let dir = if (cc_doc::math::round(to) - from) == 0.0 || dir.is_nan() { 0.0 } else { dir };
	if dir == 0.0 {
		return Ok(false);
	}
	edit_keys(host, character_id, &TVal::Null, &mut |keys: &mut TVal| {
		struct Plan {
			track: String,
			moving: Vec<f64>,
			room: f64,
		}
		let plans: Vec<Plan> = part_tracks(keys, part, Some(from))
			.into_iter()
			.map(|track| {
				let frames = frames_of(keys, &track);
				let at = frames.iter().position(|f| *f == from).map(|i| i as i64).unwrap_or(-1);
				let pose = !is_rest_key(key_at(keys, from, &track));
				let beside = |step: i64| -> Option<f64> {
					let i = at + step;
					let f = if i >= 0 { frames.get(i as usize).copied() } else { None }?;
					is_rest_key(key_at(keys, f, &track)).then_some(f)
				};
				let carried: Vec<f64> = if pose { if copy { vec![beside(dir as i64)] } else { vec![beside(-1), beside(1)] } } else { vec![] }.into_iter().flatten().collect();
				let moving: Vec<f64> = if copy { carried.clone() } else { std::iter::once(from).chain(carried.iter().copied()).collect() };
				let lead = if dir > 0.0 { moving.iter().copied().fold(from, f64::max) } else { moving.iter().copied().fold(from, f64::min) };
				let beyond: Vec<f64> = frames.iter().copied().filter(|f| !moving.contains(f) && *f != from && if dir > 0.0 { *f > lead } else { *f < lead }).collect();
				let stop = if dir > 0.0 { beyond.iter().copied().fold(last + 1.0, f64::min) } else { beyond.iter().copied().fold(-1.0, f64::max) };
				Plan { track, moving, room: 0f64.max((stop - lead).abs() - 1.0) }
			})
			.collect();
		let shift = dir * plans.iter().map(|p| p.room).fold((cc_doc::math::round(to) - from).abs(), f64::min);
		if plans.is_empty() || shift == 0.0 {
			return false;
		}
		for plan in &plans {
			let source = key_at(keys, from, &plan.track).cloned().unwrap_or(TVal::Undef);
			let lifted: Vec<(f64, TVal)> = plan.moving.iter().map(|f| (*f, key_at(keys, *f, &plan.track).cloned().unwrap_or(TVal::Undef))).collect();
			for (f, _) in &lifted {
				drop_at(keys, *f, &plan.track);
			}
			for (f, key) in lifted {
				set_at(keys, f + shift, &plan.track, key);
			}
			if copy {
				let mut k = js::copy(&source);
				if !source.get("q").is_nullish() {
					js::set(&mut k, "q", source.get("q").clone());
				} else {
					js::set(&mut k, "q", TVal::Null);
				}
				if !source.get("p").is_nullish() {
					js::set(&mut k, "p", source.get("p").clone());
				} else {
					js::set(&mut k, "p", TVal::Null);
				}
				let mut fix = js::copy(source.get("fix"));
				js::set(&mut fix, "id", TVal::Str(new_id(&fix_ids(keys))));
				js::set(&mut k, "fix", fix);
				set_at(keys, from + shift, &plan.track, k);
			}
		}
		true
	})
}

/// `removeFixKey(owner, characterId, part, frame)`: the part's fix keys at `frame` go.
pub fn remove_fix_key(host: &mut dyn FixHost, character_id: &TVal, part: &TVal, frame: f64) -> Res<bool> {
	edit_keys(host, character_id, &TVal::Null, &mut |keys: &mut TVal| {
		let tracks = part_tracks(keys, part, Some(frame));
		if tracks.is_empty() {
			return false;
		}
		for track in &tracks {
			drop_at(keys, frame, track);
		}
		drop_empty_tracks(keys, &tracks);
		true
	})
}

/// `addRestKey(owner, characterId, part, frame)`: a rest key at `frame` on every fix-keyed track of the part.
pub fn add_rest_key(host: &mut dyn FixHost, character_id: &TVal, part: &TVal, frame: f64) -> Res<bool> {
	let last = last_frame(host, character_id);
	let at = 0f64.max(last.min(cc_doc::math::round(frame)));
	edit_keys(host, character_id, &TVal::Null, &mut |keys: &mut TVal| {
		let tracks: Vec<String> = part_tracks(keys, part, None).into_iter().filter(|t| !has(keys, at, t)).collect();
		if tracks.is_empty() {
			return false;
		}
		for track in &tracks {
			let first = frames_of(keys, track)[0];
			let fix = key_at(keys, first, track).map(|k| k.get("fix").clone()).unwrap_or(TVal::Undef);
			set_at(keys, at, track, rest_key(&fix));
		}
		true
	})
}

// ---- the trace check ----

/// The fix ids of encoded keys renamed by the order they first appear in (`#0`, `#1`, ...).
fn canonical_ids(rows: &TVal) -> TVal {
	let mut seen: Vec<String> = Vec::new();
	let mut out = rows.clone();
	if let TVal::Arr(rows) = &mut out {
		for row in rows {
			if let TVal::Obj(fields) = row {
				for (k, tracks) in fields.iter_mut() {
					if k != "tracks" {
						continue;
					}
					if let TVal::Obj(tracks) = tracks {
						for (_, key) in tracks.iter_mut() {
							let id = key.get("fix").get("id").str().to_string();
							if id.is_empty() {
								continue;
							}
							let n = seen.iter().position(|s| *s == id).unwrap_or_else(|| {
								seen.push(id.clone());
								seen.len() - 1
							});
							let mut fix = key.get("fix").clone();
							js::set(&mut fix, "id", TVal::Str(format!("#{n}")));
							js::set(key, "fix", fix);
						}
					}
				}
			}
		}
	}
	out
}

/// The trace check's host: Fix mode, the drag key, the decoded keys and the toast as the recording has them; the keys
/// the edit sets are encoded and compared with the ones the JS encoded (ids by first appearance).
struct Recorded {
	character: TVal,
	take_id: TVal,
	mismatch: Option<String>,
}
impl FixHost for Recorded {
	fn fix_mode_on(&mut self) -> bool {
		trace::answer("motion/fix-door.js#fixModeOn").is_some_and(|v| v.truthy())
	}
	fn active_character(&mut self) -> TVal {
		self.character.clone()
	}
	fn bake_ik_drag_key(&mut self, _frame: f64, _ids: &TVal) -> TVal {
		trace::answer("motion/ik-drag.js#bakeIkDragKey").unwrap_or(TVal::Null)
	}
	fn layer(&mut self, _character_id: &TVal) -> TVal {
		js::obj(vec![("take", js::obj(vec![("studioTakeId", self.take_id.clone())]))])
	}
	fn keys(&mut self, _character_id: &TVal) -> TVal {
		trace::answer("domains/motion/motion-intent-codec.js#decodeMotionKeys").unwrap_or(TVal::Map(Vec::new()))
	}
	fn motion_frames(&mut self, _character_id: &TVal) -> Option<f64> {
		None
	}
	fn set_keys(&mut self, _character_id: &TVal, keys: TVal, _preimage: &TVal) -> Res<()> {
		let mine = try_encode_motion_keys(&keys)?;
		if let Some(want) = trace::answer("domains/motion/motion-intent-codec.js#encodeMotionKeys") {
			if let Some((path, what)) = trace::same(&canonical_ids(&want), &canonical_ids(&mine)) {
				self.mismatch = Some(format!("the keys set differ from the JS's at {path}: {what}"));
			}
		}
		Ok(())
	}
	fn notify(&mut self, text: String) {
		if let Some(want) = trace::answer("locale.js#ko") {
			if want.str() != text {
				self.mismatch = Some(format!("the toast says {text:?}, the JS {:?}", want.str()));
			}
		}
	}
}

/// `bakeFixIsland({ appContext, owner, motion, drag, preimage })` in its traced form: the JS's owner and appContext are
/// not callable here, so the host answers from the recording (a trace check). The kernel calls `bake_fix_island_with`
/// with the motion owner as its host.
pub fn bake_fix_island(arg0: &TVal) -> bool {
	recorded_bake(arg0).ok() == Some(TVal::Bool(true))
}

fn recorded_bake(a: &TVal) -> Res<TVal> {
	let motion = a.get("motion");
	let drag = a.get("drag");
	// the active character is the drag's; the layer's take carries the played take's id
	let mut host = Recorded { character: drag.get("characterId").clone(), take_id: motion.get("studioTakeId").clone(), mismatch: None };
	let preimage = if a.get("preimage").is_nullish() { TVal::Null } else { a.get("preimage").clone() };
	let out = bake_fix_island_with(&mut host, motion, drag, &preimage)?;
	match host.mismatch {
		Some(why) => Err(js::error(why)),
		None => Ok(TVal::Bool(out)),
	}
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[("bakeFixIsland", |c: &mut Call| -> Res<TVal> { recorded_bake(&c.arg(0).clone()) })];

#[cfg(test)]
mod tests {
	use super::*;
	use crate::m::domains_motion_motion_intent_codec::decode_motion_keys;
	use cc_doc::json::{self, Value};

	/// The edits on saved rows, as the JS owner hands them: decoded keys in, the set keys encoded out.
	struct Rows {
		rows: TVal,
		frames: Option<f64>,
		sets: Vec<TVal>,
	}
	impl FixHost for Rows {
		fn fix_mode_on(&mut self) -> bool {
			true
		}
		fn active_character(&mut self) -> TVal {
			TVal::Str("c1".into())
		}
		fn bake_ik_drag_key(&mut self, _: f64, _: &TVal) -> TVal {
			TVal::Null
		}
		fn layer(&mut self, _: &TVal) -> TVal {
			js::obj(vec![("ikKeys", self.rows.clone())])
		}
		fn keys(&mut self, _: &TVal) -> TVal {
			decode_motion_keys(&self.rows)
		}
		fn motion_frames(&mut self, _: &TVal) -> Option<f64> {
			self.frames
		}
		fn set_keys(&mut self, _: &TVal, keys: TVal, _: &TVal) -> Res<()> {
			self.sets.push(try_encode_motion_keys(&keys)?);
			Ok(())
		}
		fn notify(&mut self, _: String) {}
	}

	/// moveFixKey (move and copy), removeFixKey and addRestKey on random saved rows, against the JS's answers and the
	/// rows it sets, fix ids by first appearance (made by the review's fix-edits.mjs):
	///   CC_POSE_FIX_EDITS=<fix-edits.json> cargo test -j 2 -p cc-pose --lib fix_edits -- --nocapture
	#[test]
	fn fix_edits() {
		let Some(path) = std::env::var_os("CC_POSE_FIX_EDITS") else { return };
		let cases = json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
		let (mut same, mut differ) = (0, Vec::new());
		for (i, c) in cases.as_arr().unwrap().iter().enumerate() {
			let g = |k: &str| js::from_case(c.get(k).unwrap());
			let mut host = Rows { rows: g("ikKeys"), frames: c.get("frames").and_then(Value::as_f64), sets: Vec::new() };
			let (part, from, to) = (g("part"), g("from").num(), g("to").num());
			let got = match g("op").str() {
				"move" => move_fix_key(&mut host, &TVal::Str("c1".into()), &part, from, to, false),
				"copy" => move_fix_key(&mut host, &TVal::Str("c1".into()), &part, from, to, true),
				"remove" => remove_fix_key(&mut host, &TVal::Str("c1".into()), &part, from),
				_ => add_rest_key(&mut host, &TVal::Str("c1".into()), &part, to),
			};
			let want = g("ret");
			let ok_ret = match (&got, want.get("ret")) {
				(Ok(b), TVal::Bool(w)) => b == w,
				_ => false,
			};
			let want_sets = TVal::Arr(js::arr(&g("sets")).iter().map(canonical_ids).collect());
			let got_sets = TVal::Arr(host.sets.iter().map(canonical_ids).collect());
			match (ok_ret, crate::trace::same(&want_sets, &got_sets)) {
				(true, None) => same += 1,
				(r, d) => differ.push(format!("case {i} {}: answer same {r}, rows {d:?}", g("op").str())),
			}
		}
		println!("fix edits: {same} same, {} differ", differ.len());
		for d in differ.iter().take(10) {
			println!("  {d}");
		}
		assert!(differ.is_empty());
	}
}
