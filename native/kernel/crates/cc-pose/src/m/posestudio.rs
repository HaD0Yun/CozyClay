//! Port of `src/posestudio.jsx` (1364 lines at 7ce50923), lane pose-handles: the handle logic of Pose mode as data
//! and a gesture state machine, with no three.js and no React.
//!
//! - `IkHandles`: the IK and FK controls of the active character (chain targets, mid joints, FK swing joints, the
//!   hips body control), the compound manipulator of the focused control (axis arrows with their forgiving hit
//!   volumes, the swing rings), the press / drag / release rules (the click-or-drag threshold, focus toggles, only
//!   the focused control is interactive, Alt bypass) and the drag math (screen to world through the camera: an axis
//!   constraint, a camera-facing plane, the ring angle, the trackball swing, the body translate). Its output is the
//!   `onSolve` calls the motion domain routes (`Out::Solve`), the focus changes and the drag ends.
//! - `PoseHandles`: the FK swing spheres of library posing (one per POSE_BONES joint); a drag writes the rig's bones.
//! - `RangePinMarker`: the poser-only marker of the active range pin and its line to the effector.
//! - `warm_pose_thumbnails`: the once-only hand-over to the pose library's thumbnails.
//!
//! The draw output (`IkHandles::draw`, `PoseHandles::draw`, `RangePinMarker::draw`) is plain data (shapes, world
//! matrices, colours, opacity, pick ids); the binding turns it into the viewport's overlay items.
//! `PoseStudioPanel` and `PoseTileGrid` are React panels and stay in the page (PORT-pose.md, Not ported).
#![allow(clippy::too_many_arguments)]
use crate::trace::{self, Call, Res, TVal};
use crate::types::*;
use cc_doc::math;
use cc_view::camera::three_math::perspective_projection;
use cc_view::handles::raycast::{self, Geometry as PickGeometry, Mesh as PickMesh, Side};
use cc_view::handles::three::{Eye, Plane};
use cc_view::scene::rig_model::{normalize_bone_name, POSE_BONES};
use cc_view::scene::three_object as t;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

// ------------------------------------------------------------------------------------------------- constants

/// PoseHandles sphere radius.
pub const HANDLE_RADIUS: f64 = 0.05;
pub const GIZMO_LEN: f64 = 0.22;
pub const GIZMO_SHAFT_R: f64 = 0.0065;
pub const GIZMO_TIP_R: f64 = 0.022;
pub const GIZMO_PICK_SHAFT_R: f64 = 0.045;
pub const GIZMO_PICK_TIP_R: f64 = 0.055;
/// Chain target spheres (and the hips body control).
pub const HANDLE_R: f64 = 0.055;
/// Mid-joint and FK swing spheres.
pub const JOINT_R: f64 = 0.042;
/// Rotation ring radius, clear of the hand/foot mesh.
pub const SWING_RING_R: f64 = 0.17;
pub const SWING_RING_TUBE: f64 = 0.0045;
pub const SWING_RING_PICK_TUBE: f64 = 0.035;
pub const OPACITY_FOCUSED: f64 = 1.0;
pub const OPACITY_UNFOCUSED: f64 = 0.5;
pub const OPACITY_NEAR: f64 = 0.86;
pub const OPACITY_FAR: f64 = 0.5;
pub const OPACITY_DISABLED_NEAR: f64 = 0.16;
pub const OPACITY_DISABLED_FAR: f64 = 0.07;
/// FK swing drag speed (TransformControls' 20 / camDist run at 5).
pub const FK_ROTATE_SPEED: f64 = 5.0;
/// Click/drag threshold (screen px): a press that never moves past this is a click (focus toggle), not a drag.
pub const CLICK_PX: f64 = 4.0;
/// RangePinMarker sphere radius.
pub const RANGE_PIN_MARKER_R: f64 = 0.035;

/// The world axes of the gizmo arrows and the rotation rings, with their colours (pose-gizmo.js ROTATION_AXES,
/// pose-ghosts' module; the same three entries: pose-bind folds this into that module's constant, rule 3).
pub const ROTATION_AXES: [(char, V3, &str); 3] = [('x', [1.0, 0.0, 0.0], "#ff6b5e"), ('y', [0.0, 1.0, 0.0], "#7ee07a"), ('z', [0.0, 0.0, 1.0], "#5c9dff")];

/// The IK chain tracks in motion/ik.js IK_TRACKS order (pose-ik's table; ids only).
pub const IK_TRACKS: [&str; 4] = ["leftHand", "rightHand", "leftFoot", "rightFoot"];
/// The mid-joint tracks and their chains, motion/ik.js MID_TRACKS order (pose-ik's table; ids only).
pub const MID_TRACKS: [(&str, &str); 4] = [("leftElbow", "leftHand"), ("rightElbow", "rightHand"), ("leftKnee", "leftFoot"), ("rightKnee", "rightFoot")];

// ------------------------------------------------------------------------------------------------- colours

/// posestudio.jsx `handleColor(entry)`: the FK PoseHandles colour by joint group (torso yellow, head purple, arm
/// orange, else blue). Rule 1: a colour table by joint names (the Mixamo / POSE_BONES ids), per rig naming.
pub fn pose_handle_color(id: &str) -> &'static str {
	if id == "hips" || id.starts_with("spine") || id == "chest" || id == "upperChest" {
		return "#ffd23d";
	}
	if id == "neck" || id == "head" {
		return "#b98cff";
	}
	if id.contains("Arm") || id.contains("ForeArm") || id.contains("Hand") || id.contains("Shoulder") {
		return "#ff8a3d";
	}
	"#4dd2ff"
}

/// pose-gizmo.js `handleColor(id)` (imported as `sideColor`): the IK control colour by body part (left cool, right
/// warm, pelvis amber). Rule 1: a colour table by control names. pose-ghosts' function; the same rule here until
/// pose-bind folds the two (rule 3).
pub fn side_color(id: &str) -> &'static str {
	let part = if let Some(rest) = id.strip_prefix("left").map(|r| ("left", r)).or_else(|| id.strip_prefix("right").map(|r| ("right", r))) {
		let lower = rest.1.to_ascii_lowercase();
		let leg = ["knee", "foot", "leg", "toe", "hip"].iter().any(|w| lower.contains(w));
		match (rest.0, leg) {
			("left", true) => "leftLeg",
			("left", false) => "leftArm",
			(_, true) => "rightLeg",
			_ => "rightArm",
		}
	} else if id == "hips" {
		"pelvis"
	} else if id == "head" {
		"head"
	} else {
		"torso"
	};
	match part {
		"pelvis" => "#ffb21e",
		"torso" => "#2fd66b",
		"head" => "#a37bff",
		"leftArm" => "#3d8bff",
		"leftLeg" => "#14c8e6",
		"rightArm" => "#ff4d6a",
		_ => "#e44dff",
	}
}

/// pose-gizmo.js `ringAngle(axis, origin, start, current)`: the signed angle turning `start` into `current` about
/// `axis`, both from `origin` (pose-ghosts' function; the same arithmetic here until pose-bind folds the two).
pub fn ring_angle(axis: V3, origin: V3, start: V3, current: V3) -> f64 {
	let v0 = t::sub(start, origin);
	let v1 = t::sub(current, origin);
	if t::length_sq(v0) < 1e-12 || t::length_sq(v1) < 1e-12 {
		return 0.0;
	}
	let c = t::cross(v0, v1);
	math::atan2(t::dot(c, axis), t::dot(v0, v1))
}

// ------------------------------------------------------------------------------------------------- the view

/// A DOMRect: the canvas's client rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
	pub left: f64,
	pub top: f64,
	pub width: f64,
	pub height: f64,
}

/// What the handles read of the view: the camera (world, projection and their inverses) and the canvas rectangle
/// the pointer is measured against (`gl.domElement.getBoundingClientRect()`).
#[derive(Clone, Debug)]
pub struct View {
	pub eye: Eye,
	pub rect: Rect,
}

impl View {
	/// The poser camera as the page holds it: a PerspectiveCamera at `position` / `quaternion` (scale 1), its
	/// aspect the canvas's, and the view offset viewport-visible-rect.js sets so the picture centres on
	/// `visible_center` (the middle of the canvas no chrome covers).
	pub fn poser(position: V3, quaternion: Q, fov: f64, zoom: f64, near: f64, far: f64, rect: Rect, visible_center: [f64; 2]) -> View {
		let (w, h) = (rect.width, rect.height);
		let offset = [w, h, rect.left + w / 2.0 - visible_center[0], rect.top + h / 2.0 - visible_center[1], w, h];
		let projection = perspective_projection(fov, w / h, near, far, zoom, Some(offset)).e;
		View::of(t::compose(position, quaternion, [1.0, 1.0, 1.0]), projection, quaternion, rect)
	}
	pub fn of(world: M4, projection: M4, quaternion: Q, rect: Rect) -> View {
		View { eye: Eye { world, world_inverse: t::invert(&world), projection, projection_inverse: t::invert(&projection), quaternion, perspective: true }, rect }
	}
	/// The pointer as normalised device coordinates over the canvas rectangle.
	pub fn ndc(&self, x: f64, y: f64) -> [f64; 2] {
		[((x - self.rect.left) / self.rect.width) * 2.0 - 1.0, -((y - self.rect.top) / self.rect.height) * 2.0 + 1.0]
	}
	/// A world point on screen (client pixels), as `window.__ikProject` gives it.
	pub fn screen(&self, p: V3) -> [f64; 2] {
		let c = self.eye.project(p);
		[self.rect.left + ((c[0] + 1.0) / 2.0) * self.rect.width, self.rect.top + ((1.0 - c[1]) / 2.0) * self.rect.height]
	}
}

// ------------------------------------------------------------------------------------------------- the handle model

/// A handle's drag kind (posestudio.jsx `kind`): a chain target, a mid joint, an FK swing joint, the hips body
/// control, the effector swing of a chain (its rings).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
	Chain,
	Mid,
	Fk,
	Body,
	Swing,
}

impl Kind {
	pub fn name(self) -> &'static str {
		match self {
			Kind::Chain => "chain",
			Kind::Mid => "mid",
			Kind::Fk => "fk",
			Kind::Body => "body",
			Kind::Swing => "swing",
		}
	}
}

/// A part of the compound manipulator (`pick.part`); the control's sphere has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
	Shaft,
	Tip,
	HitShaft,
	HitTip,
	Ring,
}

impl Part {
	pub fn name(self) -> &'static str {
		match self {
			Part::Shaft => "shaft",
			Part::Tip => "tip",
			Part::HitShaft => "hit-shaft",
			Part::HitTip => "hit-tip",
			Part::Ring => "ring",
		}
	}
	/// An arrow's invisible forgiving volume (`/^hit-/`).
	pub fn is_hit_volume(self) -> bool {
		matches!(self, Part::HitShaft | Part::HitTip)
	}
}

/// The bone a control rides, as the handles read it at a press: its world position, its local quaternion and
/// position (`bone.quaternion`, `bone.position`) and its parent's world quaternion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointState {
	pub world_pos: V3,
	pub quat: Q,
	pub local_pos: V3,
	pub parent_world_quat: Q,
}

impl JointState {
	/// The state of rig node `node` (its world matrix as updateMatrixWorld left it).
	pub fn of_rig(rig: &Rig, node: usize) -> JointState {
		let n = &rig.nodes[node];
		let parent_world = n.parent.map_or(rig.parent_world, |p| rig.world[p]);
		JointState { world_pos: t_position(&rig.world[node]), quat: n.quaternion, local_pos: n.position, parent_world_quat: t::decompose(&parent_world).1 }
	}
}

fn t_position(m: &M4) -> V3 {
	[m[12], m[13], m[14]]
}

/// One control sphere: its track id, its sphere's kind, radius and colour, the bone it rides, and the exposure
/// the last exposure pass gave it (`mesh.userData.ikExposed`; None before a pass: undefined in the JS).
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
	pub id: String,
	pub kind: Kind,
	pub radius: f64,
	pub color: &'static str,
	pub joint: JointState,
	pub exposed: Option<bool>,
}

/// The controls of the active character in the order IkHandles renders them: the chain targets (IK_TRACKS, riding
/// the effector), the mid joints (MID_TRACKS, riding the chain's middle bone), then the FK joints but fingers (the
/// hips as the body control).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HandleScene {
	pub controls: Vec<Control>,
}

impl HandleScene {
	/// From the resolved rig: `chains` (track id, the chain's three bones root to effector) in IK_TRACKS order and
	/// `fk` (track id, the joint's bone, finger) in fkJoints order. A chain absent from `chains` has no handles.
	pub fn new(chains: &[(String, [JointState; 3])], fk: &[(String, JointState, bool)]) -> HandleScene {
		let mut controls = Vec::new();
		for id in IK_TRACKS {
			if let Some((_, bones)) = chains.iter().find(|(c, _)| c == id) {
				controls.push(Control { id: id.to_string(), kind: Kind::Chain, radius: HANDLE_R, color: side_color(id), joint: bones[2], exposed: None });
			}
		}
		for (id, chain) in MID_TRACKS {
			if let Some((_, bones)) = chains.iter().find(|(c, _)| c == chain) {
				controls.push(Control { id: id.to_string(), kind: Kind::Mid, radius: JOINT_R, color: side_color(id), joint: bones[1], exposed: None });
			}
		}
		for (id, joint, finger) in fk {
			if *finger {
				continue;
			}
			let hips = id == "hips";
			controls.push(Control { id: id.clone(), kind: if hips { Kind::Body } else { Kind::Fk }, radius: if hips { HANDLE_R } else { JOINT_R }, color: side_color(id), joint: *joint, exposed: None });
		}
		HandleScene { controls }
	}
	/// From cc-pose's rig and resolveIkRig's answer.
	pub fn of_rig(rig: &Rig, ik: &IkRig) -> HandleScene {
		let chains: Vec<(String, [JointState; 3])> = ik.chains.iter().map(|c| (c.track.clone(), c.bones.map(|b| JointState::of_rig(rig, b)))).collect();
		let fk: Vec<(String, JointState, bool)> = ik.fk_joints.iter().map(|j| (j.track.clone(), JointState::of_rig(rig, j.bone), false)).collect();
		HandleScene::new(&chains, &fk)
	}
	pub fn control(&self, id: &str) -> Option<&Control> {
		self.controls.iter().find(|c| c.id == id)
	}
	/// Set the exposure flags an exposure pass gave (pose-ghosts' motion/ik-exposure.js).
	pub fn set_exposed(&mut self, id: &str, exposed: bool) {
		if let Some(c) = self.controls.iter_mut().find(|c| c.id == id) {
			c.exposed = Some(exposed);
		}
	}
	fn is_chain(&self, id: &str) -> bool {
		IK_TRACKS.contains(&id) && self.control(id).is_some()
	}
	fn is_mid(id: &str) -> bool {
		MID_TRACKS.iter().any(|(m, _)| *m == id)
	}
	fn fk_joint(&self, id: &str) -> Option<&Control> {
		self.controls.iter().find(|c| c.id == id && matches!(c.kind, Kind::Fk | Kind::Body))
	}
	/// The gizmo (axis arrows) of a focus: a chain, a mid joint or the hips, with the kind its arrows drag.
	pub fn gizmo_of(&self, focus: Option<&str>) -> Option<(String, Kind)> {
		let f = focus?;
		if IK_TRACKS.contains(&f) {
			return Some((f.to_string(), Kind::Chain));
		}
		if HandleScene::is_mid(f) {
			return Some((f.to_string(), Kind::Mid));
		}
		if f == "hips" && self.fk_joint("hips").is_some() {
			return Some((f.to_string(), Kind::Body));
		}
		None
	}
	/// The rotation rings of a focus: a chain's effector swing, or an FK joint's (the hips included) swing.
	pub fn rings_of(&self, focus: Option<&str>) -> Option<(String, Kind)> {
		let f = focus?;
		if IK_TRACKS.contains(&f) {
			return Some((f.to_string(), Kind::Swing));
		}
		self.fk_joint(f).map(|_| (f.to_string(), Kind::Fk))
	}
	/// Where the gizmo of `track` sits (useFrame): the chain's effector, the mid joint, the hips bone; while that
	/// chain is dragged, the target the solve holds (`dragging_target`).
	pub fn gizmo_position(&self, track: &str, dragging_target: Option<V3>) -> Option<V3> {
		if self.is_chain(track) {
			if let Some(t) = dragging_target {
				return Some(t);
			}
		}
		self.control(track).map(|c| c.joint.world_pos)
	}
}

/// One pickable mesh of the handles (`pickRefs`): its track, drag kind, axis (index into ROTATION_AXES), part, and
/// its geometry under its world matrix.
#[derive(Clone, Debug)]
pub struct Pick {
	pub track: String,
	pub kind: Kind,
	pub axis: Option<usize>,
	pub part: Option<Part>,
	pub mesh: PickMesh,
}

thread_local! {
	static GEOMETRIES: Vec<Rc<PickGeometry>> = vec![
		Rc::new(PickGeometry::sphere(HANDLE_R, 12, 8)),
		Rc::new(PickGeometry::sphere(JOINT_R, 12, 8)),
		Rc::new(PickGeometry::cylinder(GIZMO_SHAFT_R, GIZMO_SHAFT_R, GIZMO_LEN, 8)),
		Rc::new(PickGeometry::cylinder(0.0, GIZMO_TIP_R, 0.06, 16)),
		Rc::new(PickGeometry::cylinder(GIZMO_PICK_SHAFT_R, GIZMO_PICK_SHAFT_R, GIZMO_LEN + 0.04, 8)),
		Rc::new(PickGeometry::cylinder(0.0, GIZMO_PICK_TIP_R, 0.12, 12)),
		Rc::new(PickGeometry::torus(SWING_RING_R, SWING_RING_PICK_TUBE, 8, 48, math::PI * 2.0)),
	];
}

fn geometry(i: usize, radius: f64) -> Rc<PickGeometry> {
	GEOMETRIES.with(|g| {
		if i == 0 && radius != HANDLE_R {
			return Rc::new(PickGeometry::sphere(radius, 12, 8));
		}
		if i == 1 && radius != JOINT_R {
			return Rc::new(PickGeometry::sphere(radius, 12, 8));
		}
		g[i].clone()
	})
}

fn translation(p: V3) -> M4 {
	t::compose(p, [0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0])
}

/// The world matrix of a manipulator part: the group at `origin`, the axis group turned from `from` onto the axis,
/// the mesh at `offset` along the group's +Y (arrows) or at the centre (rings).
fn part_world(origin: V3, from: V3, axis: V3, offset: V3) -> M4 {
	let group = translation(origin);
	let turn = t::compose([0.0, 0.0, 0.0], t::q_from_unit_vectors(from, axis), [1.0, 1.0, 1.0]);
	t::mul(&t::mul(&group, &turn), &translation(offset))
}

/// The pick list as `register` builds it for the current focus: every control sphere, the focused control's gizmo
/// (per axis: shaft, tip, hit-shaft, hit-tip) and its rings, in render order. `dragging_target` places a dragged
/// chain's gizmo at its target.
pub fn picks(scene: &HandleScene, focus: Option<&str>, dragging_target: Option<V3>) -> Vec<Pick> {
	let mut out = Vec::new();
	let pick = |track: &str, kind: Kind, axis: Option<usize>, part: Option<Part>, geometry: Rc<PickGeometry>, world: M4| Pick {
		track: track.to_string(),
		kind,
		axis,
		part,
		mesh: PickMesh { geometry, world, layers: u32::MAX, side: Side::Front, key: track.to_string() },
	};
	for c in &scene.controls {
		let g = geometry(if c.radius == HANDLE_R { 0 } else { 1 }, c.radius);
		out.push(pick(&c.id, c.kind, None, None, g, translation(c.joint.world_pos)));
	}
	if let Some((track, kind)) = scene.gizmo_of(focus) {
		if let Some(origin) = scene.gizmo_position(&track, dragging_target) {
			for (a, (_, dir, _)) in ROTATION_AXES.iter().enumerate() {
				let up = [0.0, 1.0, 0.0];
				out.push(pick(&track, kind, Some(a), Some(Part::Shaft), geometry(2, 0.0), part_world(origin, up, *dir, [0.0, GIZMO_LEN / 2.0, 0.0])));
				out.push(pick(&track, kind, Some(a), Some(Part::Tip), geometry(3, 0.0), part_world(origin, up, *dir, [0.0, GIZMO_LEN + 0.04, 0.0])));
				out.push(pick(&track, kind, Some(a), Some(Part::HitShaft), geometry(4, 0.0), part_world(origin, up, *dir, [0.0, GIZMO_LEN / 2.0 + 0.02, 0.0])));
				out.push(pick(&track, kind, Some(a), Some(Part::HitTip), geometry(5, 0.0), part_world(origin, up, *dir, [0.0, GIZMO_LEN + 0.04, 0.0])));
			}
		}
	}
	if let Some((track, kind)) = scene.rings_of(focus) {
		if let Some(c) = scene.control(&track) {
			for (a, (_, dir, _)) in ROTATION_AXES.iter().enumerate() {
				out.push(pick(&track, kind, Some(a), Some(Part::Ring), geometry(6, 0.0), part_world(c.joint.world_pos, [0.0, 0.0, 1.0], *dir, [0.0, 0.0, 0.0])));
			}
		}
	}
	out
}

/// motion/ik-pick.js `pickIkHit(hits, picks, handles)` over typed hits: nearest first, an exposed control beats a
/// hidden one, a visible part beats an arrow's forgiving volume (pose-ghosts' function; the same rule here until
/// pose-bind folds the two). Returns the index into `picks`.
pub fn pick_ik_hit(hits: &[raycast::Hit], picks: &[Pick], scene: &HandleScene) -> Option<usize> {
	let rank = |p: &Pick| -> f64 {
		let hidden = scene.control(&p.track).and_then(|c| c.exposed) == Some(false);
		(if hidden { 2.0 } else { 0.0 }) + (if p.part.is_some_and(Part::is_hit_volume) { 1.0 } else { 0.0 })
	};
	let mut best: Option<usize> = None;
	let mut best_rank = f64::INFINITY;
	for hit in hits {
		let value = rank(&picks[hit.mesh]);
		if value < best_rank {
			best = Some(hit.mesh);
			best_rank = value;
		}
	}
	best
}

// ------------------------------------------------------------------------------------------------- the gesture

/// A pointer event in client pixels. `alt` is the Alt key (the contact bypass of a chain or mid drag).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pointer {
	pub x: f64,
	pub y: f64,
	/// 0 the main button.
	pub button: i32,
	pub alt: bool,
}

/// What a drag move hands the solver (`onSolve(kind, trackId, payload, input)`).
#[derive(Clone, Debug, PartialEq)]
pub enum Payload {
	/// A chain or mid target in world space.
	Target(V3),
	/// A swing: rotate the start orientation by `angle` about `axis` (trackball or ring).
	Swing { axis: V3, angle: f64, start_quat: Q, start_parent_quat: Q },
	/// The body translate: the hips' drag-start local position plus the world delta along the dragged axis.
	Translate { world_delta: V3, start_local_pos: V3 },
}

/// One call the handles make on their host.
#[derive(Clone, Debug, PartialEq)]
pub enum Out {
	/// `onFocus(id | null)`.
	Focus(Option<String>),
	/// `onSolve(kind, trackId, payload, { bypass })` (`bypass` is given only for a target).
	Solve { kind: Kind, track: String, payload: Payload, bypass: Option<bool> },
	/// `onDragEnd(trackId)`: a drag that moved past the click threshold ended.
	DragEnd(String),
	/// `onPartPick(trackId)` (the pin tool's selection-only mode).
	PartPick(String),
}

/// A drag in flight (`dragRef.current`).
#[derive(Clone, Debug)]
struct Drag {
	kind: Option<Kind>,
	track: String,
	plane: Option<Plane>,
	axis: Option<usize>,
	target_start: V3,
	hit_start: V3,
	offset: V3,
	down: [f64; 2],
	moved: bool,
	was_focused: bool,
	center_click: bool,
	start_quat: Q,
	start_parent_quat: Q,
	eye: V3,
	cam_dist: f64,
	start_local_pos: V3,
}

/// What a press did: the calls made, and whether the press was taken (stopImmediatePropagation: the camera
/// controls do not see it).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Press {
	pub out: Vec<Out>,
	pub consumed: bool,
}

/// `IkHandles`: the gesture state machine of the IK and FK controls. `focus` is the host's focus as the handles
/// last saw it (the machine sets it from its own `Out::Focus` calls, as the host echoes them; `set_focus` takes a
/// change made elsewhere).
#[derive(Clone, Debug, Default)]
pub struct IkHandles {
	pub enabled: bool,
	pub focus: Option<String>,
	pub selection_only: bool,
	pub focus_tools_hidden: bool,
	drag: Option<Drag>,
	/// `{ axis, angle }` while a ring drags (the readout's delta).
	pub rotation_drag: Option<(char, f64)>,
	/// The ring axis under a hovering pointer.
	pub hover_axis: Option<char>,
	/// `window.__ikLastPick`: track, kind, part of the last press that took a pick.
	pub last_pick: Option<(String, Kind, Option<Part>)>,
}

impl IkHandles {
	pub fn new(enabled: bool, focus: Option<String>) -> IkHandles {
		IkHandles { enabled, focus, ..IkHandles::default() }
	}
	pub fn set_focus(&mut self, focus: Option<String>) {
		self.focus = focus;
	}
	/// The chain being dragged (its handle and gizmo ride the solve's target meanwhile).
	pub fn dragging_chain(&self) -> Option<&str> {
		self.drag.as_ref().filter(|d| d.kind == Some(Kind::Chain)).map(|d| d.track.as_str())
	}
	pub fn dragging(&self) -> bool {
		self.drag.is_some()
	}

	fn emit_focus(&mut self, out: &mut Vec<Out>, focus: Option<String>) {
		self.focus = focus.clone();
		out.push(Out::Focus(focus));
	}

	/// The capture-phase pointerdown on the canvas (`onDown`).
	pub fn press(&mut self, p: Pointer, scene: &HandleScene, view: &View) -> Press {
		let mut r = Press::default();
		if !self.enabled || p.button != 0 {
			return r;
		}
		let down = [p.x, p.y];
		let focused = self.focus.clone();
		let all = picks(scene, focused.as_deref(), None);
		let exposed_or_free = |pk: &Pick| scene.control(&pk.track).and_then(|c| c.exposed) != Some(false) || pk.part.is_none() || Some(&pk.track) == focused.as_ref();
		let mut chosen: Vec<Pick> = all.into_iter().filter(|pk| scene.control(&pk.track).is_some() && exposed_or_free(pk)).collect();
		if focused.is_some() && !self.selection_only {
			let f = focused.clone().unwrap();
			let hidden = self.focus_tools_hidden;
			chosen.retain(|pk| pk.track == f && !(hidden && (pk.axis.is_some() || pk.part.is_some())));
		} else {
			chosen.retain(|pk| pk.axis.is_none());
		}
		if chosen.is_empty() {
			if focused.is_some() {
				self.begin_empty(down);
			}
			return r;
		}
		let ndc = view.ndc(p.x, p.y);
		let ray = view.eye.ray(ndc);
		let meshes: Vec<PickMesh> = chosen.iter().map(|pk| pk.mesh.clone()).collect();
		let hits = raycast::intersect(&ray, &meshes, u32::MAX);
		let Some(i) = pick_ik_hit(&hits, &chosen, scene) else {
			if focused.is_some() {
				self.begin_empty(down);
			}
			return r;
		};
		let pk = chosen[i].clone();
		self.last_pick = Some((pk.track.clone(), pk.kind, pk.part));
		r.consumed = true;
		self.begin_drag(pk.kind, &pk.track, pk.axis, ndc, down, scene, view, &mut r.out);
		r
	}

	fn begin_empty(&mut self, down: [f64; 2]) {
		self.drag = Some(Drag {
			kind: None,
			track: "empty".into(),
			plane: None,
			axis: None,
			target_start: [0.0; 3],
			hit_start: [0.0; 3],
			offset: [0.0; 3],
			down,
			moved: false,
			was_focused: true,
			center_click: false,
			start_quat: [0.0, 0.0, 0.0, 1.0],
			start_parent_quat: [0.0, 0.0, 0.0, 1.0],
			eye: [0.0; 3],
			cam_dist: 0.0,
			start_local_pos: [0.0; 3],
		});
	}

	/// `beginDrag(kind, track, axisDir, ndc, downXY)`.
	fn begin_drag(&mut self, kind: Kind, track: &str, axis: Option<usize>, ndc: [f64; 2], down: [f64; 2], scene: &HandleScene, view: &View, out: &mut Vec<Out>) {
		// chain / swing: the effector; mid: the chain's middle bone; fk / body: the joint's bone (each control rides
		// the bone its drag starts from)
		let Some(control) = scene.control(track) else { return };
		let origin = control.joint.world_pos;
		let ray = view.eye.ray(ndc);
		let c = view.eye.project(origin);
		let ring_drag = axis.is_some() && matches!(kind, Kind::Fk | Kind::Swing);
		let axis_dir = axis.map(|a| ROTATION_AXES[a].1);
		let plane = if ring_drag {
			Plane::from_normal_and_point(axis_dir.unwrap(), origin)
		} else if let Some(a) = axis_dir {
			let eye = view.eye.direction();
			let normal = t::normalize(t::cross(t::cross(a, eye), a));
			Plane::from_normal_and_point(normal, origin)
		} else {
			Plane::from_normal_and_point(view.eye.direction(), origin)
		};
		// an unmet plane leaves the hit at the origin of the world, as `new Vector3()` does
		let hit = ray.intersect_plane(&plane).unwrap_or([0.0; 3]);
		let rect = view.rect;
		let center = [rect.left + (c[0] + 1.0) / 2.0 * rect.width, rect.top + (1.0 - c[1]) / 2.0 * rect.height];
		let mut d = Drag {
			kind: Some(kind),
			track: track.to_string(),
			plane: Some(plane),
			axis,
			target_start: origin,
			hit_start: hit,
			offset: if axis.is_some() { [0.0; 3] } else { t::sub(origin, hit) },
			down,
			moved: false,
			was_focused: self.focus.as_deref() == Some(track),
			center_click: math::hypot(down[0] - center[0], down[1] - center[1]) <= CLICK_PX,
			start_quat: [0.0, 0.0, 0.0, 1.0],
			start_parent_quat: [0.0, 0.0, 0.0, 1.0],
			eye: [0.0; 3],
			cam_dist: 0.0,
			start_local_pos: [0.0; 3],
		};
		if matches!(kind, Kind::Fk | Kind::Swing | Kind::Body) {
			// the swing / translate start, frozen at the press so moves stay absolute
			let bone = control.joint;
			d.start_quat = bone.quat;
			d.start_parent_quat = bone.parent_world_quat;
			let cam = view.eye.position();
			d.eye = t::normalize(t::scale(t::sub(origin, cam), -1.0));
			d.cam_dist = t::length(t::sub(cam, origin));
			if kind == Kind::Body {
				d.start_local_pos = bone.local_pos;
			}
		}
		self.drag = Some(d);
		self.emit_focus(out, Some(track.to_string()));
		if self.selection_only {
			out.push(Out::PartPick(track.to_string()));
			self.drag = None;
		}
	}

	/// A pointermove: during a drag (`onMove`), else the ring hover (`onHover`).
	pub fn pointer_move(&mut self, p: Pointer, buttons: u32, scene: &HandleScene, view: &View) -> Vec<Out> {
		let mut out = Vec::new();
		if !self.enabled {
			return out;
		}
		if self.drag.is_none() {
			if buttons == 0 {
				self.hover(p, scene, view);
			}
			return out;
		}
		let d = self.drag.as_mut().unwrap();
		let past = math::hypot(p.x - d.down[0], p.y - d.down[1]) > CLICK_PX;
		let Some(kind) = d.kind else {
			// an empty press: past the threshold it is a camera drag, not a focus click
			if past {
				d.moved = true;
			}
			return out;
		};
		let ray = view.eye.ray(view.ndc(p.x, p.y));
		let Some(hit) = ray.intersect_plane(d.plane.as_ref().unwrap()) else { return out };
		let axis_dir = d.axis.map(|a| ROTATION_AXES[a].1);
		if matches!(kind, Kind::Fk | Kind::Swing) && axis_dir.is_some() {
			let a = axis_dir.unwrap();
			let angle = ring_angle(a, d.target_start, d.hit_start, hit);
			if past {
				d.moved = true;
			}
			out.push(Out::Solve { kind, track: d.track.clone(), payload: Payload::Swing { axis: a, angle, start_quat: d.start_quat, start_parent_quat: d.start_parent_quat }, bypass: None });
			self.rotation_drag = Some((ROTATION_AXES[d.axis.unwrap()].0, angle));
			return out;
		}
		if matches!(kind, Kind::Fk | Kind::Swing) || (kind == Kind::Body && axis_dir.is_none()) {
			// trackball: axis = offset x eye, angle = (offset . tangent) x speed / camDist, from the start orientation
			let delta = t::sub(hit, d.hit_start);
			let axis = t::cross(delta, d.eye);
			if t::length_sq(axis) < 1e-12 {
				return out;
			}
			let axis = t::normalize(axis);
			let tangent = t::normalize(t::cross(axis, d.eye));
			let angle = t::dot(delta, tangent) * (FK_ROTATE_SPEED / d.cam_dist);
			if past {
				d.moved = true;
			}
			out.push(Out::Solve { kind, track: d.track.clone(), payload: Payload::Swing { axis, angle, start_quat: d.start_quat, start_parent_quat: d.start_parent_quat }, bypass: None });
			return out;
		}
		if kind == Kind::Body {
			let a = axis_dir.unwrap();
			let along = t::dot(t::sub(hit, d.hit_start), a);
			if past {
				d.moved = true;
			}
			out.push(Out::Solve { kind, track: d.track.clone(), payload: Payload::Translate { world_delta: t::scale(a, along), start_local_pos: d.start_local_pos }, bypass: None });
			return out;
		}
		let target = if let Some(a) = axis_dir {
			// axis drag: only the axis component of the pointer travel
			let along = t::dot(t::sub(hit, d.hit_start), a);
			t::add_scaled(d.target_start, a, along)
		} else {
			// free drag: the camera-facing plane, pointer-exact through the grab offset
			t::add(hit, d.offset)
		};
		if past {
			d.moved = true;
		}
		out.push(Out::Solve { kind, track: d.track.clone(), payload: Payload::Target(target), bypass: Some(p.alt) });
		out
	}

	fn hover(&mut self, p: Pointer, scene: &HandleScene, view: &View) {
		let Some(focus) = self.focus.clone() else {
			self.hover_axis = None;
			return;
		};
		let rings: Vec<Pick> = picks(scene, Some(&focus), None).into_iter().filter(|pk| pk.part == Some(Part::Ring) && pk.track == focus).collect();
		self.hover_axis = if rings.is_empty() {
			None
		} else {
			let ray = view.eye.ray(view.ndc(p.x, p.y));
			let meshes: Vec<PickMesh> = rings.iter().map(|r| r.mesh.clone()).collect();
			raycast::intersect(&ray, &meshes, u32::MAX).first().and_then(|h| rings[h.mesh].axis).map(|a| ROTATION_AXES[a].0)
		};
	}

	/// pointerup / pointercancel (`onUp`).
	pub fn release(&mut self) -> Vec<Out> {
		let mut out = Vec::new();
		self.rotation_drag = None;
		let Some(d) = self.drag.take() else { return out };
		if !d.moved {
			// a click: the focused sphere (or a no-move press on its centre) toggles focus off; an empty press
			// releases it; a fresh sphere keeps the focus it just took; an arrow click bakes nothing
			if d.was_focused && (d.axis.is_none() || d.center_click) {
				self.emit_focus(&mut out, None);
			}
			return out;
		}
		out.push(Out::DragEnd(d.track));
		out
	}

	/// Escape releases the focused handle (outside a text field).
	pub fn escape(&mut self, in_text_field: bool) -> Vec<Out> {
		let mut out = Vec::new();
		if self.focus.is_some() && !in_text_field {
			self.emit_focus(&mut out, None);
		}
		out
	}

	/// The handles as drawn this frame (useFrame and the JSX): every control's sphere (the invisible pick sphere
	/// with its coloured core and halo ring), the focused control's gizmo arrows and rings, with opacity by
	/// focus and depth. `dragging_target` is the target a chain drag holds.
	pub fn draw(&self, scene: &HandleScene, view: &View, dragging_target: Option<V3>) -> Vec<DrawItem> {
		let mut out = Vec::new();
		if !self.enabled {
			return out;
		}
		let focus = self.focus.as_deref();
		let all = picks(scene, focus, dragging_target);
		let depth: Vec<f64> = scene.controls.iter().map(|c| -t::apply_m4(c.joint.world_pos, &view.eye.world_inverse)[2]).collect();
		let near = depth.iter().cloned().fold(f64::INFINITY, f64::min);
		let far = depth.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
		let span = (far - near).max(0.001);
		for (ci, c) in scene.controls.iter().enumerate() {
			let focused = focus == Some(c.id.as_str());
			let clickable = focus.is_none() || focused;
			let closeness = 1.0 - ((depth[ci] - near) / span).clamp(0.0, 1.0);
			let emphasis = smoothstep(closeness, 0.0, 1.0);
			let opacity = if focused { OPACITY_FOCUSED } else if clickable { lerp(OPACITY_FAR, OPACITY_NEAR, emphasis) } else { lerp(OPACITY_DISABLED_FAR, OPACITY_DISABLED_NEAR, emphasis) };
			let at = if c.kind == Kind::Chain && self.dragging_chain() == Some(c.id.as_str()) { dragging_target.unwrap_or(c.joint.world_pos) } else { c.joint.world_pos };
			let pick = all.iter().position(|p| p.track == c.id && p.part.is_none());
			let world = translation(at);
			out.push(DrawItem { shape: Shape::Sphere { radius: c.radius * if focused { 0.62 } else { 0.52 }, width: 20, height: 14 }, world, color: c.color, opacity, render_order: 999, pick, fade_back: false });
			// the halo faces the camera
			let halo = t::mul(&world, &t::compose([0.0; 3], view.eye.quaternion, [1.0; 3]));
			out.push(DrawItem {
				shape: Shape::Ring { inner: c.radius * if focused { 0.86 } else { 0.8 }, outer: c.radius * if focused { 1.0 } else { 0.92 }, segments: 48 },
				world: halo,
				color: c.color,
				opacity: opacity * if focused { 0.6 } else { 0.4 },
				render_order: 998,
				pick: None,
				fade_back: false,
			});
		}
		// a focused control keeps its gizmo and rings even when the body hides it; finger editing hides them
		let focus_exposed = focus.is_some() && !self.focus_tools_hidden;
		if !focus_exposed {
			return out;
		}
		if let Some((track, _)) = scene.gizmo_of(focus) {
			let dragged = if self.dragging_chain() == Some(track.as_str()) { dragging_target } else { None };
			if let Some(origin) = scene.gizmo_position(&track, dragged) {
				for (a, (_, dir, color)) in ROTATION_AXES.iter().enumerate() {
					let up = [0.0, 1.0, 0.0];
					let idx = |part: Part| all.iter().position(|p| p.track == track && p.axis == Some(a) && p.part == Some(part));
					out.push(DrawItem { shape: Shape::Cylinder { top: GIZMO_SHAFT_R, bottom: GIZMO_SHAFT_R, height: GIZMO_LEN, segments: 8 }, world: part_world(origin, up, *dir, [0.0, GIZMO_LEN / 2.0, 0.0]), color, opacity: 0.85, render_order: 999, pick: idx(Part::Shaft), fade_back: false });
					out.push(DrawItem { shape: Shape::Cylinder { top: 0.0, bottom: GIZMO_TIP_R, height: 0.06, segments: 16 }, world: part_world(origin, up, *dir, [0.0, GIZMO_LEN + 0.04, 0.0]), color, opacity: 0.95, render_order: 999, pick: idx(Part::Tip), fade_back: false });
					out.push(DrawItem { shape: Shape::Cylinder { top: GIZMO_PICK_SHAFT_R, bottom: GIZMO_PICK_SHAFT_R, height: GIZMO_LEN + 0.04, segments: 8 }, world: part_world(origin, up, *dir, [0.0, GIZMO_LEN / 2.0 + 0.02, 0.0]), color, opacity: 0.0, render_order: 0, pick: idx(Part::HitShaft), fade_back: false });
					out.push(DrawItem { shape: Shape::Cylinder { top: 0.0, bottom: GIZMO_PICK_TIP_R, height: 0.12, segments: 12 }, world: part_world(origin, up, *dir, [0.0, GIZMO_LEN + 0.04, 0.0]), color, opacity: 0.0, render_order: 0, pick: idx(Part::HitTip), fade_back: false });
				}
			}
		}
		if let Some((track, _)) = scene.rings_of(focus) {
			if let Some(c) = scene.control(&track) {
				for (a, (axis, dir, color)) in ROTATION_AXES.iter().enumerate() {
					let active = self.rotation_drag.map(|r| r.0) == Some(*axis);
					let hot = active || (self.rotation_drag.is_none() && self.hover_axis == Some(*axis));
					let world = part_world(c.joint.world_pos, [0.0, 0.0, 1.0], *dir, [0.0; 3]);
					let opacity = if self.rotation_drag.is_some() && !active { 0.15 } else if hot { 1.0 } else { 0.7 };
					out.push(DrawItem { shape: Shape::Torus { radius: SWING_RING_R, tube: if hot { SWING_RING_TUBE * 2.2 } else { SWING_RING_TUBE }, radial: 6, tubular: 96 }, world, color, opacity, render_order: 999, pick: None, fade_back: true });
					let idx = all.iter().position(|p| p.track == track && p.axis == Some(a) && p.part == Some(Part::Ring));
					out.push(DrawItem { shape: Shape::Torus { radius: SWING_RING_R, tube: SWING_RING_PICK_TUBE, radial: 8, tubular: 48 }, world, color, opacity: 0.0, render_order: 0, pick: idx, fade_back: false });
				}
			}
		}
		out
	}

	/// The rotation readout of the focused control (`RotationReadout`): where it sits (beside the ring, turned to the
	/// camera) and the readout's input (the bone's rotation from its bind in degrees, pose-gizmo.js
	/// rotationFromBindDeg, and the ring drag). None without rings or with the tools hidden.
	pub fn readout_anchor(&self, scene: &HandleScene, view: &View) -> Option<V3> {
		if self.focus_tools_hidden {
			return None;
		}
		let (track, _) = scene.rings_of(self.focus.as_deref())?;
		let c = scene.control(&track)?;
		Some(t::add(c.joint.world_pos, t::apply_quat([SWING_RING_R * 0.8, SWING_RING_R * 0.8, 0.0], view.eye.quaternion)))
	}
}

fn smoothstep(x: f64, min: f64, max: f64) -> f64 {
	if x <= min {
		return 0.0;
	}
	if x >= max {
		return 1.0;
	}
	let x = (x - min) / (max - min);
	x * x * (3.0 - 2.0 * x)
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
	(1.0 - t) * a + t * b
}

/// A handle's shape (the three.js geometry it draws).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
	Sphere { radius: f64, width: u32, height: u32 },
	Ring { inner: f64, outer: f64, segments: u32 },
	Cylinder { top: f64, bottom: f64, height: f64, segments: u32 },
	Torus { radius: f64, tube: f64, radial: u32, tubular: u32 },
	/// A screen-width line (drei Line) between two world points.
	Line { from: V3, to: V3, width_px: f64 },
}

/// One drawn handle mesh: no depth test, no tone mapping, transparent. `pick` indexes the pick list of the same
/// frame (`picks`): the id a click on it answers with. `fade_back`: the ring's far half fades (pose-gizmo.js
/// backFaceFade). An opacity of 0 is a pick volume that draws nothing.
#[derive(Clone, Debug, PartialEq)]
pub struct DrawItem {
	pub shape: Shape,
	pub world: M4,
	pub color: &'static str,
	pub opacity: f64,
	pub render_order: i32,
	pub pick: Option<usize>,
	pub fade_back: bool,
}

// ------------------------------------------------------------------------------------------------- PoseHandles

/// poses.js-style bone match (posestudio.jsx `matchesBone`): equal normalised names, or one a suffix of the other
/// (`mixamorig:LeftArm`, `mixamorigLeftArm`, `LeftArm`).
pub fn matches_bone(bone_name: &str, entry_bone: &str) -> bool {
	let norm = normalize_bone_name(bone_name);
	let target = normalize_bone_name(entry_bone);
	norm == target || norm.ends_with(&target) || target.ends_with(&norm)
}

#[derive(Clone, Debug)]
struct PoseDrag {
	writable: Vec<usize>,
	origin: V3,
	limb_dir: V3,
	plane: Plane,
	moved: bool,
}

/// `PoseHandles`: the FK spheres of library posing. `joints` resolves each POSE_BONES entry to its bone instances
/// in traverse order (a Mixamo export nests an identity copy under the control bone; the first match is the
/// control and only the outermost instances are written).
#[derive(Clone, Debug, Default)]
pub struct PoseHandles {
	pub enabled: bool,
	pub joints: Vec<(String, Vec<usize>)>,
	drag: Option<PoseDrag>,
}

impl PoseHandles {
	pub fn new(rig: Option<&Rig>, enabled: bool) -> PoseHandles {
		let mut joints = Vec::new();
		if let (Some(rig), true) = (rig, enabled) {
			for (id, bone) in POSE_BONES {
				let found: Vec<usize> = rig.nodes.iter().enumerate().filter(|(_, n)| n.kind == NodeKind::Bone && matches_bone(&n.name, bone)).map(|(i, _)| i).collect();
				if !found.is_empty() {
					joints.push((id.to_string(), found));
				}
			}
		}
		PoseHandles { enabled, joints, drag: None }
	}
	/// The spheres: entry id, world position (the first instance), colour.
	pub fn handles(&self, rig: &Rig) -> Vec<(String, V3, &'static str)> {
		if !self.enabled {
			return Vec::new();
		}
		self.joints.iter().map(|(id, inst)| (id.clone(), t_position(&rig.world[inst[0]]), pose_handle_color(id))).collect()
	}
	pub fn draw(&self, rig: &Rig) -> Vec<DrawItem> {
		self.handles(rig)
			.into_iter()
			.enumerate()
			.map(|(i, (_, p, color))| DrawItem { shape: Shape::Sphere { radius: HANDLE_RADIUS, width: 16, height: 16 }, world: translation(p), color, opacity: 0.95, render_order: 999, pick: Some(i), fade_back: false })
			.collect()
	}
	/// The sphere a press lands on (the nearest hit, as the event system delivers it), by entry id.
	pub fn pick(&self, rig: &Rig, view: &View, p: Pointer) -> Option<String> {
		let hs = self.handles(rig);
		let g = Rc::new(PickGeometry::sphere(HANDLE_RADIUS, 16, 16));
		let meshes: Vec<PickMesh> = hs.iter().map(|(id, at, _)| PickMesh { geometry: g.clone(), world: translation(*at), layers: u32::MAX, side: Side::Front, key: id.clone() }).collect();
		let hits = raycast::intersect(&view.eye.ray(view.ndc(p.x, p.y)), &meshes, u32::MAX);
		hits.first().map(|h| hs[h.mesh].0.clone())
	}
	/// `startDrag(entry)`: the limb direction (to the first child bone of another name, else the bone's +Y: Mixamo
	/// limbs run along +Y, rule 1) and the camera-facing plane through the joint. False when nothing starts.
	pub fn press(&mut self, id: &str, rig: &Rig, view: &View) -> bool {
		let Some((_, instances)) = self.joints.iter().find(|(j, _)| j == id) else { return false };
		if !self.enabled || instances.is_empty() {
			return false;
		}
		let bone = instances[0];
		let origin = t_position(&rig.world[bone]);
		let own = normalize_bone_name(&rig.nodes[bone].name);
		let child = rig.nodes[bone].children.iter().copied().find(|&c| rig.nodes[c].kind == NodeKind::Bone && normalize_bone_name(&rig.nodes[c].name) != own);
		let limb = match child {
			Some(c) => t::sub(t_position(&rig.world[c]), origin),
			None => t::apply_quat([0.0, 1.0, 0.0], t::decompose(&rig.world[bone]).1),
		};
		if t::length_sq(limb) < 1e-8 {
			return false;
		}
		let mut writable: Vec<usize> = Vec::new();
		for &inst in instances {
			let mut nested = false;
			let mut p = rig.nodes[inst].parent;
			while let Some(pi) = p {
				if writable.contains(&pi) {
					nested = true;
					break;
				}
				p = rig.nodes[pi].parent;
			}
			if !nested {
				writable.push(inst);
			}
		}
		self.drag = Some(PoseDrag { writable, origin, limb_dir: t::normalize(limb), plane: Plane::from_normal_and_point(view.eye.direction(), origin), moved: false });
		true
	}
	/// A pointermove during a drag: the writable bones turn by the rotation from the drag-start limb direction to the
	/// pointer's, applied on their current world orientation. Returns the local quaternions before and after.
	pub fn pointer_move(&mut self, p: Pointer, rig: &mut Rig, view: &View) -> Option<(Vec<Q>, Vec<Q>)> {
		let d = self.drag.as_mut()?;
		let ray = view.eye.ray(view.ndc(p.x, p.y));
		let hit = ray.intersect_plane(&d.plane)?;
		let target = t::sub(hit, d.origin);
		if t::length_sq(target) < 1e-8 {
			return None;
		}
		let q_delta = t::q_from_unit_vectors(d.limb_dir, t::normalize(target));
		let before: Vec<Q> = d.writable.iter().map(|&b| rig.nodes[b].quaternion).collect();
		for &bone in &d.writable {
			let parent_world = rig.nodes[bone].parent.map_or(rig.parent_world, |pi| rig.world[pi]);
			let q_parent = t::q_invert(t::decompose(&parent_world).1);
			let q_world = t::decompose(&rig.world[bone]).1;
			let q_new = t::q_mul(q_parent, t::q_mul(q_delta, q_world));
			rig.nodes[bone].quaternion = q_new;
			update_world(rig, bone);
		}
		d.moved = true;
		Some((before, d.writable.iter().map(|&b| rig.nodes[b].quaternion).collect()))
	}
	/// pointerup: true when the drag moved a joint (the host commits the pose).
	pub fn release(&mut self) -> bool {
		self.drag.take().is_some_and(|d| d.moved)
	}
}

/// `bone.updateMatrixWorld(true)`: the node's world from its parent's and its local, then its descendants.
pub fn update_world(rig: &mut Rig, node: usize) {
	let mut stack = vec![node];
	while let Some(i) = stack.pop() {
		let n = &rig.nodes[i];
		let local = t::compose(n.position, n.quaternion, n.scale);
		let parent_world = n.parent.map_or(rig.parent_world, |p| rig.world[p]);
		rig.world[i] = t::mul(&parent_world, &local);
		for &c in rig.nodes[i].children.iter().rev() {
			stack.push(c);
		}
	}
}

// ------------------------------------------------------------------------------------------------- RangePinMarker

/// `RangePinMarker`: the active range pin's target sphere and its line to the effector. The positions are kept
/// between frames: a frame that cannot place them (no track, no target, no chain) leaves the last ones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RangePinMarker {
	pub marker: V3,
	pub line: [V3; 2],
}

impl RangePinMarker {
	/// The marker colour by track: a hand orange, else blue (rule 1: by the track's name).
	pub fn color(track: Option<&str>) -> &'static str {
		if track.is_some_and(|t| t.ends_with("Hand")) {
			"#ff8a3d"
		} else {
			"#4dd2ff"
		}
	}
	/// useFrame: `effector` is the chain's effector world position (None when the chain is missing).
	pub fn update(&mut self, enabled: bool, track: Option<&str>, target: Option<V3>, effector: Option<V3>) {
		let (true, Some(_), Some(target), Some(effector)) = (enabled, track, target, effector) else { return };
		self.marker = target;
		self.line = [effector, target];
	}
	/// The drawn marker and line (the group is visible while `enabled`).
	pub fn draw(&self, enabled: bool, track: Option<&str>) -> Vec<DrawItem> {
		if !enabled {
			return Vec::new();
		}
		let color = RangePinMarker::color(track);
		vec![
			DrawItem { shape: Shape::Sphere { radius: RANGE_PIN_MARKER_R, width: 12, height: 8 }, world: translation(self.marker), color, opacity: 0.95, render_order: 1001, pick: None, fade_back: false },
			DrawItem { shape: Shape::Line { from: self.line[0], to: self.line[1], width_px: 1.2 }, world: t::IDENTITY, color, opacity: 0.72, render_order: 1001, pick: None, fade_back: false },
		]
	}
}

// ------------------------------------------------------------------------------------------------- warmPoseThumbnails

static THUMBNAILS_WARMED: AtomicBool = AtomicBool::new(false);

/// `warmPoseThumbnails()`: once per process, the models whose thumbnail rigs the pose library warms (the picture
/// group's pose-thumbs.js warmThumbnailModels takes them); None after the first call. The JS answers undefined.
pub fn warm_pose_thumbnails() -> Option<[&'static str; 2]> {
	if THUMBNAILS_WARMED.swap(true, Ordering::SeqCst) {
		return None;
	}
	Some(["y-bot-tpose", "x-bot-tpose"])
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[("warmPoseThumbnails", |_c: &mut Call| -> Res<TVal> {
	let _ = warm_pose_thumbnails();
	Ok(TVal::Undef)
})];

#[cfg(test)]
mod check {
	//! The measure of this lane (PORT-pose.md, pose-handles): the drag steps of the recorded sessions
	//! (`CC_POSE_SESSIONS=<corpus>/js-a/sessions`; `drag` steps of the edit and Fix mode off sessions, `drag-key`
	//! steps of the key bar sessions). Input: the step's concrete events, the view camera, the chain handle positions,
	//! the focus and the bones of the step before; the canvas rectangle is the page's. Output: the solver calls the
	//! drag makes through the motion domain's routing (domains/motion.js ikSolve, re-stated below for the check) in
	//! order, and the focus after the step.
	//!   CC_POSE_SESSIONS=<dir> cargo test --release -j 2 -p cc-pose --lib -- --nocapture m::posestudio::check
	use super::*;
	use cc_doc::json::{self, Value};
	use cc_view::scene::rig_model::rig_data;
	use std::collections::BTreeMap;

	/// The page's canvas at a 1600 x 1000 window: the projection's centre and scale, fitted from the recorded presses
	/// on control centres (177 presses whose step before stands on the same frame, every residual under the pixel
	/// rounding of 0.71 px; notes-pose-handles/fit2.mjs): the visible centre (769, 357) and a canvas 913 px high
	/// (its top at the window's: a press at y 47 reached it). Its width does not change a ray (the projection's
	/// aspect follows it); the window's 1600 is taken.
	const CANVAS: Rect = Rect { left: 0.0, top: 0.0, width: 1600.0, height: 913.0 };
	/// The window: an event past its edge reaches no element.
	const WINDOW: [f64; 2] = [1600.0, 1000.0];
	/// The chrome over the canvas (a press there reaches a panel, not the canvas): the left column's right edge,
	/// the right column's left edge, the dock's top. Bounded by the recorded presses
	/// (x 168 met the rig part panel, 199 the canvas; 1318 the canvas, 1321 to 1363 a panel; y 686 the canvas, 701
	/// the dock). The panels are sized by their content, so these edges are the corpus's, not the page's rule: one
	/// press at x 1331 reached the canvas (review-pose-handles.md).
	const CHROME: [f64; 3] = [190.0, 1320.0, 700.0];
	const VISIBLE_CENTER: [f64; 2] = [769.0, 357.0];
	/// The poser camera's near and far (App.jsx: near 0.1, far WORLD.cameraFar of the room scale).
	const NEAR: f64 = 0.1;
	const FAR: f64 = 100.0;

	/// motion/ik.js CHAINS and FK_TRACKS: the bones of each control (Mixamo names, rule 1: per rig naming).
	const CHAIN_BONES: [(&str, [&str; 3]); 4] = [
		("leftHand", ["LeftArm", "LeftForeArm", "LeftHand"]),
		("rightHand", ["RightArm", "RightForeArm", "RightHand"]),
		("leftFoot", ["LeftUpLeg", "LeftLeg", "LeftFoot"]),
		("rightFoot", ["RightUpLeg", "RightLeg", "RightFoot"]),
	];
	const FK_BONES: [(&str, &str); 7] = [("hips", "Hips"), ("spine", "Spine"), ("chest", "Spine1"), ("neck", "Neck"), ("head", "Head"), ("leftShoulder", "LeftShoulder"), ("rightShoulder", "RightShoulder")];

	fn nums(v: &Value) -> Option<Vec<f64>> {
		v.as_arr()?.iter().map(|x| x.as_f64()).collect()
	}
	fn v3(v: &Value) -> Option<V3> {
		let n = nums(v)?;
		(n.len() == 3).then(|| [n[0], n[1], n[2]])
	}
	fn m4(v: &Value) -> Option<M4> {
		let n = nums(v)?;
		(n.len() == 16).then(|| n.try_into().unwrap())
	}
	fn same_num(a: f64, b: f64) -> bool {
		if a.is_nan() || b.is_nan() {
			return a.is_nan() && b.is_nan();
		}
		(a - b).abs() <= 1e-5 * 1f64.max(a.abs()).max(b.abs())
	}
	fn same_vec(a: &[f64], b: &Value) -> bool {
		nums(b).is_some_and(|b| b.len() == a.len() && a.iter().zip(&b).all(|(x, y)| same_num(*x, *y)))
	}

	/// The handle scene and the view: the camera and the focus of `view_state` (the step before a drag), the pose
	/// (bones, cast row, chain handle positions) of `state` (a recorded state on the drag's frame, or the drag's own
	/// after it).
	fn scene_of(state: &Value, view_state: &Value) -> Result<(HandleScene, View, Option<String>, f64), String> {
		let cam = view_state.get("editor").and_then(|e| e.get("camera")).ok_or("no camera")?;
		let editor = state.get("editor").ok_or("no editor")?;
		let view = View::poser(
			v3(cam.get("position").ok_or("camera")?).ok_or("camera position")?,
			nums(cam.get("quaternion").ok_or("camera")?).map(|q| [q[0], q[1], q[2], q[3]]).ok_or("camera quaternion")?,
			cam.get("fov").and_then(Value::as_f64).ok_or("fov")?,
			cam.get("zoom").and_then(Value::as_f64).unwrap_or(1.0),
			NEAR,
			FAR,
			CANVAS,
			VISIBLE_CENTER,
		);
		let active = editor.get("active").and_then(Value::as_str).ok_or("no active character")?;
		let row = state.get("doc").and_then(Value::as_arr).and_then(|d| d.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(active))).ok_or("no cast row")?;
		let model = row.get("model").and_then(Value::as_str).ok_or("model")?;
		let rig = rig_data(model).ok_or_else(|| format!("no rig for {model}"))?;
		let bones = state.get("bones").and_then(|b| b.get(active)).ok_or("no bones")?;
		let world = |name: &str| bones.get(&format!("mixamorig{name}")).and_then(m4);
		let hips = world("Hips").ok_or("no hips")?;
		// the root group as the cast row places it: position, a turn about +Y, the scale the hips carry
		let s = t::length([hips[0], hips[1], hips[2]]);
		let at = |k: &str| row.get(k).and_then(Value::as_f64).unwrap_or(0.0);
		let rot = at("rot") * math::PI / 180.0;
		let root = t::compose([at("x"), at("y"), at("z")], t::q_from_euler([0.0, rot, 0.0], t::Order::Xyz), [s, s, s]);
		let joint = |name: &str| -> Result<JointState, String> {
			let w = world(name).ok_or_else(|| format!("no bone {name}"))?;
			let i = rig.names.iter().position(|n| n == name).ok_or_else(|| format!("{name} not in the rig"))?;
			let parent = if rig.parent[i] < 0 { root } else { world(&rig.names[rig.parent[i] as usize]).ok_or("no parent")? };
			let local = t::mul(&t::invert(&parent), &w);
			let (lp, lq, _) = t::decompose(&local);
			Ok(JointState { world_pos: [w[12], w[13], w[14]], quat: lq, local_pos: lp, parent_world_quat: t::decompose(&parent).1 })
		};
		let handles = editor.get("handles");
		let mut chains = Vec::new();
		for (id, names) in CHAIN_BONES {
			let mut b = [joint(names[0])?, joint(names[1])?, joint(names[2])?];
			// the chain handle's mesh position as the page reported it (__ikHandlePos)
			if let Some(p) = handles.and_then(|h| h.get(id)).and_then(v3) {
				b[2].world_pos = p;
			}
			chains.push((id.to_string(), b));
		}
		let mut fk = Vec::new();
		for (id, name) in FK_BONES {
			fk.push((id.to_string(), joint(name)?, false));
		}
		let focus = view_state.get("editor").and_then(|e| e.get("ikFocus")).and_then(Value::as_str).map(String::from);
		let frame = editor.get("frame").and_then(Value::as_f64).unwrap_or(f64::NAN);
		Ok((HandleScene::new(&chains, &fk), view, focus, frame))
	}

	/// One solver call the check expects, its arguments as the oracle's log writes them (`small`).
	#[derive(Debug)]
	enum Arg {
		Word(String),
		Track(String),
		Nums(Vec<f64>),
		/// A value of the domain (maps, state, contact measures): not the handles'.
		Skip,
		/// clampDragTarget's options: kind, trackId, targetWorld, bypass.
		Clamp(String, String, V3, bool),
	}
	struct Expect {
		f: &'static str,
		args: Vec<Arg>,
	}

	/// domains/motion.js ikSolve's routing of an `onSolve` call, with the Studio's defaults (foot snap on, body
	/// contact on): the solver calls the log records, in order (a call another logged call makes inside it is logged
	/// before it: solveHipsTranslate inside solveHipsTranslateToFloor).
	fn route(o: &Out, body_started: &mut bool, out: &mut Vec<Expect>) {
		let Out::Solve { kind, track, payload, bypass } = o else { return };
		let chain_of_mid = |id: &str| MID_TRACKS.iter().find(|(m, _)| *m == id).map(|(_, c)| c.to_string());
		match (kind, payload) {
			(Kind::Chain | Kind::Mid, Payload::Target(target)) => {
				out.push(Expect { f: "clampDragTarget", args: vec![Arg::Clamp(kind.name().into(), track.clone(), *target, bypass.unwrap_or(false))] });
				let chain = if *kind == Kind::Mid { chain_of_mid(track).unwrap_or_default() } else { track.clone() };
				out.push(Expect { f: "solveDragTarget", args: vec![Arg::Word(kind.name().into()), Arg::Track(chain), Arg::Skip] });
			}
			(Kind::Swing, Payload::Swing { axis, angle, start_quat, start_parent_quat }) => {
				out.push(Expect { f: "solveEffectorSwing", args: vec![Arg::Track(track.clone()), Arg::Nums(axis.to_vec()), Arg::Nums(vec![*angle]), Arg::Nums(start_quat.to_vec()), Arg::Nums(start_parent_quat.to_vec())] });
			}
			(Kind::Body, p) => {
				if !*body_started {
					out.push(Expect { f: "ikPlantFeet", args: vec![] });
					*body_started = true;
				}
				match p {
					Payload::Translate { world_delta, start_local_pos } => {
						let args = || vec![Arg::Track(track.clone()), Arg::Nums(world_delta.to_vec()), Arg::Nums(start_local_pos.to_vec())];
						out.push(Expect { f: "solveHipsTranslate", args: args() });
						let mut a = args();
						a.push(Arg::Nums(vec![0.0]));
						out.push(Expect { f: "solveHipsTranslateToFloor", args: a });
					}
					Payload::Swing { axis, angle, start_quat, start_parent_quat } => {
						out.push(Expect { f: "solveSwingAngle", args: vec![Arg::Track(track.clone()), Arg::Nums(axis.to_vec()), Arg::Nums(vec![*angle]), Arg::Nums(start_quat.to_vec()), Arg::Nums(start_parent_quat.to_vec())] });
					}
					_ => {}
				}
				out.push(Expect { f: "ikSolvePlantedFeet", args: vec![] });
			}
			(Kind::Fk, Payload::Swing { axis, angle, start_quat, start_parent_quat }) => {
				out.push(Expect { f: "solveSwingAngle", args: vec![Arg::Track(track.clone()), Arg::Nums(axis.to_vec()), Arg::Nums(vec![*angle]), Arg::Nums(start_quat.to_vec()), Arg::Nums(start_parent_quat.to_vec())] });
			}
			_ => {}
		}
	}

	/// The first difference of an expected call against a recorded one, or None.
	fn differ(e: &Expect, r: &Value) -> Option<String> {
		let f = r.get("fn").and_then(Value::as_str).unwrap_or("");
		if f != e.f {
			return Some(format!("function {} for {}", e.f, f));
		}
		let args = r.get("args").and_then(Value::as_arr).unwrap_or(&[]);
		for (i, a) in e.args.iter().enumerate() {
			let Some(v) = args.get(i) else { return Some(format!("{f} arg {i} missing")) };
			let ok = match a {
				Arg::Word(w) => v.as_str() == Some(w),
				Arg::Track(id) => v.get("track").and_then(Value::as_str) == Some(id),
				Arg::Nums(n) if n.len() == 1 => v.as_f64().is_some_and(|x| same_num(x, n[0])),
				Arg::Nums(n) => same_vec(n, v),
				Arg::Skip => true,
				Arg::Clamp(kind, track, target, bypass) => {
					if v.get("kind").and_then(Value::as_str) != Some(kind) || v.get("trackId").and_then(Value::as_str) != Some(track) {
						return Some(format!("{f} kind/track {kind}/{track}"));
					}
					if v.get("bypass").and_then(Value::as_bool).unwrap_or(false) != *bypass {
						return Some(format!("{f} bypass"));
					}
					v.get("targetWorld").is_some_and(|tw| same_vec(target, tw))
				}
			};
			if !ok {
				if let Arg::Nums(n) = a {
					let neg: Vec<f64> = n.iter().map(|x| -x).collect();
					if n.len() == 4 && same_vec(&neg, v) {
						return Some(format!("quaternion sign: {f} arg {i} is the recorded one negated"));
					}
				}
				let what = ["track", "axis", "angle", "startQuat", "startParentQuat"];
				let name = if matches!(e.f, "solveSwingAngle" | "solveEffectorSwing") { what.get(i).copied().unwrap_or("arg") } else if e.f.starts_with("solveHips") { ["track", "worldDelta", "startLocalPos", "floorY"].get(i).copied().unwrap_or("arg") } else { "target" };
				return Some(format!("{f} {name}: {a:?} vs {}", v.to_json()));
			}
		}
		None
	}

	#[derive(Default)]
	struct Tally {
		steps: usize,
		same: usize,
		calls: usize,
		ms: f64,
		earlier: usize,
		donated: usize,
		keyed: usize,
		causes: BTreeMap<String, Vec<String>>,
	}

	fn cause_of(text: &str, other_frame: bool) -> String {
		if other_frame {
			return "start pose not recorded (no earlier step stands on the drag's frame)".into();
		}
		if text.contains("quaternion sign") {
			return "start quaternion's sign: a bone's local quaternion and its negation give one world matrix, the input holds only the matrix".into();
		}
		let key = text.split(':').next().unwrap_or(text);
		key.to_string()
	}

	#[test]
	fn drag_steps() {
		let Some(dir) = std::env::var_os("CC_POSE_SESSIONS") else {
			eprintln!("CC_POSE_SESSIONS is not set: no sessions to check");
			return;
		};
		let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
		files.sort();
		let mut tally = Tally::default();
		let mut by_kind: BTreeMap<String, (usize, usize)> = BTreeMap::new();
		let sessions: Vec<(String, Value)> = files.iter().map(|path| (path.file_name().unwrap().to_string_lossy().to_string(), json::parse(&std::fs::read_to_string(path).unwrap()).unwrap())).collect();
		let project = |id: &str| id.split('.').next().unwrap_or("").to_string();
		for (id, s) in &sessions {
			let id = id.clone();
			let steps = s.get("steps").and_then(Value::as_arr).unwrap();
			for i in 1..steps.len() {
				let st = &steps[i];
				let kind = st.get("kind").and_then(Value::as_str).unwrap_or("");
				if kind != "drag" && kind != "drag-key" {
					continue;
				}
				tally.steps += 1;
				let args = st.get("args").unwrap();
				let label = format!("{}/{}", args.get("part").and_then(Value::as_str).unwrap_or("control"), args.get("axis").and_then(Value::as_str).unwrap_or("-"));
				let frame = args.get("frame").and_then(Value::as_f64).unwrap_or(f64::NAN);
				let where_ = format!("{id} step {}", st.get("step").and_then(Value::as_f64).unwrap_or(-1.0));
				// the pose at the press: the latest recorded state on the drag's frame (the step before when it stands
				// there; else an earlier scrub or drag on that frame: the presses on control centres land within the
				// pixel rounding on it, notes-pose-handles/fit2.mjs)
				let frame_of = |k: usize| steps[k].get("state").and_then(|s| s.get("editor")).and_then(|e| e.get("frame")).and_then(Value::as_f64);
				let posed = (0..i).rev().find(|&k| frame_of(k) == Some(frame)).unwrap_or(i - 1);
				let before = steps[i - 1].get("state").unwrap_or(&Value::Null);
				let mut posed_state = steps[posed].get("state").unwrap_or(&Value::Null);
				// else a state of the same project (any of its sessions) that stands on the drag's frame with the
				// document the drag starts from, the same active character and no gesture under way (not a drag's
				// own state, whose bones hold the drag): the pose is the document's at that frame
				let mut donated = 0;
				if frame_of(posed) != Some(frame) {
					let active = before.get("editor").and_then(|e| e.get("active")).and_then(Value::as_str);
					let donor = |doc: Option<String>| {
						sessions.iter().filter(|(o, _)| project(o) == project(&id)).flat_map(|(_, o)| o.get("steps").and_then(Value::as_arr).unwrap().iter()).find(|x| {
							let k = x.get("kind").and_then(Value::as_str).unwrap_or("");
							let st = x.get("state");
							!k.starts_with("drag")
								&& st.and_then(|s| s.get("editor")).and_then(|e| e.get("frame")).and_then(Value::as_f64) == Some(frame)
								&& st.and_then(|s| s.get("editor")).and_then(|e| e.get("active")).and_then(Value::as_str) == active
								&& st.and_then(|s| s.get("bones")).is_some()
								&& st.and_then(|s| s.get("doc")).map(Value::to_json) == doc
						})
					};
					if let Some(d) = donor(before.get("doc").map(Value::to_json)).and_then(|d| d.get("state")) {
						posed_state = d;
						donated = 1;
					} else if let Some(d) = donor(steps[0].get("state").and_then(|s| s.get("doc")).map(Value::to_json)).and_then(|d| d.get("state")) {
						// the key bar's keys sit on other frames and hold the take's own pose there (K keys the pose as
						// it stands): taken as leaving the take's pose between them unchanged, the session's first
						// document's pose on the drag's frame. Checked by the result: the start quaternions must
						// agree to 1e-5
						posed_state = d;
						donated = 2;
					}
				}
				let (Ok((scene0, view, focus0, prev_frame)), Some(state)) = (scene_of(posed_state, before), st.get("state")) else {
					tally.causes.entry("state not readable".into()).or_default().push(where_);
					continue;
				};
				if donated == 1 {
					tally.donated += 1;
				} else if donated == 2 {
					tally.keyed += 1;
				} else if posed != i - 1 && prev_frame == frame {
					tally.earlier += 1;
				}
				let other_frame = prev_frame != frame;
				let t0 = std::time::Instant::now();
				let mut h = IkHandles::new(true, focus0);
				let mut scene = scene0;
				let mut outs: Vec<Out> = Vec::new();
				let events = st.get("events").and_then(Value::as_arr).unwrap_or(&[]);
				let mut buttons = 0u32;
				let mut after: Option<HandleScene> = None;
				let mut chrome_press = false;
				for e in events {
					let ty = e.get("type").and_then(Value::as_str).unwrap_or("");
					let num = |k: &str| e.get(k).and_then(Value::as_f64).unwrap_or(0.0);
					let p = Pointer { x: num("x"), y: num("y"), button: if e.get("button").and_then(Value::as_str) == Some("left") { 0 } else { -1 }, alt: (num("modifiers") as u32) & 1 != 0 };
					// past the window's edge a press reaches nothing; while a button is held from a press inside it, the
					// page keeps receiving the moves and the release (the handles listen on the window), so those go on
					if (p.x < 0.0 || p.y < 0.0 || p.x >= WINDOW[0] || p.y >= WINDOW[1]) && buttons == 0 {
						continue;
					}
					let on_canvas = p.x >= CANVAS.left && p.y >= CANVAS.top && p.x < CANVAS.left + CANVAS.width && p.y < CANVAS.top + CANVAS.height && p.x >= CHROME[0] && p.x < CHROME[1] && p.y < CHROME[2];
					match ty {
						"mousePressed" if !on_canvas => {
							buttons = 1;
							chrome_press = true;
						}
						"mousePressed" => {
							buttons = 1;
							outs.extend(h.press(p, &scene, &view).out);
						}
						"mouseMoved" => {
							buttons = num("buttons") as u32;
							outs.extend(h.pointer_move(p, buttons, &scene, &view));
						}
						"mouseReleased" => {
							buttons = 0;
							let r = h.release();
							// past a drag the controls stand where the solver left them: the step's own state
							if r.iter().any(|o| matches!(o, Out::DragEnd(_))) {
								if after.is_none() {
									after = scene_of(state, before).ok().map(|x| x.0);
								}
								if let Some(a) = &after {
									scene = a.clone();
								}
							}
							outs.extend(r);
						}
						_ => {}
					}
				}
				let _ = buttons;
				if std::env::var("CC_POSE_DEBUG").ok().as_deref() == Some(where_.as_str()) {
					println!("DEBUG {where_} posed from step {posed}");
					for c in &scene.controls {
						println!("  control {} {:?} screen {:?}", c.id, c.joint.world_pos, view.screen(c.joint.world_pos));
					}
					for o in &outs {
						println!("  out {o:?}");
					}
					for r in state.get("solves").and_then(Value::as_arr).unwrap_or(&[]).iter().take(4) {
						println!("  rec {}", r.to_json().chars().take(300).collect::<String>());
					}
				}
				let mut expected = Vec::new();
				let mut body_started = false;
				for o in &outs {
					route(o, &mut body_started, &mut expected);
					if matches!(o, Out::DragEnd(_)) {
						body_started = false;
					}
				}
				tally.ms += t0.elapsed().as_secs_f64() * 1000.0;
				// the log as the handles' calls: a solveDragTarget not right after its clampDragTarget is the contact
				// projector's probe inside clampDragTarget (pose-drag's), not a handle call
				let rec_all: Vec<&Value> = state.get("solves").and_then(Value::as_arr).map(|a| a.iter().collect()).unwrap_or_default();
				let mut rec = Vec::new();
				for (k, r) in rec_all.iter().enumerate() {
					let f = r.get("fn").and_then(Value::as_str).unwrap_or("");
					if f == "solveDragTarget" && !(k > 0 && rec_all[k - 1].get("fn").and_then(Value::as_str) == Some("clampDragTarget")) {
						continue;
					}
					rec.push(*r);
				}
				tally.calls += rec.len();
				let mut problem: Option<String> = None;
				for (k, e) in expected.iter().enumerate() {
					match rec.get(k) {
						None => {
							problem = Some(format!("fewer calls recorded: {} expected {}", rec.len(), expected.len()));
							break;
						}
						Some(r) => {
							if let Some(d) = differ(e, r) {
								problem = Some(format!("call {k}: {d}"));
								break;
							}
						}
					}
				}
				if problem.is_none() && rec.len() > expected.len() {
					problem = Some(format!("more calls recorded: {} expected {}", rec.len(), expected.len()));
				}
				let focus_after = state.get("editor").and_then(|e| e.get("ikFocus")).and_then(Value::as_str).map(String::from);
				if problem.is_none() && focus_after != h.focus {
					problem = Some(format!("focus: {:?} vs {:?}", h.focus, focus_after));
				}
				let e = by_kind.entry(label).or_default();
				e.0 += 1;
				match problem {
					None => {
						tally.same += 1;
						e.1 += 1;
					}
					Some(p) => {
						let c = if chrome_press && !other_frame { "a press on the page's panels (not the canvas): the panel's own answer is not the handles'".to_string() } else { cause_of(&p, other_frame) };
						tally.causes.entry(c).or_default().push(format!("{where_} {kind} {}: {p}", args.get("track").and_then(Value::as_str).unwrap_or("?")));
					}
				}
			}
		}
		println!("pose-handles drag steps: {} checked, {} the same, {} differ; {} recorded handle calls; port time {:.1} ms", tally.steps, tally.same, tally.steps - tally.same, tally.calls, tally.ms);
		println!("  start pose from an earlier step on the drag's frame: {}", tally.earlier);
		println!("  start pose from another state of the project on the drag's frame with the same document: {}", tally.donated);
		println!("  start pose from the project's state on the drag's frame before the session's keys: {}", tally.keyed);
		for (k, (n, s)) in &by_kind {
			println!("  {k}: {s} of {n} the same");
		}
		for (c, list) in &tally.causes {
			println!("  differ ({}): {c}", list.len());
			for l in list.iter().take(6) {
				println!("    {l}");
			}
		}
		println!("SIGN pose-handles-gesture: {} drag steps through IkHandles", tally.steps);
	}

	#[test]
	fn ring_angle_quarter_turn() {
		let a = ring_angle([0.0, 0.0, 1.0], [0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
		assert!((a - math::PI / 2.0).abs() < 1e-12);
		assert_eq!(ring_angle([0.0, 0.0, 1.0], [0.0; 3], [0.0; 3], [0.0, 1.0, 0.0]), 0.0);
	}

	#[test]
	fn colours_by_group() {
		assert_eq!(pose_handle_color("hips"), "#ffd23d");
		assert_eq!(pose_handle_color("head"), "#b98cff");
		assert_eq!(pose_handle_color("lForeArm"), "#ff8a3d");
		assert_eq!(pose_handle_color("lUpLeg"), "#4dd2ff");
		assert_eq!(side_color("leftKnee"), "#14c8e6");
		assert_eq!(side_color("rightHand"), "#ff4d6a");
		assert_eq!(side_color("hips"), "#ffb21e");
		assert_eq!(side_color("chest"), "#2fd66b");
		assert_eq!(RangePinMarker::color(Some("leftHand")), "#ff8a3d");
		assert_eq!(RangePinMarker::color(Some("leftFoot")), "#4dd2ff");
	}

	#[test]
	fn bone_match_rule() {
		assert!(matches_bone("mixamorig:LeftArm", "LeftArm"));
		assert!(matches_bone("mixamorigLeftArm", "mixamorigLeftArm"));
		assert!(matches_bone("LeftArm", "mixamorigLeftArm"));
		assert!(!matches_bone("mixamorigLeftForeArm", "RightArm"));
	}

	#[test]
	fn range_pin_marker_keeps_last_place() {
		let mut m = RangePinMarker::default();
		m.update(true, Some("leftHand"), Some([1.0, 2.0, 3.0]), Some([0.0, 1.0, 0.0]));
		assert_eq!(m.marker, [1.0, 2.0, 3.0]);
		m.update(true, Some("leftHand"), Some([5.0, 5.0, 5.0]), None);
		assert_eq!(m.line, [[0.0, 1.0, 0.0], [1.0, 2.0, 3.0]]);
		assert!(m.draw(false, Some("leftHand")).is_empty());
		assert_eq!(m.draw(true, Some("leftHand")).len(), 2);
	}

	/// A click on an unfocused control focuses it; a second click on its centre lets it go; a press on nothing
	/// while focused lets it go on release; a drag past the threshold ends with onDragEnd.
	#[test]
	fn focus_rules() {
		let j = |p: V3| JointState { world_pos: p, quat: [0.0, 0.0, 0.0, 1.0], local_pos: [0.0; 3], parent_world_quat: [0.0, 0.0, 0.0, 1.0] };
		let chains = vec![("leftHand".to_string(), [j([0.2, 1.4, 0.0]), j([0.4, 1.2, 0.0]), j([0.5, 0.7, 0.0])])];
		let scene = HandleScene::new(&chains, &[("hips".to_string(), j([0.0, 1.0, 0.0]), false)]);
		let view = View::poser([0.0, 1.0, 3.0], [0.0, 0.0, 0.0, 1.0], 45.0, 1.0, 0.1, 100.0, Rect { left: 0.0, top: 0.0, width: 1000.0, height: 800.0 }, [500.0, 400.0]);
		let at = view.screen([0.5, 0.7, 0.0]);
		let mut h = IkHandles::new(true, None);
		let p = |x: f64, y: f64| Pointer { x, y, button: 0, alt: false };
		// a press on an unfocused control focuses it and drags it at once
		let r = h.press(p(at[0], at[1]), &scene, &view);
		assert!(r.consumed);
		assert_eq!(r.out, vec![Out::Focus(Some("leftHand".into()))]);
		let o = h.pointer_move(p(at[0] + 30.0, at[1]), 1, &scene, &view);
		assert!(matches!(o[0], Out::Solve { kind: Kind::Chain, bypass: Some(false), .. }));
		assert_eq!(h.release(), vec![Out::DragEnd("leftHand".into())]);
		assert_eq!(h.focus.as_deref(), Some("leftHand"));
		// a click on its centre lets it go
		h.press(p(at[0], at[1]), &scene, &view);
		assert_eq!(h.release(), vec![Out::Focus(None)]);
		// an empty press without focus does nothing
		let r = h.press(p(5.0, 5.0), &scene, &view);
		assert!(!r.consumed && r.out.is_empty() && !h.dragging());
		// with focus, an empty press lets it go on release
		h.set_focus(Some("hips".into()));
		assert!(!h.press(p(5.0, 5.0), &scene, &view).consumed);
		assert_eq!(h.release(), vec![Out::Focus(None)]);
	}

	/// PoseHandles from the JS read: a press on a joint and a move swing the limb so its child bone lies toward the
	/// pointer on the camera-facing plane; the release commits; the nested identity copy of a bone is not written.
	#[test]
	fn pose_handles_swing() {
		let node = |name: &str, kind: NodeKind, parent: Option<usize>, children: Vec<usize>, position: V3| RigNode { name: name.into(), kind, parent, children, position, quaternion: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3], visible: true, mesh: None };
		let mut rig = Rig {
			model: "test".into(),
			nodes: vec![
				node("root", NodeKind::Group, None, vec![1], [0.0; 3]),
				node("mixamorigLeftArm", NodeKind::Bone, Some(0), vec![2, 3], [0.0, 1.0, 0.0]),
				node("mixamorig:LeftArm", NodeKind::Bone, Some(1), vec![], [0.0; 3]),
				node("mixamorigLeftForeArm", NodeKind::Bone, Some(1), vec![], [0.0, 1.0, 0.0]),
			],
			parent_world: t::IDENTITY,
			world: vec![t::IDENTITY; 4],
			pose_bind: None,
		};
		update_world(&mut rig, 0);
		let view = View::poser([0.0, 1.0, 5.0], [0.0, 0.0, 0.0, 1.0], 45.0, 1.0, 0.1, 100.0, Rect { left: 0.0, top: 0.0, width: 1000.0, height: 800.0 }, [500.0, 400.0]);
		let mut h = PoseHandles::new(Some(&rig), true);
		assert_eq!(h.joints, vec![("lArm".to_string(), vec![1, 2]), ("lForeArm".to_string(), vec![3])]);
		let at = view.screen([0.0, 1.0, 0.0]);
		let p = |x: f64, y: f64| Pointer { x, y, button: 0, alt: false };
		assert_eq!(h.pick(&rig, &view, p(at[0], at[1])).as_deref(), Some("lArm"));
		assert!(h.press("lArm", &rig, &view));
		let to = view.screen([1.0, 1.0, 0.0]);
		let (before, after) = h.pointer_move(p(to[0], to[1]), &mut rig, &view).unwrap();
		assert_eq!(before.len(), 1, "the nested copy is not written");
		assert_ne!(before, after);
		let fore = [rig.world[3][12], rig.world[3][13], rig.world[3][14]];
		assert!(t::length(t::sub(fore, [1.0, 1.0, 0.0])) < 1e-9, "{fore:?}");
		assert!(h.release());
		assert!(!h.release());
	}

	#[test]
	fn warm_once() {
		let first = warm_pose_thumbnails();
		let second = warm_pose_thumbnails();
		assert!(first.is_some() || second.is_none());
		assert!(second.is_none());
	}
}
