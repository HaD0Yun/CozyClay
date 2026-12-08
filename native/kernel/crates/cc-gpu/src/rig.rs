//! Rig characters: the skinned model's skeleton.
//!
//! Lane `picture-figure` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/rig-model.js 160 (buildRigModel)`
//! - `src/scene-mesh-cache.js 131 (loading the model file)`
//! - `public rig models (x-bot-tpose): skeleton and bind pose`
//!
//! Measured by: the Bone nodes of every dump at rest and the boneMatrices of the skinned meshes.
//! Map stub: the signatures are the map's guess; the lane may retype a function only it calls (its check follows).
#![allow(unused_variables, dead_code)]

/// The skeleton of a rig model: bone names, parents, bind (rest) local matrices.
#[derive(Debug, Clone)]
pub struct Skeleton {
	pub names: Vec<String>,
	pub parents: Vec<Option<usize>>,
	pub rest: Vec<crate::frame::Mat4>,
}

pub fn skeleton(model: &str) -> Result<Skeleton, String> {
	let _ = model;
	unimplemented!("picture-figure: rig::skeleton")
}

/// The module against the JS original's records (tests/traces.rs runs it). Map stub: reports every case as not
/// ported until the lane writes it.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	vec![crate::measure::CaseResult::differs(format!("rig ({} captures)", inputs.captures().len()), "not ported")]
}
