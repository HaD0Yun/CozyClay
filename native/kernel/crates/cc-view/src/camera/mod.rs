//! Lane screen-camera (PORT-screen.md): the editor camera and its navigation (FlyControls), the shot camera at a
//! frame (ShotRig, MoveRig, FollowCamRig, rails, the export camera `sampleStateAt`), panes and the camera frame
//! overlay (dualview), the plan's orthographic camera and the sculpt turntable. The entry points below keep their
//! signatures: the session (screen-page) and screen-handles call them.
//!
//! Beside them, for the session: `shot_camera_from` and `export_camera_with` (the shot camera the page holds, as
//! MoveRig and FollowCamRig leave it: a gap keeps it; call it on a frame step and after any document edit),
//! `pivot_of` (App.jsx `getPivot`) and `framing::frame_to_with`. `three_math` is the screen group's three.js math.
//! `oracle_check` (the lane's reading of the screen oracle over these functions alone) and `parity` (the pure modules
//! against their JS originals in Node) are tests.
#![allow(dead_code, unused_imports, unused_variables)]

use crate::types::{CamState, Input, Setup};
use cc_doc::json::Value;

pub mod camera_block;
pub mod camera_direction;
pub mod camera_follow;
pub mod camera_follow_bounds;
pub mod camera_hold_body;
pub mod camera_move;
pub mod camera_optics;
pub mod camera_performance;
pub mod camera_rail_head;
pub mod camera_rail_schedule;
pub mod camera_readout;
pub mod camera_travel;
pub mod controls;
pub mod cuts;
pub mod dolly_spring;
pub mod dualview;
pub mod editor_view_frame;
pub mod fly_speed;
pub mod framing;
pub mod rail_aim_feel;
pub mod sculpt_stage;
pub mod shot;
pub mod shot_camera;
pub mod shot_frame;
pub mod shot_lens;
pub mod stage_canvas_rigs;
pub mod three_math;
pub mod monotone_cubic;
pub mod nav_lock;
pub mod nav_signal;
pub mod orbit_controls;
pub mod page_modes;
pub mod sculpt_turntable;
pub mod page_ops;
pub mod sightline;
pub mod speed_envelope;
mod oracle_check;
mod parity;
pub mod use_rail_recording;
pub mod viewport_visible_rect;
// lane tr-camera: the page's camera, travel and placement modules on `view.camera`
pub mod closeup_framing;
pub mod tr_camera;

/// Whether a listener took an input (it called stopPropagation/preventDefault so the next listener does not act).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
	Taken,
	Passed,
}

/// The editor's working eye: the camera and the yaw/pitch the app reads (`editorLook`), the held navigation
/// gesture (FlyControls `gesture`), the held WASD keys and the fly speed.
#[derive(Debug, Clone)]
pub struct EditorEye {
	pub cam: CamState,
	pub yaw: f64,
	pub pitch: f64,
	pub speed: f64,
	/// The held gesture, as FlyControls keeps it.
	pub gesture: Option<controls::Gesture>,
	pub keys: Vec<String>,
	/// The canvas cursor FlyControls sets during a hold ("crosshair", "grabbing", "move"; "" after).
	pub cursor: String,
	/// App's `flyingRef` (FlyControls `onFlyStateChange`): true while a right-drag flies.
	pub flying: bool,
}

impl EditorEye {
	/// The eye a recorded camera shows (yaw and pitch read back from its YXZ rotation, as `useFrame` set them).
	pub fn from_cam(cam: &CamState) -> EditorEye {
		let (yaw, pitch) = controls::look_of(cam);
		EditorEye { cam: cam.clone(), yaw, pitch, speed: 1.0, gesture: None, keys: Vec::new(), cursor: String::new(), flying: false }
	}
}

/// What FlyControls asks of the page: whether it is enabled, the orbit pivot `getPivot()` (the selection's centre).
pub struct CameraCtx<'a> {
	pub setup: &'a Setup,
	pub enabled: bool,
	pub pivot: Option<[f64; 3]>,
}

/// App.jsx's `getPivot` for FlyControls: the selected object's centre `{ x, y + height / 2, z }` by `objectSize`
/// (screen-scene's `scene::object_size`); None when the id is not an object of the active scene.
pub fn pivot_of(doc: &Value, object_id: &str) -> Option<[f64; 3]> {
	pivot_with(doc, object_id, &crate::scene::object_size)
}

/// `pivot_of` with the object sizes from `size_of`.
pub fn pivot_with(doc: &Value, object_id: &str, size_of: &dyn Fn(&Value) -> Value) -> Option<[f64; 3]> {
	let object = doc.path(&["scene", "objects"]).and_then(Value::as_arr)?.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(object_id))?;
	let size = size_of(object);
	let height = size.get("height").and_then(Value::as_f64).unwrap_or(f64::NAN);
	let num = |k: &str| object.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
	let y = object.get("y").and_then(Value::as_f64).unwrap_or(0.0);
	Some([num("x"), y + height / 2.0, num("z")])
}

/// FlyControls' canvas and window listeners for one input (pointerdown/move/up, wheel, contextmenu, keydown/up,
/// Escape in the capture phase). `controls.jsx`.
pub fn pointer(eye: &mut EditorEye, input: &Input, ctx: &CameraCtx) -> Claim {
	controls::fly_controls_input(eye, input, ctx)
}

/// One drawn frame of `useFrame` (camera rotation from yaw/pitch; WASD walking during a fly, `dt` seconds).
pub fn tick(eye: &mut EditorEye, dt: f64) {
	controls::fly_controls_frame(eye, true, dt)
}

/// Where a framing move (`frameWorldTarget`, `frameAll`, `frameSelection` of App.jsx through CameraGlide) leaves the
/// editor camera once its glide has ended. `what`: `{ target, distance }`, `"all"` or a hierarchy id.
pub fn frame_to(eye: &mut EditorEye, doc: &Value, what: &Value, setup: &Setup) {
	framing::frame_to(eye, doc, what)
}

/// The shot camera at `frame` as the viewport's shot camera shows it (ShotRig, MoveRig, FollowCamRig).
pub fn shot_camera_at(doc: &Value, frame: u32, setup: &Setup) -> CamState {
	shot_camera_from(&shot_camera::seed_shot_camera(doc), doc, frame)
}

/// The shot camera at `frame` from the shot camera the page holds (`prev`): MoveRig follows the playhead into a shot
/// with keys; a gap or a shot without keys leaves `prev` as it is. `doc` is the active scene; the cast stands where
/// its takes, placements, routes and carries put it (`stage_canvas_rigs::playback_shot_scene`).
pub fn shot_camera_from(prev: &CamState, doc: &Value, frame: u32) -> CamState {
	shot_camera::shot_camera_follow(prev, &stage_canvas_rigs::playback_shot_scene(doc), frame as f64)
}

/// `sampleStateAt(frame)` with the shot camera the page holds (a gap answers that camera, `readStudioCamera`).
pub fn export_camera_with(shot: &CamState, doc: &Value, frame: u32) -> Value {
	shot_camera::export_camera_from(shot, doc, &stage_canvas_rigs::playback_shot_scene(doc), frame as f64)
}

/// `sampleStateAt(frame)`: `{ camera, filmback }` as the oracle records it (the export camera of a frame).
pub fn export_camera_at(doc: &Value, frame: u32) -> Value {
	export_camera_with(&shot_camera_from(&shot_camera::seed_shot_camera(doc), doc, frame), doc, frame)
}

/// The pane a camera draws in and its projection there (dualview: aspect lock, view offset of the visible rect).
pub fn pane_camera(cam: &CamState, setup: &Setup, inset: bool) -> CamState {
	// the inset holds the plan (orthographic) or, in pose mode, the shot camera at the output aspect
	let shot = inset && cam.kind == "PerspectiveCamera";
	dualview::pane_projection(cam, setup, shot, cam.aspect.unwrap_or(dualview::SHOT_ASPECT), None)
}

/// The camera frame overlay over the editor view (dualview's shot frame), as draw-list overlays: in look-through the
/// shot camera fills the main pane and the page clears the whole canvas first, so the bars are the drawing buffer
/// less the picture (`fitAspect(main pane, shot aspect)`). Otherwise the main pane draws the editor camera without
/// bars (the shot preview card's bars need the card's rect, which `Setup` does not carry). The dark theme's colour.
pub fn frame_overlay(setup: &Setup, shot: &CamState) -> Vec<cc_gpu::frame::Overlay> {
	if !setup.look_through_shot {
		return Vec::new();
	}
	// dualview's rects are from the stage's top left; the canvas fills the stage
	let m = setup.main_pane;
	let pane = [m[0] - setup.canvas[0], m[1] - setup.canvas[1], m[2], m[3]];
	dualview::letterbox_bars(pane, None, shot.aspect.unwrap_or(dualview::SHOT_ASPECT), setup.canvas[3], setup.buffer, setup.dpr, false)
}
