//! Port of `src/rig-model.js` (160 lines at 251d40bb), lane screen-scene: the rig character's model, its bones from
//! the rig JSON (`src/motion3/rigs/x-bot-tpose.json`, `y-bot-tpose.json`), named `mixamorig<name>`, under one root
//! group the caller scales by 0.01. Also the bone side of `src/poses.js` the playback and the Studio's pose effect
//! use (primeBindPose, applyPose, applyHipsOffset, DEFAULT_POSE, POSE_BONES) and `REST_BONES` of
//! `src/stage-startup-defaults.js`.
//!
//! Not drawn, so not built: the two skinned meshes (`Figure_Surface`, `Figure_Joints`) buildRigModel cuts from the
//! look: skin.jsx hides every mesh of a rig the look draws over (LowvisSkin), so the draw holds none of them. The
//! physics surface, ghosts and part colours that read those meshes are not this lane's.

use super::three_object::{self as t, M4, Q, V3};
use cc_doc::json::{self, Value};
use std::sync::OnceLock;

pub const X_BOT_JSON: &str = include_str!("../../../../../../src/motion3/rigs/x-bot-tpose.json");
pub const Y_BOT_JSON: &str = include_str!("../../../../../../src/motion3/rigs/y-bot-tpose.json");

/// One rig JSON's bones in file order.
#[derive(Debug, Clone)]
pub struct RigData {
	pub model: String,
	/// The file's bone names (no prefix).
	pub names: Vec<String>,
	pub parent: Vec<i64>,
	pub local_pos: Vec<V3>,
	pub local_quat: Vec<Q>,
	/// Children of each bone, in file order (bones[parent].add(bones[i])).
	pub children: Vec<Vec<usize>>,
}

fn read_rig(model: &str, text: &str) -> RigData {
	let v = json::parse(text).expect("rig json");
	let bones = v.get("bones").and_then(Value::as_arr).expect("rig bones");
	let arr = |b: &Value, k: &str| -> Vec<f64> { b.get(k).and_then(Value::as_arr).unwrap().iter().map(|x| x.as_f64().unwrap()).collect() };
	let parent: Vec<i64> = bones.iter().map(|b| b.get("parent").and_then(Value::as_f64).unwrap() as i64).collect();
	let mut children = vec![Vec::new(); bones.len()];
	for (i, &p) in parent.iter().enumerate() {
		if p >= 0 {
			children[p as usize].push(i);
		}
	}
	RigData {
		model: model.to_string(),
		names: bones.iter().map(|b| b.get("name").and_then(Value::as_str).unwrap().to_string()).collect(),
		parent,
		local_pos: bones.iter().map(|b| { let p = arr(b, "localPos"); [p[0], p[1], p[2]] }).collect(),
		local_quat: bones.iter().map(|b| { let q = arr(b, "localQuat"); [q[0], q[1], q[2], q[3]] }).collect(),
		children,
	}
}

/// The rig JSON of a model id ("x-bot-tpose", "y-bot-tpose"), or None (buildRigModel throws for another model).
pub fn rig_data(model: &str) -> Option<&'static RigData> {
	static X: OnceLock<RigData> = OnceLock::new();
	static Y: OnceLock<RigData> = OnceLock::new();
	match model {
		"x-bot-tpose" => Some(X.get_or_init(|| read_rig(model, X_BOT_JSON))),
		"y-bot-tpose" => Some(Y.get_or_init(|| read_rig(model, Y_BOT_JSON))),
		_ => None,
	}
}

/// A built rig model: the live bones (local position and quaternion), with the bind primeBindPose stamped.
#[derive(Debug, Clone)]
pub struct RigModel {
	pub data: &'static RigData,
	/// `mixamorig<name>` per bone.
	pub bone_names: Vec<String>,
	pub position: Vec<V3>,
	pub quaternion: Vec<Q>,
	/// The traverse order of the bones from the root (depth first, children in add order).
	pub order: Vec<usize>,
}

/// `buildRigModel(model)`: the bones at their bind; None for a model with no rig.
pub fn build_rig_model(model: &str) -> Option<RigModel> {
	let data = rig_data(model)?;
	let mut order = Vec::new();
	let mut stack = vec![0usize];
	while let Some(i) = stack.pop() {
		order.push(i);
		for &c in data.children[i].iter().rev() {
			stack.push(c);
		}
	}
	Some(RigModel {
		data,
		bone_names: data.names.iter().map(|n| format!("mixamorig{n}")).collect(),
		position: data.local_pos.clone(),
		quaternion: data.local_quat.clone(),
		order,
	})
}

impl RigModel {
	/// Each bone's matrixWorld under `model_world` (the root group's own world matrix): parent x local, down from
	/// bone 0, as updateMatrixWorld computes it.
	pub fn worlds(&self, model_world: &M4) -> Vec<M4> {
		let mut out = vec![t::IDENTITY; self.position.len()];
		for &i in &self.order {
			let local = t::compose(self.position[i], self.quaternion[i], [1.0; 3]);
			let p = self.data.parent[i];
			out[i] = if p < 0 { t::mul(model_world, &local) } else { t::mul(&out[p as usize], &local) };
		}
		out
	}
	/// The first bone in traverse order whose normalised name equals or ends with the normalised `target`
	/// (motion3/playback.js controlBones, skin-pose.js jointBones).
	pub fn find(&self, target: &str) -> Option<usize> {
		let target = normalize_bone_name(target);
		// `first`: the first bone of each normalised name, in traverse order (a Map keeps insertion order)
		let mut seen: Vec<String> = Vec::new();
		let mut firsts: Vec<usize> = Vec::new();
		for &i in &self.order {
			let n = normalize_bone_name(&self.bone_names[i]);
			if !seen.contains(&n) {
				seen.push(n);
				firsts.push(i);
			}
		}
		seen.iter().zip(firsts).find(|(n, _)| **n == target || n.ends_with(&target)).map(|(_, i)| i)
	}
}

/// poses.js `normalizeBoneName`.
pub fn normalize_bone_name(name: &str) -> String {
	name.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect()
}

/// poses.js POSE_BONES: (id, bone).
pub const POSE_BONES: [(&str, &str); 20] = [
	("hips", "mixamorigHips"),
	("spine", "mixamorigSpine"),
	("chest", "mixamorigSpine1"),
	("upperChest", "mixamorigSpine2"),
	("neck", "mixamorigNeck"),
	("head", "mixamorigHead"),
	("lShoulder", "mixamorigLeftShoulder"),
	("rShoulder", "mixamorigRightShoulder"),
	("lArm", "mixamorigLeftArm"),
	("rArm", "mixamorigRightArm"),
	("lForeArm", "mixamorigLeftForeArm"),
	("rForeArm", "mixamorigRightForeArm"),
	("lHand", "mixamorigLeftHand"),
	("rHand", "mixamorigRightHand"),
	("lUpLeg", "mixamorigLeftUpLeg"),
	("rUpLeg", "mixamorigRightUpLeg"),
	("lLeg", "mixamorigLeftLeg"),
	("rLeg", "mixamorigRightLeg"),
	("lFoot", "mixamorigLeftFoot"),
	("rFoot", "mixamorigRightFoot"),
];

/// poses.js DEFAULT_POSE bones.
pub fn default_pose() -> Value {
	json::parse(r#"{"id":"default","bones":{"lArm":[1.5632,0.1164,-0.2889],"rArm":[1.5632,-0.1164,0.2889],"lForeArm":[-0.0076,0.0003,-0.0874],"rForeArm":[-0.0076,-0.0003,0.0874]}}"#).unwrap()
}

fn bone_matches(bone_name: &str, entry_bone: &str) -> bool {
	let norm = normalize_bone_name(bone_name);
	let target = normalize_bone_name(entry_bone);
	norm == target || norm.ends_with(&target) || target.ends_with(&norm)
}

/// poses.js qFromEuler (XYZ).
fn q_from_euler(x: f64, y: f64, z: f64) -> Q {
	t::q_from_euler([x, y, z], t::Order::Xyz)
}
/// poses.js qMultiply (its own term order).
fn q_multiply(a: Q, b: Q) -> Q {
	let (ax, ay, az, aw) = (a[0], a[1], a[2], a[3]);
	let (bx, by, bz, bw) = (b[0], b[1], b[2], b[3]);
	[aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz]
}

impl RigModel {
	/// poses.js `applyPose(root, pose)`: per POSE_BONES joint with an [x, y, z] in `pose`, delta x bind on every
	/// matching bone (the first of a nested chain only).
	pub fn apply_pose(&mut self, pose: &Value) {
		for (id, bone) in POSE_BONES {
			let Some(value) = pose.get(id).and_then(Value::as_arr) else { continue };
			if value.len() < 3 {
				continue;
			}
			let list: Vec<usize> = self.order.iter().copied().filter(|&i| bone_matches(&self.bone_names[i], bone)).collect();
			if list.is_empty() {
				continue;
			}
			let num = |v: &Value| super::js::to_number(v);
			let delta = q_from_euler(num(&value[0]), num(&value[1]), num(&value[2]));
			let mut rotated: Vec<usize> = Vec::new();
			for b in list {
				if !rotated.is_empty() && self.descends_from(b, &rotated) {
					continue;
				}
				rotated.push(b);
				let q = q_multiply(delta, self.data.local_quat[b]);
				self.quaternion[b] = q;
			}
		}
	}
	fn descends_from(&self, bone: usize, rotated: &[usize]) -> bool {
		let mut p = self.data.parent[bone];
		while p >= 0 {
			if rotated.contains(&(p as usize)) {
				return true;
			}
			p = self.data.parent[p as usize];
		}
		false
	}
	/// poses.js `applyHipsOffset(root, rootY)`.
	pub fn apply_hips_offset(&mut self, root_y: f64) {
		let Some(hips) = self.order.iter().copied().find(|&i| bone_matches(&self.bone_names[i], "mixamorigHips")) else { return };
		self.position[hips][1] = self.data.local_pos[hips][1] + if root_y.is_finite() { root_y } else { 0.0 };
	}
}
