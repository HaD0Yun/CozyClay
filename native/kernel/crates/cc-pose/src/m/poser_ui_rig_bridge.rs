//! Port of `src/poser/ui/rig-bridge.js` (124 lines at 7ce50923), lane pose-ghosts: Auto Pose's hand-over. It binds a
//! character's rig (the root group in centimetres, scaled 0.01 times the stage stature) to the poser core, which
//! works on the body at its own size in the rig root's local space in metres: stage placement, turn and stature live
//! only in the root's world matrix. It reads the pose back and writes solved bone turns; POSER_KEY_TRACKS are the IK
//! tracks a release keys.
//!
//! Auto Pose's model and core stay JS (PORT-pose.md): the core's `prepare(character)` measures the body
//! (`PoserFacts`, handed in), and its `readPose(skeleton, facts, armature)` reads the bones through
//! `RigBridge::armature`. The bridge holds no rig: each call takes the rig it was made for.
#![allow(clippy::all)]
use crate::trace::{self, TVal};
use crate::types::*;
use cc_view::scene::rig_model::normalize_bone_name;
use cc_view::scene::three_object as t;

/// The IK tracks an Auto Pose write touches, so that a release keys them (the upper chest and the toes have no
/// track: their turns are dropped when keying).
pub const POSER_KEY_TRACKS: [&str; 11] = ["hips", "spine", "chest", "neck", "head", "leftShoulder", "rightShoulder", "leftHand", "rightHand", "leftFoot", "rightFoot"];
/// The joints whose bones the keys store (the signature of "the pose Auto Pose wrote"): all written joints but the
/// chest and toes.
pub const KEYED_JOINTS: [usize; 19] = [0, 1, 2, 4, 6, 10, 11, 12, 13, 16, 17, 18, 19, 22, 23, 24, 26, 27, 28];
/// poser/ui/pose-ops.js HELD_JOINTS (`[joint, parent]`): the joints whose bones no key stores. The table is the
/// core's (it stays JS); its value is copied here, as the bridge reads it.
pub const HELD_JOINTS: [(usize, usize); 3] = [(3, 2), (25, 24), (29, 28)];
/// The models Auto Pose has a rig table for (the shipped Mixamo bodies).
pub const POSER_MODELS: [&str; 2] = ["y-bot-tpose", "x-bot-tpose"];

/// `poserSupports(model)`.
pub fn poser_supports_model(model: &str) -> bool {
	POSER_MODELS.contains(&model)
}

/// What the poser core's `prepare(character)` measured that the bridge reads: metres per armature unit `s`, the
/// frame turn `R` (row-major 3x3), each joint's rest correction `E` (9 per joint), the bone of each joint (-1 for
/// none), which joints are written, the bones between written joints, and the bone names (rig JSON names).
#[derive(Clone, Debug, PartialEq)]
pub struct PoserFacts {
	pub s: f64,
	pub r: [f64; 9],
	pub e: Vec<f64>,
	pub bone_of: Vec<i64>,
	pub written: Vec<bool>,
	pub between: Vec<usize>,
	pub bones: Vec<String>,
}

type M3 = [f64; 9];

/// poser/mat3.js `mul`: a b.
fn mul3(a: &[f64], b: &[f64]) -> M3 {
	let mut out = [0.0; 9];
	for r in 0..3 {
		let (a0, a1, a2) = (a[3 * r], a[3 * r + 1], a[3 * r + 2]);
		out[3 * r] = a0 * b[0] + a1 * b[3] + a2 * b[6];
		out[3 * r + 1] = a0 * b[1] + a1 * b[4] + a2 * b[7];
		out[3 * r + 2] = a0 * b[2] + a1 * b[5] + a2 * b[8];
	}
	out
}
/// poser/mat3.js `mulTB`: a bᵀ.
fn mul_tb(a: &[f64], b: &[f64]) -> M3 {
	let mut out = [0.0; 9];
	for r in 0..3 {
		let (a0, a1, a2) = (a[3 * r], a[3 * r + 1], a[3 * r + 2]);
		for c in 0..3 {
			out[3 * r + c] = a0 * b[3 * c] + a1 * b[3 * c + 1] + a2 * b[3 * c + 2];
		}
	}
	out
}
/// poser/mat3.js `mulVec`: a v.
fn mul_vec(a: &[f64], v: V3) -> V3 {
	let (x, y, z) = (v[0], v[1], v[2]);
	[a[0] * x + a[1] * y + a[2] * z, a[3] * x + a[4] * y + a[5] * z, a[6] * x + a[7] * y + a[8] * z]
}
/// poser/mat3.js `mulTVec`: aᵀ v.
fn mul_tvec(a: &[f64], v: V3) -> V3 {
	let (x, y, z) = (v[0], v[1], v[2]);
	[a[0] * x + a[3] * y + a[6] * z, a[1] * x + a[4] * y + a[7] * z, a[2] * x + a[5] * y + a[8] * z]
}

/// `rowsOf(e)`: the row-major 3x3 of a three.js matrix's upper-left block.
fn rows_of(e: &M4) -> M3 {
	[e[0], e[4], e[8], e[1], e[5], e[9], e[2], e[6], e[10]]
}

/// `Matrix4.extractRotation(m)`: the columns divided by their lengths.
fn extract_rotation(m: &M4) -> M4 {
	let len = |i: usize| cc_doc::math::sqrt(m[i] * m[i] + m[i + 1] * m[i + 1] + m[i + 2] * m[i + 2]);
	let (sx, sy, sz) = (1.0 / len(0), 1.0 / len(4), 1.0 / len(8));
	[m[0] * sx, m[1] * sx, m[2] * sx, 0.0, m[4] * sy, m[5] * sy, m[6] * sy, 0.0, m[8] * sz, m[9] * sz, m[10] * sz, 0.0, 0.0, 0.0, 0.0, 1.0]
}

/// motion/find-bone.js `findBone(root, name)` on a rig: the first bone in traverse order whose normalised name is
/// the normalised name or ends with it.
pub fn find_bone_in(rig: &Rig, name: &str) -> Option<usize> {
	let target = normalize_bone_name(name);
	rig.nodes.iter().position(|n| {
		if n.kind != NodeKind::Bone {
			return false;
		}
		let norm = normalize_bone_name(&n.name);
		norm == target || norm.ends_with(&target)
	})
}

/// `Object3D.updateWorldMatrix(true, false)` of rig node `i`: its ancestors' world matrices and its own recomputed
/// from their locals (the rig root's from `parent_world`).
fn update_world_up(rig: &mut Rig, i: usize) {
	let parent = match rig.nodes[i].parent {
		Some(p) => {
			update_world_up(rig, p);
			rig.world[p]
		}
		None => rig.parent_world,
	};
	let n = &rig.nodes[i];
	rig.world[i] = t::mul(&parent, &t::compose(n.position, n.quaternion, n.scale));
}

/// A bone as written by Auto Pose: its name and three.js parent-relative local quaternion and position.
#[derive(Clone, Debug, PartialEq)]
pub struct WrittenBone {
	pub name: String,
	pub quaternion: Q,
	pub position: V3,
}

/// The bridge (`createRigBridge`'s answer, without the rig: the methods take it).
#[derive(Clone, Debug, PartialEq)]
pub struct RigBridge {
	pub model: String,
	pub facts: PoserFacts,
	/// The stage stature read from the rig root's world scale.
	pub stature: f64,
	/// The bones Auto Pose writes, by rig JSON name: (name, rig node).
	bones: Vec<(String, usize)>,
	/// The inverse of the rig root's world matrix as of the last refresh.
	inv: M4,
}

/// `createRigBridge(rig, model, poser)`: None when the model has no table or the rig lacks a bone Auto Pose writes.
/// Brings the rig's world matrices up to date (`updateMatrixWorld(true)`).
pub fn create_rig_bridge_for(rig: &mut Rig, model: &str, facts: PoserFacts) -> Option<RigBridge> {
	if !poser_supports_model(model) {
		return None;
	}
	super::pose_key_ghosts::update_world(rig);
	let w = rig.world[0];
	let length = |i: usize| cc_doc::math::sqrt(w[i] * w[i] + w[i + 1] * w[i + 1] + w[i + 2] * w[i + 2]);
	let stature = (length(0) + length(4) + length(8)) / 3.0 / 0.01;
	// the bones of the written joints and those between them (a Set: first appearance)
	let mut needed: Vec<String> = Vec::new();
	let named = facts.bone_of.iter().enumerate().filter(|(j, b)| **b >= 0 && facts.written.get(*j).copied().unwrap_or(false)).map(|(_, b)| *b as usize).chain(facts.between.iter().copied());
	for b in named {
		let name = facts.bones.get(b)?.clone();
		if !needed.contains(&name) {
			needed.push(name);
		}
	}
	let mut bones = Vec::new();
	for name in needed {
		let bone = find_bone_in(rig, &name)?;
		bones.push((name, bone));
	}
	let inv = t::invert(&rig.world[0]);
	Some(RigBridge { model: model.to_string(), facts, stature, bones, inv })
}

impl RigBridge {
	fn bone(&self, name: &str) -> Option<usize> {
		self.bones.iter().find(|(n, _)| n == name).map(|(_, b)| *b)
	}
	/// The rig node of a joint's bone (`jointBone(j)`), None for a joint with no bone or one not written.
	pub fn joint_bone(&self, j: usize) -> Option<usize> {
		let b = *self.facts.bone_of.get(j)?;
		if b < 0 {
			return None;
		}
		self.bone(self.facts.bones.get(b as usize)?)
	}
	/// `refresh()`: the rig's world matrices and the root's inverse brought up to date.
	pub fn refresh(&mut self, rig: &mut Rig) {
		super::pose_key_ghosts::update_world(rig);
		self.inv = t::invert(&rig.world[0]);
	}
	/// `armature(name)`: a bone's rotation (row-major) and position in the rig root's space (armature units), as it
	/// stands. The core's readPose reads the pose through this.
	pub fn armature(&self, rig: &Rig, name: &str) -> Option<(M3, V3)> {
		let b = self.bone(name)?;
		let m = t::mul(&self.inv, &rig.world[b]);
		let (v, q, _) = t::decompose(&m);
		Some((rows_of(&t::compose([0.0; 3], q, [1.0; 3])), v))
	}
	/// `toPoser(world)`: a stage world point in the poser frame (metres).
	pub fn to_poser(&self, world: V3) -> V3 {
		let v = t::apply_m4(world, &self.inv);
		let p = mul_vec(&self.facts.r, v);
		[p[0] * self.facts.s, p[1] * self.facts.s, p[2] * self.facts.s]
	}
	/// `toWorld(p)`: a poser frame point on the stage.
	pub fn to_world(&self, rig: &Rig, p: V3) -> V3 {
		let a = mul_tvec(&self.facts.r, p);
		let s = self.facts.s;
		t::apply_m4([a[0] / s, a[1] / s, a[2] / s], &rig.world[0])
	}
	/// `jointWorld(j)`: the world position of a joint's bone head. `getWorldPosition` first brings the bone's and its
	/// ancestors' world matrices up to date from their locals (`updateWorldMatrix(true, false)`), so the read is fresh
	/// even when the locals changed since the last refresh, and those world matrices stay updated for later reads.
	pub fn joint_world(&self, rig: &mut Rig, j: usize) -> Option<V3> {
		let b = self.joint_bone(j)?;
		update_world_up(rig, b);
		let w = rig.world[b];
		Some([w[12], w[13], w[14]])
	}
	/// `jointPoser(j)`.
	pub fn joint_poser(&self, rig: &mut Rig, j: usize) -> Option<V3> {
		self.joint_world(rig, j).map(|w| self.to_poser(w))
	}
	/// `turnAt(j)`: a joint's global rotation relative to its rest, in the poser frame: `R (B E_jᵀ) Rᵀ`.
	pub fn turn_at(&self, rig: &Rig, j: usize) -> Option<M3> {
		let b = *self.facts.bone_of.get(j)?;
		let name = self.facts.bones.get(usize::try_from(b).ok()?)?;
		let (big_b, _) = self.armature(rig, name)?;
		let t1 = mul_tb(&big_b, &self.facts.e[9 * j..9 * j + 9]);
		let t2 = mul3(&self.facts.r, &t1);
		Some(mul_tb(&t2, &self.facts.r))
	}
	/// `axisToPoser(axis)`: a stage world axis (unit) in the poser frame, for turning handles about world axes.
	pub fn axis_to_poser(&self, rig: &Rig, axis: V3) -> V3 {
		let turn = rows_of(&extract_rotation(&rig.world[0]));
		mul_vec(&self.facts.r, mul_tvec(&turn, axis))
	}
	/// `write(list)`: solved bones set as their locals (a name the bridge does not hold is skipped), then refresh.
	pub fn write(&mut self, rig: &mut Rig, list: &[WrittenBone]) {
		for w in list {
			let Some(b) = self.bone(&w.name) else { continue };
			rig.nodes[b].quaternion = w.quaternion;
			rig.nodes[b].position = w.position;
		}
		self.refresh(rig);
	}
	/// `heldLocals()`: the local rotations (row-major) of the bones no key stores, by joint.
	pub fn held_locals(&self, rig: &Rig) -> Vec<(usize, M3)> {
		HELD_JOINTS.iter().filter_map(|(j, _)| self.joint_bone(*j).map(|b| (*j, rows_of(&t::compose([0.0; 3], rig.nodes[b].quaternion, [1.0; 3]))))).collect()
	}
	/// `signature()`: the local quaternions of the keyed bones and the hips position (tells whether the pose changed
	/// elsewhere). None where the JS throws (no hips bone).
	pub fn signature(&self, rig: &Rig) -> Option<Vec<f64>> {
		let mut out = Vec::new();
		for j in KEYED_JOINTS {
			if let Some(b) = self.joint_bone(j) {
				out.extend_from_slice(&rig.nodes[b].quaternion);
			}
		}
		let hips = self.joint_bone(0)?;
		out.extend_from_slice(&rig.nodes[hips].position);
		Some(out)
	}
}

/// `sameSignature(a, b, eps = 1e-5)`: the same pose (quaternion sign and float noise allowed).
pub fn same_signature_of(a: Option<&[f64]>, b: Option<&[f64]>, eps: f64) -> bool {
	let (Some(a), Some(b)) = (a, b) else { return false };
	if a.len() != b.len() {
		return false;
	}
	// `a.length - 3` quaternion numbers, read four at a time (a short signature reads past its end as NaN)
	let quats = a.len() as i64 - 3;
	let at = |v: &[f64], i: i64| if i >= 0 && (i as usize) < v.len() { v[i as usize] } else { f64::NAN };
	let mut i = 0i64;
	while i < quats {
		let d = at(a, i) * at(b, i) + at(a, i + 1) * at(b, i + 1) + at(a, i + 2) * at(b, i + 2) + at(a, i + 3) * at(b, i + 3);
		if 1.0 - d.abs() > eps {
			return false;
		}
		i += 4;
	}
	let mut i = quats.max(0);
	while (i as usize) < a.len() {
		if (a[i as usize] - b[i as usize]).abs() > eps * 100.0 {
			return false;
		}
		i += 1;
	}
	true
}

fn nums(v: &TVal) -> Option<Vec<f64>> {
	match v {
		TVal::Arr(a) => Some(a.iter().map(TVal::num).collect()),
		TVal::Typed(_, d) => Some(d.to_vec()),
		_ => None,
	}
}

/// `sameSignature` (poser/ui/rig-bridge.js) on traced values (`eps` undefined: 1e-5).
pub fn same_signature(a: &TVal, b: &TVal, eps: &TVal) -> TVal {
	let eps = match eps {
		TVal::Undef => 1e-5,
		v => v.num(),
	};
	let (a, b) = (if a.truthy() { nums(a) } else { None }, if b.truthy() { nums(b) } else { None });
	TVal::Bool(same_signature_of(a.as_deref(), b.as_deref(), eps))
}

/// `poserSupports` (poser/ui/rig-bridge.js).
pub fn poser_supports(model: &TVal) -> TVal {
	TVal::Bool(poser_supports_model(model.str()))
}

/// `createRigBridge` (poser/ui/rig-bridge.js) takes a live rig and the core's poser; the port is
/// `create_rig_bridge_for` with the core's facts.
pub fn create_rig_bridge(_rig: &TVal, _model: &TVal, _poser: &TVal) -> TVal {
	TVal::Null
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[];

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::{self, Value};

	/// The Studio's rig as the JS fixture builds it (rig-model.js buildRigModel without the skin): a Group with the
	/// rig JSON's bones in traverse order, under a stage group.
	fn rig_of_model(model: &str, p: V3, q: Q, stature: f64, stage: V3) -> Rig {
		let data = cc_view::scene::rig_model::build_rig_model(model).unwrap();
		let mut nodes = vec![RigNode { name: String::new(), kind: NodeKind::Group, parent: None, children: vec![], position: p, quaternion: q, scale: [0.01 * stature; 3], visible: true, mesh: None }];
		let mut index = vec![0usize; data.bone_names.len()];
		for &b in &data.order {
			let parent = if data.data.parent[b] < 0 { 0 } else { index[data.data.parent[b] as usize] };
			let i = nodes.len();
			index[b] = i;
			nodes.push(RigNode { name: data.bone_names[b].clone(), kind: NodeKind::Bone, parent: Some(parent), children: vec![], position: data.position[b], quaternion: data.quaternion[b], scale: [1.0; 3], visible: true, mesh: None });
			nodes[parent].children.push(i);
		}
		let mut parent_world = IDENTITY;
		parent_world[12] = stage[0];
		parent_world[13] = stage[1];
		parent_world[14] = stage[2];
		let n = nodes.len();
		Rig { model: model.into(), nodes, parent_world, world: vec![IDENTITY; n], pose_bind: None }
	}

	fn f64s(v: &Value) -> Vec<f64> {
		v.as_arr().unwrap_or(&[]).iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()
	}

	fn close(a: &[f64], b: &[f64]) -> bool {
		a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 1e-9 * 1f64.max(x.abs()).max(y.abs()))
	}

	#[test]
	fn supports_and_signatures_without_a_fixture() {
		assert!(poser_supports_model("x-bot-tpose") && poser_supports_model("y-bot-tpose") && !poser_supports_model("proxy-figure"));
		let a = [0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 3.0];
		let neg = [0.0, 0.0, 0.0, -1.0, 1.0, 2.0, 3.0];
		assert!(same_signature_of(Some(&a), Some(&neg), 1e-5));
		assert!(!same_signature_of(Some(&a), Some(&[0.0, 0.0, 0.0, 1.0, 1.0, 2.0, 3.01]), 1e-5));
		assert!(!same_signature_of(None, Some(&a), 1e-5));
		assert!(!same_signature_of(Some(&a), Some(&a[..6]), 1e-5));
	}

	/// The poser's own test cases (test/poser/poser-cases.mjs) solved with the rest-pose stand-in network and run
	/// through the JS bridge in Node (notes folder: rig-bridge/make-fixture.mjs), compared with this port:
	/// CC_POSE_RIG_BRIDGE=<fixture.json> cargo test --release -j 2 -p cc-pose --lib rig_bridge_fixture -- --nocapture
	#[test]
	fn rig_bridge_fixture() {
		let Some(path) = std::env::var_os("CC_POSE_RIG_BRIDGE") else {
			eprintln!("CC_POSE_RIG_BRIDGE is not set: no fixture to check");
			return;
		};
		let doc = json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
		let facts_of = |model: &str| {
			let m = doc.path(&["models", model]).unwrap();
			let r = f64s(m.get("R").unwrap());
			PoserFacts {
				s: m.get("s").and_then(Value::as_f64).unwrap(),
				r: r.try_into().unwrap(),
				e: f64s(m.get("E").unwrap()),
				bone_of: f64s(m.get("boneOf").unwrap()).into_iter().map(|x| x as i64).collect(),
				written: m.get("written").unwrap().as_arr().unwrap().iter().map(|x| x.as_bool().unwrap()).collect(),
				between: f64s(m.get("between").unwrap()).into_iter().map(|x| x as usize).collect(),
				bones: m.get("bones").unwrap().as_arr().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect(),
			}
		};
		let places: Vec<(V3, Q, f64, V3)> = doc
			.get("places")
			.and_then(Value::as_arr)
			.unwrap()
			.iter()
			.map(|p| {
				let (a, q, s) = (f64s(p.get("p").unwrap()), f64s(p.get("q").unwrap()), f64s(p.get("stage").unwrap()));
				([a[0], a[1], a[2]], [q[0], q[1], q[2], q[3]], p.get("stature").and_then(Value::as_f64).unwrap(), [s[0], s[1], s[2]])
			})
			.collect();
		let (mut checks, mut same) = (0usize, 0usize);
		let mut differ: Vec<String> = Vec::new();
		let mut check = |what: String, ok: bool| {
			checks += 1;
			if ok {
				same += 1;
			} else if differ.len() < 20 {
				differ.push(what);
			}
		};
		let started = std::time::Instant::now();
		let mut bridge_time = std::time::Duration::ZERO;
		let runs = doc.get("runs").and_then(Value::as_arr).unwrap();
		for run in runs {
			let model = run.get("model").and_then(Value::as_str).unwrap();
			let place = &places[run.get("place").and_then(Value::as_f64).unwrap() as usize];
			let label = format!("{model} {} {}", run.get("place").and_then(Value::as_f64).unwrap(), run.get("case").and_then(Value::as_str).unwrap());
			let mut rig = rig_of_model(model, place.0, place.1, place.2, place.3);
			let t0 = std::time::Instant::now();
			let mut bridge = create_rig_bridge_for(&mut rig, model, facts_of(model)).expect("bridge");
			let list: Vec<WrittenBone> = run
				.get("write")
				.and_then(Value::as_arr)
				.unwrap()
				.iter()
				.map(|w| {
					let q = f64s(w.get("quaternion").unwrap());
					let p = f64s(w.get("position").unwrap());
					WrittenBone { name: w.get("name").and_then(Value::as_str).unwrap().into(), quaternion: [q[0], q[1], q[2], q[3]], position: [p[0], p[1], p[2]] }
				})
				.collect();
			let before = bridge.signature(&rig).unwrap();
			bridge.write(&mut rig, &list);
			let sig = bridge.signature(&rig).unwrap();
			let n_joints = bridge.facts.bone_of.len();
			let joint_world: Vec<Option<V3>> = (0..n_joints).map(|j| bridge.joint_world(&mut rig, j)).collect();
			let joint_poser: Vec<Option<V3>> = (0..n_joints).map(|j| bridge.joint_poser(&mut rig, j)).collect();
			let turn_at: Vec<Option<M3>> = (0..n_joints).map(|j| bridge.turn_at(&rig, j)).collect();
			let points = [[0.0, 1.0, 0.0], [0.3, 1.2, 0.4], [-1.0, 0.2, 2.0]];
			let to_poser: Vec<V3> = points.iter().map(|p| bridge.to_poser(*p)).collect();
			let to_world: Vec<V3> = points.iter().map(|p| bridge.to_world(&rig, *p)).collect();
			let axes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.6, 0.8, 0.0]];
			let axis_to_poser: Vec<V3> = axes.iter().map(|a| bridge.axis_to_poser(&rig, cc_view::handles::three::normalize(*a))).collect();
			let held = bridge.held_locals(&rig);
			bridge_time += t0.elapsed();
			check(format!("{label}: stature"), close(&[bridge.stature], &[run.get("stature").and_then(Value::as_f64).unwrap()]));
			check(format!("{label}: signature before"), close(&before, &f64s(run.get("signatureBefore").unwrap())));
			check(format!("{label}: signature"), close(&sig, &f64s(run.get("signature").unwrap())));
			let opt = |key: &str, got: Vec<Option<Vec<f64>>>, check: &mut dyn FnMut(String, bool)| {
				for (j, (want, got)) in run.get(key).and_then(Value::as_arr).unwrap().iter().zip(got).enumerate() {
					let ok = match (want, got) {
						(Value::Null, None) => true,
						(w, Some(g)) if !w.is_null() => close(&g, &f64s(w)),
						_ => false,
					};
					check(format!("{label}: {key}[{j}]"), ok);
				}
			};
			opt("jointWorld", joint_world.into_iter().map(|v| v.map(|a| a.to_vec())).collect(), &mut check);
			opt("jointPoser", joint_poser.into_iter().map(|v| v.map(|a| a.to_vec())).collect(), &mut check);
			opt("turnAt", turn_at.into_iter().map(|v| v.map(|a| a.to_vec())).collect(), &mut check);
			opt("toPoser", to_poser.into_iter().map(|a| Some(a.to_vec())).collect(), &mut check);
			opt("toWorld", to_world.into_iter().map(|a| Some(a.to_vec())).collect(), &mut check);
			opt("axisToPoser", axis_to_poser.into_iter().map(|a| Some(a.to_vec())).collect(), &mut check);
			// locals changed without a refresh: turnAt reads the world matrices as they stand, jointWorld updates the chain
			if let Some(stale) = run.get("stale") {
				for w in stale.get("set").and_then(Value::as_arr).unwrap() {
					let name = w.get("name").and_then(Value::as_str).unwrap();
					let b = rig.nodes.iter().position(|n| n.kind == NodeKind::Bone && n.name == name).expect("stale bone");
					let q = f64s(w.get("quaternion").unwrap());
					let p = f64s(w.get("position").unwrap());
					rig.nodes[b].quaternion = [q[0], q[1], q[2], q[3]];
					rig.nodes[b].position = [p[0], p[1], p[2]];
				}
				let label = format!("{label} stale");
				let turns = |rig: &Rig| (0..n_joints).map(|j| bridge.turn_at(rig, j).map(|a| a.to_vec())).collect::<Vec<_>>();
				let before = turns(&rig);
				let world: Vec<Option<Vec<f64>>> = (0..n_joints).map(|j| bridge.joint_world(&mut rig, j).map(|a| a.to_vec())).collect();
				let after = turns(&rig);
				let to_poser: Vec<Option<Vec<f64>>> = points.iter().map(|p| Some(bridge.to_poser(*p).to_vec())).collect();
				let mut sub = |key: &str, got: Vec<Option<Vec<f64>>>| {
					for (j, (want, got)) in stale.get(key).and_then(Value::as_arr).unwrap().iter().zip(got).enumerate() {
						let ok = match (want, got) {
							(Value::Null, None) => true,
							(w, Some(g)) if !w.is_null() => close(&g, &f64s(w)),
							_ => false,
						};
						check(format!("{label}: {key}[{j}]"), ok);
					}
				};
				sub("turnBefore", before);
				sub("jointWorld", world);
				sub("turnAfter", after);
				sub("toPoser", to_poser);
				check(format!("{label}: signature"), close(&bridge.signature(&rig).unwrap(), &f64s(stale.get("signature").unwrap())));
			}
			let want_held = run.get("heldLocals").and_then(Value::as_arr).unwrap();
			check(format!("{label}: heldLocals count"), want_held.len() == held.len());
			for (w, (j, m)) in want_held.iter().zip(&held) {
				let w = w.as_arr().unwrap();
				check(format!("{label}: heldLocals {j}"), w[0].as_f64() == Some(*j as f64) && close(m, &f64s(&w[1])));
			}
		}
		for row in doc.get("sameSignature").and_then(Value::as_arr).unwrap() {
			let row = row.as_arr().unwrap();
			let a = (!row[0].is_null()).then(|| f64s(&row[0]));
			let b = (!row[1].is_null()).then(|| f64s(&row[1]));
			check(format!("sameSignature {:?}", row[2]), Some(same_signature_of(a.as_deref(), b.as_deref(), 1e-5)) == row[2].as_bool());
		}
		for (m, want) in doc.get("poserSupports").and_then(Value::as_obj).unwrap() {
			check(format!("poserSupports {m}"), Some(poser_supports_model(m)) == want.as_bool());
		}
		let keys: Vec<&str> = doc.get("POSER_KEY_TRACKS").and_then(Value::as_arr).unwrap().iter().filter_map(Value::as_str).collect();
		check("POSER_KEY_TRACKS".into(), keys == POSER_KEY_TRACKS);
		println!("rig bridge: {} runs, {} of {} checks the same (bridge {:?}, all {:?})", runs.len(), same, checks, bridge_time, started.elapsed());
		for d in &differ {
			println!("  differ: {d}");
		}
		assert_eq!(same, checks);
	}
}
