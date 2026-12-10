//! src/motion3/playback.js: play a take v3 on a live rig: local quaternions straight onto the control bones (the first
//! bone of each normalised name in traverse order; the nested identity "skinned" copies are never written) and the
//! hips position in rig space, every other take bone back to its bind position. The rig root carries the character's
//! placement and the 0.01 centimetre scale, so metres become centimetres here.
//!
//! The rig is cc-view's `RigModel` (the built-in rig the page draws), and applyTakeFrame is already ported there
//! (cc_view::scene::character_playback::apply_take_frame, the page's playback); this module names those functions by
//! the JS's names and adds the two the JS exports besides: controlBones and isTakeV3.
use cc_doc::json::Value;
pub use cc_view::scene::character_playback::{apply_take_frame, Take};
pub use cc_view::scene::rig_model::RigModel;

/// `controlBones(rig, names).bones`: per take bone name, the rig's control bone (RigModel::find), or None.
pub fn control_bones(rig: &RigModel, names: &[String]) -> Vec<Option<usize>> {
	names.iter().map(|n| rig.find(n)).collect()
}

/// `controlBones(rig, names).bindPos`: per take bone, its control bone's bind position (cm), or None.
pub fn bind_positions(rig: &RigModel, names: &[String]) -> Vec<Option<[f64; 3]>> {
	control_bones(rig, names).into_iter().map(|b| b.map(|b| rig.data.local_pos[b])).collect()
}

/// `isTakeV3(motion)`.
pub fn is_take_v3(motion: &Value) -> bool {
	motion.get("schema").and_then(Value::as_str) == Some(super::take::TAKE_SCHEMA)
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_view::scene::rig_model::build_rig_model;

	#[test]
	fn control_bones_find_the_first_of_each_name() {
		let rig = build_rig_model("x-bot-tpose").unwrap();
		let bones = control_bones(&rig, &["Hips".to_string(), "LeftHand".to_string(), "Nope".to_string()]);
		assert_eq!(rig.bone_names[bones[0].unwrap()], "mixamorigHips");
		assert_eq!(rig.bone_names[bones[1].unwrap()], "mixamorigLeftHand");
		assert_eq!(bones[2], None);
		assert!(is_take_v3(&cc_doc::json::parse(r#"{"schema":"cozyclay.take.v3"}"#).unwrap()));
		assert!(!is_take_v3(&Value::Null));
	}

	#[test]
	fn a_frame_goes_onto_the_bones_in_centimetres() {
		let mut rig = build_rig_model("x-bot-tpose").unwrap();
		let take = Take { frame_count: 2, rig: "x-bot-tpose".into(), bones: vec!["Hips".into(), "Spine".into()], rot: vec![0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0], hips: vec![0.0, 1.0, 0.0, 0.0, 1.0, 0.5], objects: vec![], scale: None };
		apply_take_frame(&mut rig, &take, 1.4);
		let h = rig.find("Hips").unwrap();
		assert_eq!(rig.position[h], [0.0, 100.0, 50.0]);
		assert_eq!(rig.quaternion[rig.find("Spine").unwrap()], [1.0, 0.0, 0.0, 0.0]);
	}
}
