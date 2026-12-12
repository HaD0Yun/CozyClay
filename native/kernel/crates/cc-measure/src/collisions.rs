//! Body collisions of a rig in the page's motion check (src/studio-agent-motion.js over src/motion/fix-collisions.js
//! 849 lines, src/motion/collision-blockers.js 290, src/motion/far-box.js 17).
//!
//! The three JS modules are ported one to one in crate cc-pose (`m::motion_fix_collisions`,
//! `m::motion_collision_blockers`, `m::motion_far_box`; PORT-pose.md, lane pose-collide), in the value form their
//! trace checks run them in: a rig is the three.js tree as a `TVal` node. This module is their typed door for a
//! `cc_pose::types::Rig` (the rig cc-pose builds and poses): the rig as that tree (bones, world matrices,
//! userData.poseBind; no skin, since the contact radii are handed over measured), and the calls the motion check
//! makes: `supportsCollisionCleanup`, `buildCollisionCapsules` and `detectPenetrations`, `collisionBlockers`.
//! Nothing is computed twice: every number comes from the cc-pose port.
//!
//! Per-rig tables the JS carries (rules 1 and 2, ported as they are in cc-pose): fix-collisions.js CAPSULE_DEFS
//! (one capsule per Mixamo bone pair with its radius joint and caps), FINGER_NAMES, CHAIN_ROOT_CAPSULE, HOP_SEARCH and
//! HOP_LIMIT, and the per-object-kind sizes of OBJECT_LIBRARY below (scene-objects.js, the boxes a record with no
//! footprint stands for).

use cc_doc::json::Value;
use cc_pose::m::motion_collision_blockers as blockers;
use cc_pose::m::motion_fix_collisions as fix;
use cc_pose::trace::{Node, TVal};
use cc_pose::types::{NodeKind, Rig, V3};
use std::sync::Arc;

pub use fix::{Blocker, CollisionCapsules, Penetration};

/// scene-objects.js OBJECT_LIBRARY: the fields collision-blockers.js resolveSize reads (kind, footprint, height).
pub fn object_library() -> Vec<Value> {
	let entry = |kind: &str, w: f64, d: f64, h: f64| Value::obj(vec![("kind", Value::str(kind)), ("footprint", Value::obj(vec![("width", Value::Num(w)), ("depth", Value::Num(d))])), ("height", Value::Num(h))]);
	vec![entry("cube", 1.0, 1.0, 1.0), entry("sphere", 1.0, 1.0, 1.0), entry("capsule", 0.7, 0.7, 1.4), entry("cylinder", 1.0, 1.0, 1.0), entry("cone", 1.0, 1.0, 1.0), entry("plane", 2.0, 2.0, 0.0)]
}

/// The rig as the three.js tree the cc-pose port reads: node `i` of the rig is node id `i`; world matrices as the rig
/// holds them (call `poses::update_all` first, as the JS calls `updateMatrixWorld`); the root carries
/// userData.poseBind (each bone's bind position and quaternion).
pub fn rig_tree(rig: &Rig) -> TVal {
	fn kind_of(k: NodeKind) -> &'static str {
		match k {
			NodeKind::Bone => "Bone",
			NodeKind::Group => "Group",
			NodeKind::Mesh => "Mesh",
			NodeKind::SkinnedMesh => "SkinnedMesh",
			NodeKind::Other => "Object3D",
		}
	}
	fn bare(rig: &Rig, i: usize) -> Node {
		let n = &rig.nodes[i];
		Node {
			id: i as i64,
			kind: kind_of(n.kind).into(),
			name: n.name.clone(),
			bone: n.kind == NodeKind::Bone,
			position: n.position,
			quaternion: n.quaternion,
			scale: n.scale,
			up: [0.0, 1.0, 0.0],
			world: rig.world[i],
			visible: n.visible,
			user_data: TVal::Obj(Vec::new()),
			mesh: TVal::Obj(Vec::new()),
			children: Vec::new(),
		}
	}
	fn build(rig: &Rig, i: usize, user_data: Option<TVal>) -> TVal {
		let mut node = bare(rig, i);
		node.children = rig.nodes[i].children.iter().map(|&c| build(rig, c, None)).collect();
		if let Some(u) = user_data {
			node.user_data = u;
		}
		TVal::Node(Arc::new(node))
	}
	let pose_bind = rig.pose_bind.as_ref().map(|list| {
		TVal::Map(
			list.iter()
				.map(|(i, p, q)| {
					// poses.js primeBindPose's record: the quaternion's own fields and a plain position
					let position = TVal::Obj(vec![("x".into(), TVal::Num(p[0])), ("y".into(), TVal::Num(p[1])), ("z".into(), TVal::Num(p[2]))]);
					let record = TVal::Obj(vec![("x".into(), TVal::Num(q[0])), ("y".into(), TVal::Num(q[1])), ("z".into(), TVal::Num(q[2])), ("w".into(), TVal::Num(q[3])), ("position".into(), position)]);
					(TVal::Node(Arc::new(bare(rig, *i))), record)
				})
				.collect(),
		)
	});
	let user = pose_bind.map(|m| TVal::Obj(vec![("poseBind".into(), m)]));
	build(rig, 0, user)
}

/// motion/ik.js measureContactRadii's answer (`{ joint: radius }`) as the JS value the capsule builder reads.
pub fn radii_value(radii: &[(String, f64)]) -> TVal {
	TVal::Obj(radii.iter().map(|(k, v)| (k.clone(), TVal::Num(*v))).collect())
}

/// `supportsCollisionCleanup(rig)`: the rig carries every bone the capsule table requires.
pub fn supports_collision_cleanup(tree: &TVal) -> bool {
	fix::supports_collision_cleanup(tree)
}

/// `buildCollisionCapsules(rig, radii)`: the capsules of the rig's current pose with their rest calibration, or None
/// when a required bone is missing.
pub fn collision_capsules(tree: &TVal, radii: &TVal) -> Option<CollisionCapsules> {
	fix::collision_capsules(tree, radii)
}

/// `detectPenetrations(capsules, { blockers })` with the JS's other defaults: each penetration as
/// `(capsule id, other id, depth)`, deepest first (`{ a: p.a.def.id, b: p.b.def?.id ?? p.b.id, depth }`).
pub fn penetrations(capsules: Option<&CollisionCapsules>, shapes: &[Blocker]) -> Vec<(String, String, f64)> {
	let options = fix::DetectOptions { blockers: shapes.to_vec(), ..Default::default() };
	fix::detect_penetrations(capsules, &options).into_iter().map(|p| (p.a.def.id.clone(), p.b.def.id.clone(), p.depth)).collect()
}

/// `collisionBlockers({ rigs, activeId, characterIds, sceneObjects, library })`: the other cast members' capsules
/// (fingers left out) as they stand now, then one upright box per scene object. `rigs`: (character id, rig tree,
/// its measured contact radii); `cast`: the current cast's rows (characterIds).
pub fn collision_blockers(rigs: &[(String, TVal, TVal)], active_id: &str, cast: &[Value], scene_objects: &[Value]) -> Vec<Blocker> {
	let rig_map = TVal::Map(rigs.iter().map(|(id, tree, _)| (TVal::Str(id.clone()), tree.clone())).collect());
	// measureContactRadii per rig (the JS measures each rig once and keeps the answer)
	let radii = TVal::Map(rigs.iter().map(|(id, _, r)| (TVal::Str(id.clone()), r.clone())).collect());
	let ids = TVal::Arr(cast.iter().map(cc_pose::m::domains_motion::js::from_json).collect());
	let mut out = blockers::character_blocker_list(&rig_map, Some(active_id), &radii, &ids);
	let library = object_library();
	out.extend(blockers::scene_object_blockers(scene_objects, &blockers::SceneBlockerOptions { library: Some(&library), characters: cast.to_vec(), ..Default::default() }));
	out
}

/// far-box.js farFromBox (cc-pose's `motion_far_box`): the quick test before a capsule's search against a box.
pub fn far_from_box(a: V3, b: V3, center: V3, reach: f64, gap: f64) -> bool {
	cc_pose::m::motion_far_box::far_from_box(a, b, center, reach, gap)
}

#[cfg(test)]
mod tests {
	use super::*;

	/// far-box.js: a capsule clearly past the gap is far; one touching it is not (values from the JS in Node).
	#[test]
	fn far_box_as_the_js() {
		assert!(far_from_box([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [3.0, 0.5, 0.0], 1.0, 0.5));
		assert!(!far_from_box([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.4, 0.5, 0.0], 1.0, 0.5));
	}

	/// blockerSummary's ids: an object box is `obj:<id>`; a hidden or attached record is no blocker.
	#[test]
	fn object_boxes() {
		let objects = vec![
			Value::obj(vec![("id", Value::str("a")), ("renderer", Value::str("cube")), ("x", Value::Num(1.0)), ("z", Value::Num(2.0))]),
			Value::obj(vec![("id", Value::str("b")), ("renderer", Value::str("cube")), ("hidden", Value::Bool(true))]),
		];
		let list = collision_blockers(&[], "c1", &[], &objects);
		assert_eq!(list.len(), 1);
		match &list[0] {
			Blocker::Box { id, center, half_extents, .. } => {
				assert_eq!(id, "obj:a");
				assert_eq!(*center, [1.0, 0.5, 2.0]);
				assert_eq!(*half_extents, [0.5, 0.5, 0.5]);
			}
			other => panic!("{other:?}"),
		}
	}
}
