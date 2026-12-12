//! verify_result's contact sheets and views on the kernel (lane r-visual).
//!
//! `src/studio-motion-visual.js` draws every tile of a contact sheet (`visual: "contact_sheet"`, through the shot camera
//! or through views of its own) with App.jsx `renderFrameBuffer`, which read the tile synchronously from the page's
//! hidden three.js picture rig: the frame as the export draws it (`withExportFrame`), or that frame seen by a view's
//! camera (`renderView`: eye, quaternion, vertical fov, the bodies that block it see-through), with the take's poses
//! around the frame drawn in when the sheet asks for ghosts (`src/ghost-set.js` `renderWithGhosts`). Here a tile is the
//! capture's still (capture.rs `still_of` and `still_list`: the export's list of the document at the frame through the
//! export camera or the given one, its faded bodies see-through) with the ghosts added to its list (`add_ghosts`, the
//! ghost set cc-view draws for the viewport, `view_ghosts_draw.rs`), drawn offscreen on the preview device and read back in GL's
//! row order, as the rig read it.
use crate::capture::{record, still_list, still_of, Still};
use crate::list::Report;
use crate::picture::{view_doc, Refused};
use cc_doc::json::Value;
use cc_gpu::frame::{DrawList, Layer, MaterialId, MeshId, PickId};
use cc_view::scene::{EditorShow, SceneDraw};
use cc_view::types::{Setup, ViewCams};

/// The word a sheet tile's record carries (the page's QA hook `__cozyclayKernelVisual`): only this file writes it.
pub const SIGN: &str = "kernel-visual-cc-gpu";

/// A tile as the sheet asks it: capture.rs's still (`frame`, `width`, `height`, `toon`, `camera` or `view`, `fade`)
/// and `ghosts` (see `add_ghosts`). Answers the still, its list, the binding's report, the cards lettered, the items
/// faded and the ghost slots drawn.
pub fn visual_list(doc: &Value, request: &Value) -> Result<(Still, DrawList, Report, usize, usize, usize), Refused> {
	let still = still_of(doc, request)?;
	let (mut list, report, lettered, faded) = still_list(doc, &still)?;
	let mut slots = 0;
	if let Some(g) = request.get("ghosts").filter(|g| !g.is_null()) {
		let draw = scene_draw(doc, &still)?;
		slots = add_ghosts(&mut list, doc, still.picture.frame as f64, g, &draw);
	}
	Ok((still, list, report, lettered, faded, slots))
}

/// ghost-set.js `renderWithGhosts` into a still's list. `ghosts` is `{ characterId, take, settings, at }`: the
/// character whose rig the ghosts copy, its take as the page holds it (a take v3, typed arrays written as number
/// arrays), the sheet's ghost setting (view-ghosts.js `sheetGhostSettings`: mode, count, step) and the frame the editor
/// stands at (`at`: the JS reads the rig's parent where the editor holds it, before the tile's frame is drawn). The
/// poses `ghostFrames` names around `frame` are drawn as the viewport's ghost set draws them (cc-view
/// `view_ghost_slots`, `draw_slots`: a rig copy per slot posed from the take, the records the take carries at their
/// tracked place), on the picture's layer, for this still only. Answers the slots drawn; none for a take that is not
/// v3 (renderWithGhosts then just renders) or a figure with no rig.
pub fn add_ghosts(list: &mut DrawList, doc: &Value, frame: f64, ghosts: &Value, draw: &SceneDraw) -> usize {
	use cc_view::page::overlays::take_of;
	use cc_view::page::view_ghosts::{ghost_defaults, normalize_ghost_settings};
	use cc_view::page::view_ghosts_draw::{draw_slots, prop_sources, ride_ids_of, view_ghost_slots, Props, Subject};
	use cc_view::scene::object_travel::{authored_matrix, object_tracks_of, scene_object_travel_matrix_at, Tracks};
	let (Some(id), Some(take_value)) = (ghosts.get("characterId").and_then(Value::as_str), ghosts.get("take")) else { return 0 };
	if take_value.get("schema").and_then(Value::as_str) != Some("cozyclay.take.v3") {
		return 0;
	}
	let Some(take) = take_of(take_value) else { return 0 };
	// the ghosts' skin (overlays.rs): bound by the viewport's start; bound here too for a sheet drawn before it
	crate::overlays::bind();
	let at = ghosts.get("at").and_then(Value::as_f64).unwrap_or(frame);
	let settings = normalize_ghost_settings(ghosts.get("settings").unwrap_or(&Value::Null), &ghost_defaults());
	let vdoc = view_doc(doc);
	let Some(stage) = vdoc.path(&["scene", "stage"]) else { return 0 };
	let rows = cc_view::scene::figure::opened_cast(stage);
	let Some(view) = cc_view::scene::stage_characters::character_views(&rows, at).into_iter().find(|v| v.pick_id == id) else { return 0 };
	if view.model == "proxy-figure" {
		return 0;
	}
	let identity = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
	let Some(posed) = cc_view::scene::stage_characters::posed_rig(&view, at, &identity) else { return 0 };
	let root = cc_view::scene::three_object::compose([0.0; 3], [0.0, 0.0, 0.0, 1.0], [0.01 * view.scale; 3]);
	let subject = Subject { id: id.to_string(), model: view.model.clone(), group_world: posed.group_world, root, look: cc_view::scene::figure::drawn_look(&Value::Null) };
	let (_, shown) = view_ghost_slots(&settings, frame, &take, take_value, &mut Vec::new(), 1);
	// propTake: the take's own tracks over its frame count (renderWithGhosts: takeTracks(take)); the records it carries
	// copied where the scene draws them at the editor's frame (syncSources reads the mounted scene before the tile)
	let objects: Vec<Value> = vdoc.path(&["scene", "objects"]).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
	let characters = stage.get("characters").and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
	let cast = cc_view::scene::props::cast_tracks(&characters);
	let doc_frames = vdoc.path(&["scene", "shotDocument", "frameCount"]).and_then(Value::as_f64).unwrap_or(0.0);
	let now = |rid: &str| {
		let o = objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(rid))?;
		Some(scene_object_travel_matrix_at(&objects, rid, at, &Tracks(&cast), doc_frames).unwrap_or_else(|| authored_matrix(o)))
	};
	let ids = ride_ids_of(&objects, &take);
	let sources = if ids.is_empty() { Vec::new() } else { prop_sources(draw, &ids, &now) };
	let props = Props { sources, objects: objects.clone(), tracks: object_tracks_of(&[&take]), frame_count: take.frame_count as f64 };
	let drawn = draw_slots(&subject, &take, &shown, Some(&props));
	let slots = drawn.bones.len();
	let f = drawn.fragment;
	let (m0, a0) = (list.meshes.len() as u32, list.materials.len() as u32);
	list.meshes.extend(f.meshes);
	// the ghost set's materials carry no texture (draw_slots: a depth twin and a matcap program per slot)
	list.materials.extend(f.materials);
	for mut it in f.items {
		it.mesh = MeshId(it.mesh.0 + m0);
		it.materials = it.materials.iter().map(|m| MaterialId(m.0 + a0)).collect();
		// renderWithGhosts: a GhostSet on layer 0, so the capture draws it; it takes no ray
		it.layer = Layer::Both;
		it.pick = PickId(0);
		list.items.push(it);
	}
	slots
}

/// cc-view's draw of a still (what export.rs `draw_owners_cam` draws): its items with their owners and f64 world
/// matrices, what `prop_sources` reads of the records' drawn meshes.
fn scene_draw(doc: &Value, still: &Still) -> Result<SceneDraw, Refused> {
	let vdoc = view_doc(doc);
	let scene = vdoc.get("scene").filter(|s| !s.is_null()).ok_or_else(|| Refused::Invalid("the document has no scene".into()))?;
	let (w, h) = (still.picture.width as f64, still.picture.height as f64);
	let setup = Setup { window: [w, h], dpr: 1.0, canvas: [0.0, 0.0, w, h], buffer: [w, h], main_pane: [0.0, 0.0, w, h], inset_pane: [0.0; 4], look_through_shot: true, frame_count: scene.path(&["shotDocument", "frameCount"]).and_then(Value::as_f64).unwrap_or(360.0) as u32 };
	let cams = ViewCams { editor: still.cam.clone(), shot: still.cam.clone(), look_through_shot: true };
	Ok(cc_view::scene::draw_at(&vdoc, still.picture.frame, &cams, &setup, &EditorShow::default()))
}

/// The record of a drawn tile (`visual_last`): capture.rs's record signed `SIGN`, with the ghost slots drawn.
pub fn visual_record(still: &Still, report: &Report, lettered: usize, faded: usize, slots: usize) -> Value {
	let mut out = record(still, report, lettered, faded, 4);
	if let Value::Obj(fields) = &mut out {
		for (k, v) in fields.iter_mut() {
			if k == "sign" {
				*v = Value::str(SIGN);
			}
		}
		fields.push(("ghosts".into(), Value::Num(slots as f64)));
	}
	out
}

/// The page's entry points (wasm-bindgen, in the viewport module beside capture.rs), on the preview renderer with the export's
/// open documents (`export_open`).
#[cfg(target_arch = "wasm32")]
pub mod page {
	use super::*;
	use crate::contact_sheet::{tile_size, MAX_SIDE};
	use crate::export::page::DOCS;
	use cc_doc::json;
	use cc_gpu::frame::Target;
	use cc_gpu::sheet::Sheet;
	use std::cell::RefCell;
	use wasm_bindgen::prelude::*;

	thread_local! {
		static LAST: RefCell<Value> = const { RefCell::new(Value::Null) };
	}

	fn err(e: impl Into<String>) -> JsValue {
		JsValue::from_str(&e.into())
	}

	fn tile(handle: u32, request: &Value) -> Result<(Target, DrawList, Value), JsValue> {
		let (still, list, report, lettered, faded, slots) = DOCS
			.with(|d| {
				let d = d.borrow();
				let doc = d.get(handle as usize).and_then(Option::as_ref).ok_or_else(|| format!("no document open for export under {handle}"))?;
				visual_list(doc, request).map_err(|e| e.message().to_string())
			})
			.map_err(err)?;
		let target = Target { width: still.picture.width, height: still.picture.height };
		Ok((target, list, visual_record(&still, &report, lettered, faded, slots)))
	}

	/// One sheet tile of the document `handle`, RGBA bytes in GL's row order (bottom row first).
	#[wasm_bindgen]
	pub async fn visual_draw(handle: u32, request: String) -> Result<Vec<u8>, JsValue> {
		let request = json::parse(&request).map_err(|e| err(format!("the sheet tile's request is not JSON: {e:?}")))?;
		let (target, list, record) = tile(handle, &request)?;
		let bytes = crate::preview::pixels(&list, target.width, target.height).await?;
		LAST.with(|l| *l.borrow_mut() = record);
		Ok(bytes)
	}

	/// Full-resolution shot renders, a single read-back at sheet size. Each tile is
	/// consumed as it is drawn so a sheet never keeps a stack of full-sized images.
	#[wasm_bindgen]
	pub async fn visual_sheet(handle: u32, requests: String, columns: usize, rows: usize) -> Result<Vec<u8>, JsValue> {
		let input = json::parse(&requests).map_err(|e| err(format!("invalid sheet requests: {e:?}")))?;
		let cells = input.as_arr().ok_or_else(|| err("expected sheet requests"))?;
		if !(1..=8).contains(&columns) || !(1..=8).contains(&rows) || !(1..=8).contains(&cells.len()) || cells.len() > columns * rows {
			return Err(err("invalid shot grid"));
		}
		let (first, list, mut last) = tile(handle, &cells[0])?;
		let (tw, th) = tile_size(first.width as usize, first.height as usize, MAX_SIDE, columns, rows);
		let bytes = crate::preview::render(|renderer| {
			let sheet = Sheet::new(renderer, [tw as u32, th as u32], columns as u32, rows as u32);
			let mut place = |i, list: &DrawList| {
				let picture = renderer.color_texture(list, first).map_err(|e| err(e.0))?;
				sheet.place(&renderer.gpu, i, &picture);
				// The same queue consumes this tile before drawing the next one.
				cc_gpu::kept::give_back(&picture);
				Ok::<_, JsValue>(())
			};
			place(0, &list)?;
			for (i, request) in cells.iter().enumerate().skip(1) {
				let (target, list, record) = tile(handle, request)?;
				if target != first {
					return Err(err("shot sizes do not match"));
				}
				place(i as u32, &list)?;
				last = record;
			}
			Ok(sheet.texture)
		}).await?;
		let width = tw * columns;
		// A lost device may return an empty tile. Opaque padding in unused cells
		// must not mask it when the page decides whether to retry the preview.
		for i in 0..cells.len() {
			let start = ((rows - 1 - i / columns) * th * width + i % columns * tw) * 4;
			if !(0..th).any(|y| {
				let row = start + y * width * 4;
				bytes[row..row + tw * 4].chunks_exact(4).any(|px| px[3] != 0)
			}) {
				return Err(err("empty shot in the preview sheet"));
			}
		}
		LAST.with(|l| *l.borrow_mut() = last);
		Ok(crate::web::sized(bytes, width, th * rows))
	}

	/// The last sheet tile's record (JSON text): capture.rs's record signed `SIGN`, with `ghosts` (slots drawn).
	#[wasm_bindgen]
	pub fn visual_last() -> String {
		LAST.with(|l| l.borrow().to_json())
	}
}
