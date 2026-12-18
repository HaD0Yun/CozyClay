//! Lane screen-scene (PORT-screen.md): the document at a frame as the draw list the viewport, the final picture and
//! the video all draw (cc_gpu::frame::DrawList), with what the oracle reads of each item (kind, name, layers, owner
//! marks) beside it. Objects (props.jsx, scene-objects.js), cast figures (stage-characters.jsx, the figure look
//! lowvis/studio/skin.jsx, poses from the take), light objects, floor and room, routes and ghosts. Materials and
//! the look are the picture group's (cc-gpu); until they land this lane fills `Material::Program { program:
//! "<js file>#<export>" }` with the JS parameters and the oracle part `materials` waits. The entry points keep their
//! signatures.
#![allow(dead_code, unused_imports, unused_variables)]

use crate::types::{Setup, ViewCams};
use cc_doc::json::Value;
use cc_gpu::frame::DrawList;

pub mod character_playback;
pub mod character_rig;
pub mod coplanar_depth;
pub mod grid_floor;
pub mod held_object_pose;
pub mod object_colors;
pub mod object_glow;
pub mod object_path;
pub mod object_travel;
// lane tr-camera: src/object-travel.js whole, over the page's take
pub mod object_travel_page;
pub mod part_colours;
pub mod props;
pub mod proxy_figure;
pub mod proxy_figure_parts;
pub mod proxy_figure_shape;
pub mod rig_model;
pub mod room;
pub mod root_path;
pub mod sample_at;
pub mod scene_light_place;
pub mod scene_lights;
pub mod scene_objects;
pub mod sculpt_part_outline;
// Sculpt mode's turntable picture: isolation, furniture, flash, outline (lane sm-picture)
pub mod sculpt_stage_picture;
pub mod skin;
// the launch look and the body it stands for (figure.js)
pub mod figure;
pub mod stable_items;
pub mod stage_attach_frames;
pub mod attach_history;
pub mod stage_characters;
pub mod world_scale;
pub mod js;
pub mod three_object;
pub mod three_geometry;
pub mod convex_hull;
pub mod looks;
pub mod earcut;
pub mod text_geometry;
pub mod build;
// PORT-BIND.md: the finish look of the list (lane bind-finish)
pub mod finish_look;
// lane sh-assets: imported models and picture cards (imported-mesh.jsx, props.jsx Cutout, the asset caches)
pub mod sh_assets;
#[cfg(test)]
mod oracle_scene;

/// What the oracle records of one drawn item beside the draw list (page.js DRAW): `Mesh`, `LineSegments`, `Line`,
/// `Points`, `Sprite`, `InstancedMesh` or `SkinnedMesh`; the three.js name; the layers mask; the owner marks of its
/// ancestors (`sceneObjectId`, `characterPick`, `shotCameraPick`, `keyLightPick`, `pathIndex`, ...).
#[derive(Debug, Clone)]
pub struct ItemInfo {
	pub kind: String,
	pub name: String,
	pub layers: u32,
	pub owner: Value,
	/// three.js material type names, one per material (`MeshStandardMaterial`, ...).
	pub material_types: Vec<String>,
	/// matrixWorld in f64, as three.js keeps it (the draw list's transform is its f32 copy).
	pub world: [f64; 16],
	/// page.js `geo(g)` of the item's geometry.
	pub geometry: Value,
	/// `instances` of an InstancedMesh (its count), else None.
	pub instances: Option<u32>,
	/// Which part of the App's Canvas draws it, in mount order: `floor`, `props`, `skin`, `cast`. The other lanes'
	/// parts go between them as App.jsx mounts them: the key-light puck before `floor`; the ghosts, gizmos,
	/// editor handles, plan board and camera marks after `cast` (session.rs joins them).
	pub part: &'static str,
}

/// A draw: the list and, item by item (same order as `list.items`), what the oracle reads; lights' owners likewise.
#[derive(Debug, Clone)]
pub struct SceneDraw {
	pub list: DrawList,
	pub info: Vec<ItemInfo>,
	pub light_owners: Vec<Value>,
	/// page.js's light entries (type, colour, intensity, world, target, ...), in traverse order.
	pub lights: Vec<Value>,
	/// The scene's background (hex) and fog (`{ color, near, far, density }`), as page.js reads them.
	pub background: Value,
	pub fog: Value,
}

/// What the editor shows that is not in the document: selection, the gizmo tool, which views are on, the UI theme.
#[derive(Debug, Clone)]
pub struct EditorShow {
	pub selection: Vec<String>,
	pub gizmo_mode: String,
	pub grid: bool,
	pub preview: bool,
	/// The UI theme is light (the oracle's page and the Studio's default reading of the system theme there).
	pub light_theme: bool,
}

impl Default for EditorShow {
	fn default() -> EditorShow {
		EditorShow { selection: Vec::new(), gizmo_mode: String::new(), grid: false, preview: false, light_theme: true }
	}
}

/// The document at `frame` as drawn through `cams` (scene order as three.js traverses it). A sculpt part's mesh is
/// the shape group's: when a binder has given its meshes (`set_shape_meshes`, crate cc-viewport), they fill the
/// stand-ins, so the pickers, the cursor and the picture meet the object's real surface.
pub fn draw_at(doc: &Value, frame: u32, cams: &ViewCams, setup: &Setup, show: &EditorShow) -> SceneDraw {
	let mut draw = build::draw_at(doc, frame, cams, setup, show);
	if let Some(fill) = SHAPE_MESHES.with(|f| f.get()) {
		fill(doc, &mut draw);
	}
	draw
}

/// Fills the sculpt parts' stand-in meshes of a draw from the document (`doc` as `draw_at` takes it).
pub type ShapeMeshes = fn(&Value, &mut SceneDraw);

thread_local! {
	static SHAPE_MESHES: std::cell::Cell<Option<ShapeMeshes>> = const { std::cell::Cell::new(None) };
}

/// Gives (or takes away) the shape group's meshes for every later `draw_at` on this thread.
pub fn set_shape_meshes(fill: Option<ShapeMeshes>) {
	SHAPE_MESHES.with(|f| f.set(fill));
}

/// The oracle's draw shape without cameras (`items`, `lights`, `background`, `fog`): page.js DRAW.
pub fn summary(draw: &SceneDraw) -> Value {
	build::summary(draw)
}

/// `objectSize(record)` of scene-objects.js: `{ width, height, depth, ... }` as the JS returns it. Port this first:
/// screen-camera (framing, orbit pivot) and screen-handles (gizmo origin) call it.
pub fn object_size(record: &Value) -> Value {
	let size = js::object_size(record);
	Value::obj(vec![("width", Value::Num(size[0])), ("height", Value::Num(size[1])), ("depth", Value::Num(size[2]))])
}
// lane page-math: src/motion/waypoints.js
pub mod waypoints;
