//! Shared types of the screen group (the map's; lanes read them and change none). They mirror what the screen oracle
//! records of the JS page (`tools/oracle/screen/page.js`), so a Rust state is compared with the JS one field by field.
//! Numbers are f64 as the JS keeps them; conventions are three.js's (column-major matrices, +y up, metres, radians,
//! quaternions `[x, y, z, w]`), as in `cc_gpu::frame`.

use cc_doc::json::Value;

/// A rectangle in CSS pixels, origin top left (`getBoundingClientRect`): x, y, width, height.
pub type Rect = [f64; 4];

/// The page around the viewport (oracle `setup`).
#[derive(Debug, Clone, PartialEq)]
pub struct Setup {
	/// innerWidth, innerHeight.
	pub window: [f64; 2],
	pub dpr: f64,
	/// The GL canvas.
	pub canvas: Rect,
	/// The canvas drawing buffer, device pixels.
	pub buffer: [f64; 2],
	/// The main pane (`__cozyclay.mainPane`) and the shot inset (`insetPane`; zero size when hidden).
	pub main_pane: Rect,
	pub inset_pane: Rect,
	pub look_through_shot: bool,
	pub frame_count: u32,
}

/// A three.js camera as the oracle reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct CamState {
	/// "PerspectiveCamera" or "OrthographicCamera".
	pub kind: String,
	pub position: [f64; 3],
	pub quaternion: [f64; 4],
	pub up: [f64; 3],
	/// matrixWorld and projectionMatrix, column-major.
	pub world: [f64; 16],
	pub projection: [f64; 16],
	pub fov: Option<f64>,
	pub aspect: Option<f64>,
	pub near: f64,
	pub far: f64,
	pub zoom: f64,
	/// Orthographic bounds left, right, top, bottom (NaN where the page has none: JSON writes NaN as null).
	pub ortho: Option<[f64; 4]>,
	/// `camera.view` when enabled: fullWidth, fullHeight, offsetX, offsetY, width, height.
	pub view_offset: Option<[f64; 6]>,
}

/// Mouse buttons as the DOM numbers them (`event.button`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
	None,
	Left,
	Middle,
	Right,
}

/// Modifier bits as the oracle records them (CDP): Alt 1, Ctrl 2, Meta 4, Shift 8.
pub mod modifiers {
	pub const ALT: u32 = 1;
	pub const CTRL: u32 = 2;
	pub const META: u32 = 4;
	pub const SHIFT: u32 = 8;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseKind {
	Moved,
	Pressed,
	Released,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
	Down,
	Up,
}

/// One concrete input of a recorded case, in the order the page got it. Pointer events carry window (client)
/// coordinates; the DOM turns each mouse event into pointer events with pointerId 1 and the same buttons.
#[derive(Debug, Clone, PartialEq)]
pub enum Input {
	Mouse { kind: MouseKind, x: f64, y: f64, button: Button, buttons: u32, click_count: u32, modifiers: u32 },
	Wheel { x: f64, y: f64, delta_y: f64, modifiers: u32 },
	/// `code` is the physical key (`KeyW`, `Home`, `Delete`), `key` the character or name.
	Key { kind: KeyKind, code: String, key: String, modifiers: u32 },
	/// The timeline put on a frame (the playhead the React timeline sets; `__cozyclay.scrub`).
	Frame(u32),
}

/// A gizmo or editor handle on screen (`__gizmoHandles`): its key and its centre in window pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Handle {
	pub axis: String,
	pub x: f64,
	pub y: f64,
}

/// The page's undo depths (`__sceneHistory`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct History {
	pub past: u32,
	pub future: u32,
	pub settled: bool,
}

/// What a user sees after a gesture (oracle `state`).
#[derive(Debug, Clone, PartialEq)]
pub struct ViewState {
	pub editor: Option<CamState>,
	pub active: Option<CamState>,
	pub shot: Option<CamState>,
	pub plan: Option<CamState>,
	/// "editor", "shot", "poser" or "other".
	pub active_is: String,
	pub look_through_shot: bool,
	pub frame: u32,
	pub playing: bool,
	/// Hierarchy ids shown selected (`object:<id>`, `character:<id>`, `camera`, `light`, `props`), sorted.
	pub selection: Vec<String>,
	pub handles: Vec<Handle>,
	pub char_handles: Vec<Handle>,
	pub path_point_index: Option<u32>,
	pub object_path_owner_id: Option<String>,
	pub history: Option<History>,
	/// The canvas cursor style ("", "grab", "grabbing", "crosshair", "move", "pointer").
	pub cursor: String,
	/// `{ activeSceneId, scene }`: the active scene as the project file writes it.
	pub doc: Value,
}

/// One step's answer (oracle `steps[i]`): the state after it, the editor camera after each move inside a drag, and
/// for a frame step the draw at that frame.
#[derive(Debug, Clone, PartialEq)]
pub struct StepOut {
	pub state: ViewState,
	pub moves: Vec<CamState>,
	pub draw: Option<Value>,
}

/// The cameras a draw is seen through: the editor's working eye, the shot camera, which one the pane shows.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewCams {
	pub editor: CamState,
	pub shot: CamState,
	pub look_through_shot: bool,
}
