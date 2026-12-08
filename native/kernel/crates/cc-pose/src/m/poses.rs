//! Port of `src/poses.js` (315 lines at 7ce50923), lane pose-rig: the pose data and the pose logic of the pose studio,
//! on a three.js tree read structurally (bones, names, local turns, the bind poseBind).
//!
//! cc-view's `scene/rig_model.rs` ports the bone side of poses.js for the playback's own `RigModel` (the bones of a rig
//! JSON only, its bind fixed by the file). Here the same functions run on cc-pose's `Rig` (types.rs: any three.js tree,
//! a rig character's root group with its bones and skinned meshes, the bind in `pose_bind`), which is what the pose
//! editing holds. What is shared is taken from cc-view, not written twice: `normalize_bone_name`, `POSE_BONES` (id and
//! bone) and three.js's Euler to quaternion (`three_object::q_from_euler`, the same products as poses.js qFromEuler).
//! poses.js's own quaternion product (`q_multiply`, its term order) is written here; cc-view's is private.
//!
//! `Traced` reads the three.js nodes of a JS value (a trace) as a `Rig` with each node's trace id and writes the changes
//! back into the value; the motion/fingers.js port uses it too.
//!
//! Rules 1 and 2: POSE_BONES names the Mixamo bones (`mixamorigHips`, ...) of the rigs the Studio ships; it is
//! per-rig data the JS has, ported as it is.
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;
use cc_doc::json::Value;
use cc_doc::math;
use cc_view::scene::three_object as t;
use std::collections::HashMap;
use std::sync::Arc;

pub use cc_view::scene::rig_model::POSE_BONES;

/// POSE_BONES labels (id, label), in POSE_BONES order: what the pose panel shows.
pub const POSE_BONE_LABELS: [(&str, &str); 20] = [
	("hips", "Hips"),
	("spine", "Spine"),
	("chest", "Chest"),
	("upperChest", "Upper Chest"),
	("neck", "Neck"),
	("head", "Head"),
	("lShoulder", "L Shoulder"),
	("rShoulder", "R Shoulder"),
	("lArm", "L Upper Arm"),
	("rArm", "R Upper Arm"),
	("lForeArm", "L Forearm"),
	("rForeArm", "R Forearm"),
	("lHand", "L Hand"),
	("rHand", "R Hand"),
	("lUpLeg", "L Thigh"),
	("rUpLeg", "R Thigh"),
	("lLeg", "L Shin"),
	("rLeg", "R Shin"),
	("lFoot", "L Foot"),
	("rFoot", "R Foot"),
];

/// DEFAULT_POSE: the shape a character spawns in and "Reset pose" returns to (id, label, prompt, bones), as the JS
/// writes it.
pub fn default_pose() -> Value {
	cc_doc::json::parse(r#"{"id":"default","label":"Default","prompt":"standing relaxed with arms hanging naturally at their sides","bones":{"lArm":[1.5632,0.1164,-0.2889],"rArm":[1.5632,-0.1164,0.2889],"lForeArm":[-0.0076,0.0003,-0.0874],"rForeArm":[-0.0076,-0.0003,0.0874]}}"#).unwrap()
}

/// A pose's joints that carry an array: (POSE_BONES id, the array's numbers). `applyPose` uses an entry of at least
/// three.
pub type PoseBones = Vec<(String, Vec<f64>)>;

fn to_number(v: &TVal) -> f64 {
	match v {
		TVal::Num(n) => *n,
		TVal::Null => 0.0,
		TVal::Bool(b) => f64::from(u8::from(*b)),
		TVal::Str(s) => s.trim().parse().unwrap_or(if s.trim().is_empty() { 0.0 } else { f64::NAN }),
		_ => f64::NAN,
	}
}

/// A pose object (JS value) as `PoseBones`.
pub fn pose_bones_of(pose: &TVal) -> PoseBones {
	match pose {
		TVal::Obj(f) => f.iter().filter_map(|(k, v)| if let TVal::Arr(a) = v { Some((k.clone(), a.iter().map(to_number).collect())) } else { None }).collect(),
		_ => Vec::new(),
	}
}

/// A pose object (JSON) as `PoseBones`.
pub fn pose_bones_of_json(pose: &Value) -> PoseBones {
	match pose {
		Value::Obj(f) => f.iter().filter_map(|(k, v)| v.as_arr().map(|a| (k.clone(), a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()))).collect(),
		_ => Vec::new(),
	}
}

// ---------------------------------------------------------------------------------------------------------------
// the tree

/// Each node's local matrix and world matrix as three.js updateMatrixWorld(true) leaves them below node `i`: a node
/// with a parent is parent world x compose(position, quaternion, scale); a node without one keeps its world (the
/// root's parent, the stage, is not in the rig, and nothing here moves it).
pub fn update_world(rig: &mut Rig, i: usize) {
	if let Some(p) = rig.nodes[i].parent {
		let n = &rig.nodes[i];
		let local = t::compose(n.position, n.quaternion, n.scale);
		rig.world[i] = t::mul(&rig.world[p], &local);
	}
	for c in rig.nodes[i].children.clone() {
		update_world(rig, c);
	}
}

/// updateMatrixWorld(true) on every root of the rig.
pub fn update_all(rig: &mut Rig) {
	for i in 0..rig.nodes.len() {
		if rig.nodes[i].parent.is_none() {
			update_world(rig, i);
		}
	}
}

/// The nodes in traverse order (depth first, children in order) from node `i`.
pub fn traverse(rig: &Rig, i: usize) -> Vec<usize> {
	let mut out = Vec::new();
	let mut stack = vec![i];
	while let Some(j) = stack.pop() {
		out.push(j);
		for &c in rig.nodes[j].children.iter().rev() {
			stack.push(c);
		}
	}
	out
}

/// The root a rig's functions start from: node 0.
const ROOT: usize = 0;

fn is_bone(rig: &Rig, i: usize) -> bool {
	rig.nodes[i].kind == NodeKind::Bone
}

/// poses.js boneMatches: the normalised names are equal or one ends with the other.
pub fn bone_matches(bone_name: &str, entry_bone: &str) -> bool {
	let norm = normalize(bone_name);
	let target = normalize(entry_bone);
	norm == target || norm.ends_with(&target) || target.ends_with(&norm)
}

fn normalize(name: &str) -> String {
	cc_view::scene::rig_model::normalize_bone_name(name)
}

// ---------------------------------------------------------------------------------------------------------------
// quaternions (poses.js's own, plain math)

fn q_from_euler(x: f64, y: f64, z: f64) -> Q {
	t::q_from_euler([x, y, z], t::Order::Xyz)
}

/// poses.js qMultiply (its own term order).
pub fn q_multiply(a: Q, b: Q) -> Q {
	let (ax, ay, az, aw) = (a[0], a[1], a[2], a[3]);
	let (bx, by, bz, bw) = (b[0], b[1], b[2], b[3]);
	[aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz]
}

fn q_inverse(q: Q) -> Q {
	[-q[0], -q[1], -q[2], q[3]]
}

fn asin(x: f64) -> f64 {
	math::atan2(x, math::sqrt((1.0 - x) * (1.0 + x)))
}

/// poses.js qToEuler (XYZ).
fn q_to_euler(q: Q) -> [f64; 3] {
	let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
	let m11 = 1.0 - 2.0 * (y * y + z * z);
	let m12 = 2.0 * (x * y - w * z);
	let m13 = 2.0 * (x * z + w * y);
	let m22 = 1.0 - 2.0 * (x * x + z * z);
	let m23 = 2.0 * (y * z - w * x);
	let m32 = 2.0 * (y * z + w * x);
	let m33 = 1.0 - 2.0 * (x * x + y * y);
	let ry = asin(m13.clamp(-1.0, 1.0));
	if m13.abs() < 0.9999999 {
		return [math::atan2(-m23, m33), ry, math::atan2(-m12, m11)];
	}
	[math::atan2(m32, m22), ry, 0.0]
}

// ---------------------------------------------------------------------------------------------------------------
// the bind

fn snapshot(rig: &Rig) -> Vec<(usize, V3, Q)> {
	traverse(rig, ROOT).into_iter().filter(|&i| is_bone(rig, i)).map(|i| (i, rig.nodes[i].position, rig.nodes[i].quaternion)).collect()
}

/// `primeBindPose(root)`: stamps the true bind pose (every bone's local position and turn, in traverse order) while
/// the rig is untouched; a rig already stamped is left as it is.
pub fn prime_bind_pose_rig(rig: &mut Rig) {
	if rig.nodes.is_empty() || rig.pose_bind.is_some() {
		return;
	}
	rig.pose_bind = Some(snapshot(rig));
}

/// bindOf: the primed bind, or (a rig never primed) the rig as it is now. The JS keeps that second snapshot in a
/// per-root WeakMap that is not poseBind; here it is stamped into `pose_bind` (listed under Changed: Rig has no other
/// place for it; a primed rig, every traced call, is not affected).
fn bind_of(rig: &mut Rig) -> &Vec<(usize, V3, Q)> {
	if rig.pose_bind.is_none() {
		rig.pose_bind = Some(snapshot(rig));
	}
	rig.pose_bind.as_ref().unwrap()
}

fn bind_get(bind: &[(usize, V3, Q)], bone: usize) -> Option<(V3, Q)> {
	bind.iter().find(|(i, _, _)| *i == bone).map(|(_, p, q)| (*p, *q))
}

fn is_descendant_of(rig: &Rig, bone: usize, rotated: &[usize]) -> bool {
	let mut p = rig.nodes[bone].parent;
	while let Some(i) = p {
		if rotated.contains(&i) {
			return true;
		}
		p = rig.nodes[i].parent;
	}
	false
}

/// `applyPose(root, pose)`: every bone whose normalised name matches a POSE_BONES entry gets the pose's Euler triple
/// composed onto its bind turn (the first of a nested chain only); answers (applied, total). `None` is a missing pose.
pub fn apply_pose_rig(rig: &mut Rig, pose: Option<&PoseBones>) -> (usize, usize) {
	let total = POSE_BONES.len();
	let mut applied = 0;
	let Some(pose) = pose else { return (applied, total) };
	if rig.nodes.is_empty() {
		return (applied, total);
	}
	let binds = bind_of(rig).clone();
	let mut matches: Vec<Vec<usize>> = vec![Vec::new(); POSE_BONES.len()];
	let targets: Vec<String> = POSE_BONES.iter().map(|(_, bone)| normalize(bone)).collect();
	for i in traverse(rig, ROOT) {
		if !is_bone(rig, i) {
			continue;
		}
		let norm = normalize(&rig.nodes[i].name);
		for (k, target) in targets.iter().enumerate() {
			if norm == *target || norm.ends_with(target.as_str()) || target.ends_with(norm.as_str()) {
				matches[k].push(i);
			}
		}
	}
	for (k, (id, _)) in POSE_BONES.iter().enumerate() {
		let list = &matches[k];
		let Some((_, value)) = pose.iter().find(|(p, _)| p == id) else { continue };
		if list.is_empty() || value.len() < 3 {
			continue;
		}
		let delta = q_from_euler(value[0], value[1], value[2]);
		let mut rotated: Vec<usize> = Vec::new();
		for &bone in list {
			if !rotated.is_empty() && is_descendant_of(rig, bone, &rotated) {
				continue;
			}
			rotated.push(bone);
			let bind = bind_get(&binds, bone).or_else(|| bind_get(&binds, list[0])).map(|(_, q)| q).unwrap_or([0.0, 0.0, 0.0, 1.0]);
			rig.nodes[bone].quaternion = q_multiply(delta, bind);
		}
		applied += 1;
	}
	update_world(rig, ROOT);
	(applied, total)
}

/// `capturePose(root)`: the current turn of every POSE_BONES joint as the delta from its bind, (id, [x, y, z]) in
/// POSE_BONES order.
pub fn capture_pose_rig(rig: &mut Rig) -> Vec<(String, [f64; 3])> {
	let mut pose = Vec::new();
	if rig.nodes.is_empty() {
		return pose;
	}
	let binds = bind_of(rig).clone();
	let mut captured: Vec<(usize, usize)> = Vec::new();
	for i in traverse(rig, ROOT) {
		if !is_bone(rig, i) {
			continue;
		}
		for (k, (_, bone)) in POSE_BONES.iter().enumerate() {
			if !captured.iter().any(|(e, _)| *e == k) && bone_matches(&rig.nodes[i].name, bone) {
				captured.push((k, i));
				break;
			}
		}
	}
	for (k, (id, _)) in POSE_BONES.iter().enumerate() {
		if let Some((_, bone)) = captured.iter().find(|(e, _)| *e == k) {
			let q = rig.nodes[*bone].quaternion;
			let delta = match bind_get(&binds, *bone) {
				Some((_, b)) => q_multiply(q, q_inverse(b)),
				None => q,
			};
			pose.push((id.to_string(), q_to_euler(delta)));
		}
	}
	pose
}

fn hips_bone_of(rig: &Rig) -> Option<usize> {
	let entry = POSE_BONES.iter().find(|(id, _)| *id == "hips").unwrap().1;
	traverse(rig, ROOT).into_iter().find(|&i| is_bone(rig, i) && bone_matches(&rig.nodes[i].name, entry))
}

/// `captureHipsOffset(root)`: how far the hips have moved off their bind height, in the rig's own units.
pub fn capture_hips_offset_rig(rig: &mut Rig) -> f64 {
	if rig.nodes.is_empty() {
		return 0.0;
	}
	let Some(bone) = hips_bone_of(rig) else { return 0.0 };
	let Some((p, _)) = bind_get(bind_of(rig), bone) else { return 0.0 };
	rig.nodes[bone].position[1] - p[1]
}

/// `restoreBindPositions(root)`: every bone's local translation back to its bind value; turns are left alone.
pub fn restore_bind_positions_rig(rig: &mut Rig) {
	if rig.nodes.is_empty() {
		return;
	}
	let binds = bind_of(rig).clone();
	for i in traverse(rig, ROOT) {
		if !is_bone(rig, i) {
			continue;
		}
		if let Some((p, _)) = bind_get(&binds, i) {
			rig.nodes[i].position = p;
		}
	}
	update_world(rig, ROOT);
}

/// `applyHipsOffset(root, rootY)`: seats the hips `root_y` above (negative: below) their bind height; a number that is
/// not finite counts as 0. Always writes.
pub fn apply_hips_offset_rig(rig: &mut Rig, root_y: f64) {
	if rig.nodes.is_empty() {
		return;
	}
	let Some(bone) = hips_bone_of(rig) else { return };
	let Some((p, _)) = bind_get(bind_of(rig), bone) else { return };
	rig.nodes[bone].position[1] = p[1] + if root_y.is_finite() { root_y } else { 0.0 };
	update_world(rig, bone);
}

// ---------------------------------------------------------------------------------------------------------------
// three.js nodes of a JS value as a rig

/// The three.js nodes found in JS values, as a `Rig` (nodes in traverse order from each root, roots in the order met)
/// with each node's trace id, and the bind read from the first root's userData.poseBind. `write_back` puts the rig's
/// positions, turns and world matrices (and a stamped bind) back into a value.
pub struct Traced {
	pub rig: Rig,
	pub ids: Vec<i64>,
	/// The node as met (the copy with the most children), by rig index.
	pub originals: Vec<Arc<trace::Node>>,
	bind_was: bool,
}

impl Traced {
	pub fn of(values: &[&TVal]) -> Traced {
		let mut found: HashMap<i64, Arc<trace::Node>> = HashMap::new();
		let mut order: Vec<i64> = Vec::new();
		fn walk(v: &TVal, found: &mut HashMap<i64, Arc<trace::Node>>, order: &mut Vec<i64>) {
			match v {
				TVal::Node(n) => {
					let better = match found.get(&n.id) {
						None => {
							order.push(n.id);
							true
						}
						Some(m) => n.children.len() > m.children.len(),
					};
					if better {
						found.insert(n.id, n.clone());
					} else {
						return;
					}
					for c in &n.children {
						walk(c, found, order);
					}
					walk(&n.user_data, found, order);
				}
				TVal::Arr(a) | TVal::Set(a) => a.iter().for_each(|x| walk(x, found, order)),
				TVal::Obj(f) | TVal::Inst(_, f) => f.iter().for_each(|(_, x)| walk(x, found, order)),
				TVal::Map(e) => e.iter().for_each(|(k, x)| {
					walk(k, found, order);
					walk(x, found, order);
				}),
				_ => {}
			}
		}
		for v in values {
			walk(v, &mut found, &mut order);
		}
		// parents: a node listed among another's children
		let mut parent_of: HashMap<i64, i64> = HashMap::new();
		for id in &order {
			for c in &found[id].children {
				if let TVal::Node(c) = c {
					parent_of.insert(c.id, *id);
				}
			}
		}
		let mut rig = Rig { model: String::new(), nodes: Vec::new(), parent_world: IDENTITY, world: Vec::new(), pose_bind: None };
		let mut ids = Vec::new();
		let mut originals = Vec::new();
		fn add(id: i64, parent: Option<usize>, found: &HashMap<i64, Arc<trace::Node>>, rig: &mut Rig, ids: &mut Vec<i64>, originals: &mut Vec<Arc<trace::Node>>) {
			if ids.contains(&id) {
				return;
			}
			let n = found[&id].clone();
			let kind = match n.kind.as_str() {
				_ if n.bone => NodeKind::Bone,
				"Bone" => NodeKind::Bone,
				"Group" | "Object3D" => NodeKind::Group,
				"Mesh" => NodeKind::Mesh,
				"SkinnedMesh" => NodeKind::SkinnedMesh,
				_ => NodeKind::Other,
			};
			let i = rig.nodes.len();
			rig.nodes.push(RigNode { name: n.name.clone(), kind, parent, children: Vec::new(), position: n.position, quaternion: n.quaternion, scale: n.scale, visible: n.visible, mesh: None });
			rig.world.push(n.world);
			ids.push(id);
			originals.push(n.clone());
			if let Some(p) = parent {
				rig.nodes[p].children.push(i);
			}
			for c in &n.children {
				if let TVal::Node(c) = c {
					add(c.id, Some(i), found, rig, ids, originals);
				}
			}
		}
		for id in &order {
			if !parent_of.contains_key(id) {
				add(*id, None, &found, &mut rig, &mut ids, &mut originals);
			}
		}
		// a node whose parent was never met as a node with children (a cycle back to a placeholder): its own root
		for id in &order {
			add(*id, None, &found, &mut rig, &mut ids, &mut originals);
		}
		// a node whose parent is not in the value (a joint record's bone, a finger's bones) still moves under that
		// parent in three.js: the parent is held as a node of its own, at its world (the node's recorded world times the
		// inverse of its recorded local), which nothing here changes
		for i in 0..rig.nodes.len() {
			if rig.nodes[i].parent.is_some() {
				continue;
			}
			let n = &rig.nodes[i];
			let parent_world = t::mul(&rig.world[i], &t::invert(&t::compose(n.position, n.quaternion, n.scale)));
			if !parent_world.iter().all(|x| x.is_finite()) {
				continue;
			}
			let k = rig.nodes.len();
			rig.nodes.push(RigNode { name: String::new(), kind: NodeKind::Group, parent: None, children: vec![i], position: [0.0; 3], quaternion: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3], visible: true, mesh: None });
			rig.world.push(parent_world);
			rig.nodes[i].parent = Some(k);
			// an id no value carries: the rewrite never writes it
			ids.push(i64::MIN + k as i64);
			originals.push(Arc::new(trace::Node { id: i64::MIN + k as i64, children: Vec::new(), user_data: TVal::Undef, ..(*originals[i]).clone() }));
		}
		let mut traced = Traced { rig, ids, originals, bind_was: false };
		if let Some(root) = traced.originals.first() {
			if let TVal::Map(entries) = root.user_data.get("poseBind") {
				let bind = entries
					.iter()
					.filter_map(|(k, x)| {
						let TVal::Node(b) = k else { return None };
						let i = traced.ids.iter().position(|id| *id == b.id)?;
						let p = x.get("position");
						Some((i, [p.get("x").num(), p.get("y").num(), p.get("z").num()], [x.get("x").num(), x.get("y").num(), x.get("z").num(), x.get("w").num()]))
					})
					.collect();
				traced.rig.pose_bind = Some(bind);
				traced.bind_was = true;
			}
		}
		traced
	}

	/// The rig index of a node of the value.
	pub fn index_of(&self, v: &TVal) -> Option<usize> {
		match v {
			TVal::Node(n) => self.ids.iter().position(|id| *id == n.id),
			_ => None,
		}
	}

	/// Node `i` of the rig as a JS value, as the rig now has it.
	pub fn node(&self, i: usize) -> TVal {
		self.rewrite(&TVal::Node(self.originals[i].clone()))
	}

	fn bind_tval(&self) -> TVal {
		let bind = self.rig.pose_bind.as_ref().map(|b| b.as_slice()).unwrap_or(&[]);
		TVal::Map(
			bind.iter()
				.map(|(i, p, q)| {
					let pos = TVal::Obj(vec![("x".into(), TVal::Num(p[0])), ("y".into(), TVal::Num(p[1])), ("z".into(), TVal::Num(p[2]))]);
					(TVal::Node(self.originals[*i].clone()), TVal::Obj(vec![("x".into(), TVal::Num(q[0])), ("y".into(), TVal::Num(q[1])), ("z".into(), TVal::Num(q[2])), ("w".into(), TVal::Num(q[3])), ("position".into(), pos)]))
				})
				.collect(),
		)
	}

	/// `v` with every node of the rig as the rig now has it (local position, turn, world matrix, and the root's
	/// userData.poseBind once stamped).
	pub fn rewrite(&self, v: &TVal) -> TVal {
		match v {
			TVal::Node(n) => {
				let Some(i) = self.ids.iter().position(|id| *id == n.id) else { return v.clone() };
				let r = &self.rig.nodes[i];
				let mut user_data = n.user_data.clone();
				if i == 0 && !self.bind_was && self.rig.pose_bind.is_some() {
					let mut f = match user_data {
						TVal::Obj(f) => f,
						_ => Vec::new(),
					};
					f.retain(|(k, _)| k != "poseBind");
					f.push(("poseBind".into(), self.bind_tval()));
					user_data = TVal::Obj(f);
				}
				TVal::Node(Arc::new(trace::Node {
					position: r.position,
					quaternion: r.quaternion,
					world: self.rig.world[i],
					user_data,
					children: n.children.iter().map(|c| self.rewrite(c)).collect(),
					..(**n).clone()
				}))
			}
			TVal::Arr(a) => TVal::Arr(a.iter().map(|x| self.rewrite(x)).collect()),
			TVal::Set(a) => TVal::Set(a.iter().map(|x| self.rewrite(x)).collect()),
			TVal::Obj(f) => TVal::Obj(f.iter().map(|(k, x)| (k.clone(), self.rewrite(x))).collect()),
			TVal::Inst(c, f) => TVal::Inst(c.clone(), f.iter().map(|(k, x)| (k.clone(), self.rewrite(x))).collect()),
			TVal::Map(e) => TVal::Map(e.iter().map(|(k, x)| (self.rewrite(k), self.rewrite(x))).collect()),
			_ => v.clone(),
		}
	}
}

/// Runs `f` on the rig of argument 0 and writes the changed nodes back into the call's arguments.
fn on_root<R>(c: &mut Call, f: impl FnOnce(&mut Rig) -> R) -> Option<R> {
	if !matches!(c.arg(0), TVal::Node(_)) {
		return None;
	}
	let mut tr = Traced::of(&[c.arg(0)]);
	let out = f(&mut tr.rig);
	let after: Vec<TVal> = c.args.iter().map(|a| tr.rewrite(a)).collect();
	c.args = after;
	Some(out)
}

// ---------------------------------------------------------------------------------------------------------------
// the stubs' signatures (calls across lanes): what the JS returns. The change a function makes to the tree is made by
// its `_rig` form (on a Rig) or its `_in` form (on a JS value).

/// `normalizeBoneName` (poses.js): every character but a-z, A-Z and 0-9 dropped, lowercased.
pub fn normalize_bone_name(name: &str) -> TVal {
	TVal::Str(normalize(name))
}

/// `primeBindPose` (poses.js): answers undefined; the stamp is `prime_bind_pose_in` / `prime_bind_pose_rig`.
pub fn prime_bind_pose(root: &TVal) -> TVal {
	let mut v = root.clone();
	prime_bind_pose_in(&mut v);
	TVal::Undef
}
pub fn prime_bind_pose_in(root: &mut TVal) {
	let mut c = Call { args: vec![root.clone()], not_ported: false };
	if on_root(&mut c, prime_bind_pose_rig).is_some() {
		*root = c.args.remove(0);
	}
}

fn applied_tval(r: (usize, usize)) -> TVal {
	TVal::Obj(vec![("applied".into(), TVal::Num(r.0 as f64)), ("total".into(), TVal::Num(r.1 as f64))])
}

/// `applyPose` (poses.js): answers { applied, total }; the turns are set by `apply_pose_in` / `apply_pose_rig`.
pub fn apply_pose(root: &TVal, pose: &TVal) -> TVal {
	let mut v = root.clone();
	apply_pose_in(&mut v, pose)
}
pub fn apply_pose_in(root: &mut TVal, pose: &TVal) -> TVal {
	let bones = pose.truthy().then(|| pose_bones_of(pose));
	let mut c = Call { args: vec![root.clone()], not_ported: false };
	match on_root(&mut c, |rig| apply_pose_rig(rig, bones.as_ref())) {
		Some(r) => {
			*root = c.args.remove(0);
			applied_tval(r)
		}
		None => applied_tval((0, POSE_BONES.len())),
	}
}

/// `capturePose` (poses.js): { id: [x, y, z] } of the POSE_BONES joints the rig has.
pub fn capture_pose(root: &TVal) -> TVal {
	let mut c = Call { args: vec![root.clone()], not_ported: false };
	let pose = on_root(&mut c, capture_pose_rig).unwrap_or_default();
	TVal::Obj(pose.into_iter().map(|(k, e)| (k, TVal::Arr(e.iter().map(|x| TVal::Num(*x)).collect()))).collect())
}

/// `captureHipsOffset` (poses.js).
pub fn capture_hips_offset(root: &TVal) -> TVal {
	let mut c = Call { args: vec![root.clone()], not_ported: false };
	TVal::Num(on_root(&mut c, capture_hips_offset_rig).unwrap_or(0.0))
}

/// `restoreBindPositions` (poses.js): answers undefined; the change is `restore_bind_positions_in` / `_rig`.
pub fn restore_bind_positions(root: &TVal) -> TVal {
	let mut v = root.clone();
	restore_bind_positions_in(&mut v);
	TVal::Undef
}
pub fn restore_bind_positions_in(root: &mut TVal) {
	let mut c = Call { args: vec![root.clone()], not_ported: false };
	if on_root(&mut c, restore_bind_positions_rig).is_some() {
		*root = c.args.remove(0);
	}
}

/// `applyHipsOffset` (poses.js): answers undefined; the change is `apply_hips_offset_in` / `_rig`.
pub fn apply_hips_offset(root: &TVal, root_y: f64) -> TVal {
	let mut v = root.clone();
	apply_hips_offset_in(&mut v, root_y);
	TVal::Undef
}
pub fn apply_hips_offset_in(root: &mut TVal, root_y: f64) {
	let mut c = Call { args: vec![root.clone()], not_ported: false };
	if on_root(&mut c, |rig| apply_hips_offset_rig(rig, root_y)).is_some() {
		*root = c.args.remove(0);
	}
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("normalizeBoneName", |c: &mut Call| -> Res<TVal> {
		// String(name ?? "")
		let name = match c.arg(0) {
			TVal::Undef | TVal::Null => String::new(),
			TVal::Num(n) => cc_doc::json::fmt_number(*n),
			v => v.str().to_string(),
		};
		Ok(normalize_bone_name(&name))
	}),
	("primeBindPose", |c: &mut Call| -> Res<TVal> {
		on_root(c, prime_bind_pose_rig);
		Ok(TVal::Undef)
	}),
	("applyPose", |c: &mut Call| -> Res<TVal> {
		let bones = c.arg(1).truthy().then(|| pose_bones_of(c.arg(1)));
		Ok(applied_tval(on_root(c, |rig| apply_pose_rig(rig, bones.as_ref())).unwrap_or((0, POSE_BONES.len()))))
	}),
	("restoreBindPositions", |c: &mut Call| -> Res<TVal> {
		on_root(c, restore_bind_positions_rig);
		Ok(TVal::Undef)
	}),
	("applyHipsOffset", |c: &mut Call| -> Res<TVal> {
		// rootY = 0 when undefined
		let y = if matches!(c.arg(1), TVal::Undef) { 0.0 } else { trace::num(c.arg(1)) };
		on_root(c, |rig| apply_hips_offset_rig(rig, y));
		Ok(TVal::Undef)
	}),
	("capturePose", |c: &mut Call| -> Res<TVal> { Ok(capture_pose(c.arg(0))) }),
	("captureHipsOffset", |c: &mut Call| -> Res<TVal> { Ok(capture_hips_offset(c.arg(0))) }),
];

#[cfg(test)]
mod tests {
	use super::*;

	fn bone(name: &str, parent: Option<usize>, q: Q) -> RigNode {
		RigNode { name: name.into(), kind: NodeKind::Bone, parent, children: Vec::new(), position: [0.0, 1.0, 0.0], quaternion: q, scale: [1.0; 3], visible: true, mesh: None }
	}

	/// capturePose and captureHipsOffset (no run reached them), from the JS: a pose applied and captured back gives the
	/// same Euler triples; the hips offset reads what applyHipsOffset wrote.
	#[test]
	fn unreached_from_the_js() {
		let mut nodes = vec![RigNode { name: "root".into(), kind: NodeKind::Group, parent: None, children: vec![1], position: [0.0; 3], quaternion: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3], visible: true, mesh: None }];
		nodes.push(bone("mixamorigHips", Some(0), [0.1, 0.0, 0.0, 0.99498743710662]));
		nodes.push(bone("mixamorigLeftArm", Some(1), [0.0, 0.2, 0.0, 0.9797958971132712]));
		nodes[1].children.push(2);
		let mut rig = Rig { model: String::new(), nodes, parent_world: IDENTITY, world: vec![IDENTITY; 3], pose_bind: None };
		prime_bind_pose_rig(&mut rig);
		let pose: PoseBones = vec![("lArm".into(), vec![0.3, -0.2, 0.1]), ("hips".into(), vec![0.0, 0.5, 0.0])];
		assert_eq!(apply_pose_rig(&mut rig, Some(&pose)), (2, 20));
		let back = capture_pose_rig(&mut rig);
		let get = |id: &str| back.iter().find(|(k, _)| k == id).unwrap().1;
		for (a, b) in get("lArm").iter().zip([0.3, -0.2, 0.1]) {
			assert!((a - b).abs() < 1e-12);
		}
		assert!((get("hips")[1] - 0.5).abs() < 1e-12);
		apply_hips_offset_rig(&mut rig, -0.25);
		assert!((capture_hips_offset_rig(&mut rig) + 0.25).abs() < 1e-15);
		apply_hips_offset_rig(&mut rig, f64::NAN);
		assert_eq!(capture_hips_offset_rig(&mut rig), 0.0);
		// the world matrix follows: the arm hangs under the turned hips
		assert!(rig.world[2] != IDENTITY);
	}
}
