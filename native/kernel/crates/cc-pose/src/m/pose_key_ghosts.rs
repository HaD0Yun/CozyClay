//! Port of `src/pose-key-ghosts.jsx` (86 lines at 7ce50923), lane pose-ghosts: Pose mode's onion skin of the keyed
//! poses. Every IK key of the active character but the one on the playhead is drawn as a faded copy of the body in
//! that pose (at most GHOST_MAX, the nearest to the playhead), on the gizmo layer, never picked, casting and taking
//! no shadow. A ghost's pose is read once per key set from the motion owner (which poses the live rig at that frame
//! and puts the playhead's pose back).
//!
//! The JS component (React state, a three.js group in the scene) becomes `PoseKeyGhosts`: the same steps
//! (`showGhosts`, `follow`) on a state the caller keeps, with the owner behind `GhostOwner`. The draw takes the
//! ghosts' rigs, layer, material and render order from it.
#![allow(clippy::all)]
use super::pose_gizmo::HandleMaterial;
use crate::trace::{self, Call, Node, Res, TVal};
use crate::types::*;
use cc_view::scene::three_object as t;
use std::sync::Arc;

/// At most this many ghosts (the keys nearest the playhead).
pub const GHOST_MAX: usize = 8;
/// dualview.jsx GIZMO_LAYER: the working view draws it; the shot camera, captures and exports never do.
pub const GIZMO_LAYER: u32 = 5;
/// The ghosts' renderOrder.
pub const GHOST_RENDER_ORDER: i32 = 38;
/// The ghosts' colour (sRGB).
pub const GHOST_COLOR: &str = "#9ca8b8";

/// `ghostMaterial()`: faded, desaturated, never writing depth.
pub fn ghost_material_of() -> HandleMaterial {
	HandleMaterial {
		kind: "MeshBasicMaterial".into(),
		color: t::color_style(GHOST_COLOR).unwrap_or([1.0; 3]),
		opacity: 0.2,
		transparent: true,
		side: 0,
		depth_write: false,
		depth_test: true,
		visible: true,
		ring_back_opacity: None,
		program_key: None,
	}
}

/// `ghostMaterial` (pose-key-ghosts.jsx) as a traced value.
pub fn ghost_material() -> TVal {
	ghost_material_of().to_tval()
}

/// A ghost: a copy of the rig (SkeletonUtils.clone: the same tree, locals and world matrices, its skinned meshes
/// bound to the copied bones) drawn with the ghost material on the gizmo layer, unpickable, no shadows, never
/// frustum-culled, render order 38.
#[derive(Clone, Debug, PartialEq)]
pub struct Ghost {
	pub rig: Rig,
	pub material: HandleMaterial,
	pub layer: u32,
	pub render_order: i32,
	pub pickable: bool,
	pub cast_shadow: bool,
	pub receive_shadow: bool,
	pub frustum_culled: bool,
	pub visible: bool,
	/// The copy's name (`fix-original-ghost` names its one ghost).
	pub name: Option<String>,
}

/// `ghostOf(rig, material)`.
pub fn ghost_of_rig(rig: &Rig, material: &HandleMaterial) -> Ghost {
	Ghost { rig: rig.clone(), material: material.clone(), layer: GIZMO_LAYER, render_order: GHOST_RENDER_ORDER, pickable: false, cast_shadow: false, receive_shadow: false, frustum_culled: false, visible: true, name: None }
}

/// `bonesOf(root)`: the bones in traverse order (a rig's nodes are in traverse order).
pub fn bones_of_rig(rig: &Rig) -> Vec<usize> {
	rig.nodes.iter().enumerate().filter(|(_, n)| n.kind == NodeKind::Bone).map(|(i, _)| i).collect()
}

/// `updateMatrixWorld(true)` of a rig: every node's world from its parent's (the root's from `parent_world`).
pub fn update_world(rig: &mut Rig) {
	let mut world = vec![IDENTITY; rig.nodes.len()];
	for i in 0..rig.nodes.len() {
		let n = &rig.nodes[i];
		let local = t::compose(n.position, n.quaternion, n.scale);
		let parent = n.parent.map(|p| world[p]).unwrap_or(rig.parent_world);
		world[i] = t::mul(&parent, &local);
	}
	rig.world = world;
}

/// A pose as the ghosts keep it: each bone's local quaternion and position, in `bones_of` order.
pub type GhostPose = Vec<(Q, V3)>;

/// The motion owner as the ghosts use it.
pub trait GhostOwner {
	/// The live rig posed at `frame` (the owner puts the playhead's pose back afterwards), as its bones' locals; None
	/// when it cannot be posed.
	fn pose_rig_at(&mut self, character: &str, frame: f64) -> Option<GhostPose>;
	/// Re-project after the rig was posed elsewhere.
	fn project(&mut self);
}

/// The key frames the ghosts show: the distinct frames keyed (first appearance order) but the playhead's, nearest
/// first (the earlier of two as near), at most GHOST_MAX; none when the ghosts are off.
pub fn ghost_frames(key_frames: &[f64], frame: f64, enabled: bool) -> Vec<f64> {
	if !enabled {
		return Vec::new();
	}
	let mut unique: Vec<f64> = Vec::new();
	for f in key_frames {
		// a Set: SameValueZero
		if !unique.iter().any(|u| u == f || (u.is_nan() && f.is_nan())) {
			unique.push(*f);
		}
	}
	let mut frames: Vec<f64> = unique.into_iter().filter(|f| *f != frame).collect();
	frames.sort_by(|a, b| {
		let d = (a - frame).abs() - (b - frame).abs();
		let d = if d == 0.0 || d.is_nan() { a - b } else { d };
		d.partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
	});
	frames.truncate(GHOST_MAX);
	frames
}

/// `PoseKeyGhosts` enabled: the ghost toggle on, Pose mode on, not looking through a shot, a rig, and keys.
pub fn ghosts_enabled(shown: bool, on: bool, hidden: bool, has_rig: bool, key_count: usize) -> bool {
	shown && on && !hidden && has_rig && key_count > 0
}

/// What the QA read (`window.__cozyclayPoseGhosts`) reports: how many ghosts show, at which key frames.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GhostRead {
	pub count: usize,
	pub frames: Vec<f64>,
}

/// One ghost slot: the copy and its bones.
#[derive(Clone, Debug, PartialEq)]
pub struct GhostSlot {
	pub ghost: Ghost,
	pub bones: Vec<usize>,
}

/// The component's state: the key poses read for the current key set, the ghost slots, and the group they stand
/// in (it follows the rig's parent).
#[derive(Clone, Debug)]
pub struct PoseKeyGhosts {
	pub material: HandleMaterial,
	/// the key set the cache was read for (the caller's identity of `ikKeys`)
	cache_keys: Option<u64>,
	by_frame: Vec<(f64, GhostPose)>,
	/// the rig the slots were copied from (the caller's identity of the live rig)
	slots_rig: Option<u64>,
	pub slots: Vec<GhostSlot>,
	/// `pose-key-ghosts` group: shown, and its matrix (the rig's parent's world)
	pub group_visible: bool,
	pub group_matrix: M4,
}

impl Default for PoseKeyGhosts {
	fn default() -> Self {
		PoseKeyGhosts { material: ghost_material_of(), cache_keys: None, by_frame: Vec::new(), slots_rig: None, slots: Vec::new(), group_visible: true, group_matrix: IDENTITY }
	}
}

impl PoseKeyGhosts {
	/// `showGhosts`: read the key poses not read yet for this key set, make enough copies, pose one per key frame
	/// and hide the rest. `rig` is the live rig with the caller's identity for it; `keys` the identity of the key set.
	pub fn show(&mut self, rig: Option<(&Rig, u64)>, enabled: bool, owner: Option<&mut dyn GhostOwner>, character_id: &str, keys: Option<u64>, frames: &[f64]) -> GhostRead {
		let rig_id = rig.map(|(_, id)| id);
		if self.slots_rig != rig_id {
			self.slots.clear();
			self.slots_rig = rig_id;
		}
		if self.cache_keys != keys {
			self.by_frame.clear();
			self.cache_keys = keys;
		}
		let has = |by: &Vec<(f64, GhostPose)>, f: f64| by.iter().any(|(g, _)| *g == f);
		if let (true, Some(owner)) = (enabled, owner) {
			let missing: Vec<f64> = frames.iter().copied().filter(|f| !has(&self.by_frame, *f)).collect();
			for f in &missing {
				if let Some(pose) = owner.pose_rig_at(character_id, *f) {
					self.by_frame.push((*f, pose));
				}
			}
			if !missing.is_empty() {
				owner.project();
			}
		}
		if let (Some((rig, _)), true) = (rig, enabled) {
			while self.slots.len() < frames.len() {
				let ghost = ghost_of_rig(rig, &self.material);
				let bones = bones_of_rig(&ghost.rig);
				self.slots.push(GhostSlot { ghost, bones });
			}
		}
		for (index, slot) in self.slots.iter_mut().enumerate() {
			let pose = if enabled && index < frames.len() { self.by_frame.iter().find(|(f, _)| *f == frames[index]).map(|(_, p)| p) } else { None };
			slot.ghost.visible = pose.is_some();
			if let Some(pose) = pose {
				for (i, &b) in slot.bones.iter().enumerate() {
					if let Some((q, p)) = pose.get(i) {
						slot.ghost.rig.nodes[b].quaternion = *q;
						slot.ghost.rig.nodes[b].position = *p;
					}
				}
				update_world(&mut slot.ghost.rig);
			}
		}
		GhostRead {
			count: self.slots.iter().filter(|s| s.ghost.visible).count(),
			frames: if enabled { frames.iter().copied().filter(|f| has(&self.by_frame, *f)).collect() } else { Vec::new() },
		}
	}

	/// `follow`: the ghosts stand where the character stands, under its parent's world matrix; hidden with no parent.
	pub fn follow(&mut self, rig_parent_world: Option<M4>, enabled: bool) {
		match rig_parent_world {
			None => self.group_visible = false,
			Some(m) => {
				self.group_visible = enabled;
				self.group_matrix = m;
			}
		}
	}
}

/// A rig node as a traced value (the fields the trace's rule compares, the mesh record kept as given).
fn node_tval(rig: &Rig, i: usize, meshes: &[TVal]) -> TVal {
	let n = &rig.nodes[i];
	let kind = match n.kind {
		NodeKind::Bone => "Bone",
		NodeKind::Group => "Group",
		NodeKind::Mesh => "Mesh",
		NodeKind::SkinnedMesh => "SkinnedMesh",
		NodeKind::Other => "Object3D",
	};
	TVal::Node(Arc::new(Node {
		id: i as i64,
		kind: kind.into(),
		name: n.name.clone(),
		bone: n.kind == NodeKind::Bone,
		position: n.position,
		quaternion: n.quaternion,
		scale: n.scale,
		up: [0.0, 1.0, 0.0],
		world: rig.world[i],
		visible: n.visible,
		user_data: TVal::Obj(Vec::new()),
		mesh: meshes.get(i).cloned().unwrap_or(TVal::Obj(Vec::new())),
		children: n.children.iter().map(|c| node_tval(rig, *c, meshes)).collect(),
	}))
}

/// The mesh records of a traced tree in traverse order (the order `trace::rig_of` numbers nodes in).
fn meshes_in_order(v: &TVal, out: &mut Vec<TVal>) {
	if let TVal::Node(n) = v {
		out.push(n.mesh.clone());
		for c in &n.children {
			meshes_in_order(c, out);
		}
	}
}

/// `ghostOf` (pose-key-ghosts.jsx) on a traced rig: the copy as a traced tree.
pub fn ghost_of(rig: &TVal, material: &TVal) -> TVal {
	let Some(r) = trace::rig_of(rig) else { return TVal::Null };
	let m = HandleMaterial::from_tval(material).unwrap_or_else(ghost_material_of);
	let ghost = ghost_of_rig(&r, &m);
	let mut meshes = Vec::new();
	meshes_in_order(rig, &mut meshes);
	node_tval(&ghost.rig, 0, &meshes)
}

/// `bonesOf` (pose-key-ghosts.jsx) on a traced tree: its bones in traverse order.
pub fn bones_of(root: &TVal) -> TVal {
	let Some(r) = trace::rig_of(root) else { return TVal::Arr(Vec::new()) };
	let mut meshes = Vec::new();
	meshes_in_order(root, &mut meshes);
	TVal::Arr(bones_of_rig(&r).into_iter().map(|i| node_tval(&r, i, &meshes)).collect())
}

/// `PoseKeyGhosts` (pose-key-ghosts.jsx), a React component: the port is the `PoseKeyGhosts` state above.
pub fn pose_key_ghosts(_arg0: &TVal) -> TVal {
	TVal::Null
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("ghostOf", |c: &mut Call| -> Res<TVal> { Ok(ghost_of(c.arg(0), c.arg(1))) }),
	("ghostMaterial", |_c: &mut Call| -> Res<TVal> { Ok(ghost_material()) }),
	("bonesOf", |c: &mut Call| -> Res<TVal> { Ok(bones_of(c.arg(0))) }),
];

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::{self, Value};

	fn one_bone_rig() -> Rig {
		let node = |name: &str, kind, parent| RigNode { name: name.into(), kind, parent, children: vec![], position: [0.0; 3], quaternion: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3], visible: true, mesh: None };
		let mut nodes = vec![node("", NodeKind::Group, None), node("mixamorigHips", NodeKind::Bone, Some(0))];
		nodes[0].children.push(1);
		Rig { model: "x-bot-tpose".into(), nodes, parent_world: IDENTITY, world: vec![IDENTITY; 2], pose_bind: None }
	}

	struct Owner;
	impl GhostOwner for Owner {
		fn pose_rig_at(&mut self, _c: &str, frame: f64) -> Option<GhostPose> {
			Some(vec![([0.0, 0.0, 0.0, 1.0], [frame, 0.0, 0.0])])
		}
		fn project(&mut self) {}
	}

	#[test]
	fn frames_nearest_first_and_capped() {
		assert_eq!(ghost_frames(&[0.0, 120.0, 239.0, 60.0], 60.0, true), vec![0.0, 120.0, 239.0]);
		assert_eq!(ghost_frames(&[0.0, 120.0, 239.0, 60.0, 30.0], 120.0, true), vec![60.0, 30.0, 239.0, 0.0]);
		let many: Vec<f64> = (0..20).map(|i| i as f64 * 10.0).collect();
		assert_eq!(ghost_frames(&many, 100.0, true), vec![90.0, 110.0, 80.0, 120.0, 70.0, 130.0, 60.0, 140.0]);
		assert!(ghost_frames(&many, 100.0, false).is_empty());
	}

	#[test]
	fn ghosts_pose_and_hide() {
		let rig = one_bone_rig();
		let mut g = PoseKeyGhosts::default();
		let mut owner = Owner;
		let read = g.show(Some((&rig, 1)), true, Some(&mut owner), "a", Some(1), &[10.0, 20.0]);
		assert_eq!(read, GhostRead { count: 2, frames: vec![10.0, 20.0] });
		assert_eq!(g.slots[1].ghost.rig.world[1][12], 20.0);
		assert_eq!(g.slots[0].ghost.layer, GIZMO_LAYER);
		let read = g.show(Some((&rig, 1)), true, Some(&mut owner), "a", Some(1), &[20.0]);
		assert_eq!(read, GhostRead { count: 1, frames: vec![20.0] });
		let read = g.show(Some((&rig, 1)), false, Some(&mut owner), "a", Some(1), &[]);
		assert_eq!(read, GhostRead { count: 0, frames: vec![] });
	}

	/// The key bar sessions' ghost counts and frames (`state.ghosts` of `js-a/sessions/*.keys.json`):
	/// CC_POSE_SESSIONS=<corpus>/js-a/sessions cargo test --release -j 2 -p cc-pose --lib key_bar_sessions -- --nocapture
	#[test]
	fn key_bar_sessions_ghosts() {
		let Some(dir) = std::env::var_os("CC_POSE_SESSIONS") else {
			eprintln!("CC_POSE_SESSIONS is not set: no sessions to check");
			return;
		};
		let rig = one_bone_rig();
		let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.to_string_lossy().ends_with(".keys.json")).collect();
		files.sort();
		let (mut steps, mut same, mut sessions_same) = (0, 0, 0);
		let mut differ = Vec::new();
		let started = std::time::Instant::now();
		for f in &files {
			let doc = json::parse(&std::fs::read_to_string(f).unwrap()).unwrap();
			let mut ghosts = PoseKeyGhosts::default();
			let mut shown = true;
			let mut all = true;
			let mut owner = Owner;
			for st in doc.get("steps").and_then(Value::as_arr).unwrap_or(&[]) {
				let kind = st.get("kind").and_then(Value::as_str).unwrap_or("");
				if kind == "ghosts" {
					shown = !shown;
				}
				let Some(state) = st.get("state") else { continue };
				let editor = state.get("editor");
				let on = editor.and_then(|e| e.get("ikMode")).and_then(Value::as_bool).unwrap_or(false);
				let frame = editor.and_then(|e| e.get("frame")).and_then(Value::as_f64).unwrap_or(0.0);
				let active = editor.and_then(|e| e.get("active")).and_then(Value::as_str).unwrap_or("");
				let row = state.get("doc").and_then(Value::as_arr).unwrap_or(&[]).iter().find(|r| r.get("id").and_then(Value::as_str) == Some(active));
				let key_frames: Vec<f64> = row
					.and_then(|r| r.path(&["ikEdits", "keys"]))
					.and_then(Value::as_arr)
					.unwrap_or(&[])
					.iter()
					.filter_map(|k| k.get("frame").and_then(Value::as_f64))
					.collect();
				let enabled = ghosts_enabled(shown, on, false, true, key_frames.len());
				let frames = ghost_frames(&key_frames, frame, enabled);
				// the key set's identity: its frames (a new key array whenever a key is set or removed)
				let id = key_frames.iter().fold(key_frames.len() as u64, |h, f| h.wrapping_mul(1_000_003).wrapping_add(f.to_bits()));
				let read = ghosts.show(Some((&rig, 1)), enabled, Some(&mut owner), active, Some(id), &frames);
				let want = state.get("ghosts");
				let want_count = want.and_then(|g| g.get("count")).and_then(Value::as_f64).unwrap_or(-1.0);
				let want_frames: Vec<f64> = want.and_then(|g| g.get("frames")).and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(Value::as_f64).collect();
				steps += 1;
				if read.count as f64 == want_count && read.frames == want_frames {
					same += 1;
				} else {
					all = false;
					differ.push(format!("{} step {}: {:?} != count {} frames {:?}", f.file_name().unwrap().to_string_lossy(), st.get("step").and_then(Value::as_f64).unwrap_or(-1.0), read, want_count, want_frames));
				}
			}
			if all {
				sessions_same += 1;
			}
		}
		println!("key bar sessions: {} sessions ({} the same), {} steps, {} the same ghost count and frames ({:?})", files.len(), sessions_same, steps, same, started.elapsed());
		for d in differ.iter().take(20) {
			println!("  differ: {d}");
		}
		assert_eq!(same, steps);
	}
}
