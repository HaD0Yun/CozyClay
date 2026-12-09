//! The agent's tool pictures through the final picture's chain (picture.rs), drawn by cc-gpu: the plan from above and
//! a picture through a camera the caller gives. Lane plan-picture.
//!
//! Both are the Studio's picture of the document at a frame (the same draw list a shot picture draws: a sculpt's
//! parts as cc-shape builds them, the figures, the effects' particles and ribbons, the lights, the stage set); only the
//! camera differs.
//!
//! - The plan: straight down on the set and cast, fitted to the picture, an orthographic camera turned as the Studio's
//!   plan camera is (App.jsx `<OrthographicCamera position [0, 24, 0] rotation [-PI / 2, 0, 0]>`: +x to the right, +z
//!   toward the bottom). It is fitted as the kernel's plan was fitted (the drawn records' footprint with a 10 %
//!   margin on each side, at least 2 m across), from the drawn meshes of the records instead of the measured boxes.
//!   The capture's fog is left off (a camera 24 m above the floor would see it fogged).
//! - A given camera (renderFrameBuffer's view, stage-capture.jsx `renderView`: verify_result's own cameras, the
//!   closeups, the v4 render tool): the shot camera of the frame cloned, then put at `eye`, turned by `quaternion`,
//!   its vertical field `fov_deg` (and `near`, `far` when given), at the output's aspect. `fade` draws those scene
//!   objects see-through (capture-fade.js `withFaded`: every material of their meshes transparent at 0.18 of its
//!   opacity, no depth write; a figure is never faded); `only`, when given, draws those objects alone of the
//!   document's records, and the figures only when it lists the word "character" (the closeup's staging hides every
//!   other record's drawn node, its `ownerOf` naming any figure's node "character": studio-closeup.js `within`).
use crate::picture::{export_camera, View};
use cc_doc::json::Value;
use cc_gpu::frame::{DrawList, Material, Projection};
use cc_view::camera::controls::update_world;
use cc_view::camera::three_math::{orthographic_projection, perspective_projection};
use cc_view::scene::{EditorShow, SceneDraw};
use cc_view::types::{CamState, Setup, ViewCams};

/// A camera the caller gives (renderFrameBuffer's `view`).
#[derive(Debug, Clone, PartialEq)]
pub struct Given {
	pub eye: [f64; 3],
	/// [x, y, z, w]
	pub quaternion: [f64; 4],
	pub fov_deg: f64,
	pub near: Option<f64>,
	pub far: Option<f64>,
	/// Scene object ids drawn see-through.
	pub fade: Vec<String>,
	/// Scene object ids drawn alone, "character" for every figure (none: every record).
	pub only: Option<Vec<String>>,
}

/// capture-fade.js `FADE_OPACITY`.
pub const FADE_OPACITY: f32 = 0.18;
/// The Studio's plan camera height and planes (App.jsx `<OrthographicCamera near 0.1 far 80 position [0, 24, 0]>`).
const PLAN_HEIGHT: f64 = 24.0;
const PLAN_NEAR: f64 = 0.1;
const PLAN_FAR: f64 = 80.0;
/// The plan's fit: at least this many metres across, and this much of the footprint around it (the kernel's plan).
const PLAN_MIN_SPAN: f64 = 2.0;
const PLAN_MARGIN: f64 = 1.2;

/// The record a drawn item belongs to: a scene object's or a figure's id; none for the stage set.
pub fn owner_id(owner: &Value) -> Option<&str> {
	owner.get("sceneObjectId").or_else(|| owner.get("characterPick")).and_then(Value::as_str)
}

/// The world footprint (x and z lows and highs, and the highest y) of the records' visible meshes in a draw.
fn footprint(draw: &SceneDraw) -> Option<([f64; 3], [f64; 3])> {
	let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for (item, info) in draw.list.items.iter().zip(&draw.info) {
		if !item.visible || owner_id(&info.owner).is_none() {
			continue;
		}
		let Some(mesh) = draw.list.meshes.get(item.mesh.0 as usize) else { continue };
		let m = &info.world;
		for p in &mesh.positions {
			let (x, y, z) = (p[0] as f64, p[1] as f64, p[2] as f64);
			let w = [m[0] * x + m[4] * y + m[8] * z + m[12], m[1] * x + m[5] * y + m[9] * z + m[13], m[2] * x + m[6] * y + m[10] * z + m[14]];
			if !w.iter().all(|v| v.is_finite()) {
				continue;
			}
			for k in 0..3 {
				lo[k] = lo[k].min(w[k]);
				hi[k] = hi[k].max(w[k]);
			}
		}
	}
	lo[0].is_finite().then_some((lo, hi))
}

fn setup_of(scene: &Value, width: u32, height: u32) -> Setup {
	let (w, h) = (width as f64, height as f64);
	Setup { window: [w, h], dpr: 1.0, canvas: [0.0, 0.0, w, h], buffer: [w, h], main_pane: [0.0, 0.0, w, h], inset_pane: [0.0; 4], look_through_shot: true, frame_count: scene.path(&["shotDocument", "frameCount"]).and_then(Value::as_f64).unwrap_or(360.0) as u32 }
}

/// The plan camera of `scene` (a project's active scene) at `frame` for a `width x height` picture: over `fit`
/// (`[centre x, centre z, half width, half height]`, the kernel's plan frame), else the records drawn at that frame
/// fitted from above.
pub fn plan_camera(scene: &Value, fit: Option<[f64; 4]>, frame: u32, width: u32, height: u32) -> Result<CamState, crate::picture::Refused> {
	// the draw the records are fitted from: the camera does not move a record (the timeline's export camera)
	let cam = export_camera(scene, &View::Timeline, frame, width, height)?;
	let vdoc = Value::obj(vec![("activeSceneId", scene.get("id").cloned().unwrap_or(Value::Null)), ("scene", scene.clone())]);
	let cams = ViewCams { editor: cam.clone(), shot: cam, look_through_shot: true };
	let draw = cc_view::scene::draw_at(&vdoc, frame, &cams, &setup_of(scene, width, height), &EditorShow::default());
	let (lo, hi) = footprint(&draw).unwrap_or(([-2.0, 0.0, -2.0], [2.0, 0.0, 2.0]));
	let (cx, cz, hw, hh) = match fit {
		Some([cx, cz, hw, hh]) => (cx, cz, hw, hh),
		None => {
			let (sx, sz) = ((hi[0] - lo[0]).max(PLAN_MIN_SPAN) * PLAN_MARGIN, (hi[2] - lo[2]).max(PLAN_MIN_SPAN) * PLAN_MARGIN);
			let per = (sx / width as f64).max(sz / height as f64);
			((lo[0] + hi[0]) / 2.0, (lo[2] + hi[2]) / 2.0, per * width as f64 / 2.0, per * height as f64 / 2.0)
		}
	};
	// above the highest drawn point, and the floor inside the far plane
	let y = PLAN_HEIGHT.max(hi[1] + 1.0);
	let far = PLAN_FAR.max(y - lo[1].min(0.0) + 1.0);
	let ortho = [-hw, hw, hh, -hh];
	// rotation [-PI / 2, 0, 0]: looking down -y, the picture's up toward -z
	let half = -cc_doc::math::PI / 4.0;
	let mut cam = CamState {
		kind: "OrthographicCamera".into(),
		position: [cx, y, cz],
		quaternion: [cc_doc::math::sin(half), 0.0, 0.0, cc_doc::math::cos(half)],
		up: [0.0, 1.0, 0.0],
		world: [0.0; 16],
		projection: orthographic_projection(ortho, PLAN_NEAR, far, 1.0, None).e,
		fov: None,
		aspect: Some(width as f64 / height as f64),
		near: PLAN_NEAR,
		far,
		zoom: 1.0,
		ortho: Some(ortho),
		view_offset: None,
	};
	update_world(&mut cam);
	Ok(cam)
}

/// The given camera at `frame`: the shot camera the frame is drawn through, put where `given` says.
pub fn given_camera(scene: &Value, given: &Given, frame: u32, width: u32, height: u32) -> Result<CamState, crate::picture::Refused> {
	let mut cam = export_camera(scene, &View::Timeline, frame, width, height)?;
	cam.position = given.eye;
	cam.quaternion = given.quaternion;
	cam.fov = Some(given.fov_deg);
	if let (Some(near), Some(far)) = (given.near, given.far) {
		cam.near = near;
		cam.far = far;
	}
	let aspect = width as f64 / height as f64;
	cam.aspect = Some(aspect);
	cam.view_offset = None;
	cam.projection = perspective_projection(given.fov_deg, aspect, cam.near, cam.far, cam.zoom, None).e;
	update_world(&mut cam);
	Ok(cam)
}

/// The draw list's projection of an orthographic camera (cc-view's draw writes every camera as a perspective one).
pub fn projection_of(cam: &CamState) -> Option<Projection> {
	let b = cam.ortho.filter(|_| cam.kind == "OrthographicCamera")?;
	Some(Projection::Orthographic { left: b[0] as f32, right: b[1] as f32, top: b[2] as f32, bottom: b[3] as f32, near: cam.near as f32, far: cam.far as f32, zoom: cam.zoom as f32 })
}

fn base_mut(m: &mut Material) -> &mut cc_gpu::frame::MaterialBase {
	match m {
		Material::Standard { base, .. } | Material::Physical { base, .. } | Material::Basic { base, .. } | Material::Normal { base, .. } | Material::Matcap { base, .. } | Material::Line { base, .. } | Material::Sprite { base, .. } | Material::Program { base, .. } => base,
	}
}

/// `fade` and `only` of a given camera over the picture's list: an item's record by its pick (cc-view numbers an
/// item's pick from 1 in draw order; the binding keeps it on every item it makes from one). `fade` matches scene
/// object ids only (`withFaded`); `only` keeps an object's nodes by its id and a figure's nodes only when it lists the
/// word "character" (`within`'s `ownerOf`), the stage set always.
pub fn stage(list: &mut DrawList, draw: &SceneDraw, given: &Given) {
	let info = |pick: u32| draw.info.get((pick as usize).checked_sub(1)?).map(|i| &i.owner);
	let mut faded: Vec<(u32, u32)> = Vec::new();
	for i in 0..list.items.len() {
		let Some(owner) = info(list.items[i].pick.0) else { continue };
		let object = owner.get("sceneObjectId").and_then(Value::as_str);
		// studio-closeup.js `ownerOf`: an object's id, else the word "character" for any figure's node
		let staged = object.or_else(|| owner.get("characterPick").map(|_| "character"));
		if let (Some(only), Some(id)) = (&given.only, staged) {
			if !only.iter().any(|o| o == id) {
				list.items[i].visible = false;
				continue;
			}
		}
		// capture-fade.js `withFaded`: only the groups tagged with a scene object's id
		let Some(id) = object else { continue };
		if !given.fade.iter().any(|f| f == id) {
			continue;
		}
		for k in 0..list.items[i].materials.len() {
			let was = list.items[i].materials[k].0;
			let made = match faded.iter().find(|(from, _)| *from == was) {
				Some((_, to)) => *to,
				None => {
					let mut m = list.materials[was as usize].clone();
					let base = base_mut(&mut m);
					base.transparent = true;
					base.opacity *= FADE_OPACITY;
					base.depth_write = false;
					list.materials.push(m);
					let to = (list.materials.len() - 1) as u32;
					// the copy is drawn on the same mesh, whose castShadow is the mesh's (props.jsx Primitive)
					if list.ext.cast_with_pane.contains(&cc_gpu::frame::MaterialId(was)) {
						list.ext.cast_with_pane.push(cc_gpu::frame::MaterialId(to));
					}
					faded.push((was, to));
					to
				}
			};
			list.items[i].materials[k] = cc_gpu::frame::MaterialId(made);
		}
	}
}

/// A picture asked as JSON (the page module's `picture`, web.rs): `{ frame, width, height, toon?, view }` with `view`
/// `{ shot: id | null }`, `"timeline"`, `{ plan: [x, z, halfWidth, halfHeight] | null }` or `{ camera: { eye,
/// quaternion, fovDeg, near?, far? }, fade?: [ids], only?: [ids] }`.
pub fn picture_of(ask: &Value) -> Result<crate::picture::Picture, String> {
	let whole = |key: &str, lo: f64, hi: f64| ask.get(key).and_then(Value::as_f64).filter(|n| n.fract() == 0.0 && *n >= lo && *n <= hi).map(|n| n as u32).ok_or(format!("\"{key}\" is a whole number from {lo} to {hi}"));
	let (frame, width, height) = (whole("frame", 0.0, 28800.0)?, whole("width", 16.0, 4096.0)?, whole("height", 16.0, 4096.0)?);
	let toon = ask.get("toon").and_then(Value::as_bool).unwrap_or(true);
	let view = ask.get("view").ok_or("\"view\" is a shot, the timeline, the plan or a camera")?;
	let numbers = |v: Option<&Value>, n: usize, what: &str| -> Result<Vec<f64>, String> { v.and_then(Value::as_arr).filter(|a| a.len() == n).and_then(|a| a.iter().map(Value::as_f64).filter(|x| x.is_some_and(f64::is_finite)).collect::<Option<Vec<f64>>>()).filter(|a| a.len() == n).ok_or(format!("\"{what}\" is {n} numbers")) };
	let ids = |v: Option<&Value>, what: &str| -> Result<Option<Vec<String>>, String> {
		match v {
			None | Some(Value::Null) => Ok(None),
			Some(Value::Arr(a)) => a.iter().map(|x| x.as_str().map(String::from)).collect::<Option<Vec<String>>>().map(Some).ok_or(format!("\"{what}\" is a list of record ids")),
			Some(_) => Err(format!("\"{what}\" is a list of record ids")),
		}
	};
	let view = if view.as_str() == Some("timeline") {
		View::Timeline
	} else if let Some(shot) = view.get("shot") {
		View::Shot(shot.as_str().map(String::from))
	} else if let Some(plan) = view.get("plan") {
		View::Plan(if plan.is_null() { None } else { let p = numbers(Some(plan), 4, "plan")?; Some([p[0], p[1], p[2], p[3]]) })
	} else if let Some(cam) = view.get("camera") {
		let (eye, q) = (numbers(cam.get("eye"), 3, "eye")?, numbers(cam.get("quaternion"), 4, "quaternion")?);
		let fov_deg = cam.get("fovDeg").and_then(Value::as_f64).filter(|f| *f > 0.0 && *f < 180.0).ok_or("\"fovDeg\" is between 0 and 180")?;
		let plane = |k: &str| cam.get(k).and_then(Value::as_f64).filter(|n| *n > 0.0);
		View::Camera(Given { eye: [eye[0], eye[1], eye[2]], quaternion: [q[0], q[1], q[2], q[3]], fov_deg, near: plane("near"), far: plane("far"), fade: ids(view.get("fade"), "fade")?.unwrap_or_default(), only: ids(view.get("only"), "only")? })
	} else {
		return Err("\"view\" is a shot, the timeline, the plan or a camera".into());
	};
	Ok(crate::picture::Picture { frame, view, width, height, toon })
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_picture_asked_as_json() {
		let ask = cc_doc::json::parse(r#"{"frame":3,"width":64,"height":36,"view":{"camera":{"eye":[0,1,5],"quaternion":[0,0,0,1],"fovDeg":40},"fade":["a"]}}"#).unwrap();
		let p = picture_of(&ask).unwrap();
		assert_eq!((p.frame, p.width, p.height, p.toon), (3, 64, 36, true));
		assert_eq!(p.view, View::Camera(Given { eye: [0.0, 1.0, 5.0], quaternion: [0.0, 0.0, 0.0, 1.0], fov_deg: 40.0, near: None, far: None, fade: vec!["a".into()], only: None }));
		let plan = cc_doc::json::parse(r#"{"frame":0,"width":64,"height":36,"view":{"plan":null}}"#).unwrap();
		assert_eq!(picture_of(&plan).unwrap().view, View::Plan(None));
		let bad = cc_doc::json::parse(r#"{"frame":0,"width":8,"height":36,"view":"timeline"}"#).unwrap();
		assert!(picture_of(&bad).is_err());
	}

	#[test]
	fn the_plan_looks_straight_down_with_z_toward_the_bottom() {
		let scene = cc_doc::json::parse(r#"{"id":"s","objects":[],"shotDocument":{"shots":[],"frameCount":24}}"#).unwrap();
		let cam = plan_camera(&scene, Some([1.0, 2.0, 4.0, 2.25]), 0, 64, 36).unwrap();
		assert_eq!(cam.kind, "OrthographicCamera");
		assert_eq!(cam.ortho, Some([-4.0, 4.0, 2.25, -2.25]));
		assert_eq!((cam.position[0], cam.position[2]), (1.0, 2.0));
		// the camera's up (local +y) is world -z and it looks along world -y
		let w = cam.world;
		assert!((w[4] - 0.0).abs() < 1e-12 && (w[5] - 0.0).abs() < 1e-12 && (w[6] + 1.0).abs() < 1e-12, "{w:?}");
		assert!((w[8] - 0.0).abs() < 1e-12 && (w[9] - 1.0).abs() < 1e-12 && w[10].abs() < 1e-12, "{w:?}");
		assert!(matches!(projection_of(&cam), Some(Projection::Orthographic { .. })));
	}
}
