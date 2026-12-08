//! App.jsx onKeyDown (lines 1555-1650 at 251d40bb): Ctrl/Cmd+Z and Shift, W/E/R, Home, F, Ctrl/Cmd+D, Escape, End,
//! Delete; and object-gizmo.jsx's capture-phase `onKeyDown` while a drag is open (Escape cancels it, Ctrl/Cmd+Z
//! settles it first). Lane screen-handles (PORT-screen.md).
//!
//! Not ported: the digit keys (workflow modes) and the sculpt and pose modes' W/E/R (the measure runs in the scene
//! mode, which the corpus never leaves).

use super::edits::{self, Owner};
use super::{HandleCtx, Handles, Instance};
use crate::camera::{self, Claim, EditorEye};
use crate::types::{modifiers, Input, KeyKind};
use cc_doc::json::Value;

/// GIZMO_HOTKEYS (stage-startup-defaults.js).
fn gizmo_hotkey(code: &str) -> Option<&'static str> {
	match code {
		"KeyW" => Some("move"),
		"KeyE" => Some("rotate"),
		"KeyR" => Some("scale"),
		_ => None,
	}
}

pub fn on_key(h: &mut Handles, input: &Input, ctx: &mut HandleCtx, eye: &mut EditorEye) -> Claim {
	let Input::Key { kind, code, key, modifiers: mods } = input else { return Claim::Passed };
	if *kind == KeyKind::Up {
		// App.jsx endGestureUndo on every keyup: the stage gesture closes
		h.commit(Owner::Stage, ctx.doc);
		return Claim::Passed;
	}
	let ctrl = mods & (modifiers::CTRL | modifiers::META) != 0;
	let shift = mods & modifiers::SHIFT != 0;
	// object-gizmo.jsx onKeyDown (window capture) while a drag is open
	if let Some((inst, drag)) = &h.gizmo_drag {
		let (inst, token) = (*inst, drag.token);
		if ctrl && (code == "KeyZ" || code == "KeyY") {
			end_drag(h, ctx, inst, token, true);
		} else if code == "Escape" || key == "Escape" {
			end_drag(h, ctx, inst, token, false);
			return Claim::Taken;
		}
	}
	if h.flying {
		return Claim::Passed;
	}
	if code == "KeyZ" && ctrl {
		h.step_history(ctx.doc, shift);
		return Claim::Taken;
	}
	if let Some(mode) = gizmo_hotkey(code) {
		if h.mode != mode {
			h.active_handle = None;
			h.hovered = None;
		}
		h.mode = mode.into();
		return Claim::Taken;
	}
	if code == "Home" {
		camera::frame_to(eye, ctx.doc, &Value::str("all"), ctx.setup);
		return Claim::Taken;
	}
	let selected_object = h.selected_object_id().map(str::to_string).filter(|id| edits::objects(ctx.doc).iter().any(|o| edits::id_of(o) == Some(id.as_str())));
	if code == "KeyF" {
		if let Some(id) = &selected_object {
			camera::frame_to(eye, ctx.doc, &Value::str(format!("object:{id}")), ctx.setup);
			return Claim::Taken;
		}
		if h.selected == "light" {
			let kl = edits::key_light(ctx.doc).cloned().unwrap_or(Value::Null);
			let target = Value::obj(vec![("x", kl.get("x").cloned().unwrap_or(Value::Null)), ("y", kl.get("y").cloned().unwrap_or(Value::Null)), ("z", kl.get("z").cloned().unwrap_or(Value::Null))]);
			camera::frame_to(eye, ctx.doc, &Value::obj(vec![("target", target), ("distance", Value::Num(0.8))]), ctx.setup);
			return Claim::Taken;
		}
		let char_id = h.selected.strip_prefix("character:").map(str::to_string);
		if let Some(row) = char_id.and_then(|id| edits::characters(ctx.doc).iter().find(|r| edits::id_of(r) == Some(id.as_str())).cloned()) {
			let target = Value::obj(vec![("x", row.get("x").cloned().unwrap_or(Value::Null)), ("y", Value::Num(1.0)), ("z", row.get("z").cloned().unwrap_or(Value::Null))]);
			camera::frame_to(eye, ctx.doc, &Value::obj(vec![("target", target), ("distance", Value::Num(1.8))]), ctx.setup);
			return Claim::Taken;
		}
	}
	// `selectedSceneObjectId` is the hierarchy's object id whether or not the record still exists
	let selected_id = h.selected_object_id().map(str::to_string);
	if code == "KeyD" && ctrl && selected_id.is_some() {
		duplicate(h, ctx, selected_id.as_deref().unwrap());
		return Claim::Taken;
	}
	if key == "Escape" && selected_id.is_some() {
		h.select_hierarchy_plain("props");
		return Claim::Passed;
	}
	if code == "End" && selected_id.is_some() {
		drop_selected(h, ctx, selected_id.as_deref().unwrap());
		return Claim::Taken;
	}
	let Some(id) = selected_id else { return Claim::Passed };
	if key != "Delete" && key != "Backspace" {
		return Claim::Passed;
	}
	if h.path_point_index.is_some() {
		return Claim::Passed;
	}
	// deleteSceneObject: object.remove (a missing record throws STALE_TARGET before anything changes), then the
	// selection goes to Props
	let before = edits::slice(ctx.doc, Owner::Objects);
	if let Some(rows) = edits::remove_scene_object(edits::objects(ctx.doc), &id) {
		h.commit(Owner::Objects, ctx.doc);
		edits::set_objects(ctx.doc, rows);
		h.push_entry(Owner::Objects, before);
		h.select_hierarchy_plain("props");
	}
	Claim::Taken
}

/// object-gizmo.jsx `endDrag(commit)`: the drag's transaction commits or rolls back.
fn end_drag(h: &mut Handles, ctx: &mut HandleCtx, inst: Instance, token: bool, commit: bool) {
	h.gizmo_drag = None;
	h.cursor = String::new();
	if !token {
		return;
	}
	if commit {
		h.commit(Owner::Objects, ctx.doc);
	} else if let Some(before) = h.objects_open.take() {
		edits::put_slice(ctx.doc, Owner::Objects, before);
	}
}

/// objects.js `duplicateSelectedSceneObject`: one entry; the copy is selected.
fn duplicate(h: &mut Handles, ctx: &mut HandleCtx, id: &str) {
	let held = h.ids_held_pub(ctx.doc);
	let rows = edits::objects(ctx.doc).to_vec();
	let Some(copy) = edits::duplicate(&rows, id, &held) else { return };
	let copy_id = edits::id_of(&copy).unwrap_or("").to_string();
	h.commit(Owner::Objects, ctx.doc);
	let before = Value::Arr(rows.clone());
	let mut next = rows;
	next.push(copy);
	edits::set_objects(ctx.doc, next);
	h.push_entry(Owner::Objects, before);
	h.held_ids.get_or_insert_with(Vec::new).push(copy_id.clone());
	h.select_hierarchy_plain(&format!("object:{copy_id}"));
}

/// objects.js `dropSelectedSceneObject`: End lands the selection on the highest support below it (one entry).
fn drop_selected(h: &mut Handles, ctx: &mut HandleCtx, id: &str) {
	let rows = edits::objects(ctx.doc).to_vec();
	let Some(object) = rows.iter().find(|o| edits::id_of(o) == Some(id)).cloned() else { return };
	let others: Vec<Value> = rows.iter().filter(|o| edits::id_of(o) != Some(id)).cloned().collect();
	let Some(y) = edits::drop_to_surface(&object, &others, edits::characters(ctx.doc)) else { return };
	if let Some(next) = edits::update_scene_object(&rows, id, &vec![("y".to_string(), y)]) {
		h.commit(Owner::Objects, ctx.doc);
		edits::set_objects(ctx.doc, next);
		h.push_entry(Owner::Objects, Value::Arr(rows));
	}
}

impl Handles {
	/// `setSelectedHierarchyId(id)` without `selectHierarchy`'s settle (the keys set the hierarchy directly).
	pub fn select_hierarchy_plain(&mut self, id: &str) {
		if self.selected != id {
			self.active_handle = None;
			self.hovered = None;
		}
		if self.selected_object_id() != id.strip_prefix("object:") {
			self.path_point_index = None;
		}
		self.selected = id.to_string();
	}
	pub fn ids_held_pub(&mut self, doc: &Value) -> Vec<String> {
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
}
