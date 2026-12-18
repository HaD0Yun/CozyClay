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

use crate::camera::controls::{set_rotation, update_world};
use crate::camera::three_math::{orthographic_projection, perspective_projection};
use crate::camera::viewport_visible_rect::{update_visible_view_offset, visible_view_offset, Chrome, DomRect};
use crate::camera::{self, CameraCtx, Claim, EditorEye};
use crate::handles::{self, HandleCtx, Handles};
use crate::oracle;
use crate::scene::{self, EditorShow, SceneDraw};
use crate::types::*;
use cc_doc::json::Value;

/// A cursor no listener writes: set before a listener runs, so a write (even of the same value) is seen.
const UNWRITTEN: &str = "\u{0}";

mod document;
pub use document::ViewDocument;

pub struct Studio {
	pub setup: Setup,
	/// `{ activeSceneId, scene }`, as the oracle records the document.
	pub doc: ViewDocument,
	/// The document before a panel's first live preview. Its final commit
	/// records just one change, even if the author scrubbed many values.
	pub(crate) before_preview: Option<Value>,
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
	/// The page's overlays of the active character's motion (ghosts, draft ghost, physics overlay): overlays.rs.
	pub overlays: crate::page::overlays::Overlays,
	/// App.jsx's `isInterrupted()` for the shot rigs (lane page-modes): a camera take holds the shot camera, so the
	/// drawn frames leave it where the take put it (camera/page_modes.rs).
	pub interrupted: bool,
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
			doc: ViewDocument::new(s.doc.clone()),
			before_preview: None,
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
			overlays: Default::default(),
			interrupted: false,
		}
	}

	/// The active scene (`doc.scene`).
	pub fn scene(&self) -> &Value {
		self.doc.scene()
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
	pub(crate) fn pivot(&self) -> Option<[f64; 3]> {
		let id = self.handles.selected_object_id()?;
		camera::pivot_of(&self.doc, id)
	}

	/// The editor show the viewport draws with now (selection, gizmo tool).
	pub fn show(&self) -> EditorShow {
		EditorShow { selection: self.handles.selection(), gizmo_mode: self.handles.mode.clone(), ..Default::default() }
	}

	/// The scene the viewport has drawn for this frame (what the pickers ray-cast): the document and the furniture.
	fn scene_draw(&self) -> SceneDraw {
		pick_draw(self)
	}

	/// What ObjectPathHandles and CraneHandles read now (App.jsx's props), from the stage furniture's reading of the
	/// session (furniture stage_ctx.rs).
	fn stage_input(&self) -> handles::StageInput {
		use crate::furniture::shot_ghost::stage_ctx::StageCtx;
		use crate::handles::rail_dot_drag::Control;
		let sc = StageCtx::of(self);
		handles::StageInput {
			route_owner: self.handles.object_path_owner_id(&self.doc),
			route: sc.route,
			marks: sc.camera.crane_height.as_ref().map(|c| c.iter().map(|m| (m.0, m.1)).collect()),
			controls: sc.camera.camera_rail.as_ref().map(|c| c.iter().map(|p| Control { x: p.0, y: None, z: p.1 }).collect()),
			rail: sc.rail,
			mode: sc.mode,
			editor: self.eye.cam.clone(),
			on: !sc.preview && !sc.look_through,
			crane_scope: handles::crane_scope(&self.doc, self.frame),
		}
	}

	/// viewport-tools.js `setViewportTool(name, value)` (the measure tool, the x-ray and the rest).
	pub fn set_viewport_tool(&mut self, name: &str, value: bool) {
		handles::viewport_measurement::set_tool(&mut self.handles.measure, name, value);
	}

	/// The shot envelope with the cast where its takes, placements, routes and carries put it at each frame
	/// (App.jsx `playbackScene`: camera-direction.js `createShotSubjectSampler`, `castAimPoint`, `castBodyPoints`).
	pub fn shot_scene(&self) -> &camera::shot_camera::ShotScene {
		self.doc.tracks()
	}

	/// The shot camera at the playhead from the one the page holds (MoveRig, FollowCamRig).
	fn shot_follow(&self) -> CamState {
		camera::shot_camera::shot_camera_follow(&self.shot_camera(), self.shot_scene(), self.frame as f64)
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
			Input::Mouse { kind, x, y, buttons, .. } => {
				let pivot = self.pivot();
				// Only a primary press or a hover can pick the scene. A drag already has its target.
				let pick = match input {
					Input::Mouse { kind: MouseKind::Pressed, button: crate::types::Button::Left, modifiers, .. } => {
						modifiers & crate::types::modifiers::ALT == 0 && self.recorded_pick.is_none()
					}
					Input::Mouse { kind: MouseKind::Moved, buttons: 0, .. } => true,
					_ => false,
				};
				let draw = pick.then(|| self.scene_draw());
				let stage = (*kind != MouseKind::Moved || self.handles.stage_drag.is_some()).then(|| self.stage_input());
				self.handles.cursor = UNWRITTEN.into();
				let taken = if *kind == MouseKind::Moved && !self.handles.dragging() {
					if *buttons == 0 {
						let ctx = HandleCtx { setup: &setup, doc: &*self.doc, view: &view, draw: draw.as_ref(), frame: self.frame, frame_count: setup.frame_count, recorded_pick: self.recorded_pick.clone() };
						handles::hover(&mut self.handles, &ctx, *x, *y);
					}
					Claim::Passed
				} else {
					let mut ctx = HandleCtx { setup: &setup, doc: self.doc.edit(), view: &view, draw: draw.as_ref(), frame: self.frame, frame_count: setup.frame_count, recorded_pick: self.recorded_pick.clone() };
					handles::pointer_with(&mut self.handles, input, &mut ctx, stage.as_ref())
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
				let stage = self.stage_input();
				// ObjectPathHandles' key listener is on the window's capture phase, before the camera's
				let claim = {
					let mut ctx = HandleCtx { setup: &setup, doc: self.doc.edit(), view: &view, draw: None, frame: self.frame, frame_count: setup.frame_count, recorded_pick: self.recorded_pick.clone() };
					handles::stage_key_capture(&mut self.handles, input, &mut ctx, Some(&stage))
				};
				if claim == Claim::Taken {
					return;
				}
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
					let mut ctx = HandleCtx { setup: &setup, doc: self.doc.edit(), view: &view, draw: None, frame: self.frame, frame_count: setup.frame_count, recorded_pick: self.recorded_pick.clone() };
					handles::key_with(&mut self.handles, input, &mut ctx, &mut self.eye, Some(&stage));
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
		if !self.interrupted {
			self.shot = Some(self.shot_follow());
		}
	}

	pub fn state(&self) -> ViewState {
		self.snapshot(self.doc.clone())
	}

	/// For read-only input the caller already holds the document, but still
	/// needs current cameras, handles, cursor and history.
	pub(crate) fn state_without_doc(&self) -> Value {
		let mut state = oracle::state_value(&self.snapshot(Value::Null));
		state.remove("doc");
		state
	}

	fn snapshot(&self, doc: Value) -> ViewState {
		let view = self.view_cam();
		let (handles, char_handles) = handles::project_handles(&self.handles, &self.doc, self.frame, &view, &self.setup.main_pane);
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
			doc,
		}
	}

	/// The draw at the current frame in the oracle's shape (page.js DRAW): frame, background, fog, cameras, export
	/// camera, items, lights.
	pub fn draw(&self) -> Value {
		let shot = self.shot_follow();
		let cams = ViewCams { editor: self.eye.cam.clone(), shot: shot.clone(), look_through_shot: self.look_through_shot };
		let d = scene::draw_at(&self.doc, self.frame, &cams, &self.setup, &self.show());
		let mut out = scene::summary(&d);
		// the furniture App.jsx mounts, where the scene's traverse meets it (the sun before the floor, the rest after
		// the cast), as the oracle reads every drawn node of the scene
		let mounted = crate::furniture::mounted(&crate::furniture::Ctx { studio: self, draw: &d });
		if let Some(Value::Arr(items)) = out.get("items").cloned() {
			let records = |ps: &[crate::furniture::Piece]| ps.iter().flat_map(|p| p.records.iter().cloned()).collect::<Vec<_>>();
			let mut all = records(&mounted.before);
			all.extend(items);
			all.extend(records(&mounted.after));
			out.set("items", Value::Arr(all));
		}
		out.set("frame", Value::Num(self.frame as f64));
		let active = if self.look_through_shot { shot.clone() } else { self.eye.cam.clone() };
		out.set("cameras", Value::obj(vec![("editor", oracle::cam_value(&Some(self.eye.cam.clone()))), ("active", oracle::cam_value(&Some(active))), ("shot", oracle::cam_value(&Some(shot.clone())))]));
		out.set("exportCamera", camera::shot_camera::export_camera_from(&shot, self.scene(), self.shot_scene(), self.frame as f64));
		out
	}
}

/// What the page gives at open when no three.js viewport made the cameras (bind-input, PORT-BIND.md): the chrome
/// around the canvas (viewport-visible-rect.js reads `.studio-left-column`, `.studio-right-column`, `.topbar`,
/// `.studio-dock-slot`), the plan's zoom (`workspaceLayout.planZoom`) and the active character (cast.js `activeChar`).
#[derive(Debug, Clone, Default)]
pub struct PageStart {
	pub chrome: Chrome,
	pub plan_zoom: Option<f64>,
	pub active_character: Option<String>,
}

/// The cameras' first pose, as the mounted scene gave them (App.jsx's `<PerspectiveCamera>` and `<OrthographicCamera>`
/// props, then the components that moved them before the first frame was read).
fn perspective_at(position: [f64; 3], fov: f64, aspect: f64) -> CamState {
	let far = crate::scene::world_scale::WORLD.camera_far;
	let mut cam = CamState {
		kind: "PerspectiveCamera".into(),
		position,
		quaternion: [0.0, 0.0, 0.0, 1.0],
		up: [0.0, 1.0, 0.0],
		world: [0.0; 16],
		projection: perspective_projection(fov, aspect, 0.1, far, 1.0, None).e,
		fov: Some(fov),
		aspect: Some(aspect),
		near: 0.1,
		far,
		zoom: 1.0,
		ortho: None,
		view_offset: None,
	};
	update_world(&mut cam);
	cam
}

/// The plan camera: App.jsx `<OrthographicCamera near 0.1 far 80 position [0, 24, 0] rotation [-PI / 2, 0, 0]>`, then
/// dualview's `applyPlanView(planCam, { x: 0, z: 0, zoom: planZoom }, planPane.w / planPane.h)` (the plan pane is the
/// inset; a hidden inset is 0 x 0, so its aspect is NaN, as the JS leaves it).
fn plan_camera(setup: &Setup, plan_zoom: f64) -> CamState {
	use crate::handles::plan_navigation::{apply_plan_view, PlanView};
	let world_position = crate::scene::world_scale::WORLD.position;
	let aspect = setup.inset_pane[2] / setup.inset_pane[3];
	let f = apply_plan_view(&PlanView { x: 0.0, z: 0.0, zoom: plan_zoom }, aspect, world_position);
	let mut cam = CamState {
		kind: "OrthographicCamera".into(),
		position: [f.x, 24.0, f.z],
		quaternion: [0.0, 0.0, 0.0, 1.0],
		up: [0.0, 1.0, 0.0],
		world: [0.0; 16],
		projection: orthographic_projection([f.left, f.right, f.top, f.bottom], 0.1, 80.0, 1.0, None).e,
		fov: None,
		aspect: None,
		near: 0.1,
		far: 80.0,
		zoom: 1.0,
		ortho: Some([f.left, f.right, f.top, f.bottom]),
		view_offset: None,
	};
	set_rotation(&mut cam, -cc_doc::math::PI / 2.0, 0.0, 0.0);
	cam
}

/// dualview.jsx `updateVisibleViewOffsets` for the editor camera: the view offset that centres the picture in the part
/// of the canvas no chrome covers, at the main pane's aspect.
pub fn visible_offset(cam: &mut CamState, setup: &Setup, chrome: &Chrome) {
	let aspect = setup.main_pane[2] / setup.main_pane[3];
	let offset = visible_view_offset(Some(DomRect::from_rect(setup.canvas)), chrome, aspect);
	update_visible_view_offset(cam, offset, aspect);
}

impl Studio {
	/// The session on a page whose three.js viewport is not mounted: the cameras made here as the mounted scene made
	/// them (the editor at App.jsx's props, then `EditorCamSeed` on the active character, then the visible view
	/// offset; the shot camera at ShotRig's preset seed, which the first settle follows into the playhead's shot; the
	/// plan camera), the rest of `s` (selection, history, frame, document) as the page holds it.
	pub fn fresh(setup: &Setup, s: &ViewState, start: &PageStart) -> Studio {
		let scene = s.doc.get("scene").unwrap_or(&Value::Null);
		let rows = scene.path(&["stage", "characters"]).and_then(Value::as_arr).unwrap_or(&[]);
		// cast.js: `characters.find(entry => entry.id === activeCharacterId) ?? characters[0]`
		let subject = start.active_character.as_deref().and_then(|id| rows.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(id))).or(rows.first());
		let aspect = setup.main_pane[2] / setup.main_pane[3];
		let mut eye = EditorEye::from_cam(&perspective_at([3.6, 2.7, 5.4], 55.0, aspect));
		camera::stage_canvas_rigs::editor_cam_seed(&mut eye, subject);
		visible_offset(&mut eye.cam, setup, &start.chrome);
		// ShotRig seeds once per (preset, nonce), at its mount: the page mounts on the empty start stage
		// (scenes.js DEFAULT_SCENE_STAGE, no characters, so App's `framingSubject` is the origin) before a project is
		// read, and loading the project changes neither preset nor nonce. The JS page then reads the seed's rotation
		// (the shared look) at App.jsx's prop position `<PerspectiveCamera position={[0.97, 1.62, 2.39]}>`, not the
		// seed's position (recorded in every JS run of the screen corpus), until a shot's rig moves the camera.
		let mut at_mount = scene.clone();
		if let Some(stage) = at_mount.get_mut("stage") {
			stage.set("characters", Value::Arr(Vec::new()));
		}
		let mut shot = camera::shot_camera::seed_shot_camera(&at_mount);
		shot.position = [0.97, 1.62, 2.39];
		update_world(&mut shot);
		let state = ViewState {
			editor: Some(eye.cam.clone()),
			active: Some(if s.look_through_shot { shot.clone() } else { eye.cam.clone() }),
			shot: Some(shot),
			plan: Some(plan_camera(setup, start.plan_zoom.unwrap_or(1.0))),
			active_is: if s.look_through_shot { "shot" } else { "editor" }.to_string(),
			..s.clone()
		};
		let mut studio = Studio::seeded(setup, &state);
		studio.eye.yaw = eye.yaw;
		studio.eye.pitch = eye.pitch;
		// the frames drawn before the page is read: MoveRig and FollowCamRig move the shot camera to the playhead
		studio.settle();
		studio
	}

	/// The page's layout changed (a window resize, a pane or panel resized): the session's rectangles and the editor
	/// camera's visible view offset, as DualRender sets them on the next frame.
	pub fn resize(&mut self, setup: Setup, chrome: &Chrome) {
		self.setup = setup;
		visible_offset(&mut self.eye.cam, &self.setup, chrome);
	}

	/// FlyControls `endGesture()` with no pointer (window `blur`, the pointer lock lost): the held navigation ends,
	/// its keys are dropped and the cursor cleared.
	pub fn blur(&mut self) {
		if self.eye.gesture.is_none() {
			return;
		}
		self.eye.gesture = None;
		self.eye.keys.clear();
		self.eye.cursor = String::new();
		self.eye.flying = false;
		self.cursor = String::new();
	}
}

/// The document's draw the viewport shows now (editor camera, or the shot camera when looking through it): what the
/// furniture slots read (PORT-BIND.md).
pub fn view_draw(s: &Studio) -> SceneDraw {
	let cams = ViewCams { editor: s.eye.cam.clone(), shot: s.shot_camera(), look_through_shot: s.look_through_shot };
	scene::draw_at(&s.doc, s.frame, &cams, &s.setup, &s.show())
}

/// What the pickers ray-cast: the document's draw and the furniture's items (the key-light sun, the camera ghost, the
/// gizmos' pick proxies, the stage's marks), as the JS pickers cast the whole scene.
pub fn pick_draw(s: &Studio) -> SceneDraw {
	let mut draw = view_draw(s);
	let mounted = crate::furniture::pick_targets(&crate::furniture::Ctx { studio: s, draw: &draw });
	crate::furniture::add_to_draw(&mut draw, &mounted);
	draw
}

