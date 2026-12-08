//! Port of `src/lowvis/studio/skin.jsx` (38 lines at 251d40bb), lane screen-scene, with what it runs of
//! `src/lowvis/studio/skin-pose.js` (jointBones, fingerBones, handsClosed, followBones): the figure look drawn over a
//! rig character. The look's object3D hangs in the scene root (a `<primitive>` child of the Canvas) with the
//! character's pick id; at every matrix update it takes its joints from the rig's bones (world place / scale,
//! world turn x the joint's inverse source rest turn), stored as Float32 as the JS arrays store them. The rig's own
//! meshes are hidden (they are not built here: rig_model.rs).

use super::looks::{self, rig17};
use super::rig_model::RigModel;
use super::three_object::{self as t, Graph, Node, M4};
use cc_doc::json::Value;
use cc_doc::math;

/// rig17 joint -> the rig's control bone (skin-pose.js jointBones).
pub fn joint_bones(rig: &RigModel) -> Vec<Option<usize>> {
	rig17().joints.iter().map(|j| rig.find(j)).collect()
}

/// skin-pose.js handsClosed: per side 1 where the middle finger's first bone is curled past 37.5 degrees from its
/// bind turn (MIDDLE_BIND: the X Bot's local quaternion of that bone).
pub fn hands_closed(rig: &RigModel) -> [bool; 2] {
	let closed = 37.5 * math::PI / 180.0;
	let xbot = super::rig_model::rig_data("x-bot-tpose").unwrap();
	let mut out = [false; 2];
	for (k, side) in ["Left", "Right"].iter().enumerate() {
		let target = super::rig_model::normalize_bone_name(&format!("{side}HandMiddle1"));
		let Some(bone) = rig.order.iter().copied().find(|&i| super::rig_model::normalize_bone_name(&rig.bone_names[i]).ends_with(&target)) else { continue };
		let q = rig.quaternion[bone];
		let b = xbot.local_quat[xbot.names.iter().position(|n| n == &format!("{side}HandMiddle1")).unwrap()];
		let d = (q[0] * b[0] + q[1] * b[1] + q[2] * b[2] + q[3] * b[3]).abs().min(1.0);
		// Math.acos
		let acos = math::atan2(math::sqrt((1.0 - d) * (1.0 + d)), d);
		out[k] = 2.0 * acos > closed;
	}
	out
}

/// LowvisSkin of a rig character: the cube look posed from `worlds` (the rig's bone world matrices), drawn `scale`
/// large, with `pick_id` as its characterPick. Answers nothing when a joint has no bone (skin.jsx draws nothing).
pub fn lowvis_skin(graph: &mut Graph, parent: usize, rig: &RigModel, worlds: &[M4], scale: f64, pick_id: Option<&str>) {
	let bones = joint_bones(rig);
	if bones.iter().any(Option::is_none) {
		return;
	}
	let rig17 = rig17();
	let closed = hands_closed(rig);
	let mut root = Node::group();
	root.scale = [scale; 3];
	root.user.push(("characterPick".to_string(), pick_id.map_or(Value::Null, Value::str)));
	let root = graph.add(parent, root);
	// followBones: the joints from the bones, Float32 as the look's arrays hold them
	let mut joints = Vec::with_capacity(bones.len());
	for (j, bone) in bones.iter().enumerate() {
		let w = &worlds[bone.unwrap()];
		let p = [w[12], w[13], w[14]];
		let p = t::div(p, scale).map(|v| v as f32 as f64);
		let (_, q, _) = t::decompose(w);
		let r = rig17.source_rest_quat[j];
		let from_rest = t::q_invert([r[0], r[1], r[2], r[3]]);
		let q = t::q_mul(q, from_rest).map(|v| v as f32 as f64);
		let mut g = Node::group();
		g.position = p;
		g.quaternion = q;
		joints.push(graph.add(root, g));
	}
	for item in looks::cube_items() {
		let mut node = Node::item(item.kind, 0, vec![looks::cube_material(item.material)]);
		node.position = item.position;
		node.cast_shadow = item.cast_shadow;
		node.receive_shadow = item.receive_shadow;
		if let Some((side, shape)) = &item.hand {
			let is_closed = closed[if side == "Left" { 0 } else { 1 }];
			node.visible = if *shape == "fist" { is_closed } else { !is_closed };
		}
		let gid = graph.geometry(item.geometry.clone());
		if let super::three_object::Draws::Item { geometry, .. } = &mut node.draws {
			*geometry = gid;
		}
		graph.add(joints[item.joint], node);
	}
}
