//! The Studio viewport as one session: the three lanes' listeners in the order the DOM calls them, and what the page's
//! QA hooks read back (the oracle's state and draw). Lane screen-page.
//!
//! The DOM order (App.jsx, controls.jsx, object-gizmo.jsx): a press goes to the window's capture listeners first (the
//! object gizmo, the character gizmo, the editor handles), then to the canvas (FlyControls) unless one of them took
//! it; moves and releases reach both; the wheel is the canvas's; keys go to FlyControls' window listeners first
//! (Escape in the capture phase), then to the App's `onKeyDown`. Each listener that sets the canvas cursor writes the
//! same `style.cursor`, so the last write of an event is the cursor the page shows.
//!
//! What the page holds beside the document: the editor eye, the shot camera as the shot rigs last left it (MoveRig
//! follows the playhead into a shot with keys; a gap keeps it), the plan camera, the frame, look-through and playback.
#![allow(dead_code, unused_imports, unused_variables)]

use crate::camera::{self, CameraCtx, Claim, EditorEye};
use crate::handles::{self, HandleCtx, Handles};
use crate::oracle;
use crate::scene::{self, EditorShow, SceneDraw};
use crate::types::*;
use cc_doc::json::Value;

/// A cursor no listener writes: set before a listener runs, so a write (even of the same value) is seen.
const UNWRITTEN: &str = "\u{0}";

pub struct Studio {
	pub setup: Setup,
	/// `{ activeSceneId, scene }`, as the oracle records the document.
	pub doc: Value,
	pub eye: EditorEye,
	pub shot: Option<CamState>,
	pub plan: Option<CamState>,
	pub handles: Handles,
	pub frame: u32,
	pub look_through_shot: bool,
	pub playing: bool,
	/// The canvas's `style.cursor`: the last listener's write.
	pub cursor: String,
	/// A mouse button is held (between a press and its release): the surface reads the in-drag moves by it.
	pub pressed: bool,
	/// Replay only: what the JS picker answered for this step's press (see `HandleCtx::recorded_pick`).
	pub recorded_pick: Option<Option<String>>,
}

impl Studio {
	/// The session a recorded state shows.
	pub fn seeded(setup: &Setup, s: &ViewState) -> Studio {
		let mut handles = Handles::from_view_state(s);
		handles.cursor = s.cursor.clone();
		let mut eye = EditorEye::from_cam(s.editor.as_ref().expect("a recorded state has an editor camera"));
		eye.cursor = s.cursor.clone();
		Studio {
			setup: setup.clone(),
			doc: s.doc.clone(),
			eye,
			shot: s.shot.clone(),
			plan: s.plan.clone(),
			handles,
			frame: s.frame,
			look_through_shot: s.look_through_shot,
			playing: s.playing,
			cursor: s.cursor.clone(),
			pressed: false,
			recorded_pick: None,
		}
	}

	/// The active scene (`doc.scene`).
	pub fn scene(&self) -> &Value {
		self.doc.get("scene").unwrap_or(&Value::Null)
	}

	/// The shot camera as the page holds it now (the preset seed before any rig ran).
	pub fn shot_camera(&self) -> CamState {
		self.shot.clone().unwrap_or_else(|| camera::shot_camera_at(self.scene(), self.frame, &self.setup))
	}

	fn view_cam(&self) -> CamState {
		if self.look_through_shot {
			self.shot_camera()
		} else {
			self.eye.cam.clone()
		}
	}

	/// App.jsx FlyControls `getPivot`: the selected object's centre, read with the selection the page rendered last
	/// (before this event's listeners ran).
	fn pivot(&self) -> Option<[f64; 3]> {
		let id = self.handles.selected_object_id()?;
		camera::pivot_of(&self.doc, id)
	}

	/// The editor show the viewport draws with now (selection, gizmo tool).
	pub fn show(&self) -> EditorShow {
		EditorShow { selection: self.handles.selection(), gizmo_mode: self.handles.mode.clone(), ..Default::default() }
	}

	/// The scene the viewport has drawn for this frame (what the pickers ray-cast).
	fn scene_draw(&self) -> SceneDraw {
		let cams = ViewCams { editor: self.eye.cam.clone(), shot: self.shot_camera(), look_through_shot: self.look_through_shot };
		scene::draw_at(&self.doc, self.frame, &cams, &self.setup, &self.show())
	}

	/// The shot envelope with the cast where it stands at each frame (camera-direction.js `createShotSubjectSampler`:
	/// root-path.js `placementAt`; the take's aim point and the parent carry are not ported, so x and z are the
	/// placement's and y the row's).
	pub fn shot_scene(&self) -> camera::shot_camera::ShotScene {
		camera::shot_camera::ShotScene::with_placement(self.scene(), &|row, frame| {
			let p = scene::root_path::placement_at(row, frame);
			let y = match row.get("y") {
				None | Some(Value::Null) => 0.0,
				Some(v) => v.as_f64().unwrap_or(f64::NAN),
			};
			camera::shot_camera::Placed { x: p.x, y, z: p.z, rot: p.rot }
		})
	}

	/// The shot camera at the playhead from the one the page holds (MoveRig, FollowCamRig).
	fn shot_follow(&self) -> CamState {
		camera::shot_camera::shot_camera_follow(&self.shot_camera(), &self.shot_scene(), self.frame as f64)
	}

	fn take_cursor(&mut self, written: String) -> String {
		if written != UNWRITTEN {
			self.cursor = written.clone();
			written
		} else {
			self.cursor.clone()
		}
	}

	/// One input, as the DOM delivers it: a press goes to the window capture listeners first (gizmo, editor handles,
	/// plan) and reaches the canvas (camera) only if none took it; moves and releases reach both; the wheel is the
	/// camera's; keys go to the camera's listeners, then the App's.
	pub fn input(&mut self, input: &Input) {
		let view = self.view_cam();
		let setup = self.setup.clone();
		match input {
			Input::Frame(f) => self.frame = *f,
			Input::Wheel { .. } => {
				let ctx = CameraCtx { setup: &setup, enabled: true, pivot: None };
				self.eye.cursor = UNWRITTEN.into();
				camera::pointer(&mut self.eye, input, &ctx);
				let c = std::mem::take(&mut self.eye.cursor);
				self.eye.cursor = self.take_cursor(c);
			}
			Input::Mouse { kind, .. } => {
				let pivot = self.pivot();
				let draw = if self.recorded_pick.is_some() && *kind == MouseKind::Pressed { None } else { Some(self.scene_draw()) };
				self.handles.cursor = UNWRITTEN.into();
				let taken = {
					let mut ctx = HandleCtx { setup: &setup, doc: &mut self.doc, view: &view, draw: draw.as_ref(), frame: self.frame, frame_count: setup.frame_count, recorded_pick: self.recorded_pick.clone() };
					handles::pointer(&mut self.handles, input, &mut ctx)
				};
				let c = std::mem::take(&mut self.handles.cursor);
				self.handles.cursor = self.take_cursor(c);
				if *kind == MouseKind::Pressed && taken == Claim::Taken {
					return;
				}
				let cctx = CameraCtx { setup: &setup, enabled: true, pivot };
				self.eye.cursor = UNWRITTEN.into();
				camera::pointer(&mut self.eye, input, &cctx);
				let c = std::mem::take(&mut self.eye.cursor);
				self.eye.cursor = self.take_cursor(c);
			}
			Input::Key { .. } => {
				let cctx = CameraCtx { setup: &setup, enabled: true, pivot: None };
				self.eye.cursor = UNWRITTEN.into();
				let claim = camera::pointer(&mut self.eye, input, &cctx);
				let c = std::mem::take(&mut self.eye.cursor);
				self.eye.cursor = self.take_cursor(c);
				if claim == Claim::Taken {
					return;
				}
				self.handles.cursor = UNWRITTEN.into();
				{
					let mut ctx = HandleCtx { setup: &setup, doc: &mut self.doc, view: &view, draw: None, frame: self.frame, frame_count: setup.frame_count, recorded_pick: self.recorded_pick.clone() };
					handles::key(&mut self.handles, input, &mut ctx, &mut self.eye);
				}
				let c = std::mem::take(&mut self.handles.cursor);
				self.handles.cursor = self.take_cursor(c);
			}
		}
	}

	/// What the page does between the last input and the read: drawn frames (`useFrame`: the editor eye, MoveRig
	/// and FollowCamRig on the shot camera at the playhead, again after a document edit) and glides that end.
	pub fn settle(&mut self) {
		camera::tick(&mut self.eye, 0.0);
		self.shot = Some(self.shot_follow());
	}

	pub fn state(&self) -> ViewState {
		let view = self.view_cam();
		let mut doc = self.doc.clone();
		let ctx = HandleCtx { setup: &self.setup, doc: &mut doc, view: &view, draw: None, frame: self.frame, frame_count: self.setup.frame_count, recorded_pick: None };
		let (handles, char_handles) = handles::on_screen(&self.handles, &ctx);
		ViewState {
			editor: Some(self.eye.cam.clone()),
			active: Some(view.clone()),
			shot: self.shot.clone(),
			plan: self.plan.clone(),
			active_is: if self.look_through_shot { "shot" } else { "editor" }.to_string(),
			look_through_shot: self.look_through_shot,
			frame: self.frame,
			playing: self.playing,
			selection: self.handles.selection(),
			handles,
			char_handles,
			path_point_index: self.handles.path_point_index,
			object_path_owner_id: self.handles.object_path_owner_id(&self.doc),
			history: Some(self.handles.history()),
			cursor: self.cursor.clone(),
			doc: self.doc.clone(),
		}
	}

	/// The draw at the current frame in the oracle's shape (page.js DRAW): frame, background, fog, cameras, export
	/// camera, items, lights.
	pub fn draw(&self) -> Value {
		let shot = self.shot_follow();
		let cams = ViewCams { editor: self.eye.cam.clone(), shot: shot.clone(), look_through_shot: self.look_through_shot };
		let d = scene::draw_at(&self.doc, self.frame, &cams, &self.setup, &self.show());
		let mut out = scene::summary(&d);
		out.set("frame", Value::Num(self.frame as f64));
		let active = if self.look_through_shot { shot.clone() } else { self.eye.cam.clone() };
		out.set("cameras", Value::obj(vec![("editor", oracle::cam_value(&Some(self.eye.cam.clone()))), ("active", oracle::cam_value(&Some(active))), ("shot", oracle::cam_value(&Some(shot.clone())))]));
		out.set("exportCamera", camera::shot_camera::export_camera_from(&shot, self.scene(), &self.shot_scene(), self.frame as f64));
		out
	}
}

/// The document's draw the viewport shows now (editor camera, or the shot camera when looking through it): what the
/// furniture slots read (PORT-BIND.md).
pub fn view_draw(s: &Studio) -> SceneDraw {
	let cams = ViewCams { editor: s.eye.cam.clone(), shot: s.shot_camera(), look_through_shot: s.look_through_shot };
	scene::draw_at(&s.doc, s.frame, &cams, &s.setup, &s.show())
}
