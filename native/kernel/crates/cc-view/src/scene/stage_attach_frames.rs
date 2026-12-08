//! Port of `src/stage-attach-frames.js` (169 lines at 251d40bb), lane screen-scene: the live world frame a carried
//! prop rides (attachFrameMatrix) and a record's placement matrix (sceneObjectMatrix). The drop conversions
//! (attachPlacementPatch, placeSceneObject) are edits: screen-handles' side.

use super::js::num_or;
use super::stage_characters::PosedRig;
use super::three_object::{self as t, M4};
use cc_doc::json::Value;
use cc_doc::math;

/// Attach track id -> the Mixamo bone carrying that frame (MIXAMO_ATTACH_BONES over SCENE_ATTACH_BONES).
fn attach_bone_name(bone: &str) -> Option<&'static str> {
	Some(match bone {
		"hips" => "Hips",
		"spine" => "Spine",
		"chest" => "Spine1",
		"neck" => "Neck",
		"head" => "Head",
		"leftShoulder" => "LeftArm",
		"leftElbow" => "LeftForeArm",
		"leftHand" => "LeftHand",
		"rightShoulder" => "RightArm",
		"rightElbow" => "RightForeArm",
		"rightHand" => "RightHand",
		"leftKnee" => "LeftLeg",
		"leftFoot" => "LeftFoot",
		"rightKnee" => "RightLeg",
		"rightFoot" => "RightFoot",
		_ => return None,
	})
}

/// JS `attachFrameMatrix(rig, bone)`: the bone's place and turn at unit scale; for no bone, the hips' place at the
/// character group's own turn.
pub fn attach_frame_matrix(rig: &PosedRig, bone: Option<&str>) -> Option<M4> {
	let name = attach_bone_name(bone.unwrap_or("hips"))?;
	let node = rig.rig.find(name)?;
	let (p, q, _) = t::decompose(&rig.worlds[node]);
	if bone.is_some() {
		return Some(t::compose(p, q, [1.0; 3]));
	}
	let (_, root_q, _) = t::decompose(&rig.group_world);
	Some(t::compose(p, root_q, [1.0; 3]))
}

/// JS `sceneObjectMatrix(object)`.
pub fn scene_object_matrix(object: &Value) -> M4 {
	let d = math::PI / 180.0;
	let n = |k: &str, dflt: f64| num_or(object.get(k), dflt);
	t::compose([n("x", 0.0), n("y", 0.0), n("z", 0.0)], t::q_from_euler([n("rotX", 0.0) * d, n("rot", 0.0) * d, n("rotZ", 0.0) * d], t::Order::Xyz), [n("scaleX", 1.0), n("scaleY", 1.0), n("scaleZ", 1.0)])
}
