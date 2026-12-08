//! A look drawn over a rig character's bones.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/lowvis/studio/skin-pose.js 64 (jointBones, fingerBones, followBones)`
//! - `src/lowvis/studio/skin.jsx 38 (LowvisSkin: the rig's meshes hidden, the look in their place)`
//!
//! Measured by: the character meshes of every dump, given the rig bones' world matrices of the same dump.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

use crate::fragment::Fragment;

/// The look's figure following a rig's bones: `bones` the world matrices of the 17 joint bones (jointBones order),
/// `closed` the hands the take holds closed, at `scale`.
pub fn follow_bones(look: &str, tint: Option<&str>, colour: Option<&str>, bones: &[crate::frame::Mat4], scale: f64, closed: [bool; 2]) -> Fragment {
	let _ = (look, tint, colour, bones, scale, closed);
	unimplemented!("picture-figure: skin_pose::follow_bones")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("skin_pose ({} captures)", inputs.captures().len()), "not ported")]
}
