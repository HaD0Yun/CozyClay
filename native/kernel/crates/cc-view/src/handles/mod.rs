//! Lane screen-handles (PORT-screen.md): the page's pickers, the selection, the object and character gizmos and their
//! drags, the key-light sun, the keys of App.jsx and the document edits and undo depths they make. The entry points
//! keep their signatures.
//!
//! What runs for one input, in the DOM's order (App.jsx at 251d40bb):
//! - a press: the cast owner opens its gesture (domains/cast.js, window capture); the character gizmo (the pick-only
//!   ObjectGizmo, mounted first) and the primary ObjectGizmo run their window-capture `onDown`; when neither stopped
//!   the press, the canvas listeners run: the key-light sun (`KeyLightPuck`), then the camera (the session's).
//! - a move: an open drag applies (`applyDrag`, the sun's `onMove`); without a button, the hover cursor.
//! - a release: the sun's drag ends, the cast gesture commits, the gizmo drag ends (commit), the stage gesture closes.
//! - a key: App.jsx `onKeyDown` (after the camera's listeners; the session calls the camera first).
#![allow(dead_code, unused_imports, unused_variables)]

use crate::camera::{Claim, EditorEye};
use crate::scene::SceneDraw;
use crate::types::{Button, CamState, Handle, History, Input, KeyKind, MouseKind, Setup, ViewState};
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
pub mod scene_bridge;
pub mod route_owner;
pub mod sculpt_part_gizmo;
pub mod sculpt_pick;
pub mod stage_editor_gizmos;
pub mod stage_gizmo;
pub mod three;
pub mod viewport_measurement;
pub mod viewport_tools;

#[cfg(test)]
mod check;

use edits::{Owner, OwnerHistory};
use object_gizmo::{Drag, Gizmo};
use stage_editor_gizmos::PuckDrag;

/// `objectSize(object)` (object-size.js) as `[width, height, depth]`. No lane's list names object-size.js; the scene
/// lane's `scene::object_size` returns the same numbers as a JS object.
pub fn object_size(o: &Value) -> [f64; 3] {
	edits::object_size(o)
}

/// Which ObjectGizmo instance holds a drag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instance {
	/// The pick-only instance on the selected cast member.
	Character,
	/// The primary instance (a scene object, the key light).
	Primary,
}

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
	/// Unused: the held drag is `gizmo_drag` (typed). Kept for the map's signature.
	pub drag: Option<Value>,
	/// The objects owner's undo stacks of `scene.objects` snapshots (what `__sceneHistory` counts).
	pub past: Vec<Value>,
	pub future: Vec<Value>,
	pub cursor: String,
	/// The objects owner's open transaction (a gizmo drag): the objects when it began.
	pub objects_open: Option<Value>,
	/// The cast and stage owners' histories and open gestures.
	pub cast: OwnerHistory,
	pub stage: OwnerHistory,
	/// app-context.js: the order entries were made in, which Ctrl+Z and Ctrl+Shift+Z step.
	pub order_past: Vec<Owner>,
	pub order_future: Vec<Owner>,
	/// object-made.js: every id the objects document has held since it was opened (a removed id is not reused).
	pub held_ids: Option<Vec<String>>,
	pub gizmo_drag: Option<(Instance, Drag)>,
	pub puck_drag: Option<PuckDrag>,
	/// The handle under the pointer (`hoveredHandle`).
	pub hovered: Option<String>,
	/// The character the motion layer has loaded (domains/cast.js `loadedLayerCharRef`), when known.
	pub active_character: Option<String>,
	/// The active character's compiled take (`{ frames, hips, ... }`), by character id: the motion layer's, handed in
	/// by the session (screen-page). A character without one stands where its row (or its root path) puts it.
	pub clips: Vec<(String, Value)>,
	/// The right button flies the camera (App.jsx `flyingRef`): keys are the camera's.
	pub flying: bool,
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

fn mode_of(handles: &[Handle]) -> Option<&'static str> {
	if handles.iter().any(|h| h.axis == "screen") {
		Some("rotate")
	} else if handles.iter().any(|h| h.axis == "centre" || h.axis.starts_with("corner:")) {
		Some("scale")
	} else if handles.iter().any(|h| h.axis.starts_with("plane:")) {
		Some("move")
	} else {
		None
	}
}

impl Handles {
	/// The tools as a recorded state shows them (selection from the hierarchy, history depths as entries whose
	/// documents are not known). The gizmo tool is not in these two: "move", the page's default.
	pub fn from_state(selection: &[String], history: Option<History>) -> Handles {
		let h = history.unwrap_or(History { past: 0, future: 0, settled: true });
		Handles {
			selected: selection.first().cloned().unwrap_or_default(),
			mode: "move".into(),
			snap: true,
			past: vec![Value::Null; h.past as usize],
			future: vec![Value::Null; h.future as usize],
			order_past: vec![Owner::Objects; h.past as usize],
			order_future: vec![Owner::Objects; h.future as usize],
			path_point_index: None,
			..Default::default()
		}
	}

	/// The tools a whole recorded state shows: `from_state`, and the gizmo tool read off the handles on screen (a
	/// screen ring is the rotate tool, a centre knob the scale tool, plane squares the move tool).
	/// JOIN NOTE: the session should seed with this (the tool is not in the selection or the history).
	pub fn from_view_state(s: &ViewState) -> Handles {
		let mut h = Handles::from_state(&s.selection, s.history);
		if let Some(mode) = mode_of(&s.handles).or_else(|| mode_of(&s.char_handles)) {
			h.mode = mode.into();
		}
		h.path_point_index = s.path_point_index;
		h.active_character = h.selected.strip_prefix("character:").map(str::to_string);
		h
	}

	/// The hierarchy ids shown selected (`selection` of a state).
	pub fn selection(&self) -> Vec<String> {
		if self.selected.is_empty() {
			vec![]
		} else {
			vec![self.selected.clone()]
		}
	}

	/// `__sceneHistory()`: the objects owner's depths, and whether no objects transaction is open.
	pub fn history(&self) -> History {
		History { past: self.past.len() as u32, future: self.future.len() as u32, settled: self.objects_open.is_none() }
	}

	/// `objectPathOwnerId`: the record whose route the selection stands for (route-owner.js `routeOwnerFor`).
	pub fn object_path_owner_id(&self, doc: &Value) -> Option<String> {
		let rows = edits::objects(doc);
		route_owner::route_owner_for(rows, self.selected_object_id()).and_then(|i| edits::id_of(&rows[i]).map(str::to_string))
	}

	fn owner(&mut self, owner: Owner) -> &mut OwnerHistory {
		match owner {
			Owner::Cast => &mut self.cast,
			Owner::Stage => &mut self.stage,
			Owner::Objects => unreachable!(),
		}
	}

	/// An owner's transaction opens (a no-op when one is open): the slice it began from.
	pub fn open(&mut self, owner: Owner, doc: &Value) {
		let now = edits::slice(doc, owner);
		match owner {
			Owner::Objects => {
				if self.objects_open.is_none() {
					self.objects_open = Some(now);
				}
			}
			o => {
				let h = self.owner(o);
				if h.open.is_none() {
					h.open = Some(now);
				}
			}
		}
	}

	/// An owner's transaction commits: one entry when its slice changed (document-store.js `commit`, app-context.js
	/// `remember`).
	pub fn commit(&mut self, owner: Owner, doc: &Value) {
		let before = match owner {
			Owner::Objects => self.objects_open.take(),
			o => self.owner(o).open.take(),
		};
		let Some(before) = before else { return };
		if before == edits::slice(doc, owner) {
			return;
		}
		self.push_entry(owner, before);
	}

	/// A whole edit as one entry (`recordAction`): `before` is the slice before it.
	pub fn push_entry(&mut self, owner: Owner, before: Value) {
		match owner {
			Owner::Objects => {
				self.past.push(before);
				self.future.clear();
			}
			o => {
				let h = self.owner(o);
				h.past.push(before);
				h.future.clear();
			}
		}
		self.order_past.push(owner);
		self.order_future.clear();
	}

	fn ids_held(&mut self, doc: &Value) -> Vec<String> {
		let held = self.held_ids.get_or_insert_with(Vec::new);
		for row in edits::objects(doc) {
			if let Some(id) = edits::id_of(row) {
				if !held.iter().any(|h| h == id) {
					held.push(id.to_string());
				}
			}
		}
		held.clone()
	}

	/// One history step (`edit.undo` / `edit.redo` through app-context.js's frontier). Returns whether it moved.
	pub fn step_history(&mut self, doc: &mut Value, redo: bool) -> bool {
		// the objects owner settles its open drag first (createSceneHistoryStore.undo: settle(false))
		self.commit(Owner::Objects, doc);
		let owner = if redo { self.order_future.first().copied() } else { self.order_past.last().copied() };
		let Some(owner) = owner else { return false };
		let present = edits::slice(doc, owner);
		let (past, future) = match owner {
			Owner::Objects => (&mut self.past, &mut self.future),
			Owner::Cast => (&mut self.cast.past, &mut self.cast.future),
			Owner::Stage => (&mut self.stage.past, &mut self.stage.future),
		};
		let next = if redo {
			if future.is_empty() {
				return false;
			}
			let next = future.remove(0);
			past.push(present);
			next
		} else {
			let Some(next) = past.pop() else { return false };
			future.insert(0, present);
			next
		};
		if redo {
			let o = self.order_future.remove(0);
			self.order_past.push(o);
		} else {
			let o = self.order_past.pop().unwrap();
			self.order_future.insert(0, o);
		}
		// a seeded entry's document is not known: the depths move, the document stays
		if !next.is_null() {
			edits::put_slice(doc, owner, next);
		}
		true
	}

	/// App.jsx `selectHierarchy(id)`: settle an open drag, select, and make a selected character the active one (its
	/// route loads into the shot document's waypoints).
	pub fn select_hierarchy(&mut self, id: &str, doc: &mut Value) {
		self.commit(Owner::Objects, doc);
		if self.selected != id {
			// the gizmo's last-dragged highlight belongs to the selection it was made in (activeScopeRef)
			self.active_handle = None;
			self.hovered = None;
		}
		if self.selected_object_id() != id.strip_prefix("object:") {
			// App.jsx: a point index belongs to one object's route
			self.path_point_index = None;
		}
		self.selected = id.to_string();
		if let Some(char_id) = id.strip_prefix("character:") {
			if self.active_character.as_deref() != Some(char_id) {
				edits::load_character_layer(doc, char_id);
			}
			self.active_character = Some(char_id.to_string());
		}
	}

	/// `selectedSceneObjectId`.
	pub fn selected_object_id(&self) -> Option<&str> {
		self.selected.strip_prefix("object:")
	}

	/// The pick-only gizmo on the selected cast member, when one stands (App.jsx `gizmoView`, `characterGizmoObject`).
	pub fn character_gizmo(&self, doc: &Value, frame: u32) -> Option<(Gizmo, stage_gizmo::GizmoView, String)> {
		let char_id = self.selected.strip_prefix("character:")?;
		let rows = edits::characters(doc);
		let clip = rows.iter().find(|r| edits::id_of(r) == Some(char_id)).and_then(|e| scene_bridge::clip_of(e, &self.clips));
		let view = stage_gizmo::character_gizmo_view(true, rows, char_id, clip.as_ref(), frame)?;
		let entry = rows.iter().find(|r| edits::id_of(r) == Some(char_id));
		let object = stage_gizmo::character_gizmo_object(&view, entry);
		Some((Gizmo { object: object.clone(), objects: vec![object], mode: self.mode.clone(), held: None }, view, char_id.to_string()))
	}

	/// The primary gizmo's object (App.jsx: camera ?? light ?? the selected, shown object).
	/// Not ported: the shot camera as an object (`cameraGizmoObject`, selection "camera": the handles are not handed
	/// the shot camera's pose; no case selects it).
	pub fn primary_gizmo(&self, doc: &Value) -> Option<Gizmo> {
		let objects = edits::objects(doc).to_vec();
		if self.selected == "light" {
			let kl = edits::key_light(doc)?;
			let n = |k: &str| edits::num(kl, k).unwrap_or(f64::NAN);
			let object = Value::obj(vec![
				("id", Value::str("__keylight__")),
				("x", Value::Num(n("x"))),
				("y", Value::Num(n("y") - 0.2)),
				("z", Value::Num(n("z"))),
				("height", Value::Num(0.4)),
				("footprint", Value::obj(vec![("width", Value::Num(0.4)), ("depth", Value::Num(0.4))])),
				("rotY", Value::Num(0.0)),
				("scaleX", Value::Num(1.0)),
				("scaleY", Value::Num(1.0)),
				("scaleZ", Value::Num(1.0)),
			]);
			return Some(Gizmo { object, objects, mode: "move".into(), held: None });
		}
		let id = self.selected_object_id()?;
		let object = objects.iter().find(|o| edits::id_of(o) == Some(id))?.clone();
		if edits::is_effectively_hidden(&object, &objects, edits::characters(doc)) {
			return None;
		}
		// JOIN NOTE: a routed record's gizmo stands on its drawn pose (`sceneObjectsAt`, screen-scene); no route here
		Some(Gizmo { object, objects, mode: self.mode.clone(), held: None })
	}
}

/// The window capture-phase listeners for one input, before the camera's (object-gizmo.jsx onDown/applyDrag/
/// onPointerUp, onHover, the key-light sun).
pub fn pointer(h: &mut Handles, input: &Input, ctx: &mut HandleCtx) -> Claim {
	let Input::Mouse { kind, x, y, button, buttons, modifiers, .. } = input else { return Claim::Passed };
	let (x, y) = (*x, *y);
	let pane = ctx.setup.main_pane;
	match kind {
		MouseKind::Pressed => {
			// domains/cast.js: every press opens the cast gesture
			h.open(Owner::Cast, ctx.doc);
			if *button == Button::Right {
				h.flying = true;
			}
			if *button != Button::Left || modifiers & crate::types::modifiers::ALT != 0 {
				return Claim::Passed;
			}
			let mut stopped = false;
			let char_gizmo = h.character_gizmo(ctx.doc, ctx.frame);
			let primary = h.primary_gizmo(ctx.doc);
			let dot_claims = stage_editor_gizmos::dot_claims(ctx, x, y);
			// the character gizmo (pick-only), mounted before the primary
			if let Some((g, _, _)) = &char_gizmo {
				if let Some(entry) = object_gizmo::pick_handle(g, ctx.view, &pane, x, y) {
					if !dot_claims {
						if let Some(drag) = object_gizmo::begin_drag(g, entry, ctx.view, &pane, x, y, false) {
							h.active_handle = Some(drag.key.clone());
							h.cursor = "grabbing".into();
							h.gizmo_drag = Some((Instance::Character, drag));
							stopped = true;
						}
					}
				}
			}
			// the primary instance
			let primary_grabbed = primary.as_ref().and_then(|g| object_gizmo::pick_handle(g, ctx.view, &pane, x, y).map(|e| (g, e)));
			let mut primary_done = false;
			if let Some((g, entry)) = primary_grabbed {
				if dot_claims {
					primary_done = true;
				} else {
					let light = g.object.get("id").and_then(Value::as_str) == Some("__keylight__");
					if let Some(drag) = object_gizmo::begin_drag(g, entry, ctx.view, &pane, x, y, !light) {
						if !light {
							// beginSceneTransaction: settle, then open the objects transaction
							h.commit(Owner::Objects, ctx.doc);
							h.open(Owner::Objects, ctx.doc);
						}
						h.active_handle = Some(drag.key.clone());
						h.cursor = "grabbing".into();
						h.gizmo_drag = Some((Instance::Primary, drag));
						return Claim::Taken;
					}
				}
			}
			if !primary_done {
				// a press on a surface that owns it (the twin's handles, the sun) is not the primary's to claim
				let twin = char_gizmo.as_ref().is_some_and(|(g, _, _)| object_gizmo::pick_handle(g, ctx.view, &pane, x, y).is_some());
				let claimed = twin || stage_editor_gizmos::puck_hit(ctx, x, y).is_some();
				if !claimed && object_gizmo::to_ndc(&pane, x, y).is_some() {
					let picked = pick(ctx, x, y);
					// onSelect: "__shotcam__" -> camera, "__keylight__" -> light, "char:<id>" -> its row, else object
					let id = match picked.as_deref() {
						Some("__shotcam__") => "camera".to_string(),
						Some("__keylight__") => "light".to_string(),
						Some(c) if c.starts_with("char:") => {
							let key = &c[5..];
							let rows = edits::characters(ctx.doc);
							let is_row = rows.iter().any(|r| edits::id_of(r) == Some(c));
							format!("character:{}", if is_row { c } else { key })
						}
						Some(o) => format!("object:{o}"),
						None => "props".to_string(),
					};
					h.select_hierarchy(&id, ctx.doc);
					return Claim::Taken;
				}
			}
			if stopped {
				return Claim::Taken;
			}
			// the canvas listeners: the key-light sun
			if let Some(drag) = stage_editor_gizmos::puck_down(ctx, x, y) {
				h.select_hierarchy("light", ctx.doc);
				h.puck_drag = Some(drag);
				return Claim::Taken;
			}
			Claim::Passed
		}
		MouseKind::Moved => {
			let ctrl = modifiers & (crate::types::modifiers::CTRL | crate::types::modifiers::META) != 0;
			if let Some(drag) = h.puck_drag.as_mut() {
				if let Some(patch) = stage_editor_gizmos::puck_move(drag, ctx, x, y) {
					h.open(Owner::Stage, ctx.doc);
					edits::change_key_light(ctx.doc, &patch);
				}
			}
			if let Some((inst, mut drag)) = h.gizmo_drag.take() {
				let g = match inst {
					Instance::Character => h.character_gizmo(ctx.doc, ctx.frame).map(|(g, v, id)| (g, Some((v, id)))),
					Instance::Primary => h.primary_gizmo(ctx.doc).map(|g| (g, None)),
				};
				if let Some((g, view)) = g {
					if let Some((id, patch)) = object_gizmo::apply_drag(&g, &mut drag, ctx.view, &pane, x, y, ctrl, h.snap) {
						on_change(h, ctx, inst, &id, &patch, view);
					}
				}
				h.gizmo_drag = Some((inst, drag));
				return Claim::Passed;
			}
			if *buttons == 0 {
				hover(h, ctx, x, y);
			}
			Claim::Passed
		}
		MouseKind::Released => {
			if let Some(drag) = h.puck_drag.take() {
				if drag.moved {
					h.commit(Owner::Stage, ctx.doc);
				}
			}
			h.commit(Owner::Cast, ctx.doc);
			if let Some((inst, drag)) = h.gizmo_drag.take() {
				h.cursor = String::new();
				if drag.token {
					h.commit(Owner::Objects, ctx.doc);
				}
			}
			// App.jsx endGestureUndo on every pointerup
			h.commit(Owner::Stage, ctx.doc);
			if *button == Button::Right {
				h.flying = false;
			}
			Claim::Passed
		}
	}
}

/// The gizmo instances' `onChange`: the primary edits the record (objects.js `changeSceneObject` in the drag's
/// transaction) or the key light (App.jsx `changeKeyLightFromGizmo`); the character gizmo moves the cast member
/// (App.jsx 4618-4637: the offset, the clamps, a body that only yaws, one stature knob).
fn on_change(h: &mut Handles, ctx: &mut HandleCtx, inst: Instance, id: &str, patch: &object_patch::Patch, view: Option<(stage_gizmo::GizmoView, String)>) {
	use object_patch::patch_get;
	match inst {
		Instance::Character => {
			let Some((view, char_id)) = view else { return };
			let mut next: Vec<(String, f64)> = vec![];
			let xz = edits::CHARACTER_GIZMO_XZ;
			if let Some(x) = patch_get(patch, "x") {
				next.push(("x".into(), object_patch::clamp(x - view.offset[0], -xz, xz)));
			}
			if let Some(y) = patch_get(patch, "y") {
				next.push(("y".into(), 0f64.max(y)));
			}
			if let Some(z) = patch_get(patch, "z") {
				next.push(("z".into(), object_patch::clamp(z - view.offset[1], -xz, xz)));
			}
			// `patch.rotY`: no gizmo patch carries that key (rotatePatch writes rot, rotX, rotZ), so a ring drag never
			// turns a body (ported as it is)
			if let Some(rot) = patch_get(patch, "rotY") {
				next.push(("rot".into(), rot));
			}
			if let Some(s) = patch_get(patch, "scaleX").or_else(|| patch_get(patch, "scaleY")).or_else(|| patch_get(patch, "scaleZ")) {
				next.push(("scale".into(), object_patch::clamp(s, edits::CHARACTER_SCALE_MIN, edits::CHARACTER_SCALE_MAX)));
			}
			h.open(Owner::Cast, ctx.doc);
			if let Some(rows) = edits::move_character(edits::characters(ctx.doc), &char_id, &next) {
				edits::set_characters(ctx.doc, rows);
			}
		}
		Instance::Primary => {
			if id == "__keylight__" {
				let current = edits::key_light(ctx.doc).cloned().unwrap_or(Value::Null);
				let n = |k: &str| edits::num(&current, k).unwrap_or(f64::NAN);
				let next = vec![
					("x".to_string(), patch_get(patch, "x").unwrap_or(n("x"))),
					("y".to_string(), patch_get(patch, "y").map(|y| y + 0.2).unwrap_or(n("y"))),
					("z".to_string(), patch_get(patch, "z").unwrap_or(n("z"))),
				];
				h.open(Owner::Stage, ctx.doc);
				edits::change_key_light(ctx.doc, &next);
				return;
			}
			if let Some(rows) = edits::update_scene_object(edits::objects(ctx.doc), id, patch) {
				edits::set_objects(ctx.doc, rows);
			}
		}
	}
}

/// `onHover`: the canvas cursor over a handle ("grab"), an object ("pointer") or nothing (""). The character
/// instance runs first, then the primary, whose answer stands.
fn hover(h: &mut Handles, ctx: &mut HandleCtx, x: f64, y: f64) {
	let pane = ctx.setup.main_pane;
	if let Some((g, _, _)) = h.character_gizmo(ctx.doc, ctx.frame) {
		if object_gizmo::pick_handle(&g, ctx.view, &pane, x, y).is_some() {
			h.cursor = "grab".into();
		}
	}
	let grabbed = h.primary_gizmo(ctx.doc).and_then(|g| object_gizmo::pick_handle(&g, ctx.view, &pane, x, y));
	h.hovered = grabbed.as_ref().map(object_gizmo_parts::handle_key);
	if grabbed.is_some() {
		h.cursor = "grab".into();
		return;
	}
	if object_gizmo::to_ndc(&pane, x, y).is_none() {
		return;
	}
	// pickObject over the draw (the recorded pick answers only presses)
	if ctx.draw.is_some() {
		h.cursor = if pick(ctx, x, y).is_some() { "pointer" } else { "" }.into();
	}
}

/// App.jsx `onKeyDown` (lines 1555-1650) for one key input; framing keys move `eye` through screen-camera.
pub fn key(h: &mut Handles, input: &Input, ctx: &mut HandleCtx, eye: &mut EditorEye) -> Claim {
	keys::on_key(h, input, ctx, eye)
}

/// `__gizmoHandles()` and `__characterGizmoHandles()`: the handles on screen, sorted by key.
pub fn on_screen(h: &Handles, ctx: &HandleCtx) -> (Vec<Handle>, Vec<Handle>) {
	let pane = ctx.setup.main_pane;
	let list = |g: Option<&Gizmo>| {
		let mut out: Vec<Handle> = g.map(|g| object_gizmo::get_handles(g, ctx.view, &pane)).unwrap_or_default().into_iter().map(|(axis, x, y)| Handle { axis, x, y }).collect();
		out.sort_by(|a, b| a.axis.cmp(&b.axis));
		out
	};
	let primary = h.primary_gizmo(ctx.doc);
	let chars = h.character_gizmo(ctx.doc, ctx.frame);
	(list(primary.as_ref()), list(chars.as_ref().map(|(g, _, _)| g)))
}

/// `__objectPick(x, y)`: the id the page's object picker answers at a window pixel. Until the scene lane draws, the
/// press a case recorded answers with what the JS picker said; without either, nothing is under the pointer.
pub fn pick(ctx: &HandleCtx, x: f64, y: f64) -> Option<String> {
	if let Some(recorded) = &ctx.recorded_pick {
		return recorded.clone();
	}
	let draw = ctx.draw?;
	let ndc = object_gizmo::to_ndc(&ctx.setup.main_pane, x, y)?;
	raycast::pick_object(&three::Eye::of(ctx.view).ray(ndc), draw)
}
