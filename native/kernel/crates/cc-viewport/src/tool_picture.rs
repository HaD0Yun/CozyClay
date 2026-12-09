//! The agent's tool pictures. Lanes plan-picture and plan.
//!
//! - The plan (plan_diagram.rs, canvas.rs): the Studio's plan diagram (src/plan-diagram.js, the picture behind
//!   capture_plan_png and verify_result visual "plan"): a 2D diagram drawn on the CPU from the document's records:
//!   grid, footprints, cast circles with their facing, every shot camera's wedge, the current shot's action line.
//! - A given camera, through the final picture's chain (picture.rs) drawn by cc-gpu: the Studio's picture of the
//!   document at a frame (the same draw list a shot picture draws); only the camera differs. A given camera
//!   (renderFrameBuffer's view, stage-capture.jsx `renderView`: verify_result's own cameras, the closeups, the v4
//!   render tool): the shot camera of the frame cloned, then put at `eye`, turned by `quaternion`,
//!   its vertical field `fov_deg` (and `near`, `far` when given), at the output's aspect. `fade` draws those scene
//!   objects see-through (capture-fade.js `withFaded`: every material of their meshes transparent at 0.18 of its
//!   opacity, no depth write; a figure is never faded); `only`, when given, draws those objects alone of the
//!   document's records, and the figures only when it lists the word "character" (the closeup's staging hides every
//!   other record's drawn node, its `ownerOf` naming any figure's node "character": studio-closeup.js `within`).
pub mod canvas;
pub mod plan_diagram;
pub mod plan_occlusion;

use crate::picture::{export_camera, View};
use cc_doc::json::Value;
use cc_gpu::frame::{DrawList, Material};
use cc_view::camera::controls::update_world;
use cc_view::camera::three_math::perspective_projection;
use cc_view::scene::SceneDraw;
use cc_view::types::CamState;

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
					faded.push((was, to));
					to
				}
			};
			list.items[i].materials[k] = cc_gpu::frame::MaterialId(made);
		}
	}
}

/// A picture asked as JSON (the page module's `picture`, web.rs): `{ frame, width, height, toon?, view }` with `view`
/// `{ shot: id | null }`, `"timeline"` or `{ camera: { eye,
/// quaternion, fovDeg, near?, far? }, fade?: [ids], only?: [ids] }`.
pub fn picture_of(ask: &Value) -> Result<crate::picture::Picture, String> {
	let whole = |key: &str, lo: f64, hi: f64| ask.get(key).and_then(Value::as_f64).filter(|n| n.fract() == 0.0 && *n >= lo && *n <= hi).map(|n| n as u32).ok_or(format!("\"{key}\" is a whole number from {lo} to {hi}"));
	let (frame, width, height) = (whole("frame", 0.0, 28800.0)?, whole("width", 16.0, 4096.0)?, whole("height", 16.0, 4096.0)?);
	let toon = ask.get("toon").and_then(Value::as_bool).unwrap_or(true);
	let view = ask.get("view").ok_or("\"view\" is a shot, the timeline or a camera")?;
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
	} else if let Some(cam) = view.get("camera") {
		let (eye, q) = (numbers(cam.get("eye"), 3, "eye")?, numbers(cam.get("quaternion"), 4, "quaternion")?);
		let fov_deg = cam.get("fovDeg").and_then(Value::as_f64).filter(|f| *f > 0.0 && *f < 180.0).ok_or("\"fovDeg\" is between 0 and 180")?;
		let plane = |k: &str| cam.get(k).and_then(Value::as_f64).filter(|n| *n > 0.0);
		View::Camera(Given { eye: [eye[0], eye[1], eye[2]], quaternion: [q[0], q[1], q[2], q[3]], fov_deg, near: plane("near"), far: plane("far"), fade: ids(view.get("fade"), "fade")?.unwrap_or_default(), only: ids(view.get("only"), "only")? })
	} else {
		return Err("\"view\" is a shot, the timeline or a camera".into());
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
		assert!(picture_of(&plan).is_err());
		let bad = cc_doc::json::parse(r#"{"frame":0,"width":8,"height":36,"view":"timeline"}"#).unwrap();
		assert!(picture_of(&bad).is_err());
	}
}
