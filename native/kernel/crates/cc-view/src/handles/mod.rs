//! Lane screen-handles (PORT-screen.md): the page's pickers (three.js raycasts over the scene lane's draw), the
//! selection, the object and character gizmos and their drags, the editor handles (key light, camera ghost, rails,
//! routes, crane), the plan board, the keys of App.jsx and the document edits and undo depths they make. The entry
//! points keep their signatures.
#![allow(dead_code, unused_imports, unused_variables)]

use crate::camera::{Claim, EditorEye};
use crate::scene::SceneDraw;
use crate::types::{CamState, Handle, History, Input, Setup};
use cc_doc::json::Value;

pub mod crane_turn_rings;
pub mod edits;
pub mod floor_raycast;
pub mod gizmo_claim;
pub mod held_object_edit;
pub mod keys;
pub mod line2_raycast_guard;
pub mod object_gizmo;
pub mod object_gizmo_parts;
pub mod object_patch;
pub mod plan_cast_ring;
pub mod plan_navigation;
pub mod planview;
pub mod rail_dot_drag;
pub mod raycast;
pub mod route_owner;
pub mod sculpt_part_gizmo;
pub mod sculpt_pick;
pub mod stage_editor_gizmos;
pub mod stage_gizmo;
pub mod viewport_measurement;
pub mod viewport_tools;

/// The editor's selection and tools as App.jsx and the gizmos keep them.
#[derive(Debug, Clone, Default)]
pub struct Handles {
	/// The hierarchy id selected (`object:<id>`, `character:<id>`, `camera`, `light`, `props`).
	pub selected: String,
	/// "move", "rotate" or "scale" (GIZMO_HOTKEYS).
	pub mode: String,
	pub snap: bool,
	pub active_handle: Option<String>,
	pub path_point_index: Option<u32>,
	/// The held drag, as the gizmo keeps it; the lane gives it its own type.
	pub drag: Option<Value>,
	/// The page's undo stacks of documents (past, future), what `__sceneHistory` counts.
	pub past: Vec<Value>,
	pub future: Vec<Value>,
	pub cursor: String,
}

/// What the handles read and change: the document, the camera the pane shows, the draw to pick in, the frame. Until
/// the scene lane draws, `recorded_pick` answers a pick with what the JS page's picker answered at that pixel (the
/// case's gesture); `None` means pick for real.
pub struct HandleCtx<'a> {
	pub setup: &'a Setup,
	pub doc: &'a mut Value,
	pub view: &'a CamState,
	pub draw: Option<&'a SceneDraw>,
	pub frame: u32,
	pub frame_count: u32,
	pub recorded_pick: Option<Option<String>>,
}

impl Handles {
	/// The tools as a recorded state shows them (selection from the hierarchy, history depths as empty entries).
	pub fn from_state(selection: &[String], history: Option<History>) -> Handles {
		todo!("screen-handles: seed from a recorded state")
	}
}

/// The window capture-phase listeners for one input, before the camera's (object-gizmo.jsx onDown/applyDrag/
/// onPointerUp, onHover, the editor handles, the plan board).
pub fn pointer(h: &mut Handles, input: &Input, ctx: &mut HandleCtx) -> Claim {
	todo!("screen-handles: object-gizmo.jsx and the editor handles' listeners")
}

/// App.jsx `onKeyDown` (lines 1555-1650) for one key input; framing keys move `eye` through screen-camera.
pub fn key(h: &mut Handles, input: &Input, ctx: &mut HandleCtx, eye: &mut EditorEye) -> Claim {
	todo!("screen-handles: App.jsx onKeyDown")
}

/// `__gizmoHandles()` and `__characterGizmoHandles()`: the handles on screen, sorted by key.
pub fn on_screen(h: &Handles, ctx: &HandleCtx) -> (Vec<Handle>, Vec<Handle>) {
	todo!("screen-handles: object-gizmo.jsx getHandles")
}

/// `__objectPick(x, y)`: the id the page's object picker answers at a window pixel.
pub fn pick(ctx: &HandleCtx, x: f64, y: f64) -> Option<String> {
	todo!("screen-handles: object-gizmo.jsx pickObject")
}
