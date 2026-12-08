//! The Studio viewport as one session: the three lanes' listeners in the order the DOM calls them, and what the page's
//! QA hooks read back (the oracle's state and draw). Lane screen-page; the map wrote this first version, which the
//! lane completes (the poser and plan cameras, look-through, playback).
#![allow(dead_code, unused_imports, unused_variables)]

use crate::camera::{self, CameraCtx, Claim, EditorEye};
use crate::handles::{self, HandleCtx, Handles};
use crate::oracle;
use crate::scene::{self, EditorShow};
use crate::types::*;
use cc_doc::json::Value;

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
	/// Replay only: what the JS picker answered for this step's press (see `HandleCtx::recorded_pick`).
	pub recorded_pick: Option<Option<String>>,
}

impl Studio {
	/// The session a recorded state shows.
	pub fn seeded(setup: &Setup, s: &ViewState) -> Studio {
		Studio {
			setup: setup.clone(),
			doc: s.doc.clone(),
			eye: EditorEye::from_cam(s.editor.as_ref().expect("a recorded state has an editor camera")),
			shot: s.shot.clone(),
			plan: s.plan.clone(),
			handles: Handles::from_state(&s.selection, s.history),
			frame: s.frame,
			look_through_shot: s.look_through_shot,
			playing: s.playing,
			recorded_pick: None,
		}
	}

	fn view_cam(&self) -> CamState {
		if self.look_through_shot {
			self.shot.clone().unwrap_or_else(|| self.eye.cam.clone())
		} else {
			self.eye.cam.clone()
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
				camera::pointer(&mut self.eye, input, &ctx);
			}
			Input::Mouse { kind, .. } => {
				let mut ctx = HandleCtx { setup: &setup, doc: &mut self.doc, view: &view, draw: None, frame: self.frame, frame_count: setup.frame_count, recorded_pick: self.recorded_pick.clone() };
				let taken = handles::pointer(&mut self.handles, input, &mut ctx);
				if *kind == MouseKind::Pressed && taken == Claim::Taken {
					return;
				}
				let pivot = None; // screen-page: getPivot() from the selected object (App.jsx FlyControls getPivot)
				let cctx = CameraCtx { setup: &setup, enabled: true, pivot };
				camera::pointer(&mut self.eye, input, &cctx);
			}
			Input::Key { .. } => {
				let cctx = CameraCtx { setup: &setup, enabled: true, pivot: None };
				if camera::pointer(&mut self.eye, input, &cctx) == Claim::Taken {
					return;
				}
				let mut ctx = HandleCtx { setup: &setup, doc: &mut self.doc, view: &view, draw: None, frame: self.frame, frame_count: setup.frame_count, recorded_pick: self.recorded_pick.clone() };
				handles::key(&mut self.handles, input, &mut ctx, &mut self.eye);
			}
		}
	}

	/// What the page does between the last input and the read: drawn frames (`useFrame`) and glides that end.
	pub fn settle(&mut self) {
		camera::tick(&mut self.eye, 0.0);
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
			selection: vec![self.handles.selected.clone()],
			handles,
			char_handles,
			path_point_index: self.handles.path_point_index,
			object_path_owner_id: None,
			history: Some(History { past: self.handles.past.len() as u32, future: self.handles.future.len() as u32, settled: true }),
			cursor: self.handles.cursor.clone(),
			doc: self.doc.clone(),
		}
	}

	/// The draw at the current frame in the oracle's shape (page.js DRAW): frame, background, fog, cameras, export
	/// camera, items, lights.
	pub fn draw(&self) -> Value {
		let shot = camera::shot_camera_at(self.doc.get("scene").unwrap_or(&Value::Null), self.frame, &self.setup);
		let cams = ViewCams { editor: self.eye.cam.clone(), shot: shot.clone(), look_through_shot: self.look_through_shot };
		let show = EditorShow { selection: vec![self.handles.selected.clone()], gizmo_mode: self.handles.mode.clone(), ..Default::default() };
		let d = scene::draw_at(&self.doc, self.frame, &cams, &self.setup, &show);
		let mut out = scene::summary(&d);
		out.set("frame", Value::Num(self.frame as f64));
		out.set("cameras", Value::obj(vec![("editor", oracle::cam_value(&Some(self.eye.cam.clone()))), ("active", oracle::cam_value(&Some(self.view_cam()))), ("shot", oracle::cam_value(&Some(shot)))]));
		out.set("exportCamera", camera::export_camera_at(self.doc.get("scene").unwrap_or(&Value::Null), self.frame));
		out
	}
}
