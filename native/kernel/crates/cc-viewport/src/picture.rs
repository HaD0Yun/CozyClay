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
use cc_view::camera::shot_camera::{apply_sample, sample_camera_at, seed_shot_camera, shot_camera_follow, ShotScene};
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
	/// The plan from above (tool_picture.rs): `[centre x, centre z, half width, half height]` of the floor it shows,
	/// or none to fit it to the drawn records.
	Plan(Option<[f64; 4]>),
	/// A camera the caller gives, with records drawn see-through or alone (tool_picture.rs).
	Camera(crate::tool_picture::Given),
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

/// `{ activeSceneId, scene }` of a project document (cc-view's document), the active scene as kernel-doc.js reads it,
/// each record's transform as the Studio holds it once it has opened the file (`transform_limits`).
pub fn view_doc(doc: &Value) -> Value {
	let mut scene = cc_view::page::kernel_doc::active_scene(doc).cloned().unwrap_or(Value::Null);
	if let Some(objects) = scene.get_mut("objects").and_then(Value::as_arr_mut) {
		objects.iter_mut().for_each(transform_limits);
	}
	Value::obj(vec![("activeSceneId", doc.path(&["scenes", "activeSceneId"]).cloned().unwrap_or(Value::Null)), ("scene", scene)])
}

/// scene-objects.js `normalizeSceneObject`'s transform (the page runs it on every record of a file it opens):
/// `TRANSFORM_LIMITS` on each numeric channel the record has: x and z within the room, y from the floor up (0 .. the
/// room; a carried record's numbers are local to its bone, and the Studio clamps them all the same), the turns
/// wrapped to [-180, 180), the scales within 0.01 .. the room's. A record already in its limits is unchanged.
fn transform_limits(object: &mut Value) {
	for key in cc_view::handles::object_patch::TRANSFORM_KEYS {
		let Some(v) = object.get(key).and_then(Value::as_f64).filter(|v| v.is_finite()) else { continue };
		if let Some(limited) = cc_view::handles::object_patch::transform_limit(key, v).filter(|l| *l != v) {
			object.set(key, Value::Num(limited));
		}
	}
}

fn num(v: &Value, key: &str) -> Option<f64> {
	v.get(key).and_then(Value::as_f64)
}

/// The shot and the frame of it whose camera draws `frame` through `view`.
/// The shot a frame is drawn through and the frame it is sampled at; None: a timeline with no shot at all, drawn through
/// the seeded shot camera (ShotRig's preset framing of the active character, `seed_shot_camera`), as the Studio's
/// export draws a shotless project through its shot camera. Changed from the JS page, which keeps the seed it made
/// before the project opened (around the startup subject): PORT-BIND.md, lane flip.
fn camera_source<'a>(shots: &'a [Value], view: &View, frame: u32) -> Result<Option<(&'a Value, f64)>, Refused> {
	let at = frame as f64;
	match view {
		View::Plan(_) | View::Camera(_) => Err(Refused::Invalid("the plan and a given camera are not a shot's camera".into())),
		View::Shot(Some(id)) => shots.iter().find(|s| s.get("id").and_then(Value::as_str) == Some(id.as_str())).map(|s| Some((s, at))).ok_or_else(|| Refused::NotFound(format!("no shot {id}"))),
		View::Shot(None) => shot_at_frame(shots, at).map(|s| Some((s, at))).ok_or_else(|| Refused::NotFound(format!("no shot owns frame {frame}"))),
		View::Timeline => {
			if let Some(s) = shot_at_frame(shots, at) {
				return Ok(Some((s, at)));
			}
			let end = |s: &Value| num(s, "endFrame").unwrap_or(f64::NAN);
			let start = |s: &Value| num(s, "startFrame").unwrap_or(f64::NAN);
			let before = shots.iter().filter(|s| end(s) < at).max_by(|a, b| end(a).partial_cmp(&end(b)).unwrap_or(std::cmp::Ordering::Equal));
			let first = shots.iter().min_by(|a, b| start(a).partial_cmp(&start(b)).unwrap_or(std::cmp::Ordering::Equal));
			match (before, first) {
				(Some(s), _) => Ok(Some((s, end(s)))),
				(None, Some(s)) => Ok(Some((s, start(s)))),
				(None, None) => Ok(None),
			}
		}
	}
}

/// The shot envelope with the cast where its takes, placements, routes and carries put it at each frame, as the
/// Studio session reads it (cc-view `stage_canvas_rigs::playback_shot_scene`, App.jsx `playbackScene`).
pub fn shot_scene(scene: &Value) -> ShotScene {
	cc_view::camera::stage_canvas_rigs::playback_shot_scene(scene)
}

/// The export camera of `frame` at the output's aspect: the shot sampled in its own mode, applied to the shot camera
/// (ShotRig's seed); a shot the sample answers nothing for keeps the shot camera MoveRig leaves (`readStudioCamera`).
/// The capture rig's clone takes the output's aspect (`cam.aspect = width / height`, no view offset).
pub fn export_camera(scene: &Value, view: &View, frame: u32, width: u32, height: u32) -> Result<CamState, Refused> {
	match view {
		View::Plan(frame_of) => return crate::tool_picture::plan_camera(scene, *frame_of, frame, width, height),
		View::Camera(given) => return crate::tool_picture::given_camera(scene, given, frame, width, height),
		_ => {}
	}
	let shots = scene.path(&["shotDocument", "shots"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
	let source = camera_source(&shots, view, frame)?;
	let shot_scene = shot_scene(scene);
	let seed = seed_shot_camera(scene);
	let mut cam = match source {
		Some((shot, at)) => match sample_camera_at(&shot_scene, Some(shot), at, false) {
			Some(sample) => apply_sample(&seed, &sample),
			None => shot_camera_follow(&seed, &shot_scene, at),
		},
		None => shot_camera_follow(&seed, &shot_scene, frame as f64),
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
	let cam = export_camera(scene, &picture.view, picture.frame, picture.width, picture.height)?;
	picture_draw_cam(doc, picture, cam)
}

/// `picture_draw` through a camera the caller gives (the page's stills: the shot camera as the session holds it, a
/// verify view's own eye), not the export camera of the frame; `picture.view` is not read.
pub fn picture_draw_cam(doc: &Value, picture: &Picture, cam: CamState) -> Result<(DrawList, Report), Refused> {
	let vdoc = view_doc(doc);
	let scene = vdoc.get("scene").filter(|s| !s.is_null()).ok_or_else(|| Refused::Invalid("the document has no scene".into()))?;
	let stage = scene.get("stage").cloned().unwrap_or(Value::Null);
	let (w, h) = (picture.width as f64, picture.height as f64);
	// the capture draws offscreen at its own size; the page around it is not read by the draw
	let setup = Setup { window: [w, h], dpr: 1.0, canvas: [0.0, 0.0, w, h], buffer: [w, h], main_pane: [0.0, 0.0, w, h], inset_pane: [0.0; 4], look_through_shot: true, frame_count: scene.path(&["shotDocument", "frameCount"]).and_then(Value::as_f64).unwrap_or(360.0) as u32 };
	let cams = ViewCams { editor: cam.clone(), shot: cam, look_through_shot: true };
	// nothing selected, no grid view; the light UI theme (the recorded pages': 31 of 31 studio-lit captures carry its
	// hemisphere ground)
	let show = EditorShow::default();
	let mut draw = cc_view::scene::draw_at(&vdoc, picture.frame, &cams, &setup, &show);
	// the plan's orthographic camera (cc-view's draw writes every camera as a perspective one)
	let ortho = crate::tool_picture::projection_of(&cams.shot);
	if let Some(p) = ortho {
		draw.list.camera.projection = p;
	}
	// the capture camera's layers: an item is in the picture when it is on a layer the camera draws (set on cc-view's
	// items, one per info, before `gpu_list` turns a scatter part into one item per instance)
	let mask = cc_gpu::capture::capture_layers(SHOT_CAMERA_LAYERS);
	for (item, info) in draw.list.items.iter_mut().zip(&draw.info) {
		item.layer = if info.layers & mask != 0 { Layer::Both } else { Layer::ViewOnly };
	}
	let (mut list, report) = gpu_list(&draw, scene);
	if let Some(p) = ortho {
		list.camera.projection = p;
	}
	if let View::Camera(given) = &picture.view {
		crate::tool_picture::stage(&mut list, &draw, given);
	}
	object_light_shadows(&mut list, &draw, scene, picture.frame);
	list.layer = Layer::PictureOnly;
	// the effects' particles and ribbons (EffectsLayer, the picture group's; cc-view draws only their editor markers):
	// crate cc-gpu's effect meshes of the document's emitters at the frame, in the Studio's take (the shot document's
	// length, 24 fps, the cast's object tracks)
	let objects = scene.get("objects").and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
	let take = cc_gpu::effects::Take { frame_count: setup.frame_count as f64, fps: 24.0, tracks: Some(cc_gpu::effect_meshes::object_tracks_of(doc)) };
	cc_gpu::effect_meshes::add_to(&mut list, cc_gpu::effect_meshes::document_effects(&objects, take, picture.frame as f64, 1.0, None));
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
	// the plan sees the floor from 24 m: no fog (tool_picture.rs)
	if matches!(picture.view, View::Plan(_)) {
		list.look.fog = None;
	}
	// the finish look: stage-finish-view.jsx's choice for the project's form and the view setting
	let form = doc.get("form").and_then(Value::as_str);
	list.look.passes = cc_view::scene::finish_look::passes_for(&stage, form, picture.toon);
	// the look's surface layer (stage-finish-surface.js reads FINISH_LOOKS[look].surface; the device reads it from the
	// finish pass, device.rs `surface_of_list`), which `finish::stage_pass` does not carry
	let look = cc_gpu::composite::look_for(form, picture.toon).and_then(cc_gpu::finish::finish_look);
	if let Some(look) = &look {
		for pass in list.look.passes.iter_mut().filter(|p| p.program == "stage-finish.js") {
			pass.params.extend(surface_params(&look.surface));
		}
	}
	let bands = look.as_ref().is_some_and(|l| matches!(l.surface, cc_gpu::finish::Surface::Bands { .. }));
	aim_fill_lights(&mut list, &draw, &stage, bands);
	Ok((list, report))
}

/// The draw list of `doc` for `picture`.
pub fn picture_list(doc: &Value, picture: &Picture) -> Result<DrawList, String> {
	picture_draw(doc, picture).map(|(list, _)| list).map_err(|e| e.message().to_string())
}

/// A finish look's surface layer as the finish pass's params (`surface.plain`, `surface.bands.<key>` with the JS keys).
pub fn surface_params(surface: &cc_gpu::finish::Surface) -> Vec<(String, cc_gpu::frame::Param)> {
	use cc_gpu::frame::Param;
	match surface {
		cc_gpu::finish::Surface::Plain => vec![("surface.plain".into(), Param::Bool(true))],
		cc_gpu::finish::Surface::Bands { level, fill, pool, pool_at, pool_soft, reach } => [("level", level), ("fill", fill), ("pool", pool), ("poolAt", pool_at), ("poolSoft", pool_soft), ("reach", reach)].into_iter().map(|(k, v)| (format!("surface.bands.{k}"), Param::Float(*v as f32))).collect(),
	}
}

/// stage-finish-surface.js `applySurfaceLook`'s lights (`aimFillLight`): the stage rig's fill and rim (room.jsx
/// `userData-fillLight`) have no direction under a look with bands (the target on the light itself, as cc-view's room
/// hands them) and their own aim, three's default target at the origin, under any other look and with the look off.
/// The rig's lights come first in the list, without owner marks, in `stage_light_recs`'s order (list.rs reads them
/// the same way for their shadows).
pub fn aim_fill_lights(list: &mut DrawList, draw: &cc_view::scene::SceneDraw, stage: &Value, bands: bool) {
	use cc_gpu::frame::Light;
	let mut recs = cc_gpu::lights::stage_light_recs(stage, false, false);
	for (i, light) in list.lights.iter_mut().enumerate() {
		if !draw.light_owners.get(i).is_some_and(|o| o.is_null() || o.as_obj().is_some_and(|f| f.is_empty())) {
			break;
		}
		let Some(rec) = recs.get_mut(i) else { break };
		if rec.role != "fill" {
			continue;
		}
		if let Light::Directional { position, target, .. } = light {
			rec.position = position.map(f64::from);
			cc_gpu::lights::aim_fill_light(rec, bands);
			*target = rec.target.unwrap_or([0.0; 3]).map(|x| x as f32);
		}
	}
}

/// The shadows of the light objects (scene-lights.jsx makeLight, scene-light-place.js placeSceneLight): cc-view hands
/// each light with `shadow: None` and list.rs gives the stage rig's its shadow; a light object that casts (within the
/// page's cap, lights.js practicalShadows) gets the shadow `cc_gpu::lights::object_light` makes for its record at
/// the light's world place.
pub fn object_light_shadows(list: &mut DrawList, draw: &cc_view::scene::SceneDraw, scene: &Value, frame: u32) {
	use cc_gpu::frame::Light;
	let objects = scene.get("objects").and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
	let (casting, _, _) = cc_gpu::lights::practical_shadows(&objects);
	for (i, light) in list.lights.iter_mut().enumerate() {
		let Some(owner) = draw.light_owners.get(i) else { continue };
		let Some(id) = owner.get("sceneObjectId").and_then(Value::as_str) else { continue };
		let Some(object) = objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id)) else { continue };
		let Some(world) = draw.lights.get(i).and_then(|l| l.get("world")).and_then(Value::as_arr).filter(|w| w.len() == 16) else { continue };
		let world: [f32; 16] = std::array::from_fn(|k| world[k].as_f64().unwrap_or(0.0) as f32);
		let allowed = casting.iter().any(|c| c.as_str() == Some(id));
		let made = cc_gpu::lights::object_light(object, &world, frame, allowed);
		let shadow = match &made {
			Some(Light::Directional { shadow, .. } | Light::Point { shadow, .. } | Light::Spot { shadow, .. }) => shadow.clone(),
			_ => None,
		};
		if let Light::Directional { shadow: s, .. } | Light::Point { shadow: s, .. } | Light::Spot { shadow: s, .. } = light {
			*s = shadow;
		}
	}
}
