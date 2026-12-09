//! The timeline's IK key presses on the kernel (md-timeline): what motion/timeline.jsx hands useMotion
//! (src/domains/motion.js) on the Full-Body lane.
//!
//! - The lane's + key (shown in Pose mode): `ikAddKeyframe()`: the tracked parts as the rig shows them at the playhead,
//!   keyed by `ik.setKey` (bakeCurrentKey), and the toast "Full-body IK key at frame N"; nothing tracked: no key.
//! - A key's or a baked run's right-click (any mode): `ikDeleteKeyframe(frame)`: `character.removeIkKey` on the active
//!   character; nothing without a key at `frame`.
//!
//! Each is a press in the `pose` method's drag form (`drag.after`: `{ addKey: true }`, `{ deleteKey: frame }`), run on
//! the Editor of `super::session` like the other panel presses (`super::rest::Control`), so the edit is one kernel
//! transaction and the page shows it as one page edit.
use crate::m::domains_motion::{js, Motion, PResult, ProtocolError};
use cc_doc::json::Value;

/// A press on the Full-Body lane.
#[derive(Clone, Debug, PartialEq)]
pub enum TimelineKey {
	/// `{ addKey: true }`: ikAddKeyframe().
	Add,
	/// `{ deleteKey: frame }`: ikDeleteKeyframe(frame).
	Delete(f64),
}

impl TimelineKey {
	pub fn from_value(v: &Value) -> Option<TimelineKey> {
		if v.get("addKey").and_then(Value::as_bool) == Some(true) {
			return Some(TimelineKey::Add);
		}
		v.get("deleteKey").and_then(Value::as_f64).map(TimelineKey::Delete)
	}
	pub fn to_value(&self) -> Value {
		match self {
			TimelineKey::Add => Value::obj(vec![("addKey", Value::Bool(true))]),
			TimelineKey::Delete(f) => Value::obj(vec![("deleteKey", Value::Num(*f))]),
		}
	}
	/// The + key lives in Pose mode (timeline.jsx shows it with `ikMode`, and ikAddKeyframe needs the IK chains Pose
	/// mode resolves); a key is deleted from the lane in any mode.
	pub fn needs_pose_mode(&self) -> bool {
		matches!(self, TimelineKey::Add)
	}
	/// Runs the press on the motion domain's controller; a refused delete answers the bus's refusal.
	pub fn run(&self, m: &mut Motion) -> PResult<()> {
		match self {
			TimelineKey::Add => m.ik_add_keyframe(),
			TimelineKey::Delete(frame) => {
				let r = m.ik_delete_keyframe(*frame);
				if r.ok {
					return Ok(());
				}
				Err(ProtocolError::new(r.code.as_deref().unwrap_or(""), r.message.unwrap_or_default()))
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn presses_read_as_the_page_sends_them() {
		let v = |s: &str| cc_doc::json::parse(s).unwrap();
		assert_eq!(TimelineKey::from_value(&v(r#"{"addKey":true}"#)), Some(TimelineKey::Add));
		assert_eq!(TimelineKey::from_value(&v(r#"{"deleteKey":12}"#)), Some(TimelineKey::Delete(12.0)));
		assert_eq!(TimelineKey::from_value(&v(r#"{"addKey":false}"#)), None);
		assert_eq!(TimelineKey::from_value(&v(r#"{"moveKey":[1,2]}"#)), None);
		for k in [TimelineKey::Add, TimelineKey::Delete(4.0)] {
			assert_eq!(TimelineKey::from_value(&k.to_value()), Some(k.clone()));
		}
		assert!(TimelineKey::Add.needs_pose_mode());
		assert!(!TimelineKey::Delete(1.0).needs_pose_mode());
	}
}
