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
pub mod skin;
pub mod stable_items;
pub mod stage_attach_frames;
pub mod stage_characters;
pub mod world_scale;
pub mod js;
pub mod three_object;
pub mod three_geometry;
pub mod convex_hull;
pub mod looks;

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
}

/// A draw: the list and, item by item (same order as `list.items`), what the oracle reads; lights' owners likewise.
#[derive(Debug, Clone)]
pub struct SceneDraw {
	pub list: DrawList,
	pub info: Vec<ItemInfo>,
	pub light_owners: Vec<Value>,
}

/// What the editor shows that is not in the document: selection, the gizmo tool, which views are on.
#[derive(Debug, Clone, Default)]
pub struct EditorShow {
	pub selection: Vec<String>,
	pub gizmo_mode: String,
	pub grid: bool,
	pub preview: bool,
}

/// The document at `frame` as drawn through `cams` (scene order as three.js traverses it).
pub fn draw_at(doc: &Value, frame: u32, cams: &ViewCams, setup: &Setup, show: &EditorShow) -> SceneDraw {
	todo!("screen-scene: the Canvas children of App.jsx at a frame")
}

/// The oracle's draw shape without cameras (`items`, `lights`, `background`, `fog`): page.js DRAW.
pub fn summary(draw: &SceneDraw) -> Value {
	todo!("screen-scene: page.js DRAW over the draw list")
}

/// `objectSize(record)` of scene-objects.js: `{ width, height, depth, ... }` as the JS returns it. Port this first:
/// screen-camera (framing, orbit pivot) and screen-handles (gizmo origin) call it.
pub fn object_size(record: &Value) -> Value {
	let size = js::object_size(record);
	Value::obj(vec![("width", Value::Num(size[0])), ("height", Value::Num(size[1])), ("depth", Value::Num(size[2]))])
}
