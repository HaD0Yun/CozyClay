//! Port of `src/pose-overlays.jsx` (17 lines at 7ce50923), lane pose-ghosts: Pose mode's hand overlays, the finger
//! handles (W tool) and the Auto Pose handles (E tool), mounted together. The JS component only splits its props
//! between the two; the port does the same.
#![allow(clippy::all)]
use crate::trace::{self, TVal};

/// Which of the two overlays are on (the props each reads besides the shared drag callbacks).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PoseOverlays {
	/// FingerHandles' `enabled` (`fingerEnabled`); its fingers are useFingerEdit's (finger_handles.rs).
	pub finger_enabled: bool,
	/// PoserHandles' `enabled` (`poserEnabled`), for the character `character_id` on `model`.
	pub poser_enabled: bool,
	pub character_id: Option<String>,
	pub model: Option<String>,
}

impl PoseOverlays {
	/// The overlays mounted, in the JS's order: the finger handles, then the Auto Pose handles.
	pub fn mounted(&self) -> [(&'static str, bool); 2] {
		[("FingerHandles", self.finger_enabled), ("PoserHandles", self.poser_enabled)]
	}
}

/// `PoseOverlays` (pose-overlays.jsx), a React component: the port is `PoseOverlays`.
pub fn pose_overlays(_arg0: &TVal) -> TVal {
	TVal::Null
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[];
