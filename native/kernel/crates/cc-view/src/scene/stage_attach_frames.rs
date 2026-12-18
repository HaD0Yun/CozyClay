//! Port of `src/stage-attach-frames.js` (169 lines at 251d40bb), lane screen-scene: the live world frame a carried
//! prop rides (attachFrameMatrix) and a record's placement matrix (sceneObjectMatrix). The drop conversions
//! (attachPlacementPatch, placeSceneObject) are edits: screen-handles' side.
//! Lane looks-assets adds the arithmetic of the drop conversion (sceneObjectPlacement, attachPlacementPatch over
//! matrices the page reads off the kernel view), which the page's glue `src/kernel/attach-kernel.js` calls.

use super::js::num_or;
use super::stage_characters::PosedRig;
use super::three_object::{self as t, M4};
use cc_doc::json::Value;
use cc_doc::math;

/// Attach track id -> the rig bone carrying that frame (MIXAMO_ATTACH_BONES over SCENE_ATTACH_BONES).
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

/// The nine authored channels of a placement, in the JS object's key order.
pub const PLACEMENT_KEYS: [&str; 9] = ["x", "y", "z", "rotX", "rot", "rotZ", "scaleX", "scaleY", "scaleZ"];

/// JS `sceneObjectPlacement(matrix)`: Matrix4.decompose, Euler.setFromQuaternion (XYZ), each channel rounded to 1e-6
/// (`Math.round(value * 1e6) / 1e6`); None when a channel is not finite (a singular frame).
pub fn scene_object_placement(matrix: &M4) -> Option<[f64; 9]> {
	let (p, q, s) = t::decompose(matrix);
	let e = crate::handles::three::euler_xyz_from_quat(q);
	let rad2deg = 180.0 / math::PI;
	let round = |v: f64| math::round(v * 1e6) / 1e6;
	let out = [round(p[0]), round(p[1]), round(p[2]), round(e[0] * rad2deg), round(e[1] * rad2deg), round(e[2] * rad2deg), round(s[0]), round(s[1]), round(s[2])];
	out.iter().all(|v| v.is_finite()).then_some(out)
}

/// JS `attachPlacementPatch(world, attach, frameOf)` with the frame already read: `frame` None places in the world
/// (no attach); Some(frame) expresses `world` in that frame (`world.premultiply(frame.invert())`).
pub fn attach_placement_patch(world: &M4, frame: Option<&M4>) -> Option<[f64; 9]> {
	match frame {
		None => scene_object_placement(world),
		Some(f) => scene_object_placement(&t::mul(&t::invert(f), world)),
	}
}

#[cfg(test)]
mod placement_tests {
	use super::*;

	fn object(text: &str) -> Value {
		cc_doc::json::parse(text).unwrap()
	}

	/// A record's matrix read back gives its own numbers (the Inspector's round trip, JS rounding to 1e-6).
	#[test]
	fn record_round_trip() {
		let o = object(r#"{"x":1.5,"y":0.25,"z":-2,"rotX":10,"rot":30,"rotZ":-20,"scaleX":2,"scaleY":1,"scaleZ":0.5}"#);
		let p = scene_object_placement(&scene_object_matrix(&o)).unwrap();
		assert_eq!(p, [1.5, 0.25, -2.0, 10.0, 30.0, -20.0, 2.0, 1.0, 0.5]);
	}

	/// In a frame: the world matrix expressed in the frame, so frame * local = world.
	#[test]
	fn placement_in_a_frame() {
		let frame = scene_object_matrix(&object(r#"{"x":2,"y":1,"z":0,"rot":90}"#));
		let world = scene_object_matrix(&object(r#"{"x":2,"y":1,"z":-1,"rot":90}"#));
		let p = attach_placement_patch(&world, Some(&frame)).unwrap();
		// one metre along world -z is one metre along the frame's -x... rotated by 90 about y: local x = 1
		assert!((p[0] - 1.0).abs() < 1e-9 && p[1].abs() < 1e-9 && p[2].abs() < 1e-9, "{p:?}");
		assert!(p[3].abs() < 1e-9 && p[4].abs() < 1e-9 && p[5].abs() < 1e-9, "{p:?}");
	}

	/// A singular frame inverts to zeros; the zero matrix decomposes to identity turn, unit scale, zero place in
	/// three r187 (det 0), so the patch is the origin: finite, as the JS answers it.
	#[test]
	fn singular_frame() {
		let world = scene_object_matrix(&object(r#"{"x":1}"#));
		let p = attach_placement_patch(&world, Some(&[0.0; 16])).unwrap();
		assert_eq!(p, [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0]);
	}

	/// A matrix with a NaN gives no placement.
	#[test]
	fn not_finite() {
		let mut m = scene_object_matrix(&object("{}"));
		m[12] = f64::NAN;
		assert!(scene_object_placement(&m).is_none());
	}
}
