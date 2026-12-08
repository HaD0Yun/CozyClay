//! The final picture's draw list of a document at a frame (PORT-BIND.md). Owner: lane bind-video.
//!
//! The chain the kernel's video and stills draw: the document at a frame -> cc-view's draw (`scene::draw_at`, the
//! export camera of the frame, no editor furniture) -> bound as the viewport binds it (list.rs: looks, sculpt meshes
//! from cc-shape, lights with their shadows) -> what the export's capture rig changes for its draw (stage-capture.jsx
//! CaptureRig `render`: the shot camera's clone at the output aspect, the gizmo layer off, the capture's fog range)
//! -> the finish look of the stage (`Look::passes`, stage-finish-view.jsx's choice) -> cc-gpu's pass graph.
//!
//! The camera of a frame is the Studio's export camera (App.jsx `sampleStudioStateAt` as cc-view's shot_camera.rs
//! ports it): the shot that owns the frame sampled in its own mode (keys, rail, follow), applied to the shot camera
//! (MoveRig `apply`, ShotLookApplier). The whole timeline's video draws a frame no shot owns through the camera of
//! the last shot that ended before it, held at its last frame, else the first shot's opening camera: the camera the
//! Studio's playing export holds there (CONTRACT-HUMAN.md 6.1).
use crate::list::{gpu_list, Report};
use cc_doc::json::Value;
use cc_gpu::frame::{DrawList, Fog, Layer};
use cc_view::camera::controls::update_world;
use cc_view::camera::cuts::shot_at_frame;
use cc_view::camera::shot_camera::{apply_sample, sample_camera_at, seed_shot_camera, shot_camera_follow, Placed, ShotScene};
use cc_view::camera::three_math::perspective_projection;
use cc_view::scene::EditorShow;
use cc_view::types::{CamState, Setup, ViewCams};

/// Which camera the picture is drawn through (the kernel's `--view`).
#[derive(Debug, Clone, PartialEq)]
pub enum View {
	/// The shot with this id (`Some`), or the shot that owns the frame (`None`).
	Shot(Option<String>),
	/// The whole timeline's video: the camera of the shot that owns each frame, held through a gap.
	Timeline,
	/// The plan from above: not a picture of this chain (the kernel's diagram, cc-render).
	Plan,
}

/// One picture: frame, view, size in pixels and the Studio's view setting "Toon look" (stage-finish-view.jsx; on
/// unless switched off; a box project draws its plain look either way).
#[derive(Debug, Clone)]
pub struct Picture {
	pub frame: u32,
	pub view: View,
	pub width: u32,
	pub height: u32,
	pub toon: bool,
}

/// The shot camera's layers (dualview.jsx: layers 0 and 3; 690 of 690 recorded captures drew with mask 9), the gizmo
/// layer taken off by the capture rig (`cc_gpu::capture::capture_layers`).
pub const SHOT_CAMERA_LAYERS: u32 = 0b1001;

/// Why a picture is not drawn: `NotFound` (no shot, no shot owns the frame) or anything else, with the sentence.
#[derive(Debug, Clone, PartialEq)]
pub enum Refused {
	NotFound(String),
	Invalid(String),
}

impl Refused {
	pub fn message(&self) -> &str {
		match self {
			Refused::NotFound(m) | Refused::Invalid(m) => m,
		}
	}
}

/// `{ activeSceneId, scene }` of a project document (cc-view's document), the active scene as kernel-doc.js reads it.
pub fn view_doc(doc: &Value) -> Value {
	let scene = cc_view::page::kernel_doc::active_scene(doc).cloned().unwrap_or(Value::Null);
	Value::obj(vec![("activeSceneId", doc.path(&["scenes", "activeSceneId"]).cloned().unwrap_or(Value::Null)), ("scene", scene)])
}

fn num(v: &Value, key: &str) -> Option<f64> {
	v.get(key).and_then(Value::as_f64)
}

/// The shot and the frame of it whose camera draws `frame` through `view`.
fn camera_source<'a>(shots: &'a [Value], view: &View, frame: u32) -> Result<(&'a Value, f64), Refused> {
	let at = frame as f64;
	match view {
		View::Plan => Err(Refused::Invalid("the plan is the kernel's diagram, not a picture of the shot camera".into())),
		View::Shot(Some(id)) => shots.iter().find(|s| s.get("id").and_then(Value::as_str) == Some(id.as_str())).map(|s| (s, at)).ok_or_else(|| Refused::NotFound(format!("no shot {id}"))),
		View::Shot(None) => shot_at_frame(shots, at).map(|s| (s, at)).ok_or_else(|| Refused::NotFound(format!("no shot owns frame {frame}"))),
		View::Timeline => {
			if let Some(s) = shot_at_frame(shots, at) {
				return Ok((s, at));
			}
			let end = |s: &Value| num(s, "endFrame").unwrap_or(f64::NAN);
			let start = |s: &Value| num(s, "startFrame").unwrap_or(f64::NAN);
			let before = shots.iter().filter(|s| end(s) < at).max_by(|a, b| end(a).partial_cmp(&end(b)).unwrap_or(std::cmp::Ordering::Equal));
			let first = shots.iter().min_by(|a, b| start(a).partial_cmp(&start(b)).unwrap_or(std::cmp::Ordering::Equal));
			match (before, first) {
				(Some(s), _) => Ok((s, end(s))),
				(None, Some(s)) => Ok((s, start(s))),
				(None, None) => Err(Refused::NotFound("the scene has no shot: the whole timeline has no camera to be drawn through (view plan draws it from the top)".into())),
			}
		}
	}
}

/// The shot envelope with the cast where it stands at each frame, as the Studio session reads it (cc-view
/// page/session.rs `shot_scene`: root-path.js `placementAt` for x, z and the heading, the row's own y).
pub fn shot_scene(scene: &Value) -> ShotScene {
	ShotScene::with_placement(scene, &|row, frame| {
		let p = cc_view::scene::root_path::placement_at(row, frame);
		let y = match row.get("y") {
			None | Some(Value::Null) => 0.0,
			Some(v) => v.as_f64().unwrap_or(f64::NAN),
		};
		Placed { x: p.x, y, z: p.z, rot: p.rot }
	})
}

/// The export camera of `frame` at the output's aspect: the shot sampled in its own mode, applied to the shot camera
/// (ShotRig's seed); a shot the sample answers nothing for keeps the shot camera MoveRig leaves (`readStudioCamera`).
/// The capture rig's clone takes the output's aspect (`cam.aspect = width / height`, no view offset).
pub fn export_camera(scene: &Value, view: &View, frame: u32, width: u32, height: u32) -> Result<CamState, Refused> {
	let shots = scene.path(&["shotDocument", "shots"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
	let (shot, at) = camera_source(&shots, view, frame)?;
	let shot_scene = shot_scene(scene);
	let seed = seed_shot_camera(scene);
	let mut cam = match sample_camera_at(&shot_scene, Some(shot), at, false) {
		Some(sample) => apply_sample(&seed, &sample),
		None => shot_camera_follow(&seed, &shot_scene, at),
	};
	let aspect = width as f64 / height as f64;
	cam.aspect = Some(aspect);
	cam.view_offset = None;
	cam.projection = perspective_projection(cam.fov.unwrap_or(45.0), aspect, cam.near, cam.far, cam.zoom, None).e;
	update_world(&mut cam);
	Ok(cam)
}

/// The draw list of `doc` (a project document, as the kernel holds it) for `picture`, with what the binding did.
pub fn picture_draw(doc: &Value, picture: &Picture) -> Result<(DrawList, Report), Refused> {
	let vdoc = view_doc(doc);
	let scene = vdoc.get("scene").filter(|s| !s.is_null()).ok_or_else(|| Refused::Invalid("the document has no scene".into()))?;
	let stage = scene.get("stage").cloned().unwrap_or(Value::Null);
	let cam = export_camera(scene, &picture.view, picture.frame, picture.width, picture.height)?;
	let (w, h) = (picture.width as f64, picture.height as f64);
	// the capture draws offscreen at its own size; the page around it is not read by the draw
	let setup = Setup { window: [w, h], dpr: 1.0, canvas: [0.0, 0.0, w, h], buffer: [w, h], main_pane: [0.0, 0.0, w, h], inset_pane: [0.0; 4], look_through_shot: true, frame_count: scene.path(&["shotDocument", "frameCount"]).and_then(Value::as_f64).unwrap_or(360.0) as u32 };
	let cams = ViewCams { editor: cam.clone(), shot: cam, look_through_shot: true };
	// nothing selected, no grid view; the light UI theme (the recorded pages': 31 of 31 studio-lit captures carry its
	// hemisphere ground)
	let show = EditorShow::default();
	let draw = cc_view::scene::draw_at(&vdoc, picture.frame, &cams, &setup, &show);
	let (mut list, report) = gpu_list(&draw, scene);
	// the capture camera's layers: an item is in the picture when it is on a layer the camera draws
	let mask = cc_gpu::capture::capture_layers(SHOT_CAMERA_LAYERS);
	for (item, info) in list.items.iter_mut().zip(&draw.info) {
		item.layer = if info.layers & mask != 0 { Layer::Both } else { Layer::ViewOnly };
	}
	list.layer = Layer::PictureOnly;
	// the canvas's tone curve: the Studio's Canvas keeps react-three-fiber's default, ACES Filmic (129 of 129 recorded
	// captures drawn without the finish: three's constant 4); with the finish on, its pass draws in the look's own curve
	list.look.tone_mapping = cc_gpu::frame::ToneMapping::AcesFilmic;
	list.overlays.clear();
	// the capture's fog: the haze's own range, else the horizon of the room
	let atmosphere = cc_gpu::stage_set::atmosphere(&stage, show.light_theme, show.grid);
	let (near, far) = cc_gpu::capture::capture_fog(atmosphere.capture_fog);
	if let Some(Fog::Linear { near: n, far: f, .. }) = &mut list.look.fog {
		*n = near as f32;
		*f = far as f32;
	}
	// the finish look: stage-finish-view.jsx's choice for the project's form and the view setting
	list.look.passes = cc_view::scene::finish_look::passes_for(&stage, doc.get("form").and_then(Value::as_str), picture.toon);
	Ok((list, report))
}

/// The draw list of `doc` for `picture`.
pub fn picture_list(doc: &Value, picture: &Picture) -> Result<DrawList, String> {
	picture_draw(doc, picture).map(|(list, _)| list).map_err(|e| e.message().to_string())
}
