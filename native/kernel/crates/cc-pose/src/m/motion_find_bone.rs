//! Port of `src/motion/find-bone.js` (13 lines at 7ce50923), lane pose-ik.
use crate::m::motion_ik::Scene;
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;
use cc_view::scene::rig_model::normalize_bone_name;

/// The nodes under `root` in three.js `traverse` order (the node itself, then each child's subtree in order).
pub fn traverse(rig: &Rig, root: usize) -> Vec<usize> {
	let mut out = Vec::new();
	let mut stack = vec![root];
	while let Some(i) = stack.pop() {
		out.push(i);
		for &c in rig.nodes[i].children.iter().rev() {
			stack.push(c);
		}
	}
	out
}

/// `findBone(root, name)`: the first bone under `root` (traverse order) whose normalised name equals the
/// normalised `name` or ends with it (the matcher accepts the `mixamorig:` prefix and prefix-less rigs).
pub fn find_bone(rig: &Rig, root: usize, name: &str) -> Option<usize> {
	let target = normalize_bone_name(name);
	traverse(rig, root).into_iter().find(|&i| {
		if rig.nodes[i].kind != NodeKind::Bone {
			return false;
		}
		let norm = normalize_bone_name(&rig.nodes[i].name);
		norm == target || norm.ends_with(&target)
	})
}

fn find_bone_adapter(c: &mut Call) -> Res<TVal> {
	let Some(sc) = Scene::of(&c.args) else { return Ok(TVal::Null) };
	let Some(root) = sc.index(c.arg(0)) else { return Ok(TVal::Null) };
	Ok(match find_bone(&sc.rig, root, trace::string(c.arg(1))) {
		Some(i) => sc.node(i),
		None => TVal::Null,
	})
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[("findBone", find_bone_adapter)];
