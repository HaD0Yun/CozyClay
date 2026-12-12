//! Port of `src/motion/pose-breakdown.js` (54 lines at 7ce50923), lane pose-take: Pose mode's Breakdown, a pose
//! between the nearest authored keys on each side of the playhead: the rig's local bone poses snapshot and restored,
//! interpolated (positions linearly, quaternions by slerp), and the placement between the two keys'. The rig is the
//! traced three.js tree (`TVal::Node`); a changed rig gets its world matrices again (updateMatrixWorld(true)).
use crate::trace::{self, Call, Node, Res, TVal};
use cc_doc::math;
use cc_view::scene::three_object::{compose, mul, M4};
use std::sync::Arc as Rc;

/// `breakdownNeighbors(keyedFrames, frame)`: { before, after, weight }, or None without a key on both sides.
pub fn breakdown_neighbors(keyed_frames: &[f64], frame: f64) -> Option<(f64, f64, f64)> {
	let before = keyed_frames.iter().copied().filter(|v| *v < frame).fold(f64::NEG_INFINITY, f64::max);
	let after = keyed_frames.iter().copied().filter(|v| *v > frame).fold(f64::INFINITY, f64::min);
	if !before.is_finite() || !after.is_finite() {
		return None;
	}
	Some((before, after, (frame - before) / (after - before)))
}

/// A bone's local pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LocalPose {
	pub position: [f64; 3],
	pub quaternion: [f64; 4],
}

/// Object3D.traverse order: the node, then each child's subtree.
fn walk<'a>(n: &'a Node, out: &mut Vec<&'a Node>) {
	out.push(n);
	for c in &n.children {
		if let TVal::Node(c) = c {
			walk(c, out);
		}
	}
}

/// `snapshotLocalRig(rig)`: each bone's local position and quaternion by name (the first bone of a name).
pub fn snapshot_local_rig(rig: Option<&Node>) -> Vec<(String, LocalPose)> {
	let mut out: Vec<(String, LocalPose)> = Vec::new();
	let Some(rig) = rig else { return out };
	let mut nodes = Vec::new();
	walk(rig, &mut nodes);
	for n in nodes {
		if !n.bone || out.iter().any(|(k, _)| *k == n.name) {
			continue;
		}
		out.push((n.name.clone(), LocalPose { position: n.position, quaternion: n.quaternion }));
	}
	out
}

/// The rig with each bone's local pose set by `pose` (None leaves a bone as it is), world matrices updated from the
/// root's (updateMatrixWorld(true); the root itself is not a bone and keeps its world).
fn reposed(root: &Node, pose: &dyn Fn(&Node) -> Option<LocalPose>) -> Node {
	fn go(n: &Node, parent_world: Option<&M4>, pose: &dyn Fn(&Node) -> Option<LocalPose>) -> Node {
		let mut node = n.clone();
		if n.bone {
			if let Some(p) = pose(n) {
				node.position = p.position;
				node.quaternion = p.quaternion;
			}
		}
		if let Some(pw) = parent_world {
			node.world = mul(pw, &compose(node.position, node.quaternion, node.scale));
		}
		let world = node.world;
		node.children = n.children.iter().map(|c| if let TVal::Node(c) = c { TVal::Node(Rc::new(go(c, Some(&world), pose))) } else { c.clone() }).collect();
		node
	}
	go(root, None, pose)
}

/// `restoreLocalRig(rig, snapshot)`: each bone of the snapshot back to its saved local pose.
pub fn restore_local_rig(rig: &Node, snapshot: &[(String, LocalPose)]) -> Node {
	reposed(rig, &|n| snapshot.iter().find(|(k, _)| *k == n.name).map(|(_, p)| *p))
}

/// three.js `Quaternion.slerp` of `a` toward `b` by `t`.
pub fn slerp(a: [f64; 4], b: [f64; 4], t: f64) -> [f64; 4] {
	if t == 0.0 {
		return a;
	}
	if t == 1.0 {
		return b;
	}
	let [x, y, z, w] = a;
	let mut cos_half = w * b[3] + x * b[0] + y * b[1] + z * b[2];
	let mut q = b;
	if cos_half < 0.0 {
		q = [-b[0], -b[1], -b[2], -b[3]];
		cos_half = -cos_half;
	}
	if cos_half >= 1.0 {
		return a;
	}
	let sqr_sin = 1.0 - cos_half * cos_half;
	if sqr_sin <= f64::EPSILON {
		let s = 1.0 - t;
		let r = [s * x + t * q[0], s * y + t * q[1], s * z + t * q[2], s * w + t * q[3]];
		let l = math::sqrt(r[0] * r[0] + r[1] * r[1] + r[2] * r[2] + r[3] * r[3]);
		return if l == 0.0 { [0.0, 0.0, 0.0, 1.0] } else { r.map(|v| v * (1.0 / l)) };
	}
	let sin_half = math::sqrt(sqr_sin);
	let half = math::atan2(sin_half, cos_half);
	let ra = math::sin((1.0 - t) * half) / sin_half;
	let rb = math::sin(t * half) / sin_half;
	[x * ra + q[0] * rb, y * ra + q[1] * rb, z * ra + q[2] * rb, w * ra + q[3] * rb]
}

/// `applyBreakdownPose(rig, before, after, weight)`: each bone both snapshots hold, between the two by `weight`
/// (clamped to 0..1).
pub fn apply_breakdown_pose(rig: &Node, before: &[(String, LocalPose)], after: &[(String, LocalPose)], weight: f64) -> Node {
	let t = 0f64.max(1f64.min(weight));
	reposed(rig, &|n| {
		let a = before.iter().find(|(k, _)| *k == n.name)?.1;
		let b = after.iter().find(|(k, _)| *k == n.name)?.1;
		let p = [0, 1, 2].map(|k| a.position[k] + (b.position[k] - a.position[k]) * t);
		Some(LocalPose { position: p, quaternion: slerp(a.quaternion, b.quaternion, t) })
	})
}

/// `breakdownPlacement(before, after, weight)`: { x, z, rot } between the two by `weight` (clamped to 0..1).
pub fn breakdown_placement(before: [f64; 3], after: [f64; 3], weight: f64) -> [f64; 3] {
	let t = 0f64.max(1f64.min(weight));
	[0, 1, 2].map(|k| before[k] + (after[k] - before[k]) * t)
}

// ---- trace conversions ----

fn snapshot_of(v: &TVal) -> Vec<(String, LocalPose)> {
	match v {
		TVal::Map(e) => e.iter().map(|(k, x)| (k.str().to_string(), LocalPose { position: trace::v3(x.get("position")), quaternion: trace::quat(x.get("quaternion")) })).collect(),
		_ => Vec::new(),
	}
}
fn snapshot_tval(s: &[(String, LocalPose)]) -> TVal {
	TVal::Map(s.iter().map(|(k, p)| (TVal::Str(k.clone()), TVal::Obj(vec![("position".into(), TVal::V3(p.position)), ("quaternion".into(), TVal::Quat(p.quaternion))]))).collect())
}
fn placement_of(v: &TVal) -> [f64; 3] {
	[v.get("x").num(), v.get("z").num(), v.get("rot").num()]
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("breakdownNeighbors", |c: &mut Call| -> Res<TVal> {
		let keyed: Vec<f64> = match c.arg(0) {
			TVal::Arr(a) => a.iter().map(TVal::num).collect(),
			_ => Vec::new(),
		};
		Ok(match breakdown_neighbors(&keyed, trace::num(c.arg(1))) {
			Some((before, after, weight)) => TVal::Obj(vec![("before".into(), TVal::Num(before)), ("after".into(), TVal::Num(after)), ("weight".into(), TVal::Num(weight))]),
			None => TVal::Null,
		})
	}),
	("snapshotLocalRig", |c: &mut Call| -> Res<TVal> {
		let rig = match c.arg(0) {
			TVal::Node(n) => Some(n.as_ref()),
			_ => None,
		};
		Ok(snapshot_tval(&snapshot_local_rig(rig)))
	}),
	("restoreLocalRig", |c: &mut Call| -> Res<TVal> {
		if let TVal::Node(n) = c.arg(0) {
			let next = restore_local_rig(n, &snapshot_of(c.arg(1)));
			c.args[0] = TVal::Node(Rc::new(next));
		}
		Ok(TVal::Undef)
	}),
	("applyBreakdownPose", |c: &mut Call| -> Res<TVal> {
		if let TVal::Node(n) = c.arg(0) {
			let next = apply_breakdown_pose(n, &snapshot_of(c.arg(1)), &snapshot_of(c.arg(2)), trace::num(c.arg(3)));
			c.args[0] = TVal::Node(Rc::new(next));
		}
		Ok(TVal::Undef)
	}),
	("breakdownPlacement", |c: &mut Call| -> Res<TVal> {
		let [x, z, rot] = breakdown_placement(placement_of(c.arg(0)), placement_of(c.arg(1)), trace::num(c.arg(2)));
		Ok(TVal::Obj(vec![("x".into(), TVal::Num(x)), ("z".into(), TVal::Num(z)), ("rot".into(), TVal::Num(rot))]))
	}),
];
