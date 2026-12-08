//! Lane screen-camera (PORT-screen.md): the editor camera and its navigation (FlyControls), the shot camera at a
//! frame (ShotRig, MoveRig, FollowCamRig, rails, the export camera `sampleStateAt`), panes and the camera frame
//! overlay (dualview), the plan's orthographic camera and the sculpt turntable. The entry points below keep their
//! signatures: the session (screen-page) and screen-handles call them.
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
pub mod rail_aim_feel;
pub mod sculpt_stage;
pub mod shot;
pub mod shot_frame;
pub mod shot_lens;
pub mod stage_canvas_rigs;
pub mod use_rail_recording;
pub mod viewport_visible_rect;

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
	/// The held gesture, as FlyControls keeps it; the lane gives it its own type.
	pub gesture: Option<Value>,
	pub keys: Vec<String>,
}

impl EditorEye {
	/// The eye a recorded camera shows (yaw and pitch read back from its YXZ rotation, as `useFrame` set them).
	pub fn from_cam(cam: &CamState) -> EditorEye {
		todo!("screen-camera: yaw/pitch from the camera's YXZ Euler")
	}
}

/// What FlyControls asks of the page: whether it is enabled, the orbit pivot `getPivot()` (the selection's centre).
pub struct CameraCtx<'a> {
	pub setup: &'a Setup,
	pub enabled: bool,
	pub pivot: Option<[f64; 3]>,
}

/// FlyControls' canvas and window listeners for one input (pointerdown/move/up, wheel, contextmenu, keydown/up,
/// Escape in the capture phase). `controls.jsx`.
pub fn pointer(eye: &mut EditorEye, input: &Input, ctx: &CameraCtx) -> Claim {
	todo!("screen-camera: controls.jsx FlyControls listeners")
}

/// One drawn frame of `useFrame` (camera rotation from yaw/pitch; WASD walking during a fly, `dt` seconds).
pub fn tick(eye: &mut EditorEye, dt: f64) {
	todo!("screen-camera: controls.jsx useFrame")
}

/// Where a framing move (`frameWorldTarget`, `frameAll`, `frameSelection` of App.jsx through CameraGlide) leaves the
/// editor camera once its glide has ended. `what`: `{ target, distance }`, `"all"` or a hierarchy id.
pub fn frame_to(eye: &mut EditorEye, doc: &Value, what: &Value, setup: &Setup) {
	todo!("screen-camera: App.jsx frameWorldTarget/frameAll/frameSelection + CameraGlide end state")
}

/// The shot camera at `frame` as the viewport's shot camera shows it (ShotRig, MoveRig, FollowCamRig).
pub fn shot_camera_at(doc: &Value, frame: u32, setup: &Setup) -> CamState {
	todo!("screen-camera: stage-canvas-rigs.jsx + camera-move/follow/rail at a frame")
}

/// `sampleStateAt(frame)`: `{ camera, filmback }` as the oracle records it (the export camera of a frame).
pub fn export_camera_at(doc: &Value, frame: u32) -> Value {
	todo!("screen-camera: App.jsx sampleStudioStateAt")
}

/// The pane a camera draws in and its projection there (dualview: aspect lock, view offset of the visible rect).
pub fn pane_camera(cam: &CamState, setup: &Setup, inset: bool) -> CamState {
	todo!("screen-camera: dualview.jsx + viewport-visible-rect.js")
}

/// The camera frame overlay over the editor view (dualview's shot frame), as draw-list overlays.
pub fn frame_overlay(setup: &Setup, shot: &CamState) -> Vec<cc_gpu::frame::Overlay> {
	todo!("screen-camera: dualview.jsx shot frame")
}
