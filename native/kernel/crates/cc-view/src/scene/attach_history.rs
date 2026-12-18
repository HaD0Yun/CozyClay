//! Port of `src/effects/attach-history.js` (64 lines) with the part of `src/effects/EffectsLayer.jsx` that used it
//! (`liveWorld`, 12 lines), lane tr-stage: where a character's bone is at ANOTHER frame than the one drawn, for the
//! effects of an emitter attached to that bone (`object.attach`). A particle is born where its emitter was at its
//! birth frame, and a trail is the emitter's path over the last second.
//!
//! The JS read the bone from the character's take through forward kinematics and calibrated it against the live
//! three.js rig on the current frame: `world(frame) = live(now) x take(now)^-1 x take(frame)`. The kernel has no live
//! rig apart from the take: its rig at a frame is the take posed at that frame (`stage_characters::pose_cast`), so the
//! calibration is the identity and `world(frame)` is the rig posed at `frame` (the same pose the JS reached on the
//! current frame, and the take's frame elsewhere, which is what the calibration was for).
//!
//! As the JS: the root frame (no bone) is not read from the take (`attachFrameAt` answers null for it), so an emitter
//! on a character's root uses the frame drawn now at every frame; a frame is read at its nearest whole frame
//! (`Math.round(f)`).

use super::stage_attach_frames::{attach_frame_matrix, scene_object_matrix};
use super::stage_characters::{character_views, pose_cast, PosedRig, View};
use super::three_object::{self as t, M4};
use cc_doc::json::Value;
use cc_doc::math;
use std::cell::RefCell;

/// The cast of one scene posed frame by frame, each frame posed once.
pub struct AttachHistory {
	cast: Vec<Value>,
	posed: RefCell<Vec<(i64, Vec<View>, Vec<Option<PosedRig>>)>>,
}

impl AttachHistory {
	/// The cast of `stage` as the page holds it after opening the stage (figure.rs `opened_cast`).
	pub fn new(stage: &Value) -> AttachHistory {
		AttachHistory { cast: super::figure::opened_cast(stage), posed: RefCell::new(Vec::new()) }
	}

	/// `attachFrameMatrix(rig posed at frame, bone)` of the character whose pick id is `character`, or None where no
	/// rig draws it.
	pub fn frame_at(&self, character: &str, bone: Option<&str>, frame: f64) -> Option<M4> {
		let k = math::round(if frame.is_finite() { frame } else { 0.0 }) as i64;
		let mut posed = self.posed.borrow_mut();
		let slot = match posed.iter().position(|(f, _, _)| *f == k) {
			Some(i) => i,
			None => {
				let views = character_views(&self.cast, k as f64);
				let rigs = pose_cast(&views, k as f64);
				posed.push((k, views, rigs));
				posed.len() - 1
			}
		};
		let (_, views, rigs) = &posed[slot];
		let i = views.iter().position(|v| v.pick_id == character)?;
		attach_frame_matrix(rigs[i].as_ref()?, bone)
	}
}

/// `attachFrameAt(...)`: the attach frame of `bone` at timeline frame `frame` while the stage is drawn at `now`; None
/// for the root frame (bone None) and where no rig draws the character.
pub fn attach_frame_at(history: &AttachHistory, character: &str, bone: Option<&str>, frame: f64) -> Option<M4> {
	bone?;
	history.frame_at(character, bone, frame)
}

/// EffectsLayer `liveWorld(...)(id, frame)`: an attached record's world matrix at `frame`: at another frame than `now`,
/// the bone where the take has it then times the record's own numbers; else (and when that cannot be read) the frame
/// drawn now times the record's own numbers; None where the character has no rig (the emitter then emits from its
/// numbers, as a detached record).
pub fn live_world(history: &AttachHistory, objects: &[Value], now: f64, id: &str, frame: f64) -> Option<M4> {
	let record = objects.iter().rev().find(|o| o.get("id").and_then(Value::as_str) == Some(id))?;
	let attach = record.get("attach").filter(|a| !a.is_null())?;
	let character = attach.get("characterId").and_then(Value::as_str).unwrap_or("");
	let bone = attach.get("bone").and_then(Value::as_str);
	let own = scene_object_matrix(record);
	if math::round(frame) != math::round(now) {
		if let Some(at) = attach_frame_at(history, character, bone, frame) {
			return Some(t::mul(&at, &own));
		}
	}
	history.frame_at(character, bone, now).map(|at| t::mul(&at, &own))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn no_cast_no_frame() {
		let stage = Value::obj(vec![("characters", Value::Arr(vec![]))]);
		let history = AttachHistory::new(&stage);
		assert!(history.frame_at("char-1", Some("leftHand"), 3.0).is_none());
		assert!(attach_frame_at(&history, "char-1", None, 3.0).is_none());
		let record = Value::obj(vec![("id", Value::str("e")), ("attach", Value::obj(vec![("characterId", Value::str("char-1")), ("bone", Value::str("leftHand"))]))]);
		assert!(live_world(&history, &[record], 0.0, "e", 5.0).is_none());
	}

	#[test]
	fn a_carried_record_rides_the_bone() {
		let character = Value::obj(vec![("id", Value::str("char-1")), ("model", Value::str("x-bot-tpose")), ("x", Value::Num(2.0)), ("y", Value::Num(0.0)), ("z", Value::Num(-1.0)), ("rot", Value::Num(30.0)), ("scale", Value::Num(1.0))]);
		let stage = Value::obj(vec![("characters", Value::Arr(vec![character]))]);
		let history = AttachHistory::new(&stage);
		let Some(hand) = history.frame_at("char-1", Some("leftHand"), 0.0) else { return };
		// unit scale, as attachFrameMatrix gives it
		let (_, _, s) = t::decompose(&hand);
		assert!(s.iter().all(|v| (v - 1.0).abs() < 1e-6), "{s:?}");
		// a record one metre up in the hand's frame
		let record = Value::obj(vec![("id", Value::str("e")), ("y", Value::Num(1.0)), ("attach", Value::obj(vec![("characterId", Value::str("char-1")), ("bone", Value::str("leftHand"))]))]);
		let world = live_world(&history, &[record.clone()], 0.0, "e", 0.0).unwrap();
		let expected = t::mul(&hand, &scene_object_matrix(&record));
		assert_eq!(world, expected);
		// a still character: the hand is where it is now at another frame too
		assert_eq!(live_world(&history, &[record], 0.0, "e", 7.0).unwrap(), expected);
		// the root frame at another frame is the frame drawn now
		assert!(attach_frame_at(&history, "char-1", None, 7.0).is_none());
	}

	#[test]
	fn a_detached_record_has_no_live_world() {
		let history = AttachHistory::new(&Value::Null);
		let record = Value::obj(vec![("id", Value::str("e")), ("x", Value::Num(1.0))]);
		assert!(live_world(&history, &[record], 0.0, "e", 0.0).is_none());
	}
}
