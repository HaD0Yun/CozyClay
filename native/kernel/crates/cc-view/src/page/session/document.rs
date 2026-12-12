//! Camera tracking depends on the scene, including the cast's motion and placement.
//! Keep one set of tracks per open document. All edits take exclusive access and
//! invalidate it, including previews, history restores and changes made by handles.
use crate::camera::{shot_camera::ShotScene, stage_canvas_rigs::playback_shot_scene};
use cc_doc::json::Value;
use std::cell::OnceCell;
use std::ops::Deref;

pub struct ViewDocument {
	value: Value,
	tracks: OnceCell<ShotScene>,
}

impl ViewDocument {
	pub fn new(value: Value) -> Self {
		Self { value, tracks: OnceCell::new() }
	}

	pub fn edit(&mut self) -> &mut Value {
		self.tracks.take();
		&mut self.value
	}

	pub fn scene(&self) -> &Value {
		self.value.get("scene").unwrap_or(&Value::Null)
	}

	pub(super) fn tracks(&self) -> &ShotScene {
		self.tracks.get_or_init(|| playback_shot_scene(self.scene()))
	}
}

impl Deref for ViewDocument {
	type Target = Value;

	fn deref(&self) -> &Value {
		&self.value
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn tracks_live_for_one_revision_in_one_session() {
		let scene = |n| Value::obj(vec![("shotDocument", Value::obj(vec![("frameCount", Value::num(n))]))]);
		let original = Value::obj(vec![("scene", scene(23.0))]);
		let mut doc = ViewDocument::new(original.clone());
		let other = ViewDocument::new(original.clone());
		let tracks = doc.tracks();
		assert_eq!(tracks.frame_count, Some(23.0));
		assert!(std::ptr::eq(tracks, doc.tracks()));
		assert!(!std::ptr::eq(tracks, other.tracks()));
		doc.edit().set("scene", scene(52.0));
		assert!(doc.tracks.get().is_none());
		assert_eq!(doc.tracks().frame_count, Some(52.0));
		assert_eq!(other.tracks().frame_count, Some(23.0));
		*doc.edit() = original;
		assert_eq!(doc.tracks().frame_count, Some(23.0));
	}
}
