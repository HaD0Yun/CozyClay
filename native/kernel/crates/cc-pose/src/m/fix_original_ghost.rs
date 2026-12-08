//! Port of `src/fix-original-ghost.jsx` (60 lines at 7ce50923), lane pose-ghosts: the A/B of fix islands. While the
//! view shows the take with its fixes, the take's original pose at the playhead is drawn as one ghost (the key
//! ghosts' look and layer) on frames a fix reaches. The original pose is read by posing the live rig without fixes
//! (the owner switches the state's fix view to "original" and back), then the rig gets its pose back.
//!
//! The JS component becomes `FixOriginalGhost`: `showOriginal` and `follow` on a state the caller keeps, the owner
//! behind `OriginalOwner`.
#![allow(clippy::all)]
use super::pose_gizmo::HandleMaterial;
use super::pose_key_ghosts::{bones_of_rig, ghost_material_of, ghost_of_rig, update_world, Ghost, GhostPose};
use crate::trace::{self, TVal};
use crate::types::*;

/// The name of the one ghost (the group is `fix-original-ghosts`).
pub const FIX_GHOST_NAME: &str = "fix-original-ghost";

/// The motion owner as this ghost uses it.
pub trait OriginalOwner {
	/// Whether the character has a live IK state (`liveIkStates().get(id)`).
	fn has_live_state(&self, character: &str) -> bool;
	/// The live rig posed at `frame` with the state's fix view set to "original" (then put back, and the rig's bones
	/// restored as fix-weight.js holdBones leaves them), as its bones' locals; None when it cannot be posed.
	fn pose_original_at(&mut self, character: &str, frame: f64) -> Option<GhostPose>;
}

/// Whether the ghost is on: Pose mode, not looking through a shot, a rig, the view showing the fixed take, a fix
/// island reaching the playhead (`islandsOf(rows)`: start and end frames), and a motion for the character.
pub fn fix_ghost_enabled(on: bool, hidden: bool, has_rig: bool, view: &str, islands: &[(f64, f64)], frame: f64, has_motion: bool) -> bool {
	let reached = islands.iter().any(|(start, end)| frame >= *start && frame <= *end);
	on && !hidden && has_rig && view == "fixed" && reached && has_motion
}

/// What the QA read (`window.__cozyclayFixGhost`) reports.
#[derive(Clone, Debug, PartialEq)]
pub struct FixGhostRead {
	pub visible: bool,
	pub frame: f64,
}

/// The component's state: the one ghost slot and its group's placement.
#[derive(Clone, Debug)]
pub struct FixOriginalGhost {
	pub material: HandleMaterial,
	slot_rig: Option<u64>,
	pub ghost: Option<Ghost>,
	bones: Vec<usize>,
	pub group_matrix: M4,
}

impl Default for FixOriginalGhost {
	fn default() -> Self {
		FixOriginalGhost { material: ghost_material_of(), slot_rig: None, ghost: None, bones: Vec::new(), group_matrix: IDENTITY }
	}
}

impl FixOriginalGhost {
	/// `showOriginal`: pose the ghost as the original take at `frame`, or hide it.
	pub fn show(&mut self, rig: Option<(&Rig, u64)>, enabled: bool, owner: &mut dyn OriginalOwner, character_id: &str, frame: f64) -> FixGhostRead {
		let rig_id = rig.map(|(_, id)| id);
		if self.slot_rig != rig_id {
			self.ghost = None;
			self.slot_rig = rig_id;
		}
		let state = enabled && owner.has_live_state(character_id);
		if state {
			let pose = owner.pose_original_at(character_id, frame);
			if let (Some(_), None, Some((rig, _))) = (&pose, &self.ghost, rig) {
				let mut g = ghost_of_rig(rig, &self.material);
				g.name = Some(FIX_GHOST_NAME.into());
				self.bones = bones_of_rig(&g.rig);
				self.ghost = Some(g);
			}
			if let (Some(pose), Some(g)) = (&pose, self.ghost.as_mut()) {
				for (i, &b) in self.bones.iter().enumerate() {
					if let Some((q, p)) = pose.get(i) {
						g.rig.nodes[b].quaternion = *q;
						g.rig.nodes[b].position = *p;
					}
				}
				update_world(&mut g.rig);
			}
			if let Some(g) = self.ghost.as_mut() {
				g.visible = pose.is_some();
			}
		} else if let Some(g) = self.ghost.as_mut() {
			g.visible = false;
		}
		FixGhostRead { visible: self.ghost.as_ref().is_some_and(|g| g.visible), frame }
	}

	/// `follow`: under the rig's parent's world matrix (left as it was with no parent).
	pub fn follow(&mut self, rig_parent_world: Option<M4>) {
		if let Some(m) = rig_parent_world {
			self.group_matrix = m;
		}
	}
}

/// `FixOriginalGhost` (fix-original-ghost.jsx), a React component: the port is the `FixOriginalGhost` state above.
pub fn fix_original_ghost(_arg0: &TVal) -> TVal {
	TVal::Null
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[];

#[cfg(test)]
mod tests {
	use super::*;

	struct Owner(bool);
	impl OriginalOwner for Owner {
		fn has_live_state(&self, _c: &str) -> bool {
			true
		}
		fn pose_original_at(&mut self, _c: &str, frame: f64) -> Option<GhostPose> {
			self.0.then(|| vec![([0.0, 0.0, 0.0, 1.0], [frame, 1.0, 0.0])])
		}
	}

	fn rig() -> Rig {
		let node = |name: &str, kind, parent| RigNode { name: name.into(), kind, parent, children: vec![], position: [0.0; 3], quaternion: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3], visible: true, mesh: None };
		let mut nodes = vec![node("", NodeKind::Group, None), node("mixamorigHips", NodeKind::Bone, Some(0))];
		nodes[0].children.push(1);
		Rig { model: "x-bot-tpose".into(), nodes, parent_world: IDENTITY, world: vec![IDENTITY; 2], pose_bind: None }
	}

	#[test]
	fn shown_on_island_frames_only() {
		assert!(fix_ghost_enabled(true, false, true, "fixed", &[(10.0, 20.0)], 15.0, true));
		assert!(!fix_ghost_enabled(true, false, true, "fixed", &[(10.0, 20.0)], 25.0, true));
		assert!(!fix_ghost_enabled(true, false, true, "original", &[(10.0, 20.0)], 15.0, true));
		let r = rig();
		let mut g = FixOriginalGhost::default();
		let read = g.show(Some((&r, 1)), true, &mut Owner(true), "a", 12.0);
		assert_eq!(read, FixGhostRead { visible: true, frame: 12.0 });
		assert_eq!(g.ghost.as_ref().unwrap().rig.world[1][12], 12.0);
		assert_eq!(g.ghost.as_ref().unwrap().name.as_deref(), Some(FIX_GHOST_NAME));
		assert!(!g.show(Some((&r, 1)), true, &mut Owner(false), "a", 12.0).visible);
		assert!(!g.show(Some((&r, 1)), false, &mut Owner(true), "a", 12.0).visible);
	}
}
