//! The page's final picture, video and stills drawn by the kernel's renderer (PORT-BIND.md). Owner: lane bind-export.
//!
//! The JS original: `src/offscreen-export.js` (the frame range, frames in order to the page's encoder) and
//! `src/stage-capture.jsx` (CaptureRig: the shot camera's clone at the output aspect, the gizmo layer off, the capture
//! fog, the finish look or the canvas's tone). The frame's list is the picture chain's (`picture.rs`, the same list
//! the kernel's video draws), with the flat lettering of text cards laid on (`cc_gpu::graph::lettering`), drawn by the
//! pass graph on the page's WebGPU device and read back with the browser's asynchronous map (as `web.rs` paints the
//! viewport). WebCodecs and the MP4 muxer stay the page's sink (`src/kernel/bind/export.js` hands the frames to
//! `exportOffscreenVideo`): an encoder cannot run in the module.
//!
//! The sculpt and made card pictures (`sculpt-thumb.js`, `made-thumb.js`) are `thumb_list` / `sculpt_thumb_list`:
//! drawn natively and measured against the page's (`thumbs_check`); the page has no entry point for them yet.
use crate::list::Report;
use crate::picture::{export_camera, picture_draw_cam, view_doc, Picture, Refused, View};
use cc_doc::json::Value;
use cc_gpu::frame::{DrawList, PickId};
use cc_view::scene::EditorShow;
use cc_view::types::{CamState, Setup, ViewCams};

/// The word an exported frame's record carries (`export_last`, the page's QA hook `__cozyclayKernelExport`): only
/// this file writes it.
pub const SIGN: &str = "kernel-export-cc-gpu";

/// The view a page export names: `shot` (the shot with `shot_id`, else the one that owns the frame), `timeline`.
pub fn view_named(view: &str, shot_id: Option<&str>) -> Result<View, Refused> {
	match view {
		"shot" => Ok(View::Shot(shot_id.filter(|s| !s.is_empty()).map(String::from))),
		"timeline" => Ok(View::Timeline),
		other => Err(Refused::Invalid(format!("an export draws a shot or the timeline, not \"{other}\""))),
	}
}

/// Whether the document's active scene holds a text record drawn as flat lettering (a card).
fn has_flat_text(scene: &Value) -> bool {
	scene.get("objects").and_then(Value::as_arr).is_some_and(|objects| objects.iter().any(|o| o.get("renderer").and_then(Value::as_str) == Some("text") && !cc_gpu::text::text_is_solid(&cc_gpu::text::stored_text(o))))
}

/// The scene object each item of the picture's draw through `cam` belongs to, by pick id (cc-view numbers an item's
/// pick from 1 in draw order; the binding keeps it on every item it makes from one). The same draw `picture_draw_cam`
/// makes.
pub fn draw_owners_cam(doc: &Value, picture: &Picture, cam: CamState) -> Result<Vec<Value>, Refused> {
	let vdoc = view_doc(doc);
	let scene = vdoc.get("scene").filter(|s| !s.is_null()).ok_or_else(|| Refused::Invalid("the document has no scene".into()))?;
	let (w, h) = (picture.width as f64, picture.height as f64);
	let setup = Setup { window: [w, h], dpr: 1.0, canvas: [0.0, 0.0, w, h], buffer: [w, h], main_pane: [0.0, 0.0, w, h], inset_pane: [0.0; 4], look_through_shot: true, frame_count: scene.path(&["shotDocument", "frameCount"]).and_then(Value::as_f64).unwrap_or(360.0) as u32 };
	let cams = ViewCams { editor: cam.clone(), shot: cam, look_through_shot: true };
	let draw = cc_view::scene::draw_at(&vdoc, picture.frame, &cams, &setup, &EditorShow::default());
	Ok(draw.info.into_iter().map(|i| i.owner).collect())
}

/// One exported frame's draw list: the picture chain's list of `doc` (a project document) for `picture`, with the
/// lettering of its text cards; and what the binding did, with the count of cards lettered.
pub fn export_list(doc: &Value, picture: &Picture) -> Result<(DrawList, Report, usize), Refused> {
	let vdoc = view_doc(doc);
	let scene = vdoc.get("scene").filter(|s| !s.is_null()).ok_or_else(|| Refused::Invalid("the document has no scene".into()))?;
	let cam = export_camera(scene, &picture.view, picture.frame, picture.width, picture.height)?;
	export_list_cam(doc, picture, cam)
}

/// The page's overlay settings an export, a capture or a picture of the page draws with (`export_overlays`): the
/// physics overlay's parts (physics-overlay-settings.js) and the active character (cast.js `activeChar`). None: the
/// kernel arm and a page that never said, which draw none.
#[derive(Debug, Clone, Default)]
pub struct PageOverlays {
	pub physics: cc_view::page::physics_overlay::OverlaySettings,
	pub active: Option<String>,
}

thread_local! {
	static PAGE_OVERLAYS: std::cell::RefCell<Option<PageOverlays>> = const { std::cell::RefCell::new(None) };
}

/// Sets (or clears) the page's overlay settings on this thread.
pub fn set_page_overlays(o: Option<PageOverlays>) {
	PAGE_OVERLAYS.with(|p| *p.borrow_mut() = o);
}

/// `{ physics: { com, support, arc, trail }, active }` as the page sends it.
pub fn page_overlays_of(v: &Value) -> PageOverlays {
	let p = v.get("physics");
	let b = |k: &str| p.and_then(|p| p.get(k)).and_then(Value::as_bool).unwrap_or(false);
	PageOverlays { physics: cc_view::page::physics_overlay::OverlaySettings { com: b("com"), support: b("support"), arc: b("arc"), trail: b("trail") }, active: v.get("active").and_then(Value::as_str).map(str::to_string) }
}

/// physics-overlay.jsx: the overlay is on SHOT_LAYER, so the export's capture camera (which drops only the gizmo
/// layer) draws it, posed for the recorded frame (App.jsx applyExportFrame `syncPhysicsOverlays(frame)`); the plan is
/// the plan diagram (tool_picture/plan_diagram.rs) and never comes here. Its items are added to `list` after the
/// scene's; answers how many.
fn physics_overlay(list: &mut DrawList, vdoc: &Value, picture: &Picture) -> usize {
	let Some(page) = PAGE_OVERLAYS.with(|p| p.borrow().clone()) else { return 0 };
	let active = cc_view::page::overlays::active_in(vdoc, page.active.as_deref());
	let Some((_, fragment, _)) = cc_view::page::overlays::physics_at(vdoc, active.as_deref(), picture.frame as f64, page.physics) else { return 0 };
	let n = fragment.items.len();
	cc_view::furniture::merge(list, vec![(cc_view::furniture::Kind::PhysicsOverlay, cc_view::furniture::Furniture { fragment, overlays: Vec::new() })]);
	// merge puts furniture on the viewport's layer; this overlay is the picture's own (SHOT_LAYER)
	let at = list.items.len() - n;
	for it in &mut list.items[at..] {
		it.layer = cc_gpu::frame::Layer::Both;
	}
	n
}

/// `export_list` through a camera the caller gives (`picture_draw_cam`).
pub fn export_list_cam(doc: &Value, picture: &Picture, cam: CamState) -> Result<(DrawList, Report, usize), Refused> {
	let (mut list, mut report) = picture_draw_cam(doc, picture, cam.clone())?;
	let vdoc = view_doc(doc);
	report.physics_overlay = physics_overlay(&mut list, &vdoc, picture);
	let scene = vdoc.get("scene").cloned().unwrap_or(Value::Null);
	let mut lettered = 0;
	if has_flat_text(&scene) {
		let owners = draw_owners_cam(doc, picture, cam)?;
		let objects = scene.get("objects").and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
		let owner = |pick: PickId| -> Option<String> { owners.get((pick.0 as usize).checked_sub(1)?)?.get("sceneObjectId").and_then(Value::as_str).map(String::from) };
		lettered = cc_gpu::graph::lettering::letter_cards(&mut list, &objects, &owner);
	}
	Ok((list, report, lettered))
}

/// The side of a sculpt or made card's picture (sculpt-thumb.js `SCULPT_THUMB_SIZE`, made-thumb.js `SIZE`).
pub const THUMB_SIZE: u32 = 256;

/// Where a card picture's camera stands (sculpt-thumb.js `sculptThumbCamera`): the box's centre seen from the front
/// three-quarter (yaw 35, elevation 15 degrees, field of view 30), its bounding sphere fitted with a margin of 1.08.
/// `None` (nothing drawn) is the JS's empty box: a point at the origin.
pub struct ThumbCamera {
	pub position: [f64; 3],
	pub target: [f64; 3],
	pub fov: f64,
	pub near: f64,
	pub far: f64,
}

pub fn thumb_camera(bounds: Option<([f64; 3], [f64; 3])>) -> ThumbCamera {
	let (yaw, elevation, fov) = (35f64, 15f64, 30f64);
	let (min, max) = bounds.unwrap_or(([0.0; 3], [0.0; 3]));
	let target = [0, 1, 2].map(|a| (min[a] + max[a]) / 2.0);
	let radius = ((max[0] - min[0]).hypot(max[1] - min[1]).hypot(max[2] - min[2]) / 2.0).max(0.05);
	let distance = (radius / (fov.to_radians() / 2.0).sin()) * 1.08;
	let (y, e) = (yaw.to_radians(), elevation.to_radians());
	let position = [target[0] + distance * y.sin() * e.cos(), target[1] + distance * e.sin(), target[2] + distance * y.cos() * e.cos()];
	ThumbCamera { position, target, fov, near: (distance - radius * 2.0).max(0.01), far: distance + radius * 2.0 }
}

/// three.js `camera.lookAt(target)` from `position` (up +y) as the camera's world matrix, column-major.
fn look_at(position: [f64; 3], target: [f64; 3]) -> [f32; 16] {
	let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
	let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
	let norm = |a: [f64; 3]| {
		let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
		if l > 0.0 { [a[0] / l, a[1] / l, a[2] / l] } else { a }
	};
	let up = [0.0, 1.0, 0.0];
	let mut z = sub(position, target);
	if z == [0.0; 3] {
		z[2] = 1.0;
	}
	z = norm(z);
	let mut x = cross(up, z);
	if x == [0.0; 3] {
		// up and z parallel: three nudges z
		z[2] += if up[2].abs() == 1.0 { 0.0001 } else { 0.0 };
		z[0] += if up[2].abs() == 1.0 { 0.0 } else { 0.0001 };
		z = norm(z);
		x = cross(up, z);
	}
	x = norm(x);
	let y = cross(z, x);
	let m = [x[0], x[1], x[2], 0.0, y[0], y[1], y[2], 0.0, z[0], z[1], z[2], 0.0, position[0], position[1], position[2], 1.0];
	m.map(|v| v as f32)
}

/// The box of the drawn items (`visible`, on the camera's scene layer): every vertex through its world matrix when
/// `precise` (three's `Box3.expandByObject(node, true)`, made-thumb.js), else the corners of each geometry's own box
/// (`Box3.setFromObject(group)`, sculpt-thumb.js); an instanced item by each instance's matrix.
fn drawn_box(list: &DrawList, precise: bool) -> Option<([f64; 3], [f64; 3])> {
	let mut min = [f64::INFINITY; 3];
	let mut max = [f64::NEG_INFINITY; 3];
	let mut grow = |p: [f64; 3]| {
		for a in 0..3 {
			min[a] = min[a].min(p[a]);
			max[a] = max[a].max(p[a]);
		}
	};
	let apply = |m: &[f32; 16], p: [f32; 3]| -> [f64; 3] {
		let (x, y, z) = (p[0] as f64, p[1] as f64, p[2] as f64);
		let w = m.map(|v| v as f64);
		[w[0] * x + w[4] * y + w[8] * z + w[12], w[1] * x + w[5] * y + w[9] * z + w[13], w[2] * x + w[6] * y + w[10] * z + w[14]]
	};
	let mul = |a: &[f32; 16], b: &[f32; 16]| -> [f32; 16] { std::array::from_fn(|i| (0..4).map(|k| a[(k * 4) + (i % 4)] * b[(i / 4) * 4 + k]).sum()) };
	for (index, item) in list.items.iter().enumerate() {
		if !item.visible {
			continue;
		}
		let Some(mesh) = list.meshes.get(item.mesh.0 as usize) else { continue };
		if mesh.positions.is_empty() {
			continue;
		}
		let instanced: Vec<[f32; 16]> = list.ext.instances.iter().filter(|i| i.item == index && !i.matrices.is_empty()).flat_map(|i| i.matrices.iter().map(|m| mul(&item.transform, m))).collect();
		if precise && instanced.is_empty() {
			for p in &mesh.positions {
				grow(apply(&item.transform, *p));
			}
			continue;
		}
		let mut lo = [f32::INFINITY; 3];
		let mut hi = [f32::NEG_INFINITY; 3];
		for p in &mesh.positions {
			for a in 0..3 {
				lo[a] = lo[a].min(p[a]);
				hi[a] = hi[a].max(p[a]);
			}
		}
		let worlds = if instanced.is_empty() { vec![item.transform] } else { instanced };
		for w in &worlds {
			for c in 0..8 {
				grow(apply(w, [if c & 1 == 0 { lo[0] } else { hi[0] }, if c & 2 == 0 { lo[1] } else { hi[1] }, if c & 4 == 0 { lo[2] } else { hi[2] }]));
			}
		}
	}
	(min[0] <= max[0]).then_some((min, max))
}

/// The draw list of a card picture (made-thumb.js `renderNow`; sculpt-thumb.js draws a recipe as one record of it):
/// `records` (scene objects) drawn by the scene's own object components at frame 0, nothing of the stage (no floor,
/// room, stage lights, environment or fog) and no editor furniture (only the scene layer a fresh camera sees); the
/// card's two lights (hemisphere 0xfff6ea over 0x5a5048 at 1.6, a white key at 2.2 from (2, 4, 3)) beside the
/// records' own lights, without shadows; the camera of `thumb_camera` fitted to the drawn box (`precise`: see
/// `drawn_box`); no tone curve, sRGB out, cleared transparent, 4 samples (the canvas's antialias).
pub fn thumb_list(records: &[Value], precise: bool) -> DrawList {
	card_list_of(records, precise, false)
}

/// [`thumb_list`]; `sculpt_minted`: the sculpt parts draw the materials lookMaterial minted (sculpt-thumb.js draws
/// buildSculptGroup's own group; made-thumb.js draws the records' components, whose sculpts draw copies).
fn card_list_of(records: &[Value], precise: bool, sculpt_minted: bool) -> DrawList {
	let scene = Value::obj(vec![("id", Value::str("thumb")), ("objects", Value::Arr(records.to_vec()))]);
	let vdoc = Value::obj(vec![("activeSceneId", Value::str("thumb")), ("scene", scene.clone())]);
	let size = THUMB_SIZE as f64;
	let setup = Setup { window: [size, size], dpr: 1.0, canvas: [0.0, 0.0, size, size], buffer: [size, size], main_pane: [0.0, 0.0, size, size], inset_pane: [0.0; 4], look_through_shot: true, frame_count: 360 };
	let seed = cc_view::camera::shot_camera::seed_shot_camera(&scene);
	let cams = ViewCams { editor: seed.clone(), shot: seed, look_through_shot: true };
	let draw = cc_view::scene::draw_at(&vdoc, 0, &cams, &setup, &EditorShow::default());
	let (mut list, _) = crate::list::gpu_list_with(&draw, &scene, sculpt_minted);
	// the records' items on layer 0 (a fresh camera's): the stage's and the furniture's are not drawn
	for item in list.items.iter_mut() {
		let info = (item.pick.0 as usize).checked_sub(1).and_then(|i| draw.info.get(i));
		let keep = info.is_some_and(|i| i.layers & 1 != 0 && i.owner.get("sceneObjectId").and_then(Value::as_str).is_some());
		item.visible &= keep;
		item.layer = cc_gpu::frame::Layer::Both;
	}
	list.layer = cc_gpu::frame::Layer::PictureOnly;
	let lin = |hex: u32| [16, 8, 0].map(|s| cc_gpu::lights::srgb_to_linear(((hex >> s) & 0xff) as f64 / 255.0) as f32);
	let mut lights = vec![
		cc_gpu::frame::Light::Hemisphere { sky: lin(0xfff6ea), ground: lin(0x5a5048), intensity: 1.6, up: [0.0, 1.0, 0.0] },
		cc_gpu::frame::Light::Directional { color: [1.0; 3], intensity: 2.2, position: [2.0, 4.0, 3.0], target: [0.0; 3], shadow: None },
	];
	for (light, owner) in list.lights.iter().zip(&draw.light_owners) {
		if owner.get("sceneObjectId").and_then(Value::as_str).is_some() {
			let mut l = light.clone();
			if let cc_gpu::frame::Light::Directional { shadow, .. } | cc_gpu::frame::Light::Point { shadow, .. } | cc_gpu::frame::Light::Spot { shadow, .. } = &mut l {
				*shadow = None;
			}
			lights.push(l);
		}
	}
	list.lights = lights;
	list.ext.light_shadows.clear();
	list.ext.clear = None;
	list.ext.background_intensity = None;
	list.ext.background_blurriness = None;
	list.ext.environment_source = None;
	list.overlays.clear();
	let fit = thumb_camera(drawn_box(&list, precise));
	list.camera = cc_gpu::frame::Camera { world: look_at(fit.position, fit.target), projection: cc_gpu::frame::Projection::Perspective { fov_y_deg: fit.fov as f32, aspect: 1.0, near: fit.near as f32, far: fit.far as f32, zoom: 1.0 }, lens: None, frame_aspect: None };
	let look = &mut list.look;
	look.tone_mapping = cc_gpu::frame::ToneMapping::None;
	look.exposure = 1.0;
	look.srgb_output = true;
	look.shadows = cc_gpu::frame::ShadowKind::Off;
	look.background = cc_gpu::frame::Background::None;
	look.environment = None;
	look.fog = None;
	look.samples = 4;
	look.pixel_ratio = 1.0;
	look.passes.clear();
	list
}

/// The sculpt card's picture of `recipe` (sculpt-thumb.js): the recipe as one record at the origin in its own clay
/// (the grey box colour tints nothing, shared-sculpt.js `tintSculpt`), boxed by its parts' own boxes.
pub fn sculpt_thumb_list(recipe: &Value) -> DrawList {
	let record = Value::obj(vec![
		("id", Value::str("sculpt-thumb")),
		("name", Value::str("sculpt")),
		("renderer", Value::str("sculpt")),
		("recipe", recipe.clone()),
		("color", Value::str("#c2c6c8")),
		("x", Value::Num(0.0)),
		("y", Value::Num(0.0)),
		("z", Value::Num(0.0)),
		("rot", Value::Num(0.0)),
		("rotX", Value::Num(0.0)),
		("rotZ", Value::Num(0.0)),
		("scaleX", Value::Num(1.0)),
		("scaleY", Value::Num(1.0)),
		("scaleZ", Value::Num(1.0)),
	]);
	card_list_of(&[record], false, true)
}

/// `normalizeFrameRange` of the export (cc-gpu capture.rs, the JS words when refused) as `{ startFrame, endFrame,
/// frameCount }`.
pub fn frame_range(start: f64, end: f64) -> Result<Value, String> {
	let (s, e, n) = cc_gpu::capture::normalize_frame_range(start, end)?;
	Ok(Value::obj(vec![("startFrame", Value::Num(s as f64)), ("endFrame", Value::Num(e as f64)), ("frameCount", Value::Num(n as f64))]))
}

/// The page's entry points (wasm-bindgen, built into the viewport module beside `web.rs`).
#[cfg(target_arch = "wasm32")]
pub mod page {
	use super::*;
	use cc_doc::json;
	use cc_gpu::device::GpuRenderer;
	use cc_gpu::frame::Target;
	use cc_gpu::Gpu;
	use std::cell::RefCell;
	use std::future::Future;
	use std::pin::Pin;
	use std::rc::Rc;
	use std::task::{Context, Poll, Waker};
	use wasm_bindgen::prelude::*;

	thread_local! {
		/// The export's own WebGPU device (the viewport's is `web.rs`'s): opened once, kept for the page's life.
		pub(crate) static RENDERER: RefCell<Option<GpuRenderer>> = const { RefCell::new(None) };
		/// Documents opened for export, by handle (a slot emptied when closed).
		pub(crate) static DOCS: RefCell<Vec<Option<Value>>> = const { RefCell::new(Vec::new()) };
		static LAST: RefCell<Value> = const { RefCell::new(Value::Null) };
		static DEVICE: RefCell<Value> = const { RefCell::new(Value::Null) };
	}

	fn err(e: impl Into<String>) -> JsValue {
		JsValue::from_str(&e.into())
	}

	/// Opens the export's WebGPU device (once); answers what it is (JSON text).
	#[wasm_bindgen]
	pub async fn export_start() -> Result<String, JsValue> {
		if RENDERER.with(|r| r.borrow().is_some()) {
			return Ok(DEVICE.with(|d| d.borrow().to_json()));
		}
		crate::list::bind();
		let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::BROWSER_WEBGPU, ..wgpu::InstanceDescriptor::new_without_display_handle_from_env() });
		let adapter = instance
			.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, force_fallback_adapter: false, compatible_surface: None, apply_limit_buckets: false })
			.await
			.map_err(|e| err(format!("no WebGPU adapter: {e}")))?;
		let (device, queue) = adapter.request_device(&wgpu::DeviceDescriptor::default()).await.map_err(|e| err(format!("no WebGPU device: {e}")))?;
		let gpu = Gpu { adapter, device, queue };
		let info = gpu.info();
		let answer = Value::obj(vec![("sign", Value::str(SIGN)), ("backend", Value::str(info.backend)), ("name", Value::str(info.name)), ("driver", Value::str(info.driver))]);
		DEVICE.with(|d| *d.borrow_mut() = answer.clone());
		RENDERER.with(|r| *r.borrow_mut() = Some(GpuRenderer::new(gpu)));
		Ok(answer.to_json())
	}

	/// Lets go of the export's WebGPU device (destroyed, with every texture and buffer still on it); the next
	/// `export_start` opens a new one. The documents opened for export stay open. The page calls it when the device
	/// draws nothing any more (a device the browser lost, as after running out of GPU memory).
	#[wasm_bindgen]
	pub fn export_reset() {
		if let Some(renderer) = RENDERER.with(|r| r.borrow_mut().take()) {
			// what the device kept between frames goes with it (cc_gpu::kept)
			cc_gpu::kept::forget(&renderer.gpu.device);
			renderer.gpu.device.destroy();
		}
		DEVICE.with(|d| *d.borrow_mut() = Value::Null);
	}

	/// Holds a project document (JSON text, as the project file writes it) for export; answers its handle.
	#[wasm_bindgen]
	pub fn export_open(document: &str) -> Result<u32, JsValue> {
		// Agent previews open a document without starting a dedicated export device.
		crate::list::bind();
		let doc = json::parse(document).map_err(|e| err(format!("the document is not JSON: {e:?}")))?;
		Ok(DOCS.with(|d| {
			let mut d = d.borrow_mut();
			match d.iter().position(Option::is_none) {
				Some(i) => {
					d[i] = Some(doc);
					i as u32
				}
				None => {
					d.push(Some(doc));
					(d.len() - 1) as u32
				}
			}
		}))
	}

	/// Lets go of a document opened for export.
	#[wasm_bindgen]
	pub fn export_close(handle: u32) {
		DOCS.with(|d| {
			if let Some(slot) = d.borrow_mut().get_mut(handle as usize) {
				*slot = None;
			}
		});
	}

	/// The page's overlay settings its exports, captures and pictures draw with (JSON text `{ physics: { com,
	/// support, arc, trail }, active }`, src/kernel/bind/export.js sends them before it draws), or none (null).
	#[wasm_bindgen]
	pub fn export_overlays(settings: &str) -> Result<(), JsValue> {
		let v = json::parse(settings).map_err(|e| err(format!("the overlay settings are not JSON: {e:?}")))?;
		super::set_page_overlays((!v.is_null()).then(|| super::page_overlays_of(&v)));
		Ok(())
	}

	/// The export's frame range (`normalizeFrameRange`), JSON text, or the JS words of its refusal.
	#[wasm_bindgen]
	pub fn export_range(start: f64, end: f64) -> Result<String, JsValue> {
		super::frame_range(start, end).map(|v| v.to_json()).map_err(err)
	}

	/// A buffer's map, awaited (the browser resolves it; nothing here polls the device).
	pub(crate) struct Mapped {
		pub(crate) state: Rc<RefCell<(Option<Result<(), wgpu::BufferAsyncError>>, Option<Waker>)>>,
	}

	impl Future for Mapped {
		type Output = Result<(), wgpu::BufferAsyncError>;
		fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
			let mut s = self.state.borrow_mut();
			match s.0.take() {
				Some(r) => Poll::Ready(r),
				None => {
					s.1 = Some(cx.waker().clone());
					Poll::Pending
				}
			}
		}
	}

	/// One frame of the document `handle` drawn by the pass graph on the export's device: RGBA rows, bottom first
	/// when `gl_rows` (what `exportOffscreenVideo`'s capture answers, as WebGL read it back), else top first.
	/// `view`: `shot` (with `shot_id`, or the shot that owns the frame) or `timeline`; `toon`: the Studio's view
	/// setting "Toon look". The record of the frame is `export_last()`.
	#[wasm_bindgen]
	#[allow(clippy::too_many_arguments)]
	pub async fn export_frame(handle: u32, frame: u32, view: String, shot_id: Option<String>, width: u32, height: u32, toon: bool, gl_rows: bool) -> Result<Vec<u8>, JsValue> {
		let view = super::view_named(&view, shot_id.as_deref()).map_err(|e| err(e.message()))?;
		let picture = Picture { frame, view, width, height, toon };
		let (list, report, lettered) = DOCS
			.with(|d| -> Result<_, String> {
				let d = d.borrow();
				let doc = d.get(handle as usize).and_then(Option::as_ref).ok_or_else(|| format!("no document open for export under {handle}"))?;
				super::export_list(doc, &picture).map_err(|e| e.message().to_string())
			})
			.map_err(err)?;
		let target = Target { width, height };
		let (texture, device, queue, skipped) = RENDERER
			.with(|r| -> Result<_, String> {
				let mut r = r.borrow_mut();
				let renderer = r.as_mut().ok_or("the export's WebGPU device is not started (export_start)")?;
				let tex = renderer.color_texture(&list, target).map_err(|e| e.0)?;
				Ok((tex, renderer.gpu.device.clone(), renderer.gpu.queue.clone(), renderer.skipped.clone()))
			})
			.map_err(err)?;
		let row = width * 4;
		let padded = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
		let buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("export read-back"), size: (padded * height) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
		let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
		enc.copy_texture_to_buffer(
			texture.as_image_copy(),
			wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(height) } },
			wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
		);
		queue.submit([enc.finish()]);
		let state: Rc<RefCell<(Option<Result<(), wgpu::BufferAsyncError>>, Option<Waker>)>> = Rc::new(RefCell::new((None, None)));
		let tell = state.clone();
		buf.slice(..).map_async(wgpu::MapMode::Read, move |r| {
			let mut s = tell.borrow_mut();
			s.0 = Some(r);
			if let Some(w) = s.1.take() {
				w.wake();
			}
		});
		Mapped { state }.await.map_err(|e| err(format!("the export's read-back failed: {e}")))?;
		let mut rgba = Vec::with_capacity((row * height) as usize);
		{
			let data = buf.slice(..).get_mapped_range().map_err(|e| err(format!("{e:?}")))?;
			for y in 0..height {
				let s = (y * padded) as usize;
				rgba.extend_from_slice(&data[s..s + row as usize]);
			}
		}
		buf.unmap();
		// the browser frees a GPU object when it is destroyed or collected, not when wgpu drops it (its WebGPU backend
		// does nothing on drop): a video's frames would each hold their memory until the page's collector runs
		buf.destroy();
		texture.destroy();
		// the texture's rows are GL's (bottom first); an exported picture carries no overlay (the gizmo layer is off)
		if !gl_rows {
			cc_gpu::measure::flip_rows(&mut rgba, width, height);
		}
		LAST.with(|l| {
			*l.borrow_mut() = Value::obj(vec![
				("sign", Value::str(SIGN)),
				("frame", Value::Num(frame as f64)),
				("width", Value::Num(width as f64)),
				("height", Value::Num(height as f64)),
				("lettered", Value::Num(lettered as f64)),
				("report", report.to_value()),
				("skipped", Value::Obj(skipped.iter().map(|(k, n)| (k.clone(), Value::Num(*n as f64))).collect())),
			])
		});
		Ok(rgba)
	}

	/// The last exported frame's record (JSON text): sign, frame, size, cards lettered, the binding's report,
	/// programs drawn around.
	#[wasm_bindgen]
	pub fn export_last() -> String {
		LAST.with(|l| l.borrow().to_json())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_range_is_the_js_range() {
		assert_eq!(frame_range(2.4, 5.6).unwrap().to_json(), r#"{"startFrame":2,"endFrame":6,"frameCount":5}"#);
		assert_eq!(frame_range(3.0, 1.0).unwrap_err(), "Offscreen export needs an inclusive non-negative range, got 3..1");
	}

	#[test]
	fn a_thumb_camera_is_the_js_fit() {
		// sculptThumbCamera({ min: [-1, 0, -1], max: [1, 2, 1] }) in the page
		let c = thumb_camera(Some(([-1.0, 0.0, -1.0], [1.0, 2.0, 1.0])));
		let radius = 3f64.sqrt();
		let distance = radius / 15f64.to_radians().sin() * 1.08;
		assert!((c.position[1] - (1.0 + distance * 15f64.to_radians().sin())).abs() < 1e-9);
		assert!((c.near - (distance - 2.0 * radius)).abs() < 1e-9 && (c.far - (distance + 2.0 * radius)).abs() < 1e-9);
		assert_eq!(thumb_camera(None).target, [0.0; 3]);
		// the camera looks down its -z at the target
		let w = look_at(c.position, c.target);
		let dir = [c.target[0] - c.position[0], c.target[1] - c.position[1], c.target[2] - c.position[2]];
		let l = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
		for a in 0..3 {
			assert!((-(w[8 + a] as f64) - dir[a] / l).abs() < 1e-6);
		}
	}

	/// The card pictures of a recorded corpus (tools/oracle/bind/export-thumbs.mjs `thumbs.json`), drawn on this
	/// machine's GPU as PNG beside the JS's: CC_THUMBS=<dir of thumbs.json> CC_THUMBS_OUT=<dir>, then
	/// tools/oracle/picture/compare.mjs <dir>/sculpt <out>/sculpt (and made).
	#[test]
	#[ignore]
	fn thumbs_check() {
		let (Some(dir), Some(out)) = (std::env::var_os("CC_THUMBS"), std::env::var_os("CC_THUMBS_OUT")) else { return };
		let (dir, out) = (std::path::PathBuf::from(dir), std::path::PathBuf::from(out));
		let corpus = cc_doc::json::parse(&std::fs::read_to_string(dir.join("thumbs.json")).unwrap()).unwrap();
		crate::list::bind();
		let mut renderer = cc_gpu::device::GpuRenderer::new(cc_gpu::Gpu::headless().unwrap());
		let target = cc_gpu::frame::Target { width: THUMB_SIZE, height: THUMB_SIZE };
		let mut ms = Vec::new();
		for kind in ["sculpt", "made"] {
			std::fs::create_dir_all(out.join(kind)).unwrap();
			for row in corpus.get(kind).and_then(Value::as_arr).unwrap_or(&[]) {
				let name = row.get("name").and_then(Value::as_str).unwrap();
				let t = std::time::Instant::now();
				let list = match kind {
					"sculpt" => sculpt_thumb_list(row.get("recipeJson").unwrap()),
					_ => thumb_list(row.get("records").and_then(Value::as_arr).unwrap(), true),
				};
				let px = cc_gpu::frame::Renderer::render(&mut renderer, &list, target, cc_gpu::frame::Output::Color).unwrap();
				ms.push(t.elapsed().as_secs_f64() * 1000.0);
				std::fs::write(out.join(kind).join(format!("{name}.png")), cc_gpu::png::encode_rgba(px.width, px.height, &px.rgba)).unwrap();
			}
		}
		ms.sort_by(f64::total_cmp);
		eprintln!("thumbs {} drawn, median {:.1} ms", ms.len(), ms.get(ms.len() / 2).copied().unwrap_or(0.0));
	}

	#[test]
	fn a_view_is_named() {
		assert_eq!(view_named("shot", Some("s1")).unwrap(), View::Shot(Some("s1".into())));
		assert_eq!(view_named("shot", None).unwrap(), View::Shot(None));
		assert_eq!(view_named("timeline", None).unwrap(), View::Timeline);
		assert!(view_named("plan", None).is_err());
	}
}
