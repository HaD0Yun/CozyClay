//! Port of `src/held-object-edit.jsx` (113 lines at 251d40bb): what the gizmo of an object a compiled take draws
//! stands on (`useHeldObjectEdit` -> `gizmo`: the drawn pose, whether a drag edits the take, the hinge flag, the tip
//! trail), over the scene lane's pose math (scene/held_object_pose.rs). The JS is the specification.
//!
//! Ported: the gizmo's `held` (pose, editable, hinge) and the trail (`HeldTrail`, drawn by furniture/held_object.rs).
//! Not ported: the drag's preview of the track (`withPreview`) and the release's `motion.keyObject` action (a motion
//! edit through the motion domain, which the kernel session does not hold); the handles hand a drag on a take-drawn
//! object the plain placement drag (listed in the lane's handoff).
use super::object_gizmo_parts::Held;
use crate::scene::held_object_pose::{drawn_pose, edit_kind_at, tip_trail, tracked_mover_of};
use crate::scene::object_travel::Tracks;
use cc_doc::json::Value;

/// The selected record's `heldEdit.gizmo` at `frame` (App.jsx 1915: every take of the cast as the object tracks), or
/// None when no take draws it.
pub fn held_of(doc: &Value, frame: u32, id: &str) -> Option<Held> {
	let scene = doc.get("scene")?;
	let objects = scene.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
	let characters = scene.path(&["stage", "characters"]).and_then(Value::as_arr).unwrap_or(&[]);
	let frame_count = scene.path(&["shotDocument", "frameCount"]).and_then(Value::as_f64).filter(|f| f.is_finite()).unwrap_or(0.0);
	let owned = crate::scene::props::cast_tracks(characters);
	let tracks = Tracks(&owned);
	let (_, track) = tracked_mover_of(objects, &tracks, id)?;
	let (centre, quat) = drawn_pose(objects, id, frame as f64, &tracks, frame_count)?;
	let kind = edit_kind_at(Some(track));
	// every track comes from a cast member's take, so `characterId` is set
	Some(Held { centre, quat, editable: matches!(kind, Some("held") | Some("hinge")), hinge: kind == Some("hinge") })
}

/// `HeldTrail`'s input: the tip arc and the key tips (`tipTrail`), None without a hold channel.
pub fn trail_of(doc: &Value, id: &str) -> Option<(Vec<[f64; 3]>, Vec<[f64; 3]>)> {
	let scene = doc.get("scene")?;
	let objects = scene.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
	let characters = scene.path(&["stage", "characters"]).and_then(Value::as_arr).unwrap_or(&[]);
	let owned = crate::scene::props::cast_tracks(characters);
	let tracks = Tracks(&owned);
	let (_, track) = tracked_mover_of(objects, &tracks, id)?;
	tip_trail(objects, id, Some(track))
}
