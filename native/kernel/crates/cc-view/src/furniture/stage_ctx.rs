//! What the stage furniture reads of a session (App.jsx props of the stage components): the scene lens and output
//! aspect, the active shot's camera block (rail and crane), the route owner of the selection, the selected route
//! mark, the gizmo tool and the editor flags.
use crate::camera::camera_block::{create_camera_block, CameraBlock};
use crate::camera::camera_follow::{build_rail, Rail};
use crate::camera::cuts::shot_index_at_frame;
use crate::camera::shot_camera::filmback_of;
use crate::handles::route_owner::route_owner_for;
use crate::page::session::Studio;
use cc_doc::json::Value;

pub struct StageCtx {
	/// The shots domain's `fovDeg`: the document does not store it, the domain's default (PRESETS.medium.fov).
	pub fov_deg: f64,
	/// `SHOT_ASPECT_PRESETS[shotAspect].aspect`.
	pub shot_aspect: f64,
	/// `selectedHierarchyId === "camera"`.
	pub shot_camera_selected: bool,
	/// The active shot's `createCameraBlock(activeShot?.camera)`.
	pub camera: CameraBlock,
	/// `railCurve`: `buildRail(cameraRail)` (spacing 0.05).
	pub rail: Option<Rail>,
	/// `routeOwner?.path` of the selected object.
	pub route: Option<Value>,
	pub path_point_index: Option<u32>,
	/// `craneSelectedIndex` (the shots domain's, which the session keeps in its handles).
	pub crane_selected_index: Option<usize>,
	/// `gizmoMode`.
	pub mode: String,
	/// `preview`, `ikMode`, `posing`: the session shows the editor (false).
	pub preview: bool,
	pub look_through: bool,
}

impl StageCtx {
	pub fn of(s: &Studio) -> StageCtx {
		let scene = s.scene();
		let shots: Vec<Value> = scene.path(&["shotDocument", "shots"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
		let idx = shot_index_at_frame(&shots, s.frame as f64);
		let active = if idx >= 0 { shots.get(idx as usize) } else { None };
		let camera = create_camera_block(active.and_then(|a| a.get("camera")).unwrap_or(&Value::Null));
		let rail = camera.camera_rail.as_ref().and_then(|c| build_rail(c, 0.05));
		let objects = scene.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
		let route = route_owner_for(objects, s.handles.selected_object_id()).and_then(|i| objects[i].get("path").cloned()).filter(|p| !p.is_null());
		StageCtx {
			fov_deg: 45.0,
			shot_aspect: filmback_of(scene).aspect_ratio.unwrap_or(16.0 / 9.0),
			shot_camera_selected: s.handles.selected == "camera",
			camera,
			rail,
			route,
			path_point_index: s.handles.path_point_index,
			crane_selected_index: s.handles.crane_selected_index(&s.doc, s.frame),
			mode: if s.handles.mode.is_empty() { "move".into() } else { s.handles.mode.clone() },
			preview: false,
			look_through: s.look_through_shot,
		}
	}
}
