//! Port of `src/motion/ik.js` (1277 lines at 7ce50923), lane pose-ik: the frame-based IK layer for direct character
//! posing. Two-bone analytic IK with bend continuity, mid-joint and swing drags, the body-root translate, plants and
//! body contact, keys baked as FK local rotations and evaluated as a layer (blend windows, correction islands, fix
//! keys), and the contact measures read from the bind-pose skin.
//!
//! The rig is a three.js scene in the JS; here it is a `Rig` (types.rs): node indices, locals, and each node's STORED
//! matrixWorld, updated exactly where three.js updates it (`updateMatrixWorld(true)` from the parent's stored world,
//! `getWorldPosition` / `getWorldQuaternion` / `getWorldScale` through `updateWorldMatrix(true, false)`), so the world
//! matrices a call leaves are the ones the JS leaves. The root's parent (the stage group the character stands in) is
//! `rig.parent_world`, held constant. A chain's `rig` is the Rig's node 0.
//!
//! Per-rig code kept as the JS has it (rules 1 and 2, named in the lane's handoff): the Mixamo bone names of CHAINS,
//! FK_TRACKS and CONTACT_JOINTS, the contact constants, the pole hints (elbows backward-down, knees forward-down).
pub use crate::m::motion_find_bone::find_bone;
use crate::m::motion_find_bone::traverse;
use crate::m::motion_fix_keys::{fix_key_sample, is_rest_track_key};
use crate::m::motion_fix_weight::{fix_held, fix_weight};
use crate::trace::{self, Call, Node, Res, TVal};
use crate::types::*;
use cc_doc::json::Value;
use cc_doc::math;
use cc_view::scene::rig_model::{default_pose, normalize_bone_name, POSE_BONES};
use cc_view::scene::three_object as t3;
use std::collections::{HashMap, HashSet};
use std::sync::Arc as Rc;


// ---------------------------------------------------------------------------------------------------------------
// JS number semantics

/// Math.max of two numbers (NaN wins).
pub fn jmax(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a > b || (a == b && a == 0.0 && b.is_sign_negative()) {
		a
	} else {
		b
	}
}
/// Math.min of two numbers (NaN wins).
pub fn jmin(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a < b || (a == b && a == 0.0 && b.is_sign_positive()) {
		a
	} else {
		b
	}
}
/// A JS value as a number (undefined NaN, null 0).
pub fn jnum(v: &TVal) -> f64 {
	match v {
		TVal::Num(n) => *n,
		TVal::Null => 0.0,
		TVal::Bool(b) => *b as u8 as f64,
		TVal::Str(s) => {
			let s = s.trim();
			if s.is_empty() {
				0.0
			} else {
				s.parse().unwrap_or(f64::NAN)
			}
		}
		_ => f64::NAN,
	}
}
/// A JSON field as a JS number (absent NaN, null 0).
pub fn vnum(v: Option<&Value>) -> f64 {
	match v {
		None => f64::NAN,
		Some(Value::Null) => 0.0,
		Some(Value::Bool(b)) => *b as u8 as f64,
		Some(Value::Num(n)) => *n,
		Some(Value::Str(s)) => {
			let s = s.trim();
			if s.is_empty() {
				0.0
			} else {
				s.parse().unwrap_or(f64::NAN)
			}
		}
		Some(_) => f64::NAN,
	}
}
/// A JSON field's truthiness (absent false).
pub fn vtruthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}
fn is_finite(v: f64) -> bool {
	v.is_finite()
}

// ---------------------------------------------------------------------------------------------------------------
// three.js math this module needs beyond three_object (r187's own order of operations)

/// Quaternion.slerp (r187: acos form, lerp and normalize under dot 0.9995).
pub fn q_slerp(a: Q, qb: Q, t: f64) -> Q {
	let (mut x, mut y, mut z, mut w) = (qb[0], qb[1], qb[2], qb[3]);
	let mut dot = a[0] * qb[0] + a[1] * qb[1] + a[2] * qb[2] + a[3] * qb[3];
	if dot < 0.0 {
		x = -x;
		y = -y;
		z = -z;
		w = -w;
		dot = -dot;
	}
	let mut s = 1.0 - t;
	let mut t = t;
	if dot < 0.9995 {
		let theta = cc_view::camera::three_math::acos(dot);
		let sin = math::sin(theta);
		s = math::sin(s * theta) / sin;
		t = math::sin(t * theta) / sin;
		[a[0] * s + x * t, a[1] * s + y * t, a[2] * s + z * t, a[3] * s + w * t]
	} else {
		t3::q_normalize([a[0] * s + x * t, a[1] * s + y * t, a[2] * s + z * t, a[3] * s + w * t])
	}
}
/// Quaternion.setFromAxisAngle.
pub fn q_axis_angle(axis: V3, angle: f64) -> Q {
	let half = angle / 2.0;
	let s = math::sin(half);
	[axis[0] * s, axis[1] * s, axis[2] * s, math::cos(half)]
}
/// Quaternion.setFromUnitVectors (r187: the opposite-direction epsilon is 1e-8).
pub fn q_unit_vectors(from: V3, to: V3) -> Q {
	let mut r = t3::dot(from, to) + 1.0;
	let q = if r < 1e-8 {
		r = 0.0;
		if from[0].abs() > from[2].abs() {
			[-from[1], from[0], 0.0, r]
		} else {
			[0.0, -from[2], from[1], r]
		}
	} else {
		[from[1] * to[2] - from[2] * to[1], from[2] * to[0] - from[0] * to[2], from[0] * to[1] - from[1] * to[0], r]
	};
	t3::q_normalize(q)
}
/// Vector3.lerp.
pub fn v_lerp(a: V3, b: V3, t: f64) -> V3 {
	[a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
fn distance(a: V3, b: V3) -> f64 {
	math::sqrt(t3::distance_sq(a, b))
}

// ---------------------------------------------------------------------------------------------------------------
// The rig's world matrices as three.js keeps them

pub fn local_matrix(rig: &Rig, i: usize) -> M4 {
	let n = &rig.nodes[i];
	t3::compose(n.position, n.quaternion, n.scale)
}
fn parent_world(rig: &Rig, i: usize) -> M4 {
	match rig.nodes[i].parent {
		Some(p) => rig.world[p],
		None => rig.parent_world,
	}
}
/// Object3D.updateWorldMatrix(updateParents, false).
pub fn update_world_matrix(rig: &mut Rig, i: usize, parents: bool) {
	if parents {
		if let Some(p) = rig.nodes[i].parent {
			update_world_matrix(rig, p, true);
		}
	}
	rig.world[i] = t3::mul(&parent_world(rig, i), &local_matrix(rig, i));
}
/// Object3D.updateMatrixWorld(true): the node from its parent's stored world, then every descendant.
pub fn update_matrix_world(rig: &mut Rig, i: usize) {
	rig.world[i] = t3::mul(&parent_world(rig, i), &local_matrix(rig, i));
	for c in rig.nodes[i].children.clone() {
		update_matrix_world(rig, c);
	}
}
/// Object3D.getWorldPosition.
pub fn world_position(rig: &mut Rig, i: usize) -> V3 {
	update_world_matrix(rig, i, true);
	let w = &rig.world[i];
	[w[12], w[13], w[14]]
}
/// Object3D.getWorldQuaternion.
pub fn world_quaternion(rig: &mut Rig, i: usize) -> Q {
	update_world_matrix(rig, i, true);
	t3::decompose(&rig.world[i]).1
}
/// Object3D.getWorldScale.
pub fn world_scale(rig: &mut Rig, i: usize) -> V3 {
	update_world_matrix(rig, i, true);
	t3::decompose(&rig.world[i]).2
}
/// The world quaternion of a node's parent (the stage group's for the root).
fn parent_world_quaternion(rig: &mut Rig, i: usize) -> Q {
	match rig.nodes[i].parent {
		Some(p) => world_quaternion(rig, p),
		None => t3::decompose(&rig.parent_world).1,
	}
}
fn parent_world_scale(rig: &mut Rig, i: usize) -> V3 {
	match rig.nodes[i].parent {
		Some(p) => world_scale(rig, p),
		None => t3::decompose(&rig.parent_world).2,
	}
}
fn is_bone(rig: &Rig, i: usize) -> bool {
	rig.nodes[i].kind == NodeKind::Bone
}

// ---------------------------------------------------------------------------------------------------------------
// Contact measures

/// CONTACT_JOINTS (Mixamo names: per-rig code kept as the JS has it, rules 1 and 2).
pub const CONTACT_JOINTS: [&str; 16] = ["LeftHand", "RightHand", "LeftFoot", "RightFoot", "LeftForeArm", "RightForeArm", "LeftLeg", "RightLeg", "Hips", "Head", "LeftArm", "RightArm", "LeftUpLeg", "RightUpLeg", "Spine", "Neck"];
pub const CONTACT_RADIUS_MIN: f64 = 0.01;
pub const CONTACT_RADIUS_MAX: f64 = 0.25;
pub const CONTACT_RADIUS_FALLBACK: f64 = 0.01;
pub const CONTACT_HEIGHT_MAX: f64 = 0.25;

/// CONTACT_TARGETS: each joint's normalised Mixamo name, once.
fn contact_targets() -> Vec<(&'static str, String)> {
	CONTACT_JOINTS.iter().map(|name| (*name, normalize_bone_name(&format!("mixamorig{name}")))).collect()
}

fn contact_joint_for(targets: &[(&'static str, String)], normalized: Option<&str>) -> Option<&'static str> {
	let n = normalized.filter(|n| !n.is_empty())?;
	targets.iter().find(|(_, target)| n == target || n.ends_with(target.as_str()) || target.ends_with(n)).map(|(name, _)| *name)
}

/// Each skeleton bone's contact joint (CONTACT_JOINTS slot), resolved once per mesh: the per-vertex loops only look
/// it up (the JS resolves it per vertex from the same names; the answer depends on the bone alone).
fn joint_slots(rig: &Rig, mesh: &MeshData, targets: &[(&'static str, String)]) -> Vec<Option<usize>> {
	mesh.bones
		.iter()
		.map(|&b| {
			let name = normalize_bone_name(&rig.nodes[b].name);
			contact_joint_for(targets, Some(&name)).and_then(|j| CONTACT_JOINTS.iter().position(|n| *n == j))
		})
		.collect()
}

/// Contact measures by joint name, in CONTACT_JOINTS order.
pub type Measures = Vec<(String, f64)>;
pub fn measure(m: &[(String, f64)], name: &str) -> Option<f64> {
	m.iter().find(|(k, _)| k == name).map(|(_, v)| *v)
}

/// The rig's first-call caches (motion/ik.js contactRadiusCache, contactHeightCache, restDeltaCache are WeakMaps keyed
/// by the rig object): the owner of a Rig holds one per rig, so a later change of the rig does not reach them, as in
/// the JS. `measure_contact_radii` / `measure_contact_heights` without a cache measure every call.
#[derive(Clone, Debug, Default)]
pub struct ContactCache {
	pub radii: Option<Measures>,
	pub heights: Option<Measures>,
}
impl ContactCache {
	pub fn radii(&mut self, rig: &mut Rig) -> Measures {
		if self.radii.is_none() {
			self.radii = Some(measure_contact_radii(rig));
		}
		self.radii.clone().unwrap()
	}
	pub fn heights(&mut self, rig: &mut Rig) -> Measures {
		if self.heights.is_none() {
			self.heights = Some(measure_contact_heights(rig));
		}
		self.heights.clone().unwrap()
	}
}

fn point_segment_distance(point: V3, start: V3, end: V3) -> f64 {
	let segment = t3::sub(end, start);
	let length_sq = t3::length_sq(segment);
	if length_sq < 1e-12 {
		return distance(point, start);
	}
	let t = jmax(0.0, jmin(1.0, t3::dot(t3::sub(point, start), segment) / length_sq));
	distance(point, t3::add_scaled(start, segment, t))
}

/// `shareContactMeasurements`: copy one rig's measured radii and heights onto another rig that shares its bind pose
/// (a skeleton clone), where that rig has none yet.
pub fn share_contact_measurements(from: &ContactCache, to: &mut ContactCache) {
	if to.radii.is_none() {
		to.radii = from.radii.clone();
	}
	if to.heights.is_none() {
		to.heights = from.heights.clone();
	}
}

/// `hasBindPose`: the rig carries a bind snapshot (userData.poseBind) worth reading.
pub fn has_bind_pose(rig: &Rig) -> bool {
	rig.pose_bind.as_ref().is_some_and(|b| !b.is_empty())
}

fn bind_local_matrix(rig: &Rig, i: usize, delta: Option<Q>) -> M4 {
	let n = &rig.nodes[i];
	let saved = if n.kind == NodeKind::Bone { rig.pose_bind.as_ref().and_then(|b| b.iter().find(|(k, _, _)| *k == i)) } else { None };
	let (p, mut q) = match saved {
		Some((_, p, q)) => (*p, *q),
		None => (n.position, n.quaternion),
	};
	if let Some(d) = delta {
		q = t3::q_mul(d, q);
	}
	t3::compose(p, q, n.scale)
}

/// Bone -> DEFAULT_POSE rotation delta for the joints the rest pose moves (poses.js applyPose's selection rules).
fn rest_deltas(rig: &Rig) -> Vec<(usize, Q)> {
	if !has_bind_pose(rig) {
		return Vec::new();
	}
	let mut matches: Vec<(&str, Vec<usize>)> = Vec::new();
	for i in traverse(rig, 0) {
		if !is_bone(rig, i) {
			continue;
		}
		let normalized = normalize_bone_name(&rig.nodes[i].name);
		for (id, bone) in POSE_BONES {
			let target = normalize_bone_name(bone);
			if !(normalized == target || normalized.ends_with(&target) || target.ends_with(&normalized)) {
				continue;
			}
			match matches.iter_mut().find(|(k, _)| *k == id) {
				Some((_, l)) => l.push(i),
				None => matches.push((id, vec![i])),
			}
		}
	}
	let pose = default_pose();
	let mut deltas: Vec<(usize, Q)> = Vec::new();
	for (id, _) in POSE_BONES {
		let Some(value) = pose.path(&["bones", id]).and_then(Value::as_arr) else { continue };
		if value.len() < 3 {
			continue;
		}
		let v: Vec<f64> = value.iter().map(|x| vnum(Some(x))).collect();
		if v[0] == 0.0 && v[1] == 0.0 && v[2] == 0.0 {
			continue;
		}
		let Some((_, list)) = matches.iter().find(|(k, _)| *k == id) else { continue };
		let mut rotated: Vec<usize> = Vec::new();
		for &bone in list {
			if !rotated.is_empty() && descends_from_any(rig, bone, &rotated) {
				continue;
			}
			rotated.push(bone);
			let q = t3::q_from_euler([v[0], v[1], v[2]], t3::Order::Xyz);
			match deltas.iter_mut().find(|(b, _)| *b == bone) {
				Some(slot) => slot.1 = q,
				None => deltas.push((bone, q)),
			}
		}
	}
	deltas
}

fn descends_from_any(rig: &Rig, bone: usize, ancestors: &[usize]) -> bool {
	let mut node = rig.nodes[bone].parent;
	while let Some(n) = node {
		if ancestors.contains(&n) {
			return true;
		}
		node = rig.nodes[n].parent;
	}
	false
}

fn composed_world_position(rig: &mut Rig, node: usize, local_of: &dyn Fn(&Rig, usize) -> M4) -> V3 {
	let mut path = Vec::new();
	let mut cursor = Some(node);
	while let Some(c) = cursor {
		if c == 0 {
			break;
		}
		path.push(c);
		cursor = rig.nodes[c].parent;
	}
	if cursor != Some(0) {
		return world_position(rig, node);
	}
	let mut world = rig.world[0];
	for &i in path.iter().rev() {
		world = t3::mul(&world, &local_of(rig, i));
	}
	[world[12], world[13], world[14]]
}

/// `bindWorldPosition`: the world position `node` would have in the rig's BIND (T-) pose.
pub fn bind_world_position(rig: &mut Rig, node: usize) -> V3 {
	composed_world_position(rig, node, &|r, i| bind_local_matrix(r, i, None))
}

/// `restWorldPosition`: the world position `node` would have in the rig's REST pose (bind with DEFAULT_POSE on).
pub fn rest_world_position(rig: &mut Rig, node: usize) -> V3 {
	let deltas = rest_deltas(rig);
	composed_world_position(rig, node, &move |r, i| bind_local_matrix(r, i, deltas.iter().find(|(b, _)| *b == i).map(|(_, q)| *q)))
}

/// A skinned mesh's vertex in world space: the bind-pose position through the mesh's world matrix, or
/// (no bind snapshot) SkinnedMesh.getVertexPosition's current skinning then localToWorld.
fn vertex_world(rig: &Rig, mesh_node: usize, mesh: &MeshData, index: usize, bind_pose: bool, bind_inverse: &M4) -> V3 {
	let v = [mesh.position[index * 3] as f64, mesh.position[index * 3 + 1] as f64, mesh.position[index * 3 + 2] as f64];
	let local = if bind_pose {
		v
	} else {
		let bind = mesh.bind_matrix.unwrap_or(IDENTITY);
		let base = t3::apply_m4(v, &bind);
		let mut out = [0.0; 3];
		for slot in 0..4 {
			let weight = mesh.skin_weight[index * 4 + slot] as f64;
			if weight != 0.0 {
				let b = mesh.skin_index[index * 4 + slot] as usize;
				let (Some(&node), Some(inv)) = (mesh.bones.get(b), mesh.bone_inverses.get(b)) else { continue };
				let m = t3::mul(&rig.world[node], inv);
				out = t3::add_scaled(out, t3::apply_m4(base, &m), weight);
			}
		}
		t3::apply_m4(out, bind_inverse)
	};
	t3::apply_m4(local, &rig.world[mesh_node])
}

fn skinned_meshes(rig: &Rig) -> Vec<usize> {
	traverse(rig, 0)
		.into_iter()
		.filter(|&i| {
			rig.nodes[i].kind == NodeKind::SkinnedMesh
				&& rig.nodes[i].mesh.as_ref().is_some_and(|m| (m.bind_matrix.is_some() || !m.bones.is_empty()) && !m.position.is_empty() && !m.skin_index.is_empty() && !m.skin_weight.is_empty())
		})
		.collect()
}

fn dominant(mesh: &MeshData, index: usize) -> (i64, f64) {
	let (mut dom, mut weight_of) = (-1i64, 0.0);
	for slot in 0..4 {
		let w = mesh.skin_weight[index * 4 + slot] as f64;
		if w > weight_of {
			weight_of = w;
			dom = mesh.skin_index[index * 4 + slot] as i64;
		}
	}
	(dom, weight_of)
}

/// Floor clearance of the posed skin. Separate hands by the dominant bone so a wrist
/// placed on the floor does not mask the clearance of the torso and legs.
pub(crate) fn skin_minima(rig: &Rig) -> [Option<f64>; 2] {
	let mut low: [Option<f64>; 2] = [None; 2];
	for node in skinned_meshes(rig) {
		let mesh = rig.nodes[node].mesh.as_ref().unwrap();
		// Attached skinning cancels the mesh transform. Precompute the world Y row
		// once per bone so dragging does not multiply matrices per vertex.
		let bind = mesh.bind_matrix.unwrap_or(IDENTITY);
		let rows: Vec<_> = mesh.bones.iter().zip(&mesh.bone_inverses).map(|(&bone, inv)| {
			let m = t3::mul(&t3::mul(&rig.world[bone], inv), &bind);
			([m[1], m[5], m[9], m[13]], rig.nodes[bone].name.contains("Hand"))
		}).collect();
		for (i, p) in mesh.position.chunks_exact(3).enumerate() {
			let mut y = 0.0;
			let mut weight = 0.0;
			let mut hand = false;
			for k in i * 4..i * 4 + 4 {
				let w = mesh.skin_weight[k];
				if w == 0.0 { continue; }
				let (row, is_hand) = rows[mesh.skin_index[k] as usize];
				y += w as f64 * (row[0] * p[0] as f64 + row[1] * p[1] as f64 + row[2] * p[2] as f64 + row[3]);
				if w > weight {
					hand = is_hand;
					weight = w;
				}
			}
			if weight == 0.0 { continue; }
			let min = &mut low[hand as usize];
			if y.is_finite() && min.is_none_or(|v| y < v) {
				*min = Some(y);
			}
		}
	}
	low
}

/// `measureContactRadii`: each contact joint's capsule radius from dominant (> 0.4) bind-pose skin weights: per mesh
/// the 90th percentile of vertex-to-segment distances, the minimum over meshes, clamped.
pub fn measure_contact_radii(rig: &mut Rig) -> Measures {
	update_matrix_world(rig, 0);
	let bind_pose = has_bind_pose(rig);
	let mut segments: Vec<(&str, V3, V3)> = Vec::new();
	for name in CONTACT_JOINTS {
		let Some(bone) = find_bone(rig, 0, &format!("mixamorig{name}")) else { continue };
		let start = if bind_pose { bind_world_position(rig, bone) } else { world_position(rig, bone) };
		let child = if name == "Hips" || name == "Head" { None } else { rig.nodes[bone].children.iter().copied().find(|&c| is_bone(rig, c)) };
		let end = match child {
			Some(c) => {
				if bind_pose {
					bind_world_position(rig, c)
				} else {
					world_position(rig, c)
				}
			}
			None => start,
		};
		segments.push((name, start, end));
	}
	let targets = contact_targets();
	let seg_of: Vec<Option<(V3, V3)>> = CONTACT_JOINTS.iter().map(|j| segments.iter().find(|(n, _, _)| n == j).map(|&(_, s, e)| (s, e))).collect();
	let mut per_mesh: Vec<Vec<Vec<f64>>> = Vec::new();
	for m in skinned_meshes(rig) {
		let mesh = rig.nodes[m].mesh.clone().unwrap();
		let slots = joint_slots(rig, &mesh, &targets);
		let bind_inverse = t3::invert(&mesh.bind_matrix.unwrap_or(IDENTITY));
		let mut distances: Vec<Vec<f64>> = vec![Vec::new(); CONTACT_JOINTS.len()];
		for index in 0..mesh.skin_index.len() / 4 {
			let (dom, w) = dominant(&mesh, index);
			if w <= 0.4 {
				continue;
			}
			let Some(slot) = usize::try_from(dom).ok().and_then(|d| slots.get(d).copied().flatten()) else { continue };
			let Some((s, e)) = seg_of[slot] else { continue };
			let vertex = vertex_world(rig, m, &mesh, index, bind_pose, &bind_inverse);
			distances[slot].push(point_segment_distance(vertex, s, e));
		}
		per_mesh.push(distances);
	}
	let mut radii = Vec::new();
	for (slot, name) in CONTACT_JOINTS.iter().enumerate() {
		let mut radius = CONTACT_RADIUS_FALLBACK;
		for distances in per_mesh.iter_mut() {
			let samples = &mut distances[slot];
			if samples.is_empty() {
				continue;
			}
			crate::m::motion_fix_weight::sort_numbers(samples);
			let p90 = samples[(samples.len() - 1).min((samples.len() as f64 * 0.9).floor() as usize)];
			radius = if radius == CONTACT_RADIUS_FALLBACK { p90 } else { jmin(radius, p90) };
		}
		radii.push((name.to_string(), jmax(CONTACT_RADIUS_MIN, jmin(CONTACT_RADIUS_MAX, radius))));
	}
	radii
}

/// `measureContactHeights` (not exported by the JS): the vertical amount of mesh below each contact bone in the bind
/// pose.
pub fn measure_contact_heights(rig: &mut Rig) -> Measures {
	update_matrix_world(rig, 0);
	let bind_pose = has_bind_pose(rig);
	let mut points: Vec<(&str, V3)> = Vec::new();
	for name in CONTACT_JOINTS {
		if let Some(bone) = find_bone(rig, 0, &format!("mixamorig{name}")) {
			let p = if bind_pose { bind_world_position(rig, bone) } else { world_position(rig, bone) };
			points.push((name, p));
		}
	}
	let targets = contact_targets();
	let point_of: Vec<Option<V3>> = CONTACT_JOINTS.iter().map(|j| points.iter().find(|(n, _)| n == j).map(|&(_, p)| p)).collect();
	let mut drops = vec![0.0; CONTACT_JOINTS.len()];
	for m in skinned_meshes(rig) {
		let mesh = rig.nodes[m].mesh.clone().unwrap();
		let slots = joint_slots(rig, &mesh, &targets);
		let bind_inverse = t3::invert(&mesh.bind_matrix.unwrap_or(IDENTITY));
		for index in 0..mesh.skin_index.len() / 4 {
			let (dom, w) = dominant(&mesh, index);
			if w <= 0.4 {
				continue;
			}
			let Some(slot) = usize::try_from(dom).ok().and_then(|d| slots.get(d).copied().flatten()) else { continue };
			let Some(point) = point_of[slot] else { continue };
			let vertex = vertex_world(rig, m, &mesh, index, bind_pose, &bind_inverse);
			drops[slot] = jmax(drops[slot], point[1] - vertex[1]);
		}
	}
	CONTACT_JOINTS
		.iter()
		.enumerate()
		.map(|(slot, name)| {
			let d = drops[slot];
			let d = if d == 0.0 || d.is_nan() { CONTACT_RADIUS_FALLBACK } else { d };
			(name.to_string(), jmax(CONTACT_RADIUS_MIN, jmin(CONTACT_HEIGHT_MAX, d)))
		})
		.collect()
}

// ---------------------------------------------------------------------------------------------------------------
// Tracks and chains

/// IK_TRACKS: (id, label, kind, side, visibilityDepth).
pub const IK_TRACKS: [(&str, &str, &str, &str, f64); 4] = [
	("leftHand", "Left Hand", "arm", "Left", 0.14),
	("rightHand", "Right Hand", "arm", "Right", 0.14),
	("leftFoot", "Left Foot", "leg", "Left", 0.14),
	("rightFoot", "Right Foot", "leg", "Right", 0.14),
];
/// MID_TRACKS: (id, label, chain, visibilityDepth).
pub const MID_TRACKS: [(&str, &str, &str, f64); 4] = [("leftElbow", "Left Elbow", "leftHand", 0.12), ("rightElbow", "Right Elbow", "rightHand", 0.12), ("leftKnee", "Left Knee", "leftFoot", 0.12), ("rightKnee", "Right Knee", "rightFoot", 0.12)];
/// FK_TRACKS: (id, label, bone, child, color, group, visibilityDepth). Mixamo names (rules 1 and 2).
pub const FK_TRACKS: [(&str, &str, &str, Option<&str>, &str, &str, f64); 7] = [
	("hips", "Hips", "mixamorigHips", Some("mixamorigSpine"), "#ffd23d", "torso", 0.34),
	("spine", "Spine", "mixamorigSpine", Some("mixamorigSpine1"), "#ffd23d", "torso", 0.32),
	("chest", "Chest", "mixamorigSpine1", Some("mixamorigSpine2"), "#ffd23d", "torso", 0.3),
	("neck", "Neck", "mixamorigNeck", Some("mixamorigHead"), "#b98cff", "head", 0.2),
	("head", "Head", "mixamorigHead", None, "#b98cff", "head", 0.24),
	("leftShoulder", "Left Shoulder", "mixamorigLeftShoulder", Some("mixamorigLeftArm"), "#ff8a3d", "shoulder", 0.2),
	("rightShoulder", "Right Shoulder", "mixamorigRightShoulder", Some("mixamorigRightArm"), "#ff8a3d", "shoulder", 0.2),
];

/// CHAINS: the bone names of a limb, root -> effector (Mixamo spelling; rules 1 and 2).
pub fn chain_names(kind: &str, side: &str) -> [String; 3] {
	if kind == "arm" {
		[format!("mixamorig{side}Arm"), format!("mixamorig{side}ForeArm"), format!("mixamorig{side}Hand")]
	} else {
		[format!("mixamorig{side}UpLeg"), format!("mixamorig{side}Leg"), format!("mixamorig{side}Foot")]
	}
}

/// `ikControlIsExposed`: whether a control centre is close enough to the first visible surface. A non-number
/// distance is NaN.
pub fn ik_control_is_exposed(target_distance: f64, blocker_distance: f64, visibility_depth: f64) -> bool {
	if !is_finite(target_distance) || target_distance <= 0.0 {
		return false;
	}
	if !is_finite(blocker_distance) {
		return true;
	}
	target_distance - blocker_distance <= visibility_depth
}

/// `resolveIkRig` with the fingers given by `fingers` (motion/fingers.js resolveFingers, pose-rig's lane).
pub fn resolve_ik_rig_with(rig: &mut Rig, cache: &mut ContactCache, fingers: impl FnOnce(&mut Rig, &mut Vec<FkJoint>) -> Value) -> Option<IkRig> {
	update_matrix_world(rig, 0);
	let char_q = rig.nodes[0].quaternion;
	let mut forward: Option<V3> = None;
	for side in ["Left", "Right"] {
		let foot = find_bone(rig, 0, &format!("mixamorig{side}Foot"));
		let toe = find_bone(rig, 0, &format!("mixamorig{side}ToeBase"));
		if let (Some(foot), Some(toe)) = (foot, toe) {
			let f = world_position(rig, foot);
			let t = world_position(rig, toe);
			if distance(f, t) > 1e-6 {
				forward = Some(t3::normalize(t3::sub(t, f)));
				break;
			}
		}
	}
	let forward = forward.unwrap_or_else(|| t3::apply_quat([0.0, 0.0, 1.0], char_q));
	let inv_char_q = t3::q_invert(char_q);
	let arm_pole = t3::apply_quat(t3::normalize(t3::add(t3::scale(forward, -1.0), [0.0, -0.5, 0.0])), inv_char_q);
	let leg_pole = t3::apply_quat(t3::normalize(t3::add(forward, [0.0, -0.2, 0.0])), inv_char_q);
	let contact_radii = cache.radii(rig);
	let mut chains = Vec::new();
	for (id, _, kind, side, _) in IK_TRACKS {
		let names = chain_names(kind, side);
		let bones: Vec<Option<usize>> = names.iter().map(|n| find_bone(rig, 0, n)).collect();
		if bones.iter().any(Option::is_none) {
			return None;
		}
		let bones = [bones[0].unwrap(), bones[1].unwrap(), bones[2].unwrap()];
		let mut lengths = [0.0; 2];
		for i in 0..2 {
			let a = world_position(rig, bones[i]);
			let b = world_position(rig, bones[i + 1]);
			let len = distance(a, b);
			if len < 1e-6 {
				return None;
			}
			lengths[i] = len;
		}
		let contact_heights = cache.heights(rig);
		let bind_positions = bones.map(|b| bind_position_of(rig, b));
		chains.push(Chain { track: id.to_string(), bones, lengths, bind_positions, pole_local: if kind == "arm" { arm_pole } else { leg_pole }, contact_radii: contact_radii.clone(), contact_heights });
	}
	let mut fk_joints = Vec::new();
	for (id, _, bone, child, ..) in FK_TRACKS {
		let b = find_bone(rig, 0, bone)?;
		let c = child.and_then(|c| find_bone(rig, 0, c));
		fk_joints.push(FkJoint { track: id.to_string(), bone: b, child: c, bind_pos: bind_position_of(rig, b) });
	}
	let fingers = fingers(rig, &mut fk_joints);
	let contact_heights = cache.heights(rig);
	Some(IkRig { chains, fk_joints, fingers, contact_radii, contact_heights })
}

/// `resolveIkRig`: the four two-bone chains and the FK swing joints, or None when any is short a bone. The fingers
/// come from motion/fingers.js resolveFingers (pose-rig), which also adds a swing joint per finger bone to the FK
/// joints: while that is a stub, both come from the trace's recorded answer (`fingers_from_answer`).
pub fn resolve_ik_rig(rig: &mut Rig) -> Option<IkRig> {
	resolve_ik_rig_with(rig, &mut ContactCache::default(), |rig, fk| {
		let answer = trace::answer("motion/fingers.js#resolveFingers").unwrap_or(TVal::Null);
		fk.extend(fingers_from_answer(rig, &answer).into_iter().map(|(j, _)| j));
		tval_to_value(&answer)
	})
}

/// The FK joints resolveFingers adds for a recorded fingers answer (Map id -> { side, name, bones, tip, trackIds }):
/// per finger bone, its joint and its track as the JS writes it. Nodes are found by name (a recorded answer's node ids
/// are its own).
pub fn fingers_from_answer(rig: &Rig, answer: &TVal) -> Vec<(FkJoint, TVal)> {
	let by_name = |n: &TVal| -> Option<usize> {
		let TVal::Node(node) = n else { return None };
		traverse(rig, 0).into_iter().find(|&i| rig.nodes[i].name == node.name)
	};
	let mut out = Vec::new();
	let TVal::Map(entries) = answer else { return out };
	for (_, finger) in entries {
		let bones = finger.get("bones");
		let tip = finger.get("tip");
		for i in 0..3 {
			let Some(bone) = by_name(bones.at(i)) else { continue };
			let child_v = if i < 2 && !bones.at(i + 1).is_nullish() { bones.at(i + 1) } else { tip };
			let child = by_name(child_v);
			let track_id = finger.get("trackIds").at(i).str().to_string();
			let track = TVal::Obj(vec![
				("id".into(), TVal::Str(track_id.clone())),
				("label".into(), TVal::Str(format!("{} {} {}", finger.get("side").str(), finger.get("name").str(), i + 1))),
				("bone".into(), TVal::Str(rig.nodes[bone].name.clone())),
				("child".into(), child.map(|c| TVal::Str(rig.nodes[c].name.clone())).unwrap_or(TVal::Null)),
				("finger".into(), TVal::Bool(true)),
				("group".into(), TVal::Str("finger".into())),
				("visibilityDepth".into(), TVal::Num(0.05)),
			]);
			out.push((FkJoint { track: track_id, bone, child, bind_pos: bind_position_of(rig, bone) }, track));
		}
	}
	out
}

fn bind_position_of(rig: &Rig, bone: usize) -> V3 {
	rig.pose_bind.as_ref().and_then(|b| b.iter().find(|(k, _, _)| *k == bone)).map(|(_, p, _)| *p).unwrap_or(rig.nodes[bone].position)
}

/// Options of `solveIk`.
#[derive(Clone, Copy, Debug)]
pub struct SolveOpts {
	pub max_extension: Option<f64>,
	pub softening: f64,
	pub exact_hinge: bool,
}
impl Default for SolveOpts {
	fn default() -> Self {
		SolveOpts { max_extension: None, softening: 0.01, exact_hinge: false }
	}
}

/// `solveIk`: two-bone analytic IK for one chain toward a world target, with bend continuity, the optional exact
/// hinge and the soft maximum-extension clamp.
pub fn solve_ik(rig: &mut Rig, chain: &Chain, target_world: V3, opts: SolveOpts) {
	let [b0, b1, b2] = chain.bones;
	let p0 = world_position(rig, b0);
	let p1cur = world_position(rig, b1);
	let mut t = target_world;
	let l0 = distance(p0, p1cur);
	let l1 = distance(p1cur, world_position(rig, b2));
	let mut d = distance(p0, t);
	let mut dir = t3::sub(t, p0);
	if t3::length_sq(dir) < 1e-12 {
		dir = t3::sub(world_position(rig, b2), p0);
		if t3::length_sq(dir) < 1e-12 {
			dir = [0.0, -1.0, 0.0];
		}
	}
	dir = t3::normalize(dir);
	let max_d = l0 + l1 - 1e-6;
	let min_d = (l0 - l1).abs() + 1e-6;
	if d > max_d {
		d = max_d;
		t = t3::add_scaled(p0, dir, d);
	} else if d < min_d {
		d = min_d;
		t = t3::add_scaled(p0, dir, d);
	}
	if let Some(max_ext) = opts.max_extension.filter(|m| is_finite(*m) && *m > 0.0) {
		let softening = opts.softening;
		let cap = jmin(max_d, max_ext);
		if cap - softening < min_d {
			d = jmin(d, cap);
			t = t3::add_scaled(p0, dir, d);
		} else if d > cap - softening {
			let saturation = 1.0 - math::pow(std::f64::consts::E, -jmax(d - cap + softening, 0.0) / softening);
			d = cap - softening + softening * saturation;
			t = t3::add_scaled(p0, dir, d);
		}
	}
	let _ = t;
	let cos_a = jmax(-1.0, jmin(1.0, (l0 * l0 + d * d - l1 * l1) / (2.0 * l0 * d)));
	let proj = l0 * cos_a;
	let off = math::sqrt(jmax(0.0, l0 * l0 - proj * proj));
	let line_point = t3::add_scaled(p0, dir, proj);
	let seg0 = t3::normalize(t3::sub(p1cur, p0));
	let seg1 = t3::normalize(t3::sub(world_position(rig, b2), p1cur));
	let is_bent = t3::dot(seg0, seg1) < 0.999;
	let mut bend: Option<V3> = None;
	if is_bent {
		bend = Some(t3::sub(p1cur, line_point));
		if opts.exact_hinge {
			bend = Some(t3::cross(dir, t3::normalize(t3::cross(seg0, seg1))));
		}
	}
	let bend = match bend {
		Some(b) if t3::length_sq(b) >= 1e-8 => b,
		_ => {
			let pole_world = t3::apply_quat(chain.pole_local, rig.nodes[0].quaternion);
			let mut b = t3::add_scaled(pole_world, dir, -t3::dot(pole_world, dir));
			if t3::length_sq(b) < 1e-8 {
				b = t3::add_scaled([0.0, 1.0, 0.0], dir, -dir[1]);
				if t3::length_sq(b) < 1e-8 {
					b = t3::add_scaled([0.0, 0.0, 1.0], dir, -dir[2]);
				}
			}
			b
		}
	};
	let bend = t3::normalize(bend);
	let p1 = t3::add_scaled(line_point, bend, off);
	let p2 = t3::add_scaled(p0, dir, d);
	aim_chain(rig, &chain.bones, &[p0, p1, p2]);
}

/// aimChain: re-aim b0 and b1 so each bone -> child direction points at the solved joint positions.
fn aim_chain(rig: &mut Rig, bones: &[usize; 3], points: &[V3; 3]) {
	for i in 0..2 {
		let bone = bones[i];
		update_matrix_world(rig, bone);
		let bone_pos = world_position(rig, bone);
		let child_pos = world_position(rig, bones[i + 1]);
		let mut current = t3::sub(child_pos, bone_pos);
		if t3::length_sq(current) < 1e-10 {
			continue;
		}
		current = t3::normalize(current);
		let mut wanted = t3::sub(points[i + 1], points[i]);
		if t3::length_sq(wanted) < 1e-10 {
			continue;
		}
		wanted = t3::normalize(wanted);
		let q_delta = q_unit_vectors(current, wanted);
		let q_world = world_quaternion(rig, bone);
		let q_parent_inv = t3::q_invert(parent_world_quaternion(rig, bone));
		rig.nodes[bone].quaternion = t3::q_mul(t3::q_mul(q_parent_inv, q_delta), q_world);
		update_matrix_world(rig, bone);
	}
}

/// `clampIkTargetToFloor`: a dragged IK position kept above the floor by the measured height of its effector or mid
/// joint. `contact_heights` None is the JS's null.
pub fn clamp_ik_target_to_floor(track_id: &str, target_world: V3, floor_y: f64, contact_heights: Option<&[(String, f64)]>) -> V3 {
	if !is_finite(target_world[1]) {
		return target_world;
	}
	let cap = |s: &str| -> String {
		if let Some(rest) = s.strip_prefix("left") {
			format!("Left{rest}")
		} else if let Some(rest) = s.strip_prefix("right") {
			format!("Right{rest}")
		} else {
			s.to_string()
		}
	};
	let side = if track_id.starts_with("left") { "Left" } else { "Right" };
	let key = if track_id.ends_with("Hand") || track_id.ends_with("Foot") {
		Some(cap(track_id))
	} else if track_id.ends_with("Elbow") {
		Some(format!("{side}ForeArm"))
	} else if track_id.ends_with("Knee") {
		Some(format!("{side}Leg"))
	} else {
		None
	};
	let height = key.and_then(|k| contact_heights.and_then(|h| measure(h, &k)));
	let Some(height) = height.filter(|h| is_finite(*h)) else { return target_world };
	[target_world[0], jmax(target_world[1], floor_y + height), target_world[2]]
}

/// `solveHipsTranslateToFloor`: translate the hips, then lift so the pelvis (by its measured height) and the
/// shoulders and hip joints (by their radius) stay above the floor.
pub fn solve_hips_translate_to_floor(rig: &mut Rig, joint: &FkJoint, world_delta: V3, start_local_pos: V3, floor_y: f64, contact_heights: Option<&[(String, f64)]>, contact_radii: Option<&[(String, f64)]>) {
	solve_hips_translate(rig, joint, world_delta, start_local_pos);
	let Some(hips_h) = contact_heights.and_then(|h| measure(h, "Hips")).filter(|h| is_finite(*h)) else { return };
	let root = joint.bone;
	let at = |rig: &Rig, name: &str| traverse(rig, root).into_iter().find(|&i| is_bone(rig, i) && rig.nodes[i].name.ends_with(name));
	let mut list: Vec<(&str, Option<f64>)> = vec![("Hips", Some(hips_h))];
	for name in ["LeftArm", "RightArm", "LeftUpLeg", "RightUpLeg"] {
		list.push((name, contact_radii.and_then(|r| measure(r, name))));
	}
	let mut lift = 0.0;
	for (name, r) in list {
		let bone = at(rig, name);
		let v = match (bone, r) {
			(Some(b), Some(r)) if is_finite(r) => floor_y + r - world_position(rig, b)[1],
			_ => 0.0,
		};
		lift = jmax(lift, v);
	}
	if lift <= 0.0 {
		return;
	}
	let parent_q = t3::q_invert(parent_world_quaternion(rig, root));
	let sx = parent_world_scale(rig, root)[0];
	let sx = if sx == 0.0 || sx.is_nan() { 1.0 } else { sx };
	let local_lift = t3::div(t3::apply_quat([0.0, lift, 0.0], parent_q), sx);
	rig.nodes[root].position = t3::add(rig.nodes[root].position, local_lift);
	update_matrix_world(rig, root);
}

/// `solveMidJoint`: put the elbow / knee at the drag point clamped to the root sphere; the forearm / shin keeps its
/// world direction. Answers the clamped position.
pub fn solve_mid_joint(rig: &mut Rig, chain: &Chain, mid_target_world: V3) -> V3 {
	let [b0, b1, b2] = chain.bones;
	let p0 = world_position(rig, b0);
	let p1cur = world_position(rig, b1);
	let p2cur = world_position(rig, b2);
	let mut dir = t3::sub(mid_target_world, p0);
	if t3::length_sq(dir) < 1e-12 {
		dir = t3::sub(p1cur, p0);
	}
	dir = t3::normalize(dir);
	let p1 = t3::add_scaled(p0, dir, distance(p0, p1cur));
	let mut fore = t3::sub(p2cur, p1cur);
	if t3::length_sq(fore) < 1e-12 {
		fore = dir;
	}
	fore = t3::normalize(fore);
	let p2 = t3::add_scaled(p1, fore, distance(p1cur, p2cur));
	aim_chain(rig, &chain.bones, &[p0, p1, p2]);
	p1
}

fn swing(start_quat: Q, start_parent_quat: Q, axis_world: V3, angle_rad: f64) -> Q {
	let q_delta = q_axis_angle(t3::normalize(axis_world), angle_rad);
	let q_world_start = t3::q_mul(start_parent_quat, start_quat);
	let q_parent_inv = t3::q_invert(start_parent_quat);
	t3::q_mul(t3::q_mul(q_parent_inv, q_delta), q_world_start)
}

/// `solveSwingAngle`: an FK swing as a trackball rotation, absolute from the drag start.
pub fn solve_swing_angle(rig: &mut Rig, joint: &FkJoint, axis_world: V3, angle_rad: f64, start_quat: Q, start_parent_quat: Q) {
	if !is_finite(angle_rad) || angle_rad.abs() < 1e-9 {
		return;
	}
	if joint.track != "hips" && !joint.bind_pos[0].is_nan() {
		rig.nodes[joint.bone].position = joint.bind_pos;
	}
	rig.nodes[joint.bone].quaternion = swing(start_quat, start_parent_quat, axis_world, angle_rad);
	update_matrix_world(rig, joint.bone);
}

/// `solveEffectorSwing`: rotate a chain's end bone around its own centre, absolute from the drag start.
pub fn solve_effector_swing(rig: &mut Rig, chain: &Chain, axis_world: V3, angle_rad: f64, start_quat: Q, start_parent_quat: Q) {
	if !is_finite(angle_rad) || angle_rad.abs() < 1e-9 {
		return;
	}
	let bone = chain.bones[2];
	rig.nodes[bone].quaternion = swing(start_quat, start_parent_quat, axis_world, angle_rad);
	update_matrix_world(rig, bone);
}

/// `solveHipsTranslate`: the hips' parent-local position = start + the world delta through the parent's rotation and
/// scale.
pub fn solve_hips_translate(rig: &mut Rig, joint: &FkJoint, world_delta: V3, start_local_pos: V3) {
	let bone = joint.bone;
	let parent_inv = t3::q_invert(parent_world_quaternion(rig, bone));
	let sx = parent_world_scale(rig, bone)[0];
	let scale = if sx == 0.0 || sx.is_nan() { 1.0 } else { sx };
	let local = t3::div(t3::apply_quat(world_delta, parent_inv), scale);
	rig.nodes[bone].position = t3::add(start_local_pos, local);
	update_matrix_world(rig, bone);
}

// ---------------------------------------------------------------------------------------------------------------
// The IK state and its keys

/// `createIkState`. (The JS state also carries chains, fkJoints and rig: the owner keeps those beside it.)
pub fn create_ik_state() -> IkState {
	IkState::default()
}

/// `ikTouch`: mark a chain as user-dragged.
pub fn ik_touch(ik_state: &mut IkState, track_id: &str) {
	if !ik_state.tracked.iter().any(|t| t == track_id) {
		ik_state.tracked.push(track_id.to_string());
	}
}

fn map_set<T>(list: &mut Vec<(String, T)>, key: &str, value: T) {
	match list.iter_mut().find(|(k, _)| k == key) {
		Some(slot) => slot.1 = value,
		None => list.push((key.to_string(), value)),
	}
}

/// `ikSeedTargets`: the live targets from the rig's current effector positions.
pub fn ik_seed_targets(rig: &mut Rig, chains: &[Chain], ik_state: &mut IkState) {
	for chain in chains {
		let pos = world_position(rig, chain.bones[2]);
		map_set(&mut ik_state.targets, &chain.track, pos);
	}
}

fn same_frame(a: f64, b: f64) -> bool {
	a == b || (a.is_nan() && b.is_nan())
}

/// Raw locals under the layer at the last evaluated frame, per chain (motion/ik.js chainClipPositions, a WeakMap keyed
/// by the chain): ikEvaluate writes it, ikBakeKeyframe reads it. The owner of the chains holds one.
#[derive(Clone, Debug, Default)]
pub struct ClipPositions(pub Vec<(String, f64, Vec<V3>)>);

/// A base-pose table of ikBakeKeyframe (a Map or object by id).
pub type BasePositions = Vec<(String, V3)>;
pub type BaseQuats = Vec<(String, Vec<Option<Q>>)>;

/// `ikBakeKeyframe`: bake the current local rotations (chain bones, FK joints) and the hips' local position into the
/// key at `frame`; `only_ids` bakes exactly those (touching them), `base_*` record the clip pose the key is a delta
/// over.
#[allow(clippy::too_many_arguments)]
pub fn ik_bake_keyframe(rig: &Rig, chains: &[Chain], ik_state: &mut IkState, frame: f64, fk_joints: &[FkJoint], only_ids: Option<&[String]>, base_positions: Option<&BasePositions>, base_quats: Option<&BaseQuats>, clip: &ClipPositions) {
	let ids: Vec<String> = match only_ids {
		Some(ids) => ids.to_vec(),
		None => ik_state.tracked.clone(),
	};
	for id in ids {
		if only_ids.is_some() {
			ik_touch(ik_state, &id);
		}
		let chain = chains.iter().find(|c| c.track == id);
		let joint = fk_joints.iter().find(|j| j.track == id);
		let (mut q, mut p, mut base_pos, mut base_q): (Option<Vec<Q>>, Option<V3>, Option<V3>, Option<Vec<Q>>) = (None, None, None, None);
		if let Some(chain) = chain {
			let qs: Vec<Q> = chain.bones.iter().map(|&b| rig.nodes[b].quaternion).collect();
			if let Some((_, bases)) = base_quats.and_then(|b| b.iter().find(|(k, _)| *k == id)) {
				if bases.len() >= qs.len() && bases.iter().all(Option::is_some) {
					base_q = Some(bases[..qs.len()].iter().map(|b| b.unwrap()).collect());
				}
			}
			q = Some(qs);
		} else if let Some(joint) = joint {
			q = Some(vec![rig.nodes[joint.bone].quaternion]);
			if !joint.bind_pos[0].is_nan() {
				p = Some(rig.nodes[joint.bone].position);
				if let Some((_, base)) = base_positions.and_then(|b| b.iter().find(|(k, _)| *k == id)) {
					base_pos = Some(*base);
					q = None;
				}
			}
		}
		if q.is_none() && p.is_none() {
			continue;
		}
		let mut key = TrackKey { q: q.clone(), p, ..TrackKey::default() };
		if let Some(chain) = chain {
			let rec = clip.0.iter().find(|(t, _, _)| *t == chain.track);
			let moved = rec.is_some_and(|(_, f, positions)| same_frame(*f, frame) && chain.bones.iter().enumerate().any(|(i, &b)| positions.get(i).is_none_or(|p| *p != rig.nodes[b].position)));
			if base_q.is_none() || moved {
				key.chain_p = Some(chain.bones.iter().map(|&b| rig.nodes[b].position).collect());
			}
			key.keep_translations = true;
		}
		if base_pos.is_some() {
			key.base_pos = base_pos;
		}
		if base_q.is_some() && q.is_some() {
			key.base_q = base_q;
		}
		let entry = match ik_state.keys.iter().position(|(f, _)| same_frame(*f, frame)) {
			Some(i) => i,
			None => {
				ik_state.keys.push((frame, Vec::new()));
				ik_state.keys.len() - 1
			}
		};
		map_set(&mut ik_state.keys[entry].1, &id, key);
	}
}

/// `ikRemoveKeyframe`: drop the whole key at `frame`.
pub fn ik_remove_keyframe(ik_state: &mut IkState, frame: f64) {
	ik_state.keys.retain(|(f, _)| !same_frame(*f, frame));
}

const LEG_IDS: [&str; 2] = ["leftFoot", "rightFoot"];

/// `ikPlantFeet`: capture the ankles as plant points when a body drag starts (a foot under the body plants).
pub fn ik_plant_feet(rig: &mut Rig, chains: &[Chain], ik_state: &mut IkState, max_y: f64) {
	for id in LEG_IDS {
		let Some(chain) = chains.iter().find(|c| c.track == id) else { continue };
		let hip = world_position(rig, chain.bones[0]);
		let knee = world_position(rig, chain.bones[1]);
		let pos = world_position(rig, chain.bones[2]);
		let leg = distance(hip, knee) + distance(knee, pos);
		if pos[1] <= max_y || hip[1] - pos[1] >= leg / 2.0 {
			map_set(&mut ik_state.plants, id, pos);
		} else {
			ik_state.plants.retain(|(k, _)| k != id);
		}
	}
}

/// `ikSolvePlantedFeet`: re-solve each planted leg so its ankle returns to its plant point.
pub fn ik_solve_planted_feet(rig: &mut Rig, chains: &[Chain], ik_state: &IkState) {
	for id in LEG_IDS {
		let plant = ik_state.plants.iter().find(|(k, _)| k == id).map(|(_, p)| *p);
		let chain = chains.iter().find(|c| c.track == id);
		if let (Some(plant), Some(chain)) = (plant, chain) {
			solve_ik(rig, chain, plant, SolveOpts::default());
		}
	}
}

fn lift_chain_contact(rig: &mut Rig, chain: &Chain, marker: usize, marker_name: &str, floor_y: f64, heights: &[(String, f64)]) -> bool {
	let height = measure(heights, marker_name).unwrap_or(CONTACT_RADIUS_FALLBACK);
	if !is_finite(height) {
		return false;
	}
	let mut changed = false;
	for _ in 0..3 {
		let marker_pos = world_position(rig, marker);
		let penetration = floor_y + height - marker_pos[1];
		if penetration <= 1e-7 {
			break;
		}
		let mut effector = world_position(rig, chain.bones[2]);
		effector[1] += penetration;
		solve_ik(rig, chain, effector, SolveOpts::default());
		changed = true;
	}
	changed
}

/// `applyBodyContact`: the live chain part of Body contact during a hips drag (feet left to the planted-foot solve
/// when `skip_feet`).
pub fn apply_body_contact(rig: &mut Rig, chains: &[Chain], floor_y: f64, skip_feet: bool) -> bool {
	let Some(first) = chains.first() else { return false };
	let heights = if first.contact_heights.is_empty() { measure_contact_heights(rig) } else { first.contact_heights.clone() };
	let mut changed = false;
	let contacts: &[(&str, &str)] = if skip_feet { &[("leftHand", "LeftHand"), ("rightHand", "RightHand")] } else { &[("leftHand", "LeftHand"), ("rightHand", "RightHand"), ("leftFoot", "LeftFoot"), ("rightFoot", "RightFoot")] };
	let lift_all = |rig: &mut Rig, changed: &mut bool| {
		for (id, name) in contacts {
			if let Some(chain) = chains.iter().find(|c| c.track == *id) {
				if lift_chain_contact(rig, chain, chain.bones[2], name, floor_y, &heights) {
					*changed = true;
				}
			}
		}
	};
	lift_all(rig, &mut changed);
	let mids: &[(&str, &str)] = if skip_feet { &[("leftHand", "LeftForeArm"), ("rightHand", "RightForeArm")] } else { &[("leftHand", "LeftForeArm"), ("rightHand", "RightForeArm"), ("leftFoot", "LeftLeg"), ("rightFoot", "RightLeg")] };
	for (id, name) in mids {
		let Some(chain) = chains.iter().find(|c| c.track == *id) else { continue };
		let pos = world_position(rig, chain.bones[1]);
		let height = measure(&heights, name).unwrap_or(CONTACT_RADIUS_FALLBACK);
		if pos[1] < floor_y + height - 1e-7 {
			solve_mid_joint(rig, chain, [pos[0], floor_y + height, pos[2]]);
			changed = true;
		}
	}
	lift_all(rig, &mut changed);
	changed
}

/// `ikKeyframes`: frames with an authored key, sorted.
pub fn ik_keyframes(ik_state: &IkState) -> Vec<f64> {
	let mut f: Vec<f64> = ik_state.keys.iter().map(|(f, _)| *f).collect();
	crate::m::motion_fix_weight::sort_numbers(&mut f);
	f
}

// ---------------------------------------------------------------------------------------------------------------
// Evaluation

/// A key as ikEvaluate consumes it: a track key (with its rotation deltas resolved), sampleChain's blend of two keys,
/// or fixKeySample's keyed pose.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sampled {
	pub q: Option<Vec<Q>>,
	pub p: Option<V3>,
	pub chain_p: Option<Vec<Option<V3>>>,
	pub chain_p_weight: Option<f64>,
	pub keep_translations: bool,
	pub delta_q: Option<Vec<Option<Q>>>,
	pub base_pos: Option<V3>,
	/// The key is a fix rest key (isRestKey of the sampled value).
	pub rest: bool,
}

/// keyDeltas: `baseQ^-1 * q` per bone, or None unless every stored rotation has a base.
fn key_deltas(key: &TrackKey) -> Option<Vec<Q>> {
	let (q, base) = (key.q.as_ref()?, key.base_q.as_ref()?);
	let mut out = Vec::new();
	for (i, target) in q.iter().enumerate() {
		let b = base.get(i)?;
		out.push(t3::q_mul(t3::q_invert(*b), *target));
	}
	Some(out)
}

/// withDeltas: a key as ikEvaluate consumes it.
fn with_deltas(key: &TrackKey) -> Sampled {
	Sampled {
		q: key.q.clone(),
		p: key.p,
		chain_p: key.chain_p.as_ref().map(|v| v.iter().map(|p| Some(*p)).collect()),
		chain_p_weight: None,
		keep_translations: key.keep_translations,
		delta_q: if key.base_q.is_some() { key_deltas(key).map(|d| d.into_iter().map(Some).collect()) } else { None },
		base_pos: key.base_pos,
		rest: is_rest_track_key(key),
	}
}

fn key_at<'a>(keys: &'a IkKeys, frame: f64, track: &str) -> Option<&'a TrackKey> {
	keys.iter().find(|(f, _)| same_frame(*f, frame)).and_then(|(_, e)| e.iter().find(|(t, _)| t == track)).map(|(_, k)| k)
}

fn sample_chain(keys: &IkKeys, track_id: &str, frame: f64, chain: Option<&Chain>) -> Option<Sampled> {
	let (mut prev, mut next): (Option<f64>, Option<f64>) = (None, None);
	for (f, entry) in keys {
		if !entry.iter().any(|(t, _)| t == track_id) {
			continue;
		}
		if *f <= frame && prev.is_none_or(|p| *f > p) {
			prev = Some(*f);
		}
		if *f >= frame && next.is_none_or(|n| *f < n) {
			next = Some(*f);
		}
	}
	match (prev, next) {
		(None, None) => return None,
		(None, Some(n)) => return key_at(keys, n, track_id).map(with_deltas),
		(Some(p), None) => return key_at(keys, p, track_id).map(with_deltas),
		(Some(p), Some(n)) if p == n => return key_at(keys, p, track_id).map(with_deltas),
		_ => {}
	}
	let (pf, nf) = (prev.unwrap(), next.unwrap());
	let a = key_at(keys, pf, track_id)?;
	let b = key_at(keys, nf, track_id)?;
	let t = (frame - pf) / (nf - pf);
	let zero = |key: &TrackKey, other: &TrackKey| -> Option<Vec<Q>> {
		if is_rest_track_key(key) {
			key_deltas(other).map(|d| d.iter().map(|_| [0.0, 0.0, 0.0, 1.0]).collect())
		} else {
			None
		}
	};
	let deltas_a = key_deltas(a).or_else(|| zero(a, b));
	let deltas_b = key_deltas(b).or_else(|| zero(b, a));
	let bind = chain.map(|c| c.bind_positions.to_vec());
	let positions_a = a.chain_p.clone().or_else(|| if a.keep_translations { None } else { bind.clone() });
	let positions_b = b.chain_p.clone().or_else(|| if b.keep_translations { None } else { bind.clone() });
	let chain_p = match (&positions_a, &positions_b) {
		(Some(x), Some(y)) => Some(x.iter().enumerate().map(|(i, p)| Some(v_lerp(*p, y.get(i).copied().unwrap_or([f64::NAN; 3]), t))).collect()),
		(x, y) => x.clone().or(y.clone()).map(|v| v.into_iter().map(Some).collect()),
	};
	let chain_p_weight = match (&positions_a, &positions_b) {
		(Some(_), Some(_)) => 1.0,
		(Some(_), None) => 1.0 - t,
		_ => t,
	};
	let delta_q = match (&deltas_a, &deltas_b) {
		(Some(x), Some(y)) if x.len() == y.len() => Some(x.iter().zip(y).map(|(d, e)| Some(q_slerp(*d, *e, t))).collect()),
		_ => None,
	};
	let q = match (&a.q, &b.q) {
		(Some(x), Some(y)) => Some(x.iter().enumerate().map(|(i, q)| q_slerp(*q, y.get(i).copied().unwrap_or([f64::NAN; 4]), t)).collect()),
		(x, y) => x.clone().or(y.clone()),
	};
	let p = match (a.p, b.p) {
		(Some(x), Some(y)) => Some(v_lerp(x, y, t)),
		(x, y) => x.or(y),
	};
	let base_pos = match (a.base_pos, b.base_pos) {
		(Some(x), Some(y)) => Some(v_lerp(x, y, t)),
		_ => None,
	};
	Some(Sampled { keep_translations: chain.is_some() || (a.keep_translations && b.keep_translations), chain_p, chain_p_weight: Some(chain_p_weight), delta_q, q, p, base_pos, rest: false })
}

/// trackIslands: a track's key islands as [first, last, firstBlend, lastBlend].
fn track_islands(keys: &IkKeys, track_id: &str, blend_window: f64) -> Vec<[f64; 4]> {
	let mut frames: Vec<(f64, f64, Option<(f64, f64)>)> = Vec::new();
	for (f, entry) in keys {
		if let Some((_, key)) = entry.iter().find(|(t, _)| t == track_id) {
			frames.push((*f, key.blend.unwrap_or(blend_window), key.correction_range));
		}
	}
	if frames.is_empty() {
		return Vec::new();
	}
	frames.sort_by(|a, b| (a.0 - b.0).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	let same_range = |a: (f64, f64), b: (f64, f64)| same_frame(a.0, b.0) && same_frame(a.1, b.1);
	let mut range_end: Vec<((f64, f64), f64)> = Vec::new();
	for (f, _, range) in &frames {
		if let Some(r) = range {
			match range_end.iter_mut().find(|(k, _)| same_range(*k, *r)) {
				Some(slot) => slot.1 = *f,
				None => range_end.push((*r, *f)),
			}
		}
	}
	let end_of = |range: &Option<(f64, f64)>| range.and_then(|r| range_end.iter().find(|(k, _)| same_range(*k, r)).map(|(_, f)| *f));
	let mut islands = Vec::new();
	let (mut first, mut first_blend, first_range) = frames[0];
	let mut connected_until = end_of(&first_range).unwrap_or(first);
	let (mut prev, mut prev_blend) = (frames[0].0, frames[0].1);
	for &(f, blend, range) in &frames[1..] {
		if f > connected_until && f - prev > jmax(prev_blend, blend) {
			islands.push([first, prev, first_blend, prev_blend]);
			first = f;
			first_blend = blend;
		}
		connected_until = jmax(connected_until, end_of(&range).unwrap_or(f));
		prev = f;
		prev_blend = blend;
	}
	islands.push([first, prev, first_blend, prev_blend]);
	islands
}

/// `correctionWeight`: 1 on a key and inside a key island, easing to 0 outward over each edge key's blend range.
pub fn correction_weight(keys: &IkKeys, track_id: &str, frame: f64, blend_window: f64) -> f64 {
	let mut best = 0.0;
	for [first, last, first_blend, last_blend] in track_islands(keys, track_id, blend_window) {
		if frame >= first && frame <= last {
			return 1.0;
		}
		let weight = if frame < first { 1.0 - (first - frame) / first_blend } else { 1.0 - (frame - last) / last_blend };
		if weight > best {
			best = weight;
		}
	}
	jmax(0.0, best)
}

fn restore_chain_positions(rig: &mut Rig, chain: &Chain, weight: f64) {
	for (i, &bone) in chain.bones.iter().enumerate() {
		let bind = chain.bind_positions[i];
		rig.nodes[bone].position = if weight >= 1.0 { bind } else { v_lerp(rig.nodes[bone].position, bind, weight) };
	}
	update_matrix_world(rig, chain.bones[0]);
}

/// `ikEvaluate`: apply the IK layer at `frame` to every tracked part with keys (slerp between keys, no re-solve);
/// `blend_window` > 0 makes it a local correction over the motion underneath. `fix_view_original`:
/// `ikState.fixView === "original"`.
#[allow(clippy::too_many_arguments)]
pub fn ik_evaluate(rig: &mut Rig, chains: &[Chain], ik_state: &IkState, frame: f64, fk_joints: &[FkJoint], blend_window: f64, fix_view_original: bool, clip: &mut ClipPositions) {
	for chain in chains {
		let positions = chain.bones.iter().map(|&b| rig.nodes[b].position).collect();
		match clip.0.iter_mut().find(|(t, _, _)| *t == chain.track) {
			Some(slot) => *slot = (chain.track.clone(), frame, positions),
			None => clip.0.push((chain.track.clone(), frame, positions)),
		}
	}
	let keys = &ik_state.keys;
	for id in ik_state.tracked.iter().filter(|t| *t != "placement") {
		let chain = chains.iter().find(|c| c.track == *id);
		let kf = fix_key_sample(keys, id, frame, fix_view_original);
		let sampled = match &kf {
			Some(k) => match &k.delta {
				Some((_, key)) => Some(with_deltas(key)),
				None => k.sampled.clone(),
			},
			None => sample_chain(keys, id, frame, chain),
		};
		let Some(sampled) = sampled else { continue };
		if sampled.rest {
			continue;
		}
		let joint = fk_joints.iter().find(|j| j.track == *id);
		let w = match &kf {
			Some(k) => k.w,
			None if blend_window > 0.0 => fix_weight(keys, id, frame, fix_view_original).unwrap_or_else(|| correction_weight(keys, id, frame, blend_window)),
			None => 1.0,
		};
		if w <= 0.0 {
			continue;
		}
		if let Some(chain) = chain {
			if let Some(cp) = &sampled.chain_p {
				for (i, &bone) in chain.bones.iter().enumerate() {
					if let Some(Some(target)) = cp.get(i) {
						rig.nodes[bone].position = v_lerp(rig.nodes[bone].position, *target, w * sampled.chain_p_weight.unwrap_or(1.0));
					}
				}
			}
			let use_deltas = blend_window > 0.0 && (match &kf { Some(k) => k.delta.is_some(), None => !fix_held(keys, id, frame) });
			let deltas = if use_deltas { sampled.delta_q.clone() } else { None };
			if let Some(deltas) = deltas {
				if !sampled.keep_translations {
					restore_chain_positions(rig, chain, w);
				}
				for (index, &bone) in chain.bones.iter().enumerate() {
					let Some(Some(d)) = deltas.get(index) else { continue };
					let mut eased = *d;
					if w < 1.0 {
						eased = q_slerp(eased, [0.0, 0.0, 0.0, 1.0], 1.0 - w);
					}
					rig.nodes[bone].quaternion = t3::q_mul(rig.nodes[bone].quaternion, eased);
				}
			} else {
				if !sampled.keep_translations {
					restore_chain_positions(rig, chain, w);
				}
				if let Some(q) = &sampled.q {
					let nan = [f64::NAN; 4];
					if w >= 1.0 {
						rig.nodes[chain.bones[0]].quaternion = q.first().copied().unwrap_or(nan);
						rig.nodes[chain.bones[1]].quaternion = q.get(1).copied().unwrap_or(nan);
						if let Some(q2) = q.get(2) {
							rig.nodes[chain.bones[2]].quaternion = *q2;
						}
					} else {
						for (i, &bone) in chain.bones.iter().enumerate().take(2) {
							rig.nodes[bone].quaternion = q_slerp(rig.nodes[bone].quaternion, q.get(i).copied().unwrap_or(nan), w);
						}
						if let Some(q2) = q.get(2) {
							rig.nodes[chain.bones[2]].quaternion = q_slerp(rig.nodes[chain.bones[2]].quaternion, *q2, w);
						}
					}
				}
			}
			update_matrix_world(rig, chain.bones[0]);
		} else if let Some(joint) = joint {
			let bone = joint.bone;
			let has_bind = !joint.bind_pos[0].is_nan();
			if sampled.p.is_none() && has_bind {
				rig.nodes[bone].position = v_lerp(rig.nodes[bone].position, joint.bind_pos, w);
			}
			if let Some(q0) = sampled.q.as_ref().and_then(|q| q.first()) {
				let d0 = sampled.delta_q.as_ref().and_then(|d| d.first().copied().flatten());
				match d0 {
					Some(d0) if blend_window > 0.0 && !fix_held(keys, id, frame) => {
						let eased = q_slerp(d0, [0.0, 0.0, 0.0, 1.0], 1.0 - w);
						rig.nodes[bone].quaternion = t3::q_mul(rig.nodes[bone].quaternion, eased);
					}
					_ => {
						rig.nodes[bone].quaternion = if w >= 1.0 { *q0 } else { q_slerp(rig.nodes[bone].quaternion, *q0, w) };
					}
				}
			}
			if let (Some(p), true) = (sampled.p, has_bind) {
				let pos = rig.nodes[bone].position;
				rig.nodes[bone].position = match sampled.base_pos {
					Some(base) if blend_window > 0.0 => t3::add_scaled(pos, t3::sub(p, base), w),
					_ if w >= 1.0 => p,
					_ => v_lerp(pos, p, w),
				};
			}
			update_matrix_world(rig, bone);
		}
	}
}

// ---------------------------------------------------------------------------------------------------------------
// Trace values: a scene of three.js nodes from a call's arguments, keys and states

/// The rig the nodes of a call's arguments form (one root), with each node's trace id, and the recorded nodes to
/// write the call's changes back into.
pub struct Scene {
	pub rig: Rig,
	pub ids: Vec<i64>,
	orig: Vec<Rc<Node>>,
	index: HashMap<i64, usize>,
}

fn collect_nodes(v: &TVal, best: &mut HashMap<i64, Rc<Node>>, order: &mut Vec<i64>, child_ids: &mut HashSet<i64>) {
	match v {
		TVal::Node(n) => {
			match best.get(&n.id) {
				None => {
					order.push(n.id);
					best.insert(n.id, n.clone());
				}
				Some(b) if b.children.len() < n.children.len() => {
					best.insert(n.id, n.clone());
				}
				_ => {}
			}
			for c in &n.children {
				if let TVal::Node(cn) = c {
					child_ids.insert(cn.id);
				}
				collect_nodes(c, best, order, child_ids);
			}
		}
		TVal::Arr(x) | TVal::Set(x) => x.iter().for_each(|x| collect_nodes(x, best, order, child_ids)),
		TVal::Obj(f) | TVal::Inst(_, f) | TVal::Three(_, f) => f.iter().for_each(|(_, x)| collect_nodes(x, best, order, child_ids)),
		TVal::Map(e) => e.iter().for_each(|(k, x)| {
			collect_nodes(k, best, order, child_ids);
			collect_nodes(x, best, order, child_ids);
		}),
		_ => {}
	}
}

impl Scene {
	/// The scene of a call's arguments, or None when they hold no node.
	pub fn of(args: &[TVal]) -> Option<Scene> {
		let (mut best, mut order, mut child_ids) = (HashMap::new(), Vec::new(), HashSet::new());
		for a in args {
			collect_nodes(a, &mut best, &mut order, &mut child_ids);
		}
		let root_id = *order.iter().find(|i| !child_ids.contains(i))?;
		let root = best[&root_id].clone();
		let mut rig = trace::rig_of(&TVal::Node(root.clone()))?;
		let mut orig = Vec::new();
		fn walk(n: &Rc<Node>, best: &HashMap<i64, Rc<Node>>, out: &mut Vec<Rc<Node>>) {
			let n = best.get(&n.id).cloned().unwrap_or_else(|| n.clone());
			out.push(n.clone());
			for c in &n.children {
				if let TVal::Node(c) = c {
					walk(c, best, out);
				}
			}
		}
		walk(&root, &best, &mut orig);
		let ids: Vec<i64> = orig.iter().map(|n| n.id).collect();
		let index: HashMap<i64, usize> = ids.iter().enumerate().map(|(i, id)| (*id, i)).collect();
		// userData.poseBind (poses.js primeBindPose): node -> { x, y, z, w, position: { x, y, z } }
		rig.pose_bind = match root.user_data.get("poseBind") {
			TVal::Map(entries) => Some(
				entries
					.iter()
					.filter_map(|(k, x)| {
						let TVal::Node(b) = k else { return None };
						let i = *index.get(&b.id)?;
						let pos = x.get("position");
						let pn = |v: &TVal| if v.is_nullish() { 0.0 } else { jnum(v) };
						Some((i, [pn(pos.get("x")), pn(pos.get("y")), pn(pos.get("z"))], [jnum(x.get("x")), jnum(x.get("y")), jnum(x.get("z")), jnum(x.get("w"))]))
					})
					.collect(),
			),
			_ => None,
		};
		// the root's parent (the stage group): its world as the root's recorded world leaves it
		rig.parent_world = t3::mul(&rig.world[0], &t3::invert(&local_matrix(&rig, 0)));
		Some(Scene { rig, ids, orig, index })
	}
	/// The node index of a node value.
	pub fn index(&self, v: &TVal) -> Option<usize> {
		match v {
			TVal::Node(n) => self.index.get(&n.id).copied(),
			_ => None,
		}
	}
	/// A node as a trace value, as the rig holds it now.
	pub fn node(&self, i: usize) -> TVal {
		self.rewrite(&TVal::Node(self.orig[i].clone()))
	}
	/// A value with every node of the scene in it as the rig holds it now.
	pub fn rewrite(&self, v: &TVal) -> TVal {
		match v {
			TVal::Node(n) => {
				let children = n.children.iter().map(|c| self.rewrite(c)).collect();
				let mut out = Node { children, ..(**n).clone() };
				if let Some(&i) = self.index.get(&n.id) {
					let r = &self.rig.nodes[i];
					out.position = r.position;
					out.quaternion = r.quaternion;
					out.scale = r.scale;
					out.world = self.rig.world[i];
				}
				TVal::Node(Rc::new(out))
			}
			TVal::Arr(x) => TVal::Arr(x.iter().map(|x| self.rewrite(x)).collect()),
			TVal::Set(x) => TVal::Set(x.iter().map(|x| self.rewrite(x)).collect()),
			TVal::Obj(f) => TVal::Obj(f.iter().map(|(k, x)| (k.clone(), self.rewrite(x))).collect()),
			TVal::Inst(c, f) => TVal::Inst(c.clone(), f.iter().map(|(k, x)| (k.clone(), self.rewrite(x))).collect()),
			TVal::Map(e) => TVal::Map(e.iter().map(|(k, x)| (self.rewrite(k), self.rewrite(x))).collect()),
			v => v.clone(),
		}
	}
	/// Every argument rewritten (the arguments as the call left them).
	pub fn write_back(&self, c: &mut Call) {
		c.args = c.args.iter().map(|a| self.rewrite(a)).collect();
	}
}

/// A Vector3-like value (a Vector3, or an object with x, y, z).
pub fn v3_like(v: &TVal) -> Option<V3> {
	match v {
		TVal::V3(a) => Some(*a),
		TVal::Obj(_) | TVal::Inst(..) if !v.get("x").is_nullish() || !v.get("y").is_nullish() => Some([jnum(v.get("x")), jnum(v.get("y")), jnum(v.get("z"))]),
		_ => None,
	}
}
/// A Quaternion-like value.
pub fn quat_like(v: &TVal) -> Option<Q> {
	match v {
		TVal::Quat(a) => Some(*a),
		TVal::Obj(_) | TVal::Inst(..) if !v.get("w").is_nullish() => Some([jnum(v.get("x")), jnum(v.get("y")), jnum(v.get("z")), jnum(v.get("w"))]),
		_ => None,
	}
}
pub fn quats_tval(q: &[Q]) -> TVal {
	TVal::Arr(q.iter().map(|q| TVal::Quat(*q)).collect())
}

/// A JS value as JSON (Maps and Sets as arrays, undefined fields dropped).
pub fn tval_to_value(v: &TVal) -> Value {
	match v {
		TVal::Undef | TVal::Null | TVal::Cut | TVal::Fn(_) | TVal::Opaque(_) => Value::Null,
		TVal::Bool(b) => Value::Bool(*b),
		TVal::Num(n) => Value::Num(*n),
		TVal::Str(s) => Value::Str(s.clone()),
		TVal::Arr(x) | TVal::Set(x) => Value::Arr(x.iter().map(tval_to_value).collect()),
		TVal::Obj(f) | TVal::Inst(_, f) | TVal::Three(_, f) => Value::Obj(f.iter().filter(|(_, x)| !matches!(x, TVal::Undef)).map(|(k, x)| (k.clone(), tval_to_value(x))).collect()),
		TVal::Map(e) => Value::Arr(e.iter().map(|(k, x)| Value::Arr(vec![tval_to_value(k), tval_to_value(x)])).collect()),
		TVal::V2(a) => Value::Arr(a.iter().map(|x| Value::Num(*x)).collect()),
		TVal::V3(a) | TVal::Color(a) => Value::Arr(a.iter().map(|x| Value::Num(*x)).collect()),
		TVal::V4(a) | TVal::Quat(a) => Value::Arr(a.iter().map(|x| Value::Num(*x)).collect()),
		TVal::Euler(a, _) => Value::Arr(a.iter().map(|x| Value::Num(*x)).collect()),
		TVal::M3(a) => Value::Arr(a.iter().map(|x| Value::Num(*x)).collect()),
		TVal::M4(a) => Value::Arr(a.iter().map(|x| Value::Num(*x)).collect()),
		TVal::Box3(a, b) => Value::Arr(a.iter().chain(b.iter()).map(|x| Value::Num(*x)).collect()),
		TVal::Typed(_, d) => Value::Arr(d.iter().map(|x| Value::Num(*x)).collect()),
		TVal::Node(n) => Value::Str(n.name.clone()),
	}
}

/// A key of ikState.keys from its JS value.
pub fn track_key_of(v: &TVal) -> TrackKey {
	let quats = |t: &TVal| match t {
		TVal::Arr(x) => Some(x.iter().map(|q| quat_like(q).unwrap_or([f64::NAN; 4])).collect()),
		_ => None,
	};
	let vecs = |t: &TVal| match t {
		TVal::Arr(x) => Some(x.iter().map(|p| v3_like(p).unwrap_or([f64::NAN; 3])).collect()),
		_ => None,
	};
	let range = v.get("correctionRange");
	TrackKey {
		q: quats(v.get("q")),
		p: v3_like(v.get("p")),
		base_q: quats(v.get("baseQ")),
		base_pos: v3_like(v.get("basePos")),
		chain_p: vecs(v.get("chainP")),
		keep_translations: v.get("keepTranslations").truthy(),
		correction_range: if range.is_nullish() { None } else { Some((jnum(range.get("start")), jnum(range.get("end")))) },
		blend: if v.get("blend").is_nullish() { None } else { Some(jnum(v.get("blend"))) },
		pin: match v.get("pin") {
			TVal::Str(s) => Some(s.clone()),
			_ => None,
		},
		fix: if v.get("fix").truthy() { Some(tval_to_value(v.get("fix"))) } else { None },
	}
}

/// A key baked here as its JS value (`{ q, p }` always written, null when absent; the rest only when set).
pub fn track_key_tval(k: &TrackKey) -> TVal {
	let mut f: Vec<(String, TVal)> = vec![("q".into(), k.q.as_ref().map(|q| quats_tval(q)).unwrap_or(TVal::Null)), ("p".into(), k.p.map(TVal::V3).unwrap_or(TVal::Null))];
	if let Some(cp) = &k.chain_p {
		f.push(("chainP".into(), TVal::Arr(cp.iter().map(|p| TVal::V3(*p)).collect())));
	}
	if k.keep_translations {
		f.push(("keepTranslations".into(), TVal::Bool(true)));
	}
	if let Some(b) = k.base_pos {
		f.push(("basePos".into(), TVal::V3(b)));
	}
	if let Some(b) = &k.base_q {
		f.push(("baseQ".into(), quats_tval(b)));
	}
	if let Some((s, e)) = k.correction_range {
		f.push(("correctionRange".into(), TVal::Obj(vec![("start".into(), TVal::Num(s)), ("end".into(), TVal::Num(e))])));
	}
	if let Some(b) = k.blend {
		f.push(("blend".into(), TVal::Num(b)));
	}
	if let Some(p) = &k.pin {
		f.push(("pin".into(), TVal::Str(p.clone())));
	}
	f.into_iter().fold(TVal::Obj(Vec::new()), |acc, (k, v)| match acc {
		TVal::Obj(mut o) => {
			o.push((k, v));
			TVal::Obj(o)
		}
		a => a,
	})
}

/// ikState.keys (a Map of frame to Map of track to key) as `IkKeys`.
pub fn ik_keys_of(v: &TVal) -> IkKeys {
	match v {
		TVal::Map(e) => e
			.iter()
			.map(|(f, entry)| {
				let tracks = match entry {
					TVal::Map(t) => t.iter().map(|(k, x)| (k.str().to_string(), track_key_of(x))).collect(),
					_ => Vec::new(),
				};
				(jnum(f), tracks)
			})
			.collect(),
		_ => Vec::new(),
	}
}

fn str_list(v: &TVal) -> Vec<String> {
	match v {
		TVal::Arr(x) | TVal::Set(x) => x.iter().map(|s| s.str().to_string()).collect(),
		_ => Vec::new(),
	}
}
fn v3_map(v: &TVal) -> Vec<(String, V3)> {
	match v {
		TVal::Map(e) => e.iter().filter_map(|(k, x)| Some((k.str().to_string(), v3_like(x)?))).collect(),
		TVal::Obj(f) => f.iter().filter_map(|(k, x)| Some((k.clone(), v3_like(x)?))).collect(),
		_ => Vec::new(),
	}
}

/// The editor's IK state from its JS value (keys, tracked, targets, plants; pins and residuals are pose-drag's).
pub fn ik_state_of(v: &TVal) -> IkState {
	IkState { keys: ik_keys_of(v.get("keys")), tracked: str_list(v.get("tracked")), targets: v3_map(v.get("targets")), plants: v3_map(v.get("plants")), pins: Vec::new(), pin_residuals: Vec::new() }
}

/// Writes a changed IK state back into its JS value: keys unchanged keep their recorded value.
fn patch_ik_state(v: &mut TVal, s: &IkState) {
	let TVal::Obj(fields) = v else { return };
	let old_keys = fields.iter().find(|(k, _)| k == "keys").map(|(_, x)| x.clone()).unwrap_or(TVal::Undef);
	let old_entry = |frame: f64, track: &str| -> Option<TVal> {
		let TVal::Map(e) = &old_keys else { return None };
		let (_, entry) = e.iter().find(|(f, _)| same_frame(jnum(f), frame))?;
		let TVal::Map(t) = entry else { return None };
		t.iter().find(|(k, _)| k.str() == track).map(|(_, x)| x.clone())
	};
	let frame_key = |frame: f64| -> TVal {
		if let TVal::Map(e) = &old_keys {
			if let Some((k, _)) = e.iter().find(|(f, _)| same_frame(jnum(f), frame)) {
				return k.clone();
			}
		}
		TVal::Num(frame)
	};
	let keys = TVal::Map(
		s.keys
			.iter()
			.map(|(frame, entry)| {
				let tracks = entry
					.iter()
					.map(|(track, key)| {
						let value = match old_entry(*frame, track) {
							Some(old) if track_key_of(&old) == *key => old,
							_ => track_key_tval(key),
						};
						(TVal::Str(track.clone()), value)
					})
					.collect();
				(frame_key(*frame), TVal::Map(tracks))
			})
			.collect(),
	);
	let v3m = |m: &[(String, V3)]| TVal::Map(m.iter().map(|(k, p)| (TVal::Str(k.clone()), TVal::V3(*p))).collect());
	for (k, x) in fields.iter_mut() {
		match k.as_str() {
			"keys" => *x = keys.clone(),
			"tracked" => *x = TVal::Set(s.tracked.iter().map(|t| TVal::Str(t.clone())).collect()),
			"targets" => *x = v3m(&s.targets),
			"plants" => *x = v3m(&s.plants),
			_ => {}
		}
	}
}

fn measures_of(v: &TVal) -> Measures {
	match v {
		TVal::Obj(f) => f.iter().map(|(k, x)| (k.clone(), jnum(x))).collect(),
		_ => Vec::new(),
	}
}
fn measures_tval(m: &[(String, f64)]) -> TVal {
	TVal::Obj(m.iter().map(|(k, v)| (k.clone(), TVal::Num(*v))).collect())
}

/// A chain from its JS value.
pub fn chain_of(sc: &Scene, v: &TVal) -> Option<Chain> {
	let bones = v.get("bones");
	let b = [sc.index(bones.at(0))?, sc.index(bones.at(1))?, sc.index(bones.at(2))?];
	let bp = v.get("bindPositions");
	let nan = [f64::NAN; 3];
	Some(Chain {
		track: v.get("track").get("id").str().to_string(),
		bones: b,
		lengths: [jnum(v.get("lengths").at(0)), jnum(v.get("lengths").at(1))],
		bind_positions: [v3_like(bp.at(0)).unwrap_or(nan), v3_like(bp.at(1)).unwrap_or(nan), v3_like(bp.at(2)).unwrap_or(nan)],
		pole_local: v3_like(v.get("poleLocal")).unwrap_or(nan),
		contact_radii: measures_of(v.get("contactRadii")),
		contact_heights: measures_of(v.get("contactHeights")),
	})
}
fn chains_of(sc: &Scene, v: &TVal) -> Vec<Chain> {
	match v {
		TVal::Map(e) => e.iter().filter_map(|(_, c)| chain_of(sc, c)).collect(),
		_ => Vec::new(),
	}
}
/// An FK joint from its JS value.
pub fn fk_of(sc: &Scene, v: &TVal) -> Option<FkJoint> {
	Some(FkJoint { track: v.get("track").get("id").str().to_string(), bone: sc.index(v.get("bone"))?, child: sc.index(v.get("child")), bind_pos: v3_like(v.get("bindPos")).unwrap_or([f64::NAN; 3]) })
}
fn fks_of(sc: &Scene, v: &TVal) -> Vec<FkJoint> {
	match v {
		TVal::Map(e) => e.iter().filter_map(|(_, c)| fk_of(sc, c)).collect(),
		_ => Vec::new(),
	}
}

fn ik_track_tval(id: &str) -> TVal {
	let (id, label, kind, side, depth) = IK_TRACKS.iter().find(|t| t.0 == id).copied().unwrap();
	TVal::Obj(vec![("id".into(), TVal::Str(id.into())), ("label".into(), TVal::Str(label.into())), ("kind".into(), TVal::Str(kind.into())), ("side".into(), TVal::Str(side.into())), ("visibilityDepth".into(), TVal::Num(depth))])
}
fn fk_track_tval(id: &str) -> TVal {
	let (id, label, bone, child, color, group, depth) = FK_TRACKS.iter().find(|t| t.0 == id).copied().unwrap();
	TVal::Obj(vec![
		("id".into(), TVal::Str(id.into())),
		("label".into(), TVal::Str(label.into())),
		("bone".into(), TVal::Str(bone.into())),
		("child".into(), child.map(|c| TVal::Str(c.into())).unwrap_or(TVal::Null)),
		("color".into(), TVal::Str(color.into())),
		("group".into(), TVal::Str(group.into())),
		("visibilityDepth".into(), TVal::Num(depth)),
	])
}

fn opt_num(v: &TVal, default: f64) -> f64 {
	match v {
		TVal::Undef => default,
		v => jnum(v),
	}
}

fn measures_arg(v: &TVal) -> Option<Measures> {
	if v.is_nullish() {
		None
	} else {
		Some(measures_of(v))
	}
}

// ---- adapters

fn a_has_bind_pose(c: &mut Call) -> Res<TVal> {
	Ok(TVal::Bool(Scene::of(&c.args).is_some_and(|sc| sc.index(c.arg(0)) == Some(0) && has_bind_pose(&sc.rig))))
}

fn world_pos_adapter(c: &mut Call, rest: bool) -> Res<TVal> {
	if c.arg(0).is_nullish() || c.arg(1).is_nullish() {
		return Ok(TVal::Null);
	}
	let Some(mut sc) = Scene::of(&c.args) else { return Ok(TVal::Null) };
	let Some(node) = sc.index(c.arg(1)) else { return Ok(TVal::Null) };
	let p = if rest { rest_world_position(&mut sc.rig, node) } else { bind_world_position(&mut sc.rig, node) };
	sc.write_back(c);
	if c.args.len() > 2 && !matches!(c.args[2], TVal::Undef) {
		c.args[2] = TVal::V3(p);
	}
	Ok(TVal::V3(p))
}

fn a_measure_contact_radii(c: &mut Call) -> Res<TVal> {
	if c.arg(0).is_nullish() {
		return Ok(TVal::Obj(Vec::new()));
	}
	let Some(mut sc) = Scene::of(&c.args) else { return Ok(TVal::Obj(Vec::new())) };
	let r = measure_contact_radii(&mut sc.rig);
	sc.write_back(c);
	Ok(measures_tval(&r))
}

fn a_resolve_ik_rig(c: &mut Call) -> Res<TVal> {
	if c.arg(0).is_nullish() {
		return Ok(TVal::Null);
	}
	let Some(mut sc) = Scene::of(&c.args) else { return Ok(TVal::Null) };
	let mut fingers = TVal::Null;
	let mut finger_tracks: Vec<(String, TVal, TVal)> = Vec::new();
	let out = resolve_ik_rig_with(&mut sc.rig, &mut ContactCache::default(), |rig, fk| {
		fingers = trace::answer("motion/fingers.js#resolveFingers").unwrap_or(TVal::Null);
		let TVal::Map(entries) = &fingers else { return Value::Null };
		let mut k = 0;
		let joints = fingers_from_answer(rig, &fingers);
		for (_, finger) in entries {
			for _ in 0..3 {
				if let Some((j, track)) = joints.get(k) {
					finger_tracks.push((j.track.clone(), track.clone(), finger.clone()));
				}
				k += 1;
			}
		}
		fk.extend(joints.into_iter().map(|(j, _)| j));
		Value::Null
	});
	sc.write_back(c);
	let Some(ik) = out else { return Ok(TVal::Null) };
	let radii = measures_tval(&ik.contact_radii);
	let heights = measures_tval(&ik.contact_heights);
	let chains = TVal::Map(
		ik.chains
			.iter()
			.map(|ch| {
				(
					TVal::Str(ch.track.clone()),
					TVal::Obj(vec![
						("track".into(), ik_track_tval(&ch.track)),
						("bones".into(), TVal::Arr(ch.bones.iter().map(|&b| sc.node(b)).collect())),
						("contactRadii".into(), radii.clone()),
						("contactHeights".into(), measures_tval(&ch.contact_heights)),
						("bindPositions".into(), TVal::Arr(ch.bind_positions.iter().map(|p| TVal::V3(*p)).collect())),
						("lengths".into(), TVal::Arr(ch.lengths.iter().map(|l| TVal::Num(*l)).collect())),
						("poleLocal".into(), TVal::V3(ch.pole_local)),
						("rig".into(), sc.node(0)),
					]),
				)
			})
			.collect(),
	);
	let fks = TVal::Map(
		ik.fk_joints
			.iter()
			.map(|j| {
				let child = j.child.map(|c| sc.node(c)).unwrap_or(TVal::Null);
				let fields = match finger_tracks.iter().find(|(t, _, _)| *t == j.track) {
					Some((_, track, finger)) => vec![("track".into(), track.clone()), ("bone".into(), sc.node(j.bone)), ("child".into(), child), ("finger".into(), finger.clone()), ("bindPos".into(), TVal::V3(j.bind_pos))],
					None => vec![("track".into(), fk_track_tval(&j.track)), ("bone".into(), sc.node(j.bone)), ("child".into(), child), ("bindPos".into(), TVal::V3(j.bind_pos))],
				};
				(TVal::Str(j.track.clone()), TVal::Obj(fields))
			})
			.collect(),
	);
	Ok(TVal::Obj(vec![("chains".into(), chains), ("fkJoints".into(), fks), ("fingers".into(), fingers), ("contactRadii".into(), radii), ("contactHeights".into(), heights)]))
}

fn a_solve_ik(c: &mut Call) -> Res<TVal> {
	let Some(mut sc) = Scene::of(&c.args) else { return Ok(TVal::Undef) };
	let Some(chain) = chain_of(&sc, c.arg(0)) else { return Ok(TVal::Undef) };
	let o = c.arg(2);
	let max_ext = o.get("maxExtension");
	let opts = SolveOpts { max_extension: match max_ext { TVal::Num(n) => Some(*n), _ => None }, softening: opt_num(o.get("softening"), 0.01), exact_hinge: o.get("exactHinge").truthy() };
	let target = v3_like(c.arg(1)).unwrap_or([f64::NAN; 3]);
	solve_ik(&mut sc.rig, &chain, target, opts);
	sc.write_back(c);
	Ok(TVal::Undef)
}

fn a_clamp(c: &mut Call) -> Res<TVal> {
	let Some(t) = v3_like(c.arg(1)) else { return Ok(c.arg(1).clone()) };
	let heights = measures_arg(c.arg(3));
	Ok(TVal::V3(clamp_ik_target_to_floor(trace::string(c.arg(0)), t, opt_num(c.arg(2), 0.0), heights.as_deref())))
}

fn a_hips_floor(c: &mut Call) -> Res<TVal> {
	let Some(mut sc) = Scene::of(&c.args) else { return Ok(TVal::Undef) };
	let Some(joint) = fk_of(&sc, c.arg(0)) else { return Ok(TVal::Undef) };
	let (h, r) = (measures_arg(c.arg(4)), measures_arg(c.arg(5)));
	solve_hips_translate_to_floor(&mut sc.rig, &joint, trace::v3(c.arg(1)), trace::v3(c.arg(2)), opt_num(c.arg(3), 0.0), h.as_deref(), r.as_deref());
	sc.write_back(c);
	Ok(TVal::Undef)
}

fn a_mid(c: &mut Call) -> Res<TVal> {
	let Some(mut sc) = Scene::of(&c.args) else { return Ok(TVal::Undef) };
	let Some(chain) = chain_of(&sc, c.arg(0)) else { return Ok(TVal::Undef) };
	let p = solve_mid_joint(&mut sc.rig, &chain, trace::v3(c.arg(1)));
	sc.write_back(c);
	Ok(TVal::V3(p))
}

fn a_swing(c: &mut Call, effector: bool) -> Res<TVal> {
	let Some(mut sc) = Scene::of(&c.args) else { return Ok(TVal::Undef) };
	let (axis, angle, sq, spq) = (trace::v3(c.arg(1)), jnum(c.arg(2)), trace::quat(c.arg(3)), trace::quat(c.arg(4)));
	if effector {
		let Some(chain) = chain_of(&sc, c.arg(0)) else { return Ok(TVal::Undef) };
		solve_effector_swing(&mut sc.rig, &chain, axis, angle, sq, spq);
	} else {
		let Some(joint) = fk_of(&sc, c.arg(0)) else { return Ok(TVal::Undef) };
		solve_swing_angle(&mut sc.rig, &joint, axis, angle, sq, spq);
	}
	sc.write_back(c);
	Ok(TVal::Undef)
}

fn a_hips(c: &mut Call) -> Res<TVal> {
	let Some(mut sc) = Scene::of(&c.args) else { return Ok(TVal::Undef) };
	let Some(joint) = fk_of(&sc, c.arg(0)) else { return Ok(TVal::Undef) };
	solve_hips_translate(&mut sc.rig, &joint, trace::v3(c.arg(1)), trace::v3(c.arg(2)));
	sc.write_back(c);
	Ok(TVal::Undef)
}

fn a_create(_c: &mut Call) -> Res<TVal> {
	let _ = create_ik_state();
	Ok(TVal::Obj(vec![
		("chains".into(), TVal::Null),
		("fkJoints".into(), TVal::Null),
		("rig".into(), TVal::Null),
		("targets".into(), TVal::Map(Vec::new())),
		("keys".into(), TVal::Map(Vec::new())),
		("tracked".into(), TVal::Set(Vec::new())),
		("plants".into(), TVal::Map(Vec::new())),
	]))
}

/// Runs `f` on the call's scene and its IK state (argument `state_arg`), then writes both back.
fn with_state(c: &mut Call, state_arg: usize, f: impl FnOnce(&mut Option<Scene>, &mut IkState, &Call) -> TVal) -> Res<TVal> {
	let mut sc = Scene::of(&c.args);
	let mut state = ik_state_of(c.arg(state_arg));
	let before = state.clone();
	let out = f(&mut sc, &mut state, c);
	if let Some(sc) = &sc {
		sc.write_back(c);
	}
	if state != before {
		patch_ik_state(&mut c.args[state_arg], &state);
	}
	Ok(out)
}

fn base_table<T>(v: &TVal, of: impl Fn(&TVal) -> Option<T>) -> Option<Vec<(String, T)>> {
	match v {
		TVal::Map(e) => Some(e.iter().filter_map(|(k, x)| Some((k.str().to_string(), of(x)?))).collect()),
		TVal::Obj(f) | TVal::Inst(_, f) => Some(f.iter().filter_map(|(k, x)| Some((k.clone(), of(x)?))).collect()),
		_ => None,
	}
}

fn a_bake(c: &mut Call) -> Res<TVal> {
	with_state(c, 1, |sc, state, c| {
		let Some(sc) = sc else { return TVal::Undef };
		let chains = chains_of(sc, c.arg(0));
		let fks = fks_of(sc, c.arg(3));
		let only: Option<Vec<String>> = if c.arg(4).truthy() { Some(str_list(c.arg(4))) } else { None };
		let bp = base_table(c.arg(5), |x| if x.truthy() { v3_like(x) } else { None });
		let bq = base_table(c.arg(6), |x| match x {
			TVal::Arr(a) => Some(a.iter().map(|q| if q.truthy() { quat_like(q) } else { None }).collect()),
			_ => None,
		});
		ik_bake_keyframe(&sc.rig, &chains, state, jnum(c.arg(2)), &fks, only.as_deref(), bp.as_ref(), bq.as_ref(), &ClipPositions::default());
		TVal::Undef
	})
}

fn a_evaluate(c: &mut Call) -> Res<TVal> {
	if c.arg(0).is_nullish() {
		return Ok(TVal::Undef);
	}
	with_state(c, 1, |sc, state, c| {
		let Some(sc) = sc else { return TVal::Undef };
		let chains = chains_of(sc, c.arg(0));
		let fks = fks_of(sc, c.arg(3));
		let original = c.arg(1).get("fixView").str() == "original";
		ik_evaluate(&mut sc.rig, &chains, state, jnum(c.arg(2)), &fks, opt_num(c.arg(4), 0.0), original, &mut ClipPositions::default());
		TVal::Undef
	})
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("hasBindPose", a_has_bind_pose),
	("bindWorldPosition", |c: &mut Call| -> Res<TVal> { world_pos_adapter(c, false) }),
	("restWorldPosition", |c: &mut Call| -> Res<TVal> { world_pos_adapter(c, true) }),
	("measureContactRadii", a_measure_contact_radii),
	("ikControlIsExposed", |c: &mut Call| -> Res<TVal> {
		let n = |v: &TVal| match v {
			TVal::Num(x) => *x,
			_ => f64::NAN,
		};
		Ok(TVal::Bool(ik_control_is_exposed(n(c.arg(0)), n(c.arg(1)), jnum(c.arg(2)))))
	}),
	("resolveIkRig", a_resolve_ik_rig),
	("solveIk", a_solve_ik),
	("clampIkTargetToFloor", a_clamp),
	("solveHipsTranslateToFloor", a_hips_floor),
	("solveMidJoint", a_mid),
	("solveSwingAngle", |c: &mut Call| -> Res<TVal> { a_swing(c, false) }),
	("solveEffectorSwing", |c: &mut Call| -> Res<TVal> { a_swing(c, true) }),
	("solveHipsTranslate", a_hips),
	("createIkState", a_create),
	("ikTouch", |c: &mut Call| -> Res<TVal> {
		let id = trace::string(c.arg(1)).to_string();
		with_state(c, 0, |_, s, _| {
			ik_touch(s, &id);
			TVal::Undef
		})
	}),
	("ikSeedTargets", |c: &mut Call| -> Res<TVal> {
		with_state(c, 1, |sc, s, c| {
			if let Some(sc) = sc {
				let chains = chains_of(sc, c.arg(0));
				ik_seed_targets(&mut sc.rig, &chains, s);
			}
			TVal::Undef
		})
	}),
	("ikBakeKeyframe", a_bake),
	("ikRemoveKeyframe", |c: &mut Call| -> Res<TVal> {
		let f = jnum(c.arg(1));
		with_state(c, 0, |_, s, _| {
			ik_remove_keyframe(s, f);
			TVal::Undef
		})
	}),
	("ikPlantFeet", |c: &mut Call| -> Res<TVal> {
		with_state(c, 1, |sc, s, c| {
			if let Some(sc) = sc {
				let chains = chains_of(sc, c.arg(0));
				ik_plant_feet(&mut sc.rig, &chains, s, opt_num(c.arg(2), 0.35));
			}
			TVal::Undef
		})
	}),
	("ikSolvePlantedFeet", |c: &mut Call| -> Res<TVal> {
		with_state(c, 1, |sc, s, c| {
			if let Some(sc) = sc {
				let chains = chains_of(sc, c.arg(0));
				ik_solve_planted_feet(&mut sc.rig, &chains, s);
			}
			TVal::Undef
		})
	}),
	("applyBodyContact", |c: &mut Call| -> Res<TVal> {
		if c.arg(0).is_nullish() || c.arg(1).is_nullish() {
			return Ok(TVal::Bool(false));
		}
		let Some(mut sc) = Scene::of(&c.args) else { return Ok(TVal::Bool(false)) };
		let chains = chains_of(&sc, c.arg(0));
		let changed = apply_body_contact(&mut sc.rig, &chains, opt_num(c.arg(2), 0.0), c.arg(3).get("skipFeet").truthy());
		sc.write_back(c);
		Ok(TVal::Bool(changed))
	}),
	("ikKeyframes", |c: &mut Call| -> Res<TVal> { Ok(TVal::Arr(ik_keyframes(&ik_state_of(c.arg(0))).into_iter().map(TVal::Num).collect())) }),
	("ikEvaluate", a_evaluate),
	("correctionWeight", |c: &mut Call| -> Res<TVal> { Ok(TVal::Num(correction_weight(&ik_keys_of(c.arg(0)), trace::string(c.arg(1)), jnum(c.arg(2)), jnum(c.arg(3))))) }),
];

/// The generated differential (beside the traces, which reach ikEvaluate, the fix weights and applyBodyContact only on
/// trivial paths): `CC_POSE_IK_GEN=<file> cargo test --release -j 2 -p cc-pose --lib gen_eval -- --nocapture`. The
/// file holds generated rigs, keys and poses with the JS original's answers (written by a Node run of motion/ik.js).
#[cfg(test)]
mod gen_eval {
	use super::*;
	use cc_doc::json;

	fn nums(v: Option<&Value>) -> Vec<f64> {
		v.and_then(Value::as_arr).unwrap_or(&[]).iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()
	}
	fn v3(v: &Value) -> Option<V3> {
		let n = nums(Some(v));
		(n.len() == 3).then(|| [n[0], n[1], n[2]])
	}
	fn q4(v: &Value) -> Option<Q> {
		let n = nums(Some(v));
		(n.len() == 4).then(|| [n[0], n[1], n[2], n[3]])
	}
	fn list<T>(v: Option<&Value>, f: impl Fn(&Value) -> Option<T>) -> Option<Vec<T>> {
		v.and_then(Value::as_arr).map(|a| a.iter().filter_map(&f).collect())
	}

	fn rig_of(v: &Value) -> Rig {
		let nodes_v = v.get("nodes").and_then(Value::as_arr).unwrap();
		let mut nodes: Vec<RigNode> = nodes_v
			.iter()
			.map(|n| RigNode {
				name: n.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
				kind: match n.get("type").and_then(Value::as_str) {
					Some("Bone") => NodeKind::Bone,
					Some("SkinnedMesh") => NodeKind::SkinnedMesh,
					_ => NodeKind::Group,
				},
				parent: n.get("parent").and_then(Value::as_f64).map(|p| p as usize),
				children: Vec::new(),
				position: v3(n.get("p").unwrap()).unwrap(),
				quaternion: q4(n.get("q").unwrap()).unwrap(),
				scale: v3(n.get("s").unwrap()).unwrap(),
				visible: true,
				mesh: None,
			})
			.collect();
		for i in 0..nodes.len() {
			if let Some(p) = nodes[i].parent {
				nodes[p].children.push(i);
			}
		}
		let m = v.get("mesh").unwrap();
		let f32s = |k: &str| nums(m.get(k)).into_iter().map(|x| x as f32).collect();
		let m16 = |x: &Value| -> M4 { nums(Some(x)).try_into().unwrap() };
		let node = m.get("node").and_then(Value::as_f64).unwrap() as usize;
		nodes[node].mesh = Some(MeshData {
			position: f32s("position"),
			skin_index: f32s("skinIndex"),
			skin_weight: f32s("skinWeight"),
			index: Vec::new(),
			bind_matrix: Some(m16(m.get("bindMatrix").unwrap())),
			bones: nums(m.get("bones")).into_iter().map(|b| b as usize).collect(),
			bone_inverses: m.get("inverses").and_then(Value::as_arr).unwrap().iter().map(m16).collect(),
		});
		let pose_bind = v.get("poseBind").and_then(Value::as_arr).unwrap().iter().map(|e| {
			let e = e.as_arr().unwrap();
			(e[0].as_f64().unwrap() as usize, v3(&e[1]).unwrap(), q4(&e[2]).unwrap())
		});
		let n = nodes.len();
		Rig { model: String::new(), nodes, parent_world: IDENTITY, world: vec![IDENTITY; n], pose_bind: Some(pose_bind.collect()) }
	}

	fn set_locals(rig: &mut Rig, l: &Value) {
		for (i, x) in l.as_arr().unwrap().iter().enumerate() {
			let x = nums(Some(x));
			rig.nodes[i].position = [x[0], x[1], x[2]];
			rig.nodes[i].quaternion = [x[3], x[4], x[5], x[6]];
		}
		update_matrix_world(rig, 0);
	}

	/// The first local (position, quaternion) that differs from the JS's, by the oracle's rule.
	fn locals_differ(rig: &Rig, l: &Value) -> Option<String> {
		for (i, x) in l.as_arr().unwrap().iter().enumerate() {
			let x = nums(Some(x));
			let n = &rig.nodes[i];
			let mine = [n.position[0], n.position[1], n.position[2], n.quaternion[0], n.quaternion[1], n.quaternion[2], n.quaternion[3]];
			if let Some(k) = (0..7).find(|&k| !trace::near(mine[k], x[k])) {
				return Some(format!("{} [{k}] {} != {}", n.name, mine[k], x[k]));
			}
		}
		None
	}

	fn key_of(v: &Value) -> TrackKey {
		let range = v.get("correctionRange");
		TrackKey {
			q: list(v.get("q"), q4),
			p: v.get("p").and_then(v3),
			base_q: list(v.get("baseQ"), q4),
			base_pos: v.get("basePos").and_then(v3),
			chain_p: list(v.get("chainP"), v3),
			keep_translations: v.get("keepTranslations").and_then(Value::as_bool).unwrap_or(false),
			correction_range: range.filter(|r| !r.is_null()).map(|r| (vnum(r.get("start")), vnum(r.get("end")))),
			blend: v.get("blend").and_then(Value::as_f64),
			pin: None,
			fix: v.get("fix").filter(|f| vtruthy(Some(f))).cloned(),
		}
	}

	fn same_key(mine: &TrackKey, js: &Value) -> bool {
		let qs = |a: &Option<Vec<Q>>, b: Option<Vec<Q>>| match (a, b) {
			(None, None) => true,
			(Some(a), Some(b)) => a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| (0..4).all(|k| trace::near(x[k], y[k]))),
			_ => false,
		};
		let vs = |a: &Option<V3>, b: Option<V3>| match (a, b) {
			(None, None) => true,
			(Some(a), Some(b)) => (0..3).all(|k| trace::near(a[k], b[k])),
			_ => false,
		};
		let cps = |a: &Option<Vec<V3>>, b: Option<Vec<V3>>| match (a, b) {
			(None, None) => true,
			(Some(a), Some(b)) => a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| (0..3).all(|k| trace::near(x[k], y[k]))),
			_ => false,
		};
		qs(&mine.q, list(js.get("q"), q4))
			&& vs(&mine.p, js.get("p").and_then(v3))
			&& cps(&mine.chain_p, list(js.get("chainP"), v3))
			&& mine.keep_translations == js.get("keepTranslations").and_then(Value::as_bool).unwrap_or(false)
			&& vs(&mine.base_pos, js.get("basePos").and_then(v3))
			&& qs(&mine.base_q, list(js.get("baseQ"), q4))
	}

	fn tval(v: &Value) -> TVal {
		match v {
			Value::Null => TVal::Null,
			Value::Bool(b) => TVal::Bool(*b),
			Value::Num(n) => TVal::Num(*n),
			Value::Str(s) => TVal::Str(s.clone()),
			Value::Arr(a) => TVal::Arr(a.iter().map(tval).collect()),
			Value::Obj(f) => TVal::Obj(f.iter().map(|(k, x)| (k.clone(), tval(x))).collect()),
		}
	}

	/// shareContactMeasurements, from reading (no run reached it): a clone's cache takes what it lacks, keeps what it has.
	#[test]
	fn share_contact_measurements_fills_only_what_is_missing() {
		let from = ContactCache { radii: Some(vec![("Hips".into(), 0.1)]), heights: Some(vec![("Hips".into(), 0.02)]) };
		let mut empty = ContactCache::default();
		share_contact_measurements(&from, &mut empty);
		assert_eq!(empty.radii, from.radii);
		assert_eq!(empty.heights, from.heights);
		let mut own = ContactCache { radii: Some(vec![("Hips".into(), 0.3)]), heights: None };
		share_contact_measurements(&from, &mut own);
		assert_eq!(own.radii, Some(vec![("Hips".into(), 0.3)]));
		assert_eq!(own.heights, from.heights);
	}

	/// The stored-row functions (islandsOf, convertBandKeys, partKeysOf, partKeyFrames) on the generated keys as rows.
	#[test]
	fn gen_rows() {
		use crate::m::motion_fix_keys::{convert_band_keys, part_keys_of};
		use crate::m::motion_fix_weight::{island_tval, islands_of, part_key_frames};
		let Some(file) = std::env::var_os("CC_POSE_IK_GEN") else { return };
		let doc = json::parse(&std::fs::read_to_string(file).unwrap()).unwrap();
		let (mut n, mut same, mut differ) = (0, 0, Vec::new());
		for (ci, case) in doc.get("cases").and_then(Value::as_arr).unwrap().iter().enumerate() {
			let rows = tval(case.get("rows").unwrap());
			let out = case.get("rowsOut").unwrap();
			let islands = |count: f64| TVal::Arr(islands_of(&rows, count).iter().map(island_tval).collect());
			let converted = convert_band_keys(&rows, 40.0);
			let parts = TVal::Arr(part_keys_of(&converted).into_iter().map(|(p, dots)| TVal::Arr(vec![TVal::Str(p), TVal::Arr(dots.into_iter().map(|d| TVal::Obj(vec![("frame".into(), d.frame), ("rest".into(), TVal::Bool(d.rest)), ("tracks".into(), TVal::Arr(d.tracks.into_iter().map(TVal::Str).collect()))])).collect())])).collect());
			let frames = TVal::Arr(part_key_frames(&rows).into_iter().map(|(p, f)| TVal::Arr(vec![TVal::Str(p), TVal::Arr(f.into_iter().map(TVal::Num).collect())])).collect());
			for (what, mine) in [("islands", islands(40.0)), ("islandsInf", islands(f64::INFINITY)), ("converted", converted.clone()), ("partKeys", parts), ("partFrames", frames)] {
				n += 1;
				match trace::same(&tval(out.get(what).unwrap()), &mine) {
					None => same += 1,
					Some(d) => differ.push(format!("case {ci} {what}: {d:?}")),
				}
			}
		}
		println!("gen_rows: {same} of {n} the same");
		for d in differ.iter().take(10) {
			println!("  differ: {d}");
		}
		assert!(differ.is_empty());
	}

	#[test]
	fn gen_eval() {
		let Some(file) = std::env::var_os("CC_POSE_IK_GEN") else {
			eprintln!("CC_POSE_IK_GEN is not set: no generated cases to check");
			return;
		};
		let doc = json::parse(&std::fs::read_to_string(file).unwrap()).unwrap();
		let cases = doc.get("cases").and_then(Value::as_arr).unwrap();
		let (mut evals, mut eval_same, mut weights, mut weight_same, mut bakes, mut bake_same, mut contacts, mut contact_same) = (0, 0, 0, 0, 0, 0, 0, 0);
		let mut changed_evals = 0;
		let mut differ: Vec<String> = Vec::new();
		for (ci, case) in cases.iter().enumerate() {
			let mut rig = rig_of(case.get("rig").unwrap());
			let start = case.get("start").unwrap();
			set_locals(&mut rig, start);
			let ik = resolve_ik_rig_with(&mut rig, &mut ContactCache::default(), |_, _| Value::Null).expect("rig resolves");
			let tracks: Vec<String> = case.get("tracks").and_then(Value::as_arr).unwrap().iter().map(|t| t.as_str().unwrap().to_string()).collect();
			let keys: IkKeys = case
				.get("spec")
				.and_then(Value::as_arr)
				.unwrap()
				.iter()
				.map(|e| {
					let e = e.as_arr().unwrap();
					(e[0].as_f64().unwrap(), e[1].as_arr().unwrap().iter().map(|t| {
						let t = t.as_arr().unwrap();
						(t[0].as_str().unwrap().to_string(), key_of(&t[1]))
					}).collect())
				})
				.collect();
			let original = case.get("fixView").and_then(Value::as_str) == Some("original");
			for ev in case.get("evals").and_then(Value::as_arr).unwrap() {
				set_locals(&mut rig, start);
				let mut state = IkState { keys: keys.clone(), tracked: tracks.clone(), ..IkState::default() };
				let frame = vnum(ev.get("frame"));
				let bw = vnum(ev.get("blendWindow"));
				let mut clip = ClipPositions::default();
				let before: Vec<Q> = rig.nodes.iter().map(|n| n.quaternion).collect();
				ik_evaluate(&mut rig, &ik.chains, &state, frame, &ik.fk_joints, bw, original, &mut clip);
				if rig.nodes.iter().zip(&before).any(|(n, q)| n.quaternion != *q) {
					changed_evals += 1;
				}
				evals += 1;
				match locals_differ(&rig, ev.get("locals").unwrap()) {
					None => eval_same += 1,
					Some(d) => differ.push(format!("case {ci} evaluate frame {frame} window {bw}: {d}")),
				}
				for w in ev.get("weights").and_then(Value::as_arr).unwrap() {
					let w = w.as_arr().unwrap();
					let t = w[0].as_str().unwrap();
					weights += 1;
					let fwj = w[1].as_f64();
					let mine = (fix_weight(&state.keys, t, frame, original), fix_held(&state.keys, t, frame), correction_weight(&state.keys, t, frame, if bw > 0.0 { bw } else { 6.0 }));
					let ok = match (mine.0, fwj) {
						(None, None) => true,
						(Some(a), Some(b)) => trace::near(a, b),
						_ => false,
					} && Some(mine.1) == w[2].as_bool()
						&& trace::near(mine.2, w[3].as_f64().unwrap_or(f64::NAN));
					if ok {
						weight_same += 1;
					} else {
						differ.push(format!("case {ci} weights {t} frame {frame}: {mine:?} != {:?}", w));
					}
				}
				let bake = ev.get("bake").unwrap();
				let bf = vnum(bake.get("frame"));
				let only: Option<Vec<String>> = bake.get("only").and_then(Value::as_arr).map(|a| a.iter().map(|x| x.as_str().unwrap().to_string()).collect());
				let bp: Option<BasePositions> = bake.get("basePositions").filter(|v| !v.is_null()).map(|v| v.as_obj().unwrap().iter().map(|(k, x)| (k.clone(), v3(x).unwrap())).collect());
				let bq: Option<BaseQuats> = bake.get("baseQuats").and_then(Value::as_arr).map(|a| {
					a.iter()
						.map(|e| {
							let e = e.as_arr().unwrap();
							(e[0].as_str().unwrap().to_string(), e[1].as_arr().unwrap().iter().map(q4).collect())
						})
						.collect()
				});
				ik_bake_keyframe(&rig, &ik.chains, &mut state, bf, &ik.fk_joints, only.as_deref(), bp.as_ref(), bq.as_ref(), &clip);
				bakes += 1;
				let js = bake.get("baked").and_then(Value::as_arr).unwrap();
				let mine: Vec<(String, TrackKey)> = state.keys.iter().find(|(f, _)| *f == bf).map(|(_, e)| e.clone()).unwrap_or_default();
				let ok = mine.len() == js.len()
					&& mine.iter().zip(js).all(|((t, k), j)| {
						let j = j.as_arr().unwrap();
						j[0].as_str() == Some(t.as_str()) && same_key(k, &j[1])
					});
				if ok {
					bake_same += 1;
				} else {
					differ.push(format!("case {ci} bake frame {bf}: {} keys, the JS {}", mine.len(), js.len()));
				}
			}
			let contact = case.get("contact").unwrap();
			set_locals(&mut rig, contact.get("start").unwrap());
			let changed = apply_body_contact(&mut rig, &ik.chains, vnum(contact.get("floorY")), contact.get("skipFeet").and_then(Value::as_bool).unwrap_or(false));
			contacts += 1;
			match (changed == contact.get("changed").and_then(Value::as_bool).unwrap(), locals_differ(&rig, contact.get("locals").unwrap())) {
				(true, None) => contact_same += 1,
				(c, d) => differ.push(format!("case {ci} contact: changed agrees {c}, {d:?}")),
			}
		}
		// timing: the same calls on the same inputs as the JS run's timing pass (contact measures cached per rig, as
		// the JS's WeakMaps are after the first call)
		let now = std::time::Instant::now;
		let mut t_resolve = [0.0f64; 2];
		let (mut t_eval, mut t_weights, mut t_bake, mut t_contact) = (0.0, 0.0, 0.0, 0.0);
		let mut caches: Vec<ContactCache> = vec![ContactCache::default(); cases.len()];
		for r in 0..10 {
			for (ci, case) in cases.iter().enumerate() {
				let mut rig = rig_of(case.get("rig").unwrap());
				let start = case.get("start").unwrap();
				set_locals(&mut rig, start);
				let t = now();
				let ik = resolve_ik_rig_with(&mut rig, &mut caches[ci], |_, _| Value::Null).unwrap();
				t_resolve[(r > 0) as usize] += t.elapsed().as_secs_f64() * 1e3;
				if r == 0 {
					continue;
				}
				let tracks: Vec<String> = case.get("tracks").and_then(Value::as_arr).unwrap().iter().map(|t| t.as_str().unwrap().to_string()).collect();
				let keys: IkKeys = case.get("spec").and_then(Value::as_arr).unwrap().iter().map(|e| {
					let e = e.as_arr().unwrap();
					(e[0].as_f64().unwrap(), e[1].as_arr().unwrap().iter().map(|t| { let t = t.as_arr().unwrap(); (t[0].as_str().unwrap().to_string(), key_of(&t[1])) }).collect())
				}).collect();
				let original = case.get("fixView").and_then(Value::as_str) == Some("original");
				for ev in case.get("evals").and_then(Value::as_arr).unwrap() {
					set_locals(&mut rig, start);
					let mut state = IkState { keys: keys.clone(), tracked: tracks.clone(), ..IkState::default() };
					let (frame, bw) = (vnum(ev.get("frame")), vnum(ev.get("blendWindow")));
					let mut clip = ClipPositions::default();
					let t = now();
					ik_evaluate(&mut rig, &ik.chains, &state, frame, &ik.fk_joints, bw, original, &mut clip);
					t_eval += t.elapsed().as_secs_f64() * 1e3;
					let t = now();
					for tr in &tracks {
						std::hint::black_box((fix_weight(&state.keys, tr, frame, original), fix_held(&state.keys, tr, frame), correction_weight(&state.keys, tr, frame, if bw > 0.0 { bw } else { 6.0 })));
					}
					t_weights += t.elapsed().as_secs_f64() * 1e3;
					let t = now();
					ik_bake_keyframe(&rig, &ik.chains, &mut state, frame, &ik.fk_joints, None, None, None, &clip);
					t_bake += t.elapsed().as_secs_f64() * 1e3;
				}
				let contact = case.get("contact").unwrap();
				set_locals(&mut rig, contact.get("start").unwrap());
				let t = now();
				apply_body_contact(&mut rig, &ik.chains, vnum(contact.get("floorY")), contact.get("skipFeet").and_then(Value::as_bool).unwrap_or(false));
				t_contact += t.elapsed().as_secs_f64() * 1e3;
			}
		}
		println!("rust times ms {{\"resolveCold\":{:.2},\"resolveWarm\":{:.2},\"evaluate\":{t_eval:.2},\"weights\":{t_weights:.2},\"bake\":{t_bake:.2},\"contact\":{t_contact:.2}}} passes after the first 9", t_resolve[0], t_resolve[1]);
		println!("gen_eval: ikEvaluate {eval_same} of {evals} the same ({changed_evals} move a bone); weights {weight_same} of {weights}; ikBakeKeyframe after evaluate {bake_same} of {bakes}; applyBodyContact {contact_same} of {contacts}");
		for d in differ.iter().take(20) {
			println!("  differ: {d}");
		}
		assert!(differ.is_empty());
	}

	/// A generated rig with any number of skinned meshes and an optional bind snapshot (gen-solve.mjs).
	fn rig_of_meshes(v: &Value) -> Rig {
		let nodes_v = v.get("nodes").and_then(Value::as_arr).unwrap();
		let mut nodes: Vec<RigNode> = nodes_v
			.iter()
			.map(|n| RigNode {
				name: n.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
				kind: match n.get("type").and_then(Value::as_str) {
					Some("Bone") => NodeKind::Bone,
					Some("SkinnedMesh") => NodeKind::SkinnedMesh,
					_ => NodeKind::Group,
				},
				parent: n.get("parent").and_then(Value::as_f64).map(|p| p as usize),
				children: Vec::new(),
				position: v3(n.get("p").unwrap()).unwrap(),
				quaternion: q4(n.get("q").unwrap()).unwrap(),
				scale: v3(n.get("s").unwrap()).unwrap(),
				visible: true,
				mesh: None,
			})
			.collect();
		for i in 0..nodes.len() {
			if let Some(p) = nodes[i].parent {
				nodes[p].children.push(i);
			}
		}
		for m in v.get("meshes").and_then(Value::as_arr).unwrap() {
			let f32s = |k: &str| nums(m.get(k)).into_iter().map(|x| x as f32).collect();
			let m16 = |x: &Value| -> M4 { nums(Some(x)).try_into().unwrap() };
			let node = m.get("node").and_then(Value::as_f64).unwrap() as usize;
			nodes[node].mesh = Some(MeshData {
				position: f32s("position"),
				skin_index: f32s("skinIndex"),
				skin_weight: f32s("skinWeight"),
				index: Vec::new(),
				bind_matrix: Some(m16(m.get("bindMatrix").unwrap())),
				bones: nums(m.get("bones")).into_iter().map(|b| b as usize).collect(),
				bone_inverses: m.get("inverses").and_then(Value::as_arr).unwrap().iter().map(m16).collect(),
			});
		}
		let pose_bind = v.get("poseBind").and_then(Value::as_arr).map(|a| {
			a.iter()
				.map(|e| {
					let e = e.as_arr().unwrap();
					(e[0].as_f64().unwrap() as usize, v3(&e[1]).unwrap(), q4(&e[2]).unwrap())
				})
				.collect()
		});
		let n = nodes.len();
		Rig { model: String::new(), nodes, parent_world: IDENTITY, world: vec![IDENTITY; n], pose_bind }
	}

	/// A JS number written as String(x) ("NaN", "Infinity", "-Infinity" included).
	fn js_num(v: Option<&Value>) -> f64 {
		match v.and_then(Value::as_str) {
			Some("NaN") => f64::NAN,
			Some("Infinity") => f64::INFINITY,
			Some("-Infinity") => f64::NEG_INFINITY,
			Some(s) => s.parse().unwrap(),
			None => vnum(v),
		}
	}
	fn v3s(v: Option<&Value>) -> V3 {
		let a = v.and_then(Value::as_arr).unwrap();
		[js_num(a.first()), js_num(a.get(1)), js_num(a.get(2))]
	}
	fn measures_json(v: Option<&Value>) -> Option<Measures> {
		v.and_then(Value::as_obj).map(|o| o.iter().map(|(k, x)| (k.clone(), x.as_f64().unwrap_or(f64::NAN))).collect())
	}
	fn near3(a: V3, b: V3) -> bool {
		(0..3).all(|k| trace::near(a[k], b[k]))
	}
	fn same_measures(a: &[(String, f64)], b: &Option<Measures>) -> bool {
		b.as_ref().is_some_and(|b| a.len() == b.len() && a.iter().zip(b).all(|((ka, va), (kb, vb))| ka == kb && trace::near(*va, *vb)))
	}

	/// The solver calls on generated rigs against the JS (CC_POSE_IK_SOLVE=<gen-solve.json>, tools/gen-solve.mjs).
	#[test]
	fn gen_solve() {
		let Some(file) = std::env::var_os("CC_POSE_IK_SOLVE") else { return };
		let doc = json::parse(&std::fs::read_to_string(file).unwrap()).unwrap();
		let mut counts: Vec<(String, usize, usize)> = Vec::new();
		let mut differ: Vec<String> = Vec::new();
		let mut tally = |what: &str, ok: bool, why: String, differ: &mut Vec<String>| {
			match counts.iter_mut().find(|(k, _, _)| k == what) {
				Some(c) => {
					c.1 += 1;
					c.2 += ok as usize;
				}
				None => counts.push((what.to_string(), 1, ok as usize)),
			}
			if !ok {
				differ.push(why);
			}
		};
		for (ci, case) in doc.get("cases").and_then(Value::as_arr).unwrap().iter().enumerate() {
			let mut rig = rig_of_meshes(case.get("rig").unwrap());
			set_locals(&mut rig, case.get("start").unwrap());
			let ik = resolve_ik_rig_with(&mut rig, &mut ContactCache::default(), |_, _| Value::Null);
			let js = case.get("resolved").filter(|v| !v.is_null());
			let (ik, js) = match (ik, js) {
				(None, None) => {
					tally("resolveIkRig", true, String::new(), &mut differ);
					continue;
				}
				(Some(ik), Some(js)) => (ik, js),
				(a, b) => {
					tally("resolveIkRig", false, format!("case {ci} resolve: rust {} js {}", a.is_some(), b.is_some()), &mut differ);
					continue;
				}
			};
			let jc = js.get("chains").and_then(Value::as_arr).unwrap();
			let chains_ok = ik.chains.len() == jc.len()
				&& ik.chains.iter().zip(jc).all(|(c, j)| {
					Some(c.track.as_str()) == j.get("id").and_then(Value::as_str)
						&& nums(j.get("bones")).iter().zip(c.bones).all(|(a, b)| *a as usize == b)
						&& nums(j.get("lengths")).iter().zip(c.lengths).all(|(a, b)| trace::near(*a, b))
						&& near3(c.pole_local, v3(j.get("pole").unwrap()).unwrap())
						&& list(j.get("bindPositions"), v3).unwrap().iter().zip(c.bind_positions).all(|(a, b)| near3(*a, b))
				});
			let jf = js.get("fk").and_then(Value::as_arr).unwrap();
			let fk_ok = ik.fk_joints.len() == jf.len()
				&& ik.fk_joints.iter().zip(jf).all(|(f, j)| {
					Some(f.track.as_str()) == j.get("id").and_then(Value::as_str)
						&& j.get("bone").and_then(Value::as_f64) == Some(f.bone as f64)
						&& j.get("child").and_then(Value::as_f64) == f.child.map(|c| c as f64)
						&& near3(f.bind_pos, v3(j.get("bindPos").unwrap()).unwrap())
				});
			let radii_ok = same_measures(&ik.contact_radii, &measures_json(js.get("radii")));
			let heights_ok = same_measures(&ik.contact_heights, &measures_json(js.get("heights")));
			tally("resolveIkRig", chains_ok && fk_ok && radii_ok && heights_ok, format!("case {ci} resolve: chains {chains_ok} fk {fk_ok} radii {radii_ok} heights {heights_ok} ({:?})", case.get("variant")), &mut differ);
			let chain = |id: &str| ik.chains.iter().find(|c| c.track == id).unwrap();
			let joint = |id: &str| ik.fk_joints.iter().find(|c| c.track == id).unwrap();
			for (oi, op) in case.get("ops").and_then(Value::as_arr).unwrap().iter().enumerate() {
				let f = op.get("fn").and_then(Value::as_str).unwrap();
				let id = op.get("id").and_then(Value::as_str).unwrap_or("");
				if let Some(b) = op.get("before") {
					set_locals(&mut rig, b);
				}
				let after_ok = |rig: &Rig, key: &str| op.get(key).map(|l| locals_differ(rig, l)).unwrap_or(None);
				let (ok, why) = match f {
					"bindRest" => {
						let n = rig.nodes.len();
						let mut bad = None;
						for i in 0..n {
							let b = bind_world_position(&mut rig, i);
							let r = rest_world_position(&mut rig, i);
							let jb = v3(&op.get("bind").and_then(Value::as_arr).unwrap()[i]).unwrap();
							let jr = v3(&op.get("rest").and_then(Value::as_arr).unwrap()[i]).unwrap();
							if bad.is_none() && !(near3(b, jb) && near3(r, jr)) {
								bad = Some(format!("node {i} bind {b:?}/{jb:?} rest {r:?}/{jr:?}"));
							}
						}
						let hb = has_bind_pose(&rig) == op.get("hasBind").and_then(Value::as_bool).unwrap();
						(bad.is_none() && hb, format!("{bad:?} hasBind {hb}"))
					}
					"solveIk" => {
						let o = op.get("opts").filter(|v| !v.is_null());
						let mut opts = SolveOpts::default();
						if let Some(o) = o {
							let me = o.get("maxExtension").filter(|v| !v.is_null());
							opts.max_extension = me.map(|v| js_num(Some(v)));
							if let Some(s) = o.get("softening").and_then(Value::as_f64) {
								opts.softening = s;
							}
							opts.exact_hinge = o.get("exactHinge").and_then(Value::as_bool).unwrap_or(false);
						}
						solve_ik(&mut rig, chain(id), v3(op.get("target").unwrap()).unwrap(), opts);
						let d = after_ok(&rig, "after");
						(d.is_none(), format!("{id} {opts:?}: {d:?}"))
					}
					"solveMidJoint" => {
						let ret = solve_mid_joint(&mut rig, chain(id), v3(op.get("target").unwrap()).unwrap());
						let d = after_ok(&rig, "after");
						let r = near3(ret, v3(op.get("ret").unwrap()).unwrap());
						(d.is_none() && r, format!("{id} ret {r}: {d:?}"))
					}
					"solveSwingAngle" | "solveEffectorSwing" => {
						let axis = v3(op.get("axis").unwrap()).unwrap();
						let angle = js_num(op.get("angle"));
						let sq = q4(op.get("startQuat").unwrap()).unwrap();
						let spq = q4(op.get("startParentQuat").unwrap()).unwrap();
						if f == "solveSwingAngle" {
							solve_swing_angle(&mut rig, joint(id), axis, angle, sq, spq);
						} else {
							solve_effector_swing(&mut rig, chain(id), axis, angle, sq, spq);
						}
						let d = after_ok(&rig, "after");
						(d.is_none(), format!("{id} angle {angle}: {d:?}"))
					}
					"solveHipsTranslate" | "solveHipsTranslateToFloor" => {
						let delta = v3(op.get("delta").unwrap()).unwrap();
						let start = v3(op.get("startLocal").unwrap()).unwrap();
						if f == "solveHipsTranslate" {
							solve_hips_translate(&mut rig, joint("hips"), delta, start);
						} else {
							let h = measures_json(op.get("heights"));
							let r = measures_json(op.get("radii"));
							solve_hips_translate_to_floor(&mut rig, joint("hips"), delta, start, vnum(op.get("floorY")), h.as_deref(), r.as_deref());
						}
						let d = after_ok(&rig, "after");
						(d.is_none(), format!("{d:?}"))
					}
					"clamp" => {
						let h = measures_json(op.get("heights"));
						let ret = clamp_ik_target_to_floor(op.get("trackId").and_then(Value::as_str).unwrap(), v3s(op.get("target")), vnum(op.get("floorY")), h.as_deref());
						let js = v3s(op.get("ret"));
						((0..3).all(|k| trace::near(ret[k], js[k]) || (ret[k].is_nan() && js[k].is_nan())), format!("{ret:?} != {js:?}"))
					}
					"plant" => {
						let mut state = IkState::default();
						let max_y = op.get("maxY").and_then(Value::as_f64).unwrap_or(0.35);
						ik_plant_feet(&mut rig, &ik.chains, &mut state, max_y);
						let jp: Vec<(String, V3)> = op.get("plants").and_then(Value::as_arr).unwrap().iter().map(|e| { let e = e.as_arr().unwrap(); (e[0].as_str().unwrap().to_string(), v3(&e[1]).unwrap()) }).collect();
						let plants_ok = state.plants.len() == jp.len() && state.plants.iter().zip(&jp).all(|((a, x), (b, y))| a == b && near3(*x, *y));
						let hips = joint("hips");
						// the hips move between the plant and the solve is solveHipsTranslate (checked on its own): take the
						// hips local position the JS left
						let mid = op.get("mid").and_then(Value::as_arr).unwrap();
						let m = nums(Some(&mid[hips.bone]));
						rig.nodes[hips.bone].position = [m[0], m[1], m[2]];
						update_matrix_world(&mut rig, hips.bone);
						let mid_d = locals_differ(&rig, op.get("mid").unwrap());
						ik_solve_planted_feet(&mut rig, &ik.chains, &state);
						ik_seed_targets(&mut rig, &ik.chains, &mut state);
						let d = after_ok(&rig, "after");
						let jt: Vec<(String, V3)> = op.get("targets").and_then(Value::as_arr).unwrap().iter().map(|e| { let e = e.as_arr().unwrap(); (e[0].as_str().unwrap().to_string(), v3(&e[1]).unwrap()) }).collect();
						let targets_ok = state.targets.len() == jt.len() && state.targets.iter().zip(&jt).all(|((a, x), (b, y))| a == b && near3(*x, *y));
						(plants_ok && mid_d.is_none() && d.is_none() && targets_ok, format!("plants {plants_ok} mid {mid_d:?} after {d:?} targets {targets_ok}"))
					}
					"contact" => {
						let changed = apply_body_contact(&mut rig, &ik.chains, vnum(op.get("floorY")), op.get("skipFeet").and_then(Value::as_bool).unwrap());
						let d = after_ok(&rig, "after");
						let c = Some(changed) == op.get("changed").and_then(Value::as_bool);
						(c && d.is_none(), format!("changed agrees {c}: {d:?}"))
					}
					other => (false, format!("unknown op {other}")),
				};
				tally(f, ok, format!("case {ci} op {oi} {f}: {why}"), &mut differ);
			}
		}
		for (what, n, same) in &counts {
			println!("gen_solve: {what} {same} of {n} the same");
		}
		for d in differ.iter().take(20) {
			println!("  differ: {d}");
		}
		assert!(differ.is_empty());
	}
}
