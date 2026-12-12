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

#[cfg(test)]
mod crane_scope_check {
	use super::*;

	fn doc(crane_b: bool) -> Value {
		let crane = r#"{"points":[{"t":0,"height":1},{"t":0.5,"height":2},{"t":1,"height":1}]}"#;
		let b = if crane_b { crane } else { "null" };
		cc_doc::json::parse(&format!(r#"{{"scene":{{"shotDocument":{{"shots":[{{"id":"a","startFrame":0,"endFrame":9,"camera":{{"craneHeight":{crane}}}}},{{"id":"b","startFrame":10,"endFrame":19,"camera":{{"craneHeight":{b}}}}}]}}}}}}"#)).unwrap()
	}

	// App.jsx: `if (id !== "camera") setCraneSelectedIndex(null)` in selectHierarchy, and the effect on
	// `[activeShot?.id, craneActive]`
	#[test]
	fn crane_mark_selection_resets_as_the_page_does() {
		let mut d = doc(true);
		let mut h = Handles::default();
		h.crane_selected = Some((1, crane_scope(&d, 3)));
		assert_eq!(h.crane_selected_index(&d, 5), Some(1));
		assert_eq!(h.crane_selected_index(&d, 12), None, "another shot");
		h.select_hierarchy("camera", &mut d);
		assert_eq!(h.crane_selected_index(&d, 5), Some(1), "the camera keeps it");
		h.select_hierarchy("props", &mut d);
		assert_eq!(h.crane_selected_index(&d, 5), None, "any other focus releases it");
		let d2 = doc(false);
		h.crane_selected = Some((1, crane_scope(&d2, 15)));
		assert_eq!(h.crane_selected_index(&doc(true), 15), None, "the shot's crane appeared");
	}
}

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
	/// The character gizmo's own `hoveredHandle`, with the selection and tool it was set under (the instance's
	/// `activeScopeRef`: another object or tool clears it).
	pub char_hovered: Option<(String, String, String)>,
	/// The character the motion layer has loaded (domains/cast.js `loadedLayerCharRef`), when known.
	pub active_character: Option<String>,
	/// The active character's compiled take (`{ frames, hips, ... }`), by character id: the motion layer's, handed in
	/// by the session (screen-page). A character without one stands where its row (or its root path) puts it.
	pub clips: Vec<(String, Value)>,
	/// The right button flies the camera (App.jsx `flyingRef`): keys are the camera's.
	pub flying: bool,
	/// The shots domain's `craneSelectedIndex`: the crane mark CraneHandles selected, with the active shot and crane it
	/// was selected under ([`crane_scope`]: App.jsx resets it when either changes).
	pub crane_selected: Option<(usize, String)>,
	/// A route or crane mark drag ObjectPathHandles or CraneHandles holds (`dragRef.current`).
	pub stage_drag: Option<StageDrag>,
	/// viewport-tools.js `measure` and ViewportMeasurement's `points` (one viewport per page).
	pub measure: viewport_measurement::Measure,
}

/// What the handles read and change: the document, the camera the pane shows, the draw to pick in, the frame. Until
/// the scene lane draws, `recorded_pick` answers a pick with what the JS page's picker answered at that pixel (the
/// case's gesture); `None` means pick for real.
pub struct HandleCtx<'a, D = &'a mut Value> {
	pub setup: &'a Setup,
	pub doc: D,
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
	pub(crate) fn dragging(&self) -> bool {
		self.gizmo_drag.is_some() || self.puck_drag.is_some() || self.stage_drag.is_some()
	}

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
		// moving the focus anywhere but the camera releases the crane dot too
		if id != "camera" {
			self.crane_selected = None;
		}
		self.selected = id.to_string();
		if let Some(char_id) = id.strip_prefix("character:") {
			if self.active_character.as_deref() != Some(char_id) {
				edits::load_character_layer(doc, char_id);
			}
			self.active_character = Some(char_id.to_string());
		}
	}

	/// `craneSelectedIndex` now: the selected crane mark while the active shot and its crane are the ones it was
	/// selected under (App.jsx's effect on `[activeShot?.id, craneActive]` sets it to null).
	pub fn crane_selected_index(&self, doc: &Value, frame: u32) -> Option<usize> {
		let scope = crane_scope(doc, frame);
		self.crane_selected.as_ref().filter(|(_, s)| *s == scope).map(|(i, _)| *i)
	}

	/// The character gizmo's hovered handle while its scope (selection, tool) holds.
	pub fn character_hovered(&self) -> Option<&str> {
		self.char_hovered.as_ref().filter(|(_, sel, mode)| *sel == self.selected && *mode == self.mode).map(|(k, _, _)| k.as_str())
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
		Some(Gizmo { object, objects, mode: self.mode.clone(), held: None })
	}

	/// The primary gizmo as App.jsx mounts it at `frame`: a scene object's gizmo stands on the record as drawn at the
	/// frame (`gizmoSceneObject`: a routed or carried record where its route or take puts it) and carries the take's
	/// pose of a held object (`held={cameraGizmoObject || lightGizmoObject ? null : heldEdit.gizmo}`); the key light's
	/// is `primary_gizmo`'s. The pickers, the drags and the draw read this one gizmo.
	pub fn primary_gizmo_at(&self, doc: &Value, frame: u32) -> Option<Gizmo> {
		let mut g = self.primary_gizmo(doc)?;
		if let Some(id) = self.selected_object_id() {
			g.object = object_gizmo::drawn_record(doc, frame, &g.object);
			g.held = held_object_edit::held_of(doc, frame, id);
		}
		Some(g)
	}
}

/// The window capture-phase listeners for one input, before the camera's (object-gizmo.jsx onDown/applyDrag/
/// onPointerUp, onHover, the key-light sun), without the stage's route and crane marks.
pub fn pointer(h: &mut Handles, input: &Input, ctx: &mut HandleCtx) -> Claim {
	pointer_with(h, input, ctx, None)
}

/// Every listener a pointer input reaches before the camera's, in the DOM's order: on a press the window capture
/// listeners (the character gizmo, the primary gizmo, the ruler: a gizmo's `stopPropagation` keeps the press from the
/// canvas but not from the other window listeners), then the canvas's (CraneHandles in the capture phase, the key-light
/// sun, ObjectPathHandles); on a move the drags (window capture); on a release the drags end, and a second release
/// brings the canvas's `dblclick` (ObjectPathHandles, then CraneHandles).
pub fn pointer_with(h: &mut Handles, input: &Input, ctx: &mut HandleCtx, stage: Option<&StageInput>) -> Claim {
	let Input::Mouse { kind, x, y, button, buttons, modifiers, click_count } = input else { return Claim::Passed };
	let (x, y) = (*x, *y);
	let pane = ctx.setup.main_pane;
	let shift = modifiers & crate::types::modifiers::SHIFT != 0;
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
			// a gizmo listener stopped the press (`stopPropagation`): the canvas's listeners do not get it
			let mut stopped = false;
			let char_gizmo = h.character_gizmo(ctx.doc, ctx.frame);
			let primary = h.primary_gizmo_at(ctx.doc, ctx.frame);
			// `dotClaims`: the sun, a route or a crane dot under the pointer outranks a gizmo handle
			let dot_claims = stage_editor_gizmos::dot_claims(ctx, x, y) || stage.is_some_and(|st| stage_dot(st, h, &pane, x, y));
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
						primary_done = true;
						stopped = true;
					}
				}
			}
			if !primary_done {
				// a press on a surface that owns it (the twin's handles, the sun, a route or crane mark: gizmo-claim.js
				// `claimsPress`) is not the primary's to claim
				let twin = char_gizmo.as_ref().is_some_and(|(g, _, _)| object_gizmo::pick_handle(g, ctx.view, &pane, x, y).is_some());
				let claimed = twin || stage_editor_gizmos::puck_hit(ctx, x, y).is_some() || stage.is_some_and(|st| stage_claims(st, h, &pane, x, y));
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
					stopped = true;
				}
			}
			// ViewportMeasurement's `onPick` (window capture, after the gizmos'): its `stopImmediatePropagation` ends the press
			if let Some(draw) = ctx.draw {
				if viewport_measurement::on_press(&mut h.measure, draw, ctx.view, &ctx.setup.canvas, x, y, true) {
					return Claim::Taken;
				}
			}
			if stopped {
				return Claim::Taken;
			}
			// the canvas's capture listener: CraneHandles
			if let Some(st) = stage {
				if crane_press(st, h, &pane, x, y, shift) {
					return Claim::Taken;
				}
			}
			// the canvas listeners: the key-light sun, then ObjectPathHandles
			if let Some(drag) = stage_editor_gizmos::puck_down(ctx, x, y) {
				h.select_hierarchy("light", ctx.doc);
				h.puck_drag = Some(drag);
				return Claim::Taken;
			}
			if let Some(st) = stage {
				if route_press(st, h, &pane, x, y, shift) {
					return Claim::Taken;
				}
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
			if let Some(st) = stage {
				stage_move(st, h, ctx, x, y);
			}
			if let Some((inst, mut drag)) = h.gizmo_drag.take() {
				let g = match inst {
					Instance::Character => h.character_gizmo(ctx.doc, ctx.frame).map(|(g, v, id)| (g, Some((v, id)))),
					Instance::Primary => h.primary_gizmo_at(ctx.doc, ctx.frame).map(|g| (g, None)),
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
			// ObjectPathHandles `onUp`: a route drag that moved commits its transaction (`onDragEnd`)
			if let Some(StageDrag::Route { .. }) = h.stage_drag.take() {
				h.commit(Owner::Objects, ctx.doc);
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
			if *click_count == 2 {
				if let Some(st) = stage {
					stage_double(st, h, ctx, x, y);
				}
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
pub(crate) fn hover<D: std::ops::Deref<Target = Value>>(h: &mut Handles, ctx: &HandleCtx<'_, D>, x: f64, y: f64) {
	let pane = ctx.setup.main_pane;
	if let Some((g, _, _)) = h.character_gizmo(&ctx.doc, ctx.frame) {
		let picked = object_gizmo::pick_handle(&g, ctx.view, &pane, x, y);
		h.char_hovered = picked.as_ref().map(|e| (object_gizmo_parts::handle_key(e), h.selected.clone(), h.mode.clone()));
		if picked.is_some() {
			h.cursor = "grab".into();
		}
	}
	let grabbed = h.primary_gizmo_at(&ctx.doc, ctx.frame).and_then(|g| object_gizmo::pick_handle(&g, ctx.view, &pane, x, y));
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
	key_with(h, input, ctx, eye, None)
}

/// The window's bubble-phase key listeners after the camera's, in the order they were added: CraneHandles `onKey`
/// (a Delete that removes a mark ends the key), ViewportMeasurement `onKey` (Escape), then App.jsx `onKeyDown`.
pub fn key_with(h: &mut Handles, input: &Input, ctx: &mut HandleCtx, eye: &mut EditorEye, stage: Option<&StageInput>) -> Claim {
	if let Input::Key { kind: KeyKind::Down, key, .. } = input {
		if let Some(st) = stage {
			if (key == "Delete" || key == "Backspace") && crane_key(st, h, ctx) {
				return Claim::Taken;
			}
		}
		viewport_measurement::on_key(&mut h.measure, key);
	}
	keys::on_key(h, input, ctx, eye)
}

/// `__gizmoHandles()` and `__characterGizmoHandles()`: the handles on screen, sorted by key.
pub fn on_screen(h: &Handles, ctx: &HandleCtx) -> (Vec<Handle>, Vec<Handle>) {
	project_handles(h, ctx.doc, ctx.frame, ctx.view, &ctx.setup.main_pane)
}

/// Project a selection without allocating an editable copy of the document.
pub(crate) fn project_handles(h: &Handles, doc: &Value, frame: u32, view: &CamState, pane: &[f64; 4]) -> (Vec<Handle>, Vec<Handle>) {
	let list = |g: Option<&Gizmo>| {
		let mut out: Vec<Handle> = g.map(|g| object_gizmo::get_handles(g, view, pane)).unwrap_or_default().into_iter().map(|(axis, x, y)| Handle { axis, x, y }).collect();
		out.sort_by(|a, b| a.axis.cmp(&b.axis));
		out
	};
	let primary = h.primary_gizmo_at(doc, frame);
	let chars = h.character_gizmo(doc, frame);
	(list(primary.as_ref()), list(chars.as_ref().map(|(g, _, _)| g)))
}

/// `__objectPick(x, y)`: the id the page's object picker answers at a window pixel. Until the scene lane draws, the
/// press a case recorded answers with what the JS picker said; without either, nothing is under the pointer.
pub fn pick<D>(ctx: &HandleCtx<'_, D>, x: f64, y: f64) -> Option<String> {
	if let Some(recorded) = &ctx.recorded_pick {
		return recorded.clone();
	}
	let draw = ctx.draw?;
	let ndc = object_gizmo::to_ndc(&ctx.setup.main_pane, x, y)?;
	raycast::pick_object(&three::Eye::of(ctx.view).ray(ndc), draw)
}

// ---------------------------------------------------------------- the stage's route and crane marks

use crate::camera::camera_follow::Rail;
use rail_dot_drag::Control;

/// What ObjectPathHandles and CraneHandles read of the page for one input (App.jsx's props): the selection's route
/// and the record that owns it (`routeOwner`), the active shot's rail, crane marks and rail control points, the gizmo
/// tool, the editor camera both cast from (`camRef={editorCamRef}`), and whether the editor view shows them
/// (`!preview && !lookThroughShot && !ikMode && !posing`).
pub struct StageInput {
	pub route: Option<Value>,
	pub route_owner: Option<String>,
	pub rail: Option<Rail>,
	pub marks: Option<Vec<(f64, f64)>>,
	pub controls: Option<Vec<Control>>,
	pub mode: String,
	pub editor: CamState,
	pub on: bool,
	/// [`crane_scope`] at this input.
	pub crane_scope: String,
}

/// What `craneSelectedIndex` belongs to: the active shot's id and whether its camera has a crane (`craneActive`).
pub fn crane_scope(doc: &Value, frame: u32) -> String {
	let shots = doc.path(&["scene", "shotDocument", "shots"]).and_then(Value::as_arr).unwrap_or(&[]);
	let idx = crate::camera::cuts::shot_index_at_frame(shots, frame as f64);
	let Some(shot) = usize::try_from(idx).ok().and_then(|i| shots.get(i)) else { return String::new() };
	let crane = crate::camera::camera_block::create_camera_block(shot.get("camera").unwrap_or(&Value::Null)).crane_height.is_some();
	format!("{}\u{0}{crane}", shot.get("id").map(Value::to_json).unwrap_or_default())
}

fn crane_index(st: &StageInput, h: &Handles) -> Option<usize> {
	h.crane_selected.as_ref().filter(|(_, s)| *s == st.crane_scope).map(|(i, _)| *i)
}

/// A drag of the stage's marks.
#[derive(Debug, Clone)]
pub enum StageDrag {
	/// ObjectPathHandles: the drag, the record that owns the route, the route when the press began.
	Route { drag: stage_editor_gizmos::RouteDrag, owner: String, path: Value },
	Crane(stage_editor_gizmos::CraneDrag),
}

fn route_ctx<'a>(st: &'a StageInput, path: &'a Value, h: &Handles, pane: &[f64; 4]) -> stage_editor_gizmos::RouteCtx<'a> {
	stage_editor_gizmos::RouteCtx { path, selected: h.path_point_index.map(|i| i as usize), mode: &st.mode, view: &st.editor, pane: *pane }
}

/// ObjectPathHandles is enabled: `!!routeOwner?.path` in the editor view.
fn route_on(st: &StageInput) -> Option<&Value> {
	st.route.as_ref().filter(|_| st.on)
}

fn crane_ctx<'a>(st: &'a StageInput, h: &Handles, pane: &[f64; 4]) -> Option<stage_editor_gizmos::CraneCtx<'a>> {
	if !st.on {
		return None;
	}
	let (rail, marks) = (st.rail.as_ref()?, st.marks.as_ref()?);
	Some(stage_editor_gizmos::CraneCtx { rail, marks, controls: st.controls.as_deref(), selected: crane_index(st, h), mode: &st.mode, view: &st.editor, pane: *pane })
}

/// `dotClaims` for the stage's marks: a route or crane dot under the pointer (`pathIndex`, `craneIndex`).
fn stage_dot(st: &StageInput, h: &Handles, pane: &[f64; 4], x: f64, y: f64) -> bool {
	route_on(st).is_some_and(|path| stage_editor_gizmos::route_down(&route_ctx(st, path, h, pane), x, y, false).select.is_some())
		|| crane_ctx(st, h, pane).is_some_and(|c| stage_editor_gizmos::crane_down(&c, x, y, false).1.is_some())
}

/// `claimsPress` for the stage's marks: any surface of theirs that owns its press (dots, arrows, the route's line).
fn stage_claims(st: &StageInput, h: &Handles, pane: &[f64; 4], x: f64, y: f64) -> bool {
	route_on(st).is_some_and(|path| stage_editor_gizmos::route_down(&route_ctx(st, path, h, pane), x, y, false).taken)
		|| crane_ctx(st, h, pane).is_some_and(|c| stage_editor_gizmos::crane_down(&c, x, y, false).0)
}

/// CraneHandles `onDown`: whether it took the press.
fn crane_press(st: &StageInput, h: &mut Handles, pane: &[f64; 4], x: f64, y: f64, shift: bool) -> bool {
	let Some(c) = crane_ctx(st, h, pane) else { return false };
	let (taken, select, drag) = stage_editor_gizmos::crane_down(&c, x, y, shift);
	if !taken {
		return false;
	}
	if let Some(i) = select {
		h.crane_selected = Some((i, st.crane_scope.clone()));
	}
	h.stage_drag = drag.map(StageDrag::Crane);
	true
}

/// ObjectPathHandles `onDown`: whether it took the press.
fn route_press(st: &StageInput, h: &mut Handles, pane: &[f64; 4], x: f64, y: f64, shift: bool) -> bool {
	let Some(path) = route_on(st) else { return false };
	let p = stage_editor_gizmos::route_down(&route_ctx(st, path, h, pane), x, y, shift);
	if !p.taken {
		return false;
	}
	if let Some(i) = p.select {
		h.path_point_index = Some(i as u32);
	}
	if let (Some(drag), Some(owner)) = (p.drag, st.route_owner.clone()) {
		h.stage_drag = Some(StageDrag::Route { drag, owner, path: path.clone() });
	}
	true
}

/// The route and crane drags' `onMove` (window capture).
fn stage_move(st: &StageInput, h: &mut Handles, ctx: &mut HandleCtx, x: f64, y: f64) {
	let pane = ctx.setup.main_pane;
	match h.stage_drag.take() {
		Some(StageDrag::Route { mut drag, owner, path }) => {
			let moved = stage_editor_gizmos::route_move(&mut drag, &route_ctx(st, &path, h, &pane), x, y);
			if let Some((patch, first)) = moved {
				if first {
					// `onDragStart`: beginSceneTransaction (settle, then open)
					h.commit(Owner::Objects, ctx.doc);
					h.open(Owner::Objects, ctx.doc);
				}
				apply_route(ctx.doc, &owner, stage_editor_gizmos::route_with(&path, &patch));
			}
			h.stage_drag = Some(StageDrag::Route { drag, owner, path });
		}
		Some(StageDrag::Crane(drag)) => {
			if let Some(c) = crane_ctx(st, h, &pane) {
				if let Some(patch) = stage_editor_gizmos::crane_move(&drag, &c, x, y) {
					apply_crane(ctx.doc, ctx.frame, Some(&patch), None);
				}
			}
			h.stage_drag = Some(StageDrag::Crane(drag));
		}
		None => {}
	}
}

/// The canvas's `dblclick` (capture): ObjectPathHandles `onDouble` adds a route dot, else CraneHandles `onDouble` a
/// crane mark (the route's `stopImmediatePropagation` keeps the crane's from a double it took).
fn stage_double(st: &StageInput, h: &mut Handles, ctx: &mut HandleCtx, x: f64, y: f64) {
	let pane = ctx.setup.main_pane;
	if let (Some(path), Some(owner)) = (route_on(st), st.route_owner.as_deref()) {
		if let Some((marks, index)) = stage_editor_gizmos::route_double(&route_ctx(st, path, h, &pane), x, y) {
			h.commit(Owner::Objects, ctx.doc);
			let before = edits::slice(ctx.doc, Owner::Objects);
			let mut next = path.clone();
			next.set("marks", stage_editor_gizmos::marks_value(&marks));
			if apply_route(ctx.doc, owner, next) {
				h.push_entry(Owner::Objects, before);
			}
			h.path_point_index = Some(index as u32);
			return;
		}
	}
	let Some(c) = crane_ctx(st, h, &pane) else { return };
	let rows = crane_rows(ctx.doc, ctx.frame);
	let num = |r: &Value, k: &str| r.get(k).and_then(Value::as_f64).unwrap_or(0.0);
	let turns: Vec<(f64, f64, f64)> = rows.iter().map(|r| (num(r, "t"), num(r, "yawDeg"), num(r, "pitchDeg"))).collect();
	if let Some(add) = stage_editor_gizmos::crane_double(&c, &turns, x, y) {
		let mut row = vec![("t", Value::Num(add.t)), ("height", Value::Num(add.height))];
		if let Some((yaw, pitch)) = add.turn {
			row.push(("yawDeg", Value::Num(yaw)));
			row.push(("pitchDeg", Value::Num(pitch)));
		}
		let mut next = rows;
		next.insert(add.index, Value::obj(row));
		apply_crane(ctx.doc, ctx.frame, None, Some(next));
		h.crane_selected = Some((add.index, st.crane_scope.clone()));
	}
}

/// ObjectPathHandles `onKey` (window capture, before the camera's keys): Delete or Backspace with a route dot
/// selected removes an interior dot; the key is the handles' either way.
pub fn stage_key_capture(h: &mut Handles, input: &Input, ctx: &mut HandleCtx, stage: Option<&StageInput>) -> Claim {
	let (Some(st), Input::Key { kind: KeyKind::Down, key, .. }) = (stage, input) else { return Claim::Passed };
	if !(key == "Delete" || key == "Backspace") || h.path_point_index.is_none() {
		return Claim::Passed;
	}
	let Some(path) = route_on(st) else { return Claim::Passed };
	let pane = ctx.setup.main_pane;
	if let (Some(marks), Some(owner)) = (stage_editor_gizmos::route_delete(&route_ctx(st, path, h, &pane)), st.route_owner.as_deref()) {
		// one transaction (beginSceneTransaction settles an open one first)
		h.commit(Owner::Objects, ctx.doc);
		let before = edits::slice(ctx.doc, Owner::Objects);
		let mut next = path.clone();
		next.set("marks", stage_editor_gizmos::marks_value(&marks));
		if apply_route(ctx.doc, owner, next) {
			h.push_entry(Owner::Objects, before);
		}
		h.path_point_index = None;
	}
	Claim::Taken
}

/// CraneHandles `onKey`: Delete or Backspace with an interior mark selected removes it. A mark it removes ends the
/// key: the page then deletes no selected object (measured by lane bind-furniture-stage: the same press and Delete
/// without a crane mark selected deletes it; read from the code, App's keydown listener, an effect without deps, is
/// removed by the re-render inside the dispatch). Ported as it is.
fn crane_key(st: &StageInput, h: &mut Handles, ctx: &mut HandleCtx) -> bool {
	let pane = ctx.setup.main_pane;
	let Some(c) = crane_ctx(st, h, &pane) else { return false };
	let Some(index) = stage_editor_gizmos::crane_delete(&c) else { return false };
	let mut rows = crane_rows(ctx.doc, ctx.frame);
	if index < rows.len() {
		rows.remove(index);
	}
	apply_crane(ctx.doc, ctx.frame, None, Some(rows));
	h.crane_selected = None;
	true
}

/// App.jsx `changeSceneObject(owner, { path: next })`: the owner's route set (as the route store makes it) when it
/// changes. Returns whether it changed.
pub fn apply_route(doc: &mut Value, owner: &str, next: Value) -> bool {
	let path = scene_bridge::create_object_path(&next);
	let mut changed = false;
	let rows: Vec<Value> = edits::objects(doc)
		.iter()
		.cloned()
		.map(|mut r| {
			if edits::id_of(&r) == Some(owner) && r.get("path").map_or(true, |p| p.to_json() != path.to_json()) {
				r.set("path", path.clone());
				changed = true;
			}
			r
		})
		.collect();
	if changed {
		edits::set_objects(doc, rows);
	}
	changed
}

/// The active shot's crane mark rows as stored.
pub fn crane_rows(doc: &Value, frame: u32) -> Vec<Value> {
	let shots: Vec<Value> = doc.path(&["scene", "shotDocument", "shots"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
	let idx = crate::camera::cuts::shot_index_at_frame(&shots, frame as f64);
	if idx < 0 {
		return Vec::new();
	}
	shots[idx as usize].path(&["camera", "craneHeight", "points"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default()
}

/// The shots domain's `changeCranePoints` / `changeCraneRail` on the active shot (`shot.setCamera`), as far as the
/// crane reaches: the marks' `t` and `height` (each row keeps its turn), the rail's points, or whole mark rows (a mark
/// added or removed).
pub fn apply_crane(doc: &mut Value, frame: u32, patch: Option<&stage_editor_gizmos::CranePatch>, rows: Option<Vec<Value>>) {
	let Some(scene) = doc.get("scene").cloned() else { return };
	let shots: Vec<Value> = scene.path(&["shotDocument", "shots"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
	let idx = crate::camera::cuts::shot_index_at_frame(&shots, frame as f64);
	if idx < 0 {
		return;
	}
	let mut shot = shots[idx as usize].clone();
	let mut camera = shot.get("camera").cloned().unwrap_or(Value::Null);
	if let Some(rows) = rows {
		camera.set("craneHeight", Value::obj(vec![("points", Value::Arr(rows))]));
	}
	match patch {
		Some(stage_editor_gizmos::CranePatch::Points(points)) => {
			let old = camera.path(&["craneHeight", "points"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
			let rows = points
				.iter()
				.enumerate()
				.map(|(i, (t, height))| {
					let mut r = old.get(i).cloned().unwrap_or_else(|| Value::obj::<&str>(vec![]));
					r.set("t", Value::Num(*t));
					r.set("height", Value::Num(*height));
					r
				})
				.collect();
			camera.set("craneHeight", Value::obj(vec![("points", Value::Arr(rows))]));
		}
		Some(stage_editor_gizmos::CranePatch::Rail(points)) => camera.set("cameraRail", Value::Arr(points.iter().map(|c| Value::obj(vec![("x", Value::Num(c.x)), ("z", Value::Num(c.z))])).collect())),
		None => {}
	}
	shot.set("camera", camera);
	let mut all = shots;
	all[idx as usize] = shot;
	let mut sd = scene.get("shotDocument").cloned().unwrap_or(Value::Null);
	sd.set("shots", Value::Arr(all));
	let mut sc = scene;
	sc.set("shotDocument", sd);
	doc.set("scene", sc);
}
