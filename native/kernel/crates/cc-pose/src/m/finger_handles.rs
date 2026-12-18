//! Port of `src/finger-handles.jsx` (128 lines at 7ce50923), lane pose-ghosts: the fingertip handles of the focused
//! hand (the W tool). A tip handle is a small sphere riding a little past the tip bone; a press picks the nearest
//! exposed tip within a few pixels of its projected edge (motion/fingertip-pick.js, the IK controls' exposure rule);
//! a drag solves that finger toward the pointer on a camera-facing plane (`onSolve("finger", id, point)`), and a
//! release that moved bakes like any IK drag (`onDragEnd`).
//!
//! Fingers are ported as the JS has them; the owner's earlier ruling against fingers in previs is an open decision
//! (PORT-pose.md). The React component and its window listeners become the functions below and `FingerDrag`; the
//! page routes the pointer events.
#![allow(clippy::all)]
use super::motion_fingertip_pick::{claim_fingertip_of, TipCandidate};
use crate::trace::{self, TVal};
use crate::types::*;
use cc_view::handles::three::{self as t3, Plane, Ray};

/// The tip sphere's radius: a little wider than the finger.
pub const TIP_R: f64 = 0.009;
/// The sphere rides this far past the tip bone along the last bone, so most of it shows past the skin.
pub const TIP_PUSH: f64 = 0.008;
/// Picking reaches this many pixels past the sphere's projected edge.
pub const PICK_SLACK_PX: f64 = 6.0;
/// A tip may sit this far under the first body surface and still be grabbed (the IK controls' allowance).
pub const TIP_VISIBILITY_DEPTH: f64 = TIP_R * 2.0;
/// `sphereGeometry args={[TIP_R, 20, 14]}`.
pub const TIP_SEGMENTS: (usize, usize) = (20, 14);
/// The sphere's material: meshStandardMaterial, the hand's handle colour, roughness 0.45, metalness 0.
pub const TIP_ROUGHNESS: f64 = 0.45;
/// dualview.jsx POSER_LAYER: the tip spheres' layer.
pub const POSER_LAYER: u32 = 4;

/// The side of the focused hand (`leftHand` / `rightHand`), or None when no hand is focused.
pub fn hand_side(ik_focus: Option<&str>) -> Option<&'static str> {
	match ik_focus {
		Some("leftHand") => Some("Left"),
		Some("rightHand") => Some("Right"),
		_ => None,
	}
}

/// A finger as the handles read it (motion/fingers.js fingersOf): its id, side, tracks and the world positions of
/// its tip (`fingerTip`) and its last bone's head (`bones[2]`).
#[derive(Clone, Debug, PartialEq)]
pub struct Finger {
	pub id: String,
	pub side: String,
	pub track_ids: Vec<String>,
	pub tip: V3,
	pub last_bone: V3,
}

/// `useFingerEdit(ikFocus, fkJoints)`: the focused hand's fingers (of `fingers`, fingersOf's values in order) and
/// whether finger editing is on (the mode is on only while the focused hand has fingers).
pub fn use_finger_edit_of<'a>(ik_focus: Option<&str>, fingers: &'a [Finger], finger_edit: bool) -> (Vec<&'a Finger>, bool) {
	let side = hand_side(ik_focus);
	let hand: Vec<&Finger> = match side {
		Some(s) => fingers.iter().filter(|f| f.side == s).collect(),
		None => Vec::new(),
	};
	let editing = finger_edit && !hand.is_empty();
	(hand, editing)
}

/// The colour of a finger's tip (pose-gizmo.js handleColor of its first track).
pub fn tip_color(finger: &Finger) -> TVal {
	super::pose_gizmo::handle_color(finger.track_ids.first().map(String::as_str).unwrap_or(""))
}

/// Where a tip's sphere stands each frame and its push: the tip, moved TIP_PUSH further along the last bone.
pub fn tip_handle(tip: V3, last_bone: V3) -> (V3, V3) {
	let push = t3::scale(t3::normalize(t3::sub(tip, last_bone)), TIP_PUSH);
	(t3::add(tip, push), push)
}

/// A camera as the press reads it: its world matrix and projection matrix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PressCamera {
	pub world: M4,
	pub projection: M4,
}

impl PressCamera {
	/// `Vector3.project(camera)`: into view space, then through the projection (each with its divide).
	pub fn project(&self, p: V3) -> V3 {
		t3::apply_m4(t3::apply_m4(p, &t3::invert(&self.world)), &self.projection)
	}
	/// `Camera.getWorldDirection()`: the world -z axis, normalised.
	pub fn direction(&self) -> V3 {
		let e = &self.world;
		let d = t3::normalize([e[8], e[9], e[10]]);
		[-d[0], -d[1], -d[2]]
	}
}

/// The canvas's client rectangle: left, top, width, height.
pub type Rect = [f64; 4];

/// The candidates of a press at client `(x, y)`: every tip sphere (id, position) with the press's pixel distance to
/// its projected centre and its projected radius plus PICK_SLACK_PX.
pub fn tip_candidates(camera: &PressCamera, rect: Rect, spheres: &[(String, V3)], x: f64, y: f64) -> Vec<TipCandidate<V3>> {
	let to_screen = |p: V3| {
		let n = camera.project(p);
		[rect[0] + ((n[0] + 1.0) / 2.0) * rect[2], rect[1] + ((1.0 - n[1]) / 2.0) * rect[3]]
	};
	let w = &camera.world;
	let right = [w[0], w[1], w[2]];
	spheres
		.iter()
		.map(|(id, p)| {
			let c = to_screen(*p);
			let e = to_screen(t3::add(*p, t3::scale(right, TIP_R)));
			TipCandidate { id: id.clone(), gap: cc_doc::math::hypot(c[0] - x, c[1] - y), reach: (e[0] - c[0]).abs() + PICK_SLACK_PX, data: *p }
		})
		.collect()
}

/// A fingertip drag: the finger, whether it moved, the push of its sphere, and the camera-facing plane through it.
#[derive(Clone, Debug)]
pub struct FingerDrag {
	pub id: String,
	pub moved: bool,
	pub push: V3,
	pub plane: Plane,
}

/// A left press on the canvas: the tip it claims (nearest exposed within reach; `exposed(point, depth)` is the IK
/// controls' probe, absent before any exposure pass) and the drag it starts. None leaves the press to the IK handles.
pub fn press(camera: &PressCamera, rect: Rect, spheres: &[(String, V3, V3)], x: f64, y: f64, exposed: Option<&dyn Fn(V3, f64) -> bool>) -> Option<FingerDrag> {
	let list: Vec<(String, V3)> = spheres.iter().map(|(id, p, _)| (id.clone(), *p)).collect();
	let candidates = tip_candidates(camera, rect, &list, x, y);
	let (picked, _claimed) = claim_fingertip_of(&candidates, |c| exposed.map_or(true, |f| f(c.data, TIP_VISIBILITY_DEPTH)));
	let picked = picked?;
	let push = spheres.iter().find(|(id, _, _)| *id == picked.id).map(|(_, _, push)| *push).unwrap_or([0.0; 3]);
	Some(FingerDrag { id: picked.id.clone(), moved: false, push, plane: Plane::from_normal_and_point(camera.direction(), picked.data) })
}

impl FingerDrag {
	/// A pointer move along `ray` (Raycaster.setFromCamera): the finger and the point to solve it toward, the
	/// plane hit less the push; None when the ray misses the plane.
	pub fn move_to(&mut self, ray: &Ray) -> Option<(String, V3)> {
		let hit = ray.intersect_plane(&self.plane)?;
		self.moved = true;
		Some((self.id.clone(), t3::sub(hit, self.push)))
	}
	/// The release: true when the drag moved (the page then calls onDragEnd).
	pub fn release(self) -> bool {
		self.moved
	}
}

/// `useFingerEdit` (finger-handles.jsx), a React hook: the port is `use_finger_edit_of`.
pub fn use_finger_edit(_ik_focus: &TVal, _fk_joints: &TVal) -> TVal {
	TVal::Null
}

/// `FingerHandles` (finger-handles.jsx), a React component: the port is the functions above.
pub fn finger_handles(_arg0: &TVal) -> TVal {
	TVal::Null
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[];

#[cfg(test)]
mod tests {
	use super::*;

	fn finger(id: &str, side: &str) -> Finger {
		Finger { id: id.into(), side: side.into(), track_ids: vec![format!("{}Index", side.to_lowercase())], tip: [0.0; 3], last_bone: [0.0; 3] }
	}

	#[test]
	fn the_focused_hand_and_its_mode() {
		let list = [finger("a", "Left"), finger("b", "Right"), finger("c", "Left")];
		let (hand, editing) = use_finger_edit_of(Some("leftHand"), &list, true);
		assert_eq!(hand.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), vec!["a", "c"]);
		assert!(editing);
		let (hand, editing) = use_finger_edit_of(Some("hips"), &list, true);
		assert!(hand.is_empty() && !editing);
		assert_eq!(tip_color(&list[0]), TVal::Str("#3d8bff".into()));
	}

	#[test]
	fn the_sphere_rides_past_the_tip_and_a_drag_solves_on_the_plane() {
		let (pos, push) = tip_handle([0.0, 0.0, 0.1], [0.0, 0.0, 0.0]);
		assert!((pos[2] - 0.108).abs() < 1e-12 && (push[2] - 0.008).abs() < 1e-12);
		// a camera at z = 1 looking down -z with a 90-degree square frustum
		let mut world = IDENTITY;
		world[14] = 1.0;
		let (n, f) = (0.1, 100.0);
		let mut projection = [0.0; 16];
		projection[0] = 1.0;
		projection[5] = 1.0;
		projection[10] = -(f + n) / (f - n);
		projection[11] = -1.0;
		projection[14] = -2.0 * f * n / (f - n);
		let camera = PressCamera { world, projection };
		let spheres = vec![("tip".to_string(), [0.0, 0.0, 0.0], push)];
		// a press at the centre of a 200 x 200 canvas picks it; one far off does not
		let mut drag = press(&camera, [0.0, 0.0, 200.0, 200.0], &spheres, 100.0, 100.0, None).expect("picked");
		assert!(press(&camera, [0.0, 0.0, 200.0, 200.0], &spheres, 150.0, 100.0, None).is_none());
		// hidden by the probe: left for the IK handles
		assert!(press(&camera, [0.0, 0.0, 200.0, 200.0], &spheres, 100.0, 100.0, Some(&|_, _| false)).is_none());
		let ray = Ray { origin: [0.0, 0.0, 1.0], direction: t3::normalize([0.1, 0.0, -1.0]) };
		let (id, target) = drag.move_to(&ray).unwrap();
		assert_eq!(id, "tip");
		assert!((target[0] - 0.1).abs() < 1e-12 && (target[2] + 0.008).abs() < 1e-12);
		assert!(drag.release());
	}
}
