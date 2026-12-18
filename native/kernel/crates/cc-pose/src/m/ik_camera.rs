//! Port of `src/ik-camera.js` (3 lines at 7ce50923), lane pose-ghosts: the camera pose Pose mode enters with.
#![allow(clippy::all)]
use crate::trace::{self, Call, Res, TVal};

/// `chooseIkEntryPose` typed: the pose remembered for the character, else the shot's when looking through it, else
/// the editor's. Generic over the pose type.
pub fn choose_entry_pose<T>(remembered: Option<T>, editor: Option<T>, shot: Option<T>, look_through_shot: bool) -> Option<T> {
	remembered.or(if look_through_shot { shot } else { editor })
}

/// `chooseIkEntryPose` (ik-camera.js): `rememberedPose ?? (lookThroughShot ? shotPose : editorPose)`.
pub fn choose_ik_entry_pose(arg0: &TVal) -> TVal {
	let remembered = arg0.get("rememberedPose");
	if !remembered.is_nullish() {
		return remembered.clone();
	}
	arg0.get(if arg0.get("lookThroughShot").truthy() { "shotPose" } else { "editorPose" }).clone()
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[("chooseIkEntryPose", |c: &mut Call| -> Res<TVal> { Ok(choose_ik_entry_pose(c.arg(0))) })];

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn remembered_wins_then_the_view_looked_through() {
		assert_eq!(choose_entry_pose(Some(1), Some(2), Some(3), true), Some(1));
		assert_eq!(choose_entry_pose(None, Some(2), Some(3), true), Some(3));
		assert_eq!(choose_entry_pose(None, Some(2), Some(3), false), Some(2));
	}
}
