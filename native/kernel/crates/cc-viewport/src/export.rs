//! The page's final picture, video and stills drawn by the kernel's renderer (PORT-BIND.md). Owner: lane bind-export.
//!
//! The JS original: `src/offscreen-export.js` (the frame range, frames in order to the page's encoder) and
//! `src/stage-capture.jsx` (CaptureRig: the shot camera's clone at the output aspect, the gizmo layer off, the capture
//! fog, the finish look or the canvas's tone). The frame's list is the picture chain's (`picture.rs`, the same list
//! the kernel's video draws), with the flat lettering of text cards laid on (`cc_gpu::graph::lettering`), drawn by the
//! pass graph on the page's WebGPU device and read back with the browser's asynchronous map (as `web.rs` paints the
//! viewport). WebCodecs and the MP4 muxer stay the page's sink (`src/kernel/bind/export.js` hands the frames to
//! `exportOffscreenVideo`): an encoder cannot run in the module.
use crate::list::Report;
use crate::picture::{export_camera, picture_draw, view_doc, Picture, Refused, View};
use cc_doc::json::Value;
use cc_gpu::frame::{DrawList, PickId};
use cc_view::scene::EditorShow;
use cc_view::types::{Setup, ViewCams};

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

/// The scene object each item of the picture's draw belongs to, by pick id (cc-view numbers an item's pick from 1 in
/// draw order; the binding keeps it on every item it makes from one). The same draw `picture_draw` makes.
fn draw_owners(doc: &Value, picture: &Picture) -> Result<Vec<Value>, Refused> {
	let vdoc = view_doc(doc);
	let scene = vdoc.get("scene").filter(|s| !s.is_null()).ok_or_else(|| Refused::Invalid("the document has no scene".into()))?;
	let cam = export_camera(scene, &picture.view, picture.frame, picture.width, picture.height)?;
	let (w, h) = (picture.width as f64, picture.height as f64);
	let setup = Setup { window: [w, h], dpr: 1.0, canvas: [0.0, 0.0, w, h], buffer: [w, h], main_pane: [0.0, 0.0, w, h], inset_pane: [0.0; 4], look_through_shot: true, frame_count: scene.path(&["shotDocument", "frameCount"]).and_then(Value::as_f64).unwrap_or(360.0) as u32 };
	let cams = ViewCams { editor: cam.clone(), shot: cam, look_through_shot: true };
	let draw = cc_view::scene::draw_at(&vdoc, picture.frame, &cams, &setup, &EditorShow::default());
	Ok(draw.info.into_iter().map(|i| i.owner).collect())
}

/// One exported frame's draw list: the picture chain's list of `doc` (a project document) for `picture`, with the
/// lettering of its text cards; and what the binding did, with the count of cards lettered.
pub fn export_list(doc: &Value, picture: &Picture) -> Result<(DrawList, Report, usize), Refused> {
	let (mut list, report) = picture_draw(doc, picture)?;
	let vdoc = view_doc(doc);
	let scene = vdoc.get("scene").cloned().unwrap_or(Value::Null);
	let mut lettered = 0;
	if has_flat_text(&scene) {
		let owners = draw_owners(doc, picture)?;
		let objects = scene.get("objects").and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
		let owner = |pick: PickId| -> Option<String> { owners.get((pick.0 as usize).checked_sub(1)?)?.get("sceneObjectId").and_then(Value::as_str).map(String::from) };
		lettered = cc_gpu::graph::lettering::letter_cards(&mut list, &objects, &owner);
	}
	Ok((list, report, lettered))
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
		static RENDERER: RefCell<Option<GpuRenderer>> = const { RefCell::new(None) };
		/// Documents opened for export, by handle (a slot emptied when closed).
		static DOCS: RefCell<Vec<Option<Value>>> = const { RefCell::new(Vec::new()) };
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

	/// Holds a project document (JSON text, as the project file writes it) for export; answers its handle.
	#[wasm_bindgen]
	pub fn export_open(document: &str) -> Result<u32, JsValue> {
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

	/// The export's frame range (`normalizeFrameRange`), JSON text, or the JS words of its refusal.
	#[wasm_bindgen]
	pub fn export_range(start: f64, end: f64) -> Result<String, JsValue> {
		super::frame_range(start, end).map(|v| v.to_json()).map_err(err)
	}

	/// A buffer's map, awaited (the browser resolves it; nothing here polls the device).
	struct Mapped {
		state: Rc<RefCell<(Option<Result<(), wgpu::BufferAsyncError>>, Option<Waker>)>>,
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
	fn a_view_is_named() {
		assert_eq!(view_named("shot", Some("s1")).unwrap(), View::Shot(Some("s1".into())));
		assert_eq!(view_named("shot", None).unwrap(), View::Shot(None));
		assert_eq!(view_named("timeline", None).unwrap(), View::Timeline);
		assert!(view_named("plan", None).is_err());
	}
}
