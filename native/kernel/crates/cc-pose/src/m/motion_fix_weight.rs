//! Port of `src/motion/fix-weight.js` (92 lines at 7ce50923), lane pose-ik. Fix islands: a hand correction of one
//! frame of an installed take whose weight is 1 on the key frame and eases to 0 across `before` / `after` frames (a
//! held fix keeps weight 1 across its band). Keys are ikState.keys (types.rs `IkKeys`); stored rows (the
//! motion-intent codec's `{ frame, tracks }`) are JS values (`TVal`).
use crate::m::motion_ik::{ik_keys_of, jmax, jmin, jnum, vnum, vtruthy, Scene};
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;
use cc_doc::json::Value;

fn smooth(t: f64) -> f64 {
	t * t * (3.0 - 2.0 * t)
}

fn island_weight(fix: &Value, back: bool, gap: f64, reach: f64) -> f64 {
	let hold = fix.get("hold");
	if !vtruthy(hold) {
		return smooth(1.0 - gap / (reach + 1.0));
	}
	let hold = hold.unwrap();
	let ease = jmin(reach, if back { vnum(hold.get("in")) } else { vnum(hold.get("out")) });
	let plateau = reach - ease;
	if gap <= plateau {
		1.0
	} else {
		smooth(1.0 - (gap - plateau) / (ease + 1.0))
	}
}

/// A key's `fix` when it is truthy.
pub fn fix_of(key: &TrackKey) -> Option<&Value> {
	key.fix.as_ref().filter(|f| vtruthy(Some(f)))
}

fn track_key<'a>(entry: &'a [(String, TrackKey)], track_id: &str) -> Option<&'a TrackKey> {
	entry.iter().find(|(t, _)| t == track_id).map(|(_, k)| k)
}

/// `fixHeld`: whether the fix that weighs most on `track_id` at `frame` is a held one.
pub fn fix_held(keys: &IkKeys, track_id: &str, frame: f64) -> bool {
	let (mut best, mut held) = (0.0, false);
	for (at, entry) in keys {
		let Some(fix) = track_key(entry, track_id).and_then(fix_of) else { continue };
		let gap = (frame - at).abs();
		let reach = if frame < *at { vnum(fix.get("before")) } else { vnum(fix.get("after")) };
		if gap > reach {
			continue;
		}
		let weight = island_weight(fix, frame < *at, gap, reach);
		if weight > best {
			best = weight;
			held = vtruthy(fix.get("hold"));
		}
	}
	held
}

/// `fixWeight`: the island weight of `track_id` at `frame`, or None when the track has no fix key (or mixes in plain
/// keys). `fix_view_original` is `ikState.fixView === "original"` (a field the shared IkState does not carry).
pub fn fix_weight(keys: &IkKeys, track_id: &str, frame: f64, fix_view_original: bool) -> Option<f64> {
	let (mut found, mut best) = (false, 0.0);
	for (at, entry) in keys {
		let Some(key) = track_key(entry, track_id) else { continue };
		let Some(fix) = fix_of(key) else { return None };
		found = true;
		let gap = (frame - at).abs();
		let reach = if frame < *at { vnum(fix.get("before")) } else { vnum(fix.get("after")) };
		if gap <= reach {
			best = jmax(best, island_weight(fix, frame < *at, gap, reach));
		}
	}
	if !found {
		return None;
	}
	Some(if fix_view_original { 0.0 } else { best })
}

/// FIX_PARTS: one timeline row per part.
pub const FIX_PARTS: [&str; 7] = ["head", "torso", "leftArm", "rightArm", "leftLeg", "rightLeg", "other"];

/// `partOf`: the part of an IK / FK track id; hands, elbows, shoulders and fingers are the arm of their side.
pub fn part_of(track: &str) -> &'static str {
	match track {
		"neck" | "head" => "head",
		"hips" | "spine" | "chest" => "torso",
		"leftFoot" | "leftKnee" => "leftLeg",
		"rightFoot" | "rightKnee" => "rightLeg",
		_ if track.starts_with("left") => "leftArm",
		_ if track.starts_with("right") => "rightArm",
		_ => "other",
	}
}

/// A stored row's tracks as (track, key) in the object's order.
pub fn row_tracks(row: &TVal) -> Vec<(String, TVal)> {
	match row.get("tracks") {
		TVal::Obj(f) => f.clone(),
		_ => Vec::new(),
	}
}

pub fn rows_of(rows: &TVal) -> Vec<TVal> {
	match rows {
		TVal::Arr(v) => v.clone(),
		_ => Vec::new(),
	}
}

/// JS sort with `(a, b) => a - b` on numbers (stable).
pub fn sort_numbers(v: &mut [f64]) {
	v.sort_by(|a, b| (a - b).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
}

/// `partKeyFrames`: the frames of each part's plain (non-fix) keys, parts in first-seen order, frames sorted.
pub fn part_key_frames(rows: &TVal) -> Vec<(String, Vec<f64>)> {
	let mut out: Vec<(String, Vec<f64>)> = Vec::new();
	for row in rows_of(rows) {
		for (track, key) in row_tracks(&row) {
			if key.get("fix").truthy() || track == "placement" {
				continue;
			}
			let part = part_of(&track);
			let frame = jnum(row.get("frame"));
			let slot = match out.iter().position(|(p, _)| p == part) {
				Some(i) => i,
				None => {
					out.push((part.to_string(), Vec::new()));
					out.len() - 1
				}
			};
			let frames = &mut out[slot].1;
			if !frames.iter().any(|f| *f == frame || (f.is_nan() && frame.is_nan())) {
				frames.push(frame);
			}
		}
	}
	for (_, frames) in out.iter_mut() {
		sort_numbers(frames);
	}
	out
}

/// One correction of `islandsOf`.
#[derive(Clone, Debug, PartialEq)]
pub struct Island {
	pub id: TVal,
	pub take_id: TVal,
	pub frame: f64,
	pub before: f64,
	pub after: f64,
	pub start: f64,
	pub end: f64,
	pub tracks: Vec<String>,
}

/// `islandsOf`: the corrections of a stored layer's IK key rows, in frame order, [start, end] clamped to the timeline.
pub fn islands_of(rows: &TVal, frame_count: f64) -> Vec<Island> {
	let rows = rows_of(rows);
	let mut frames_of: Vec<(String, Vec<f64>)> = Vec::new();
	for row in &rows {
		for (track, key) in row_tracks(row) {
			if key.get("fix").truthy() {
				let f = jnum(row.get("frame"));
				match frames_of.iter_mut().find(|(t, _)| *t == track) {
					Some((_, v)) => v.push(f),
					None => frames_of.push((track, vec![f])),
				}
			}
		}
	}
	let mut out = Vec::new();
	for row in &rows {
		let frame = jnum(row.get("frame"));
		let tracks: Vec<(String, TVal)> = row_tracks(row).into_iter().filter(|(_, k)| k.get("fix").truthy() && !k.get("fix").get("rest").truthy()).collect();
		if tracks.is_empty() {
			continue;
		}
		let fix0 = tracks[0].1.get("fix");
		let id = fix0.get("id").clone();
		let take_id = match fix0.get("takeId") {
			TVal::Undef => TVal::Null,
			v => v.clone(),
		};
		let reach = |track: &str, key: &TVal, side: i32| -> f64 {
			let fix = key.get("fix");
			if !fix.get("kf").truthy() {
				return jnum(fix.get(if side < 0 { "before" } else { "after" }));
			}
			let near: Vec<f64> = frames_of.iter().find(|(t, _)| t == track).map(|(_, v)| v.iter().copied().filter(|f| if side < 0 { *f < frame } else { *f > frame }).collect()).unwrap_or_default();
			if near.is_empty() {
				return 0.0;
			}
			let edge = if side < 0 { near.iter().copied().fold(f64::NEG_INFINITY, jmax) } else { near.iter().copied().fold(f64::INFINITY, jmin) };
			(edge - frame).abs()
		};
		let before = tracks.iter().map(|(t, k)| reach(t, k, -1)).fold(f64::NEG_INFINITY, jmax);
		let after = tracks.iter().map(|(t, k)| reach(t, k, 1)).fold(f64::NEG_INFINITY, jmax);
		out.push(Island { id, take_id, frame, before, after, start: jmax(0.0, frame - before), end: jmin(frame_count - 1.0, frame + after), tracks: tracks.into_iter().map(|(t, _)| t).collect() });
	}
	out.sort_by(|a, b| (a.frame - b.frame).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	out
}

/// `holdBones`: every bone's local transform under `root`, by node; `restore_bones` puts them back (the function the
/// JS returns) and updates the world matrices.
pub fn hold_bones(rig: &Rig, root: usize) -> Vec<(usize, V3, Q)> {
	crate::m::motion_find_bone::traverse(rig, root).into_iter().filter(|&i| rig.nodes[i].kind == NodeKind::Bone).map(|i| (i, rig.nodes[i].position, rig.nodes[i].quaternion)).collect()
}

pub fn restore_bones(rig: &mut Rig, root: usize, saved: &[(usize, V3, Q)]) {
	for (i, p, q) in saved {
		rig.nodes[*i].position = *p;
		rig.nodes[*i].quaternion = *q;
	}
	crate::m::motion_ik::update_matrix_world(rig, root);
}

/// An island as the JS value islandsOf answers.
pub fn island_tval(i: &Island) -> TVal {
	TVal::Obj(vec![
		("id".into(), i.id.clone()),
		("takeId".into(), i.take_id.clone()),
		("frame".into(), TVal::Num(i.frame)),
		("before".into(), TVal::Num(i.before)),
		("after".into(), TVal::Num(i.after)),
		("start".into(), TVal::Num(i.start)),
		("end".into(), TVal::Num(i.end)),
		("tracks".into(), TVal::Arr(i.tracks.iter().map(|t| TVal::Str(t.clone())).collect())),
	])
}

fn rows_default(v: &TVal) -> TVal {
	match v {
		TVal::Undef => TVal::Arr(Vec::new()),
		v => v.clone(),
	}
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("fixHeld", |c: &mut Call| -> Res<TVal> { Ok(TVal::Bool(fix_held(&ik_keys_of(c.arg(0)), trace::string(c.arg(1)), jnum(c.arg(2))))) }),
	("fixWeight", |c: &mut Call| -> Res<TVal> {
		let original = c.arg(3).get("fixView").str() == "original";
		Ok(fix_weight(&ik_keys_of(c.arg(0)), trace::string(c.arg(1)), jnum(c.arg(2)), original).map(TVal::Num).unwrap_or(TVal::Null))
	}),
	("partKeyFrames", |c: &mut Call| -> Res<TVal> {
		Ok(TVal::Map(part_key_frames(&rows_default(c.arg(0))).into_iter().map(|(p, f)| (TVal::Str(p), TVal::Arr(f.into_iter().map(TVal::Num).collect()))).collect()))
	}),
	("islandsOf", |c: &mut Call| -> Res<TVal> {
		let count = match c.arg(1) {
			TVal::Undef => f64::INFINITY,
			v => jnum(v),
		};
		Ok(TVal::Arr(islands_of(&rows_default(c.arg(0)), count).iter().map(island_tval).collect()))
	}),
	("holdBones", |c: &mut Call| -> Res<TVal> {
		if let Some(sc) = Scene::of(&c.args) {
			if let Some(root) = sc.index(c.arg(0)) {
				let _ = hold_bones(&sc.rig, root);
			}
		}
		Ok(TVal::Fn(String::new()))
	}),
	("partOf", |c: &mut Call| -> Res<TVal> { Ok(TVal::Str(part_of(trace::string(c.arg(0))).to_string())) }),
];
