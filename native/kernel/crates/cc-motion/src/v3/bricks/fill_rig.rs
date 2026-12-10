//! Port of src/motion3/bricks/fill-rig.js: the MotionBricks fill reads and writes poses through its body model, which
//! is mapped onto the X Bot's and the Y Bot's skeleton only. On an adapted rig it would read the wrong joints, so it
//! refuses there until that body model is mapped onto adapted rigs.
use super::host::{thrown, R};
use super::Skeleton;

/// motion3/rigs/posted.js BUILT_IN: the bodies motion3 ships.
const BUILT_IN: [&str; 2] = ["x-bot-tpose", "y-bot-tpose"];

/// posted.js `isBuiltInRig(model)`.
pub fn is_built_in_rig(model: Option<&str>) -> bool {
	model.is_some_and(|m| BUILT_IN.contains(&m))
}

/// `fillRig(sk)`: TARGET_NOT_READY unless the skeleton is the X Bot's or the Y Bot's.
pub fn fill_rig(sk: &Skeleton) -> R<()> {
	if is_built_in_rig(sk.model.as_deref()) {
		return Ok(());
	}
	let name = sk.model.clone().unwrap_or_else(|| "this character".to_string());
	thrown(Some("TARGET_NOT_READY"), format!("MotionBricks fill runs on the X Bot and the Y Bot only: {name} is an adapted rig, which its body model does not map yet"))
}
