//! The page's viewport module (wasm32, WebGPU): cc-view's `view.*` session methods, and the session drawn by cc-gpu
//! on the browser's WebGPU device. Built into `src/kernel/viewport/` (PORT-page.md); the page's glue is
//! `src/kernel/view-wasm.js` and `src/kernel/view-canvas.js`.
use crate::paint::{finish, Painted};
use cc_doc::json::{self, Value};
use cc_gpu::device::GpuRenderer;
use cc_gpu::frame::Target;
use cc_gpu::Gpu;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Poll, Waker};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
	#[wasm_bindgen(js_namespace = performance, js_name = now)]
	fn perf_now() -> f64;
}

thread_local! {
	// A retired device's callback must never mark its replacement as lost.
	static GPU_LOST: RefCell<Arc<AtomicBool>> = RefCell::new(Arc::new(AtomicBool::new(false)));
	static RENDERER: RefCell<Option<GpuRenderer>> = const { RefCell::new(None) };
	static LAST: RefCell<Value> = const { RefCell::new(Value::Null) };
	static PLAN_TEXTS: RefCell<Value> = const { RefCell::new(Value::Null) };
	/// the browser's WebGPU entry, kept for the canvases the stage draws into (`attach_canvas`)
	static INSTANCE: RefCell<Option<wgpu::Instance>> = const { RefCell::new(None) };
	/// the stage canvases by session, and what presenting keeps on the device (cc-gpu present.rs)
	static STAGES: RefCell<Vec<Stage>> = const { RefCell::new(Vec::new()) };
	static PRESENTER: RefCell<Option<cc_gpu::present::Presenter>> = const { RefCell::new(None) };
	/// the last frame's parts in ms (`paint_times`)
	static TIMES: RefCell<[f64; 5]> = const { RefCell::new([0.0; 5]) };
}

/// A session's stage canvas: its WebGPU context, the format it takes and the size it was configured at.
struct Stage {
	view: String,
	surface: wgpu::Surface<'static>,
	format: wgpu::TextureFormat,
	configured: Option<(u32, u32)>,
}

/// One request `{ id, method, params }` (JSON text) answered `{ id, ok, result }` or `{ id, ok: false, error }`, as the
/// scene kernel's envelope (CONTRACT.md 15): the `view.*` methods of cc-view's surface (route.rs).
#[wasm_bindgen]
pub fn call(request: &str) -> String {
	crate::route::call(request)
}

/// A skeleton's joint points for one pose without JSON (rig.rs `points`): the page's readers that pose a take once a
/// frame (src/kernel/rig-kernel.js).
#[wasm_bindgen]
pub fn rig_points(model: &str, quats: &[f64], hips: &[f64]) -> Vec<f64> {
	crate::rig::points(model, quats, hips)
}

/// The arrays' bytes of the last `shape.*` answer of `call` (shape.rs), handed over once.
#[wasm_bindgen]
pub fn shape_bytes() -> Vec<u8> {
	crate::shape::take_bytes()
}

/// Whether the browser took the viewport's WebGPU device away since `start_gpu` opened it.
#[wasm_bindgen]
pub fn gpu_lost() -> bool {
	GPU_LOST.with(|lost| lost.borrow().load(Ordering::Acquire))
}

/// A preview can submit to the stage's warm pipelines. Never keep this
/// borrow while waiting for a read-back or publish its skipped programs
/// as the stage's own paint report.
pub(crate) fn with_stage_renderer<T>(draw: impl FnOnce(&mut GpuRenderer) -> T) -> Option<T> {
	if gpu_lost() {
		return None;
	}
	RENDERER.with(|slot| {
		let mut slot = slot.try_borrow_mut().ok()?;
		let renderer = slot.as_mut()?;
		let skipped = std::mem::take(&mut renderer.skipped);
		let result = draw(renderer);
		renderer.skipped = skipped;
		Some(result)
	})
}

// A mapped-at-creation upload on a lost WebGPU device can throw inside wgpu.
// Refuse that draw before entering the renderer so recovery can still replace it.
fn check_device() -> Result<(), JsValue> {
	if gpu_lost() {
		return Err(JsValue::from_str("the viewport's WebGPU device was lost"));
	}
	Ok(())
}

/// Opens the browser's WebGPU device for the viewport's renderer; answers what the device is (JSON text).
#[wasm_bindgen]
pub async fn start_gpu() -> Result<String, JsValue> {
	let instance = INSTANCE.with(|i| i.borrow().clone()).unwrap_or_else(|| wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::BROWSER_WEBGPU, ..wgpu::InstanceDescriptor::new_without_display_handle_from_env() }));
	INSTANCE.with(|i| *i.borrow_mut() = Some(instance.clone()));
	let adapter = instance
		.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, force_fallback_adapter: false, compatible_surface: None, apply_limit_buckets: false })
		.await
		.map_err(|e| JsValue::from_str(&format!("no WebGPU adapter: {e}")))?;
	let (device, queue) = adapter.request_device(&wgpu::DeviceDescriptor::default()).await.map_err(|e| JsValue::from_str(&format!("no WebGPU device: {e}")))?;
	// Browsers can report "destroyed" even when the viewport itself never
	// called destroy(). Either reason invalidates the device and its resources.
	let lost = Arc::new(AtomicBool::new(false));
	GPU_LOST.with(|current| *current.borrow_mut() = lost.clone());
	device.set_device_lost_callback(move |_, _| lost.store(true, Ordering::Release));
	let gpu = Gpu { adapter, device, queue };
	let info = gpu.info();
	RENDERER.with(|r| *r.borrow_mut() = Some(GpuRenderer::new(gpu)));
	// a new device: every stage canvas is configured again on it, and presenting starts over
	PRESENTER.with(|p| *p.borrow_mut() = None);
	STAGES.with(|s| s.borrow_mut().iter_mut().for_each(|s| s.configured = None));
	Ok(Value::obj(vec![("backend", Value::str(info.backend)), ("name", Value::str(info.name)), ("driver", Value::str(info.driver))]).to_json())
}

/// Await a WebGPU callback without polling the device or blocking the browser.
async fn completion<T: Send + 'static>(start: impl FnOnce(Box<dyn FnOnce(T) + Send>)) -> T {
	let state = Arc::new(Mutex::new((None, None::<Waker>)));
	let tell = state.clone();
	start(Box::new(move |value| {
		let waker = {
			let mut s = tell.lock().unwrap();
			s.0 = Some(value);
			s.1.take()
		};
		if let Some(waker) = waker {
			waker.wake();
		}
	}));
	std::future::poll_fn(|cx| {
		let mut s = state.lock().unwrap();
		if let Some(value) = s.0.take() {
			return Poll::Ready(value);
		}
		s.1 = Some(cx.waker().clone());
		Poll::Pending
	}).await
}

/// Let the page coalesce input while its previous paint is still on the GPU.
#[wasm_bindgen]
pub async fn frame_done() {
	if gpu_lost() { return; }
	let queue = RENDERER.with(|r| r.borrow().as_ref().map(|r| r.gpu.queue.clone()));
	if let Some(queue) = queue {
		completion(|done| queue.on_submitted_work_done(move || done(()))).await;
	}
}

/// Takes `canvas` (an HTMLCanvasElement) as the stage of session `view`: its WebGPU context, which `present` draws
/// the session into. Answers the canvas format (JSON text `{ format }`). The WebGPU device must be started.
#[wasm_bindgen]
pub fn attach_canvas(view: String, canvas: JsValue) -> Result<String, JsValue> {
	check_device()?;
	let err = |e: String| JsValue::from_str(&e);
	let instance = INSTANCE.with(|i| i.borrow().clone()).ok_or_else(|| err("the viewport's WebGPU device is not started (start_gpu)".into()))?;
	let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas.unchecked_into())).map_err(|e| err(format!("the canvas gives no WebGPU context: {e}")))?;
	let format = RENDERER
		.with(|r| r.borrow().as_ref().map(|r| surface.get_capabilities(&r.gpu.adapter).formats.first().copied()))
		.ok_or_else(|| err("the viewport's WebGPU device is not started (start_gpu)".into()))?
		.ok_or_else(|| err("the canvas offers no format".into()))?;
	STAGES.with(|s| {
		let mut s = s.borrow_mut();
		s.retain(|st| st.view != view);
		s.push(Stage { view, surface, format, configured: None });
	});
	Ok(Value::obj(vec![("format", Value::str(format!("{format:?}")))]).to_json())
}

/// Lets go of session `view`'s stage canvas.
#[wasm_bindgen]
pub fn detach_canvas(view: String) {
	STAGES.with(|s| s.borrow_mut().retain(|st| st.view != view));
}

/// Draws the session `view` into its stage canvas (`attach_canvas`), `width` x `height` pixels (the canvas's drawing
/// buffer), with the main pane's picture's top left corner at (`x`, `y`): the same picture `paint` answers, put where
/// the page put it, without reading it back. Answers the paint's record (`last_paint`).
#[wasm_bindgen]
pub fn present(view: String, x: i32, y: i32, width: u32, height: u32) -> Result<String, JsValue> {
	check_device()?;
	let err = |e: String| JsValue::from_str(&e);
	let t0 = perf_now();
	let (list, report, frame) = crate::route::page_list(&view).map_err(err)?;
	let t1 = perf_now();
	let (width, height) = (width.max(1), height.max(1));
	RENDERER
		.with(|r| -> Result<(), String> {
			let mut r = r.borrow_mut();
			let renderer = r.as_mut().ok_or("the viewport's WebGPU device is not started (start_gpu)")?;
			let texture = renderer.color_texture(&list, frame.drawn).map_err(|e| e.0)?;
			let t2 = perf_now();
			let layer = cc_gpu::graph::overlays::layer(&list, frame.drawn.width, frame.drawn.height);
			let t3 = perf_now();
			STAGES.with(|s| -> Result<(), String> {
				let mut s = s.borrow_mut();
				let stage = s.iter_mut().find(|st| st.view == view).ok_or("the session has no stage canvas (attach_canvas)")?;
				if stage.configured != Some((width, height)) {
					let config = wgpu::SurfaceConfiguration {
						usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
						format: stage.format,
						color_space: Default::default(),
						width,
						height,
						present_mode: wgpu::PresentMode::Fifo,
						desired_maximum_frame_latency: 2,
						alpha_mode: wgpu::CompositeAlphaMode::PreMultiplied,
						view_formats: vec![],
					};
					stage.surface.configure(&renderer.gpu.device, &config);
					stage.configured = Some((width, height));
				}
				let current = match stage.surface.get_current_texture() {
					wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
					other => {
						stage.configured = None;
						return Err(format!("the stage canvas gave no texture ({})", match other {
							wgpu::CurrentSurfaceTexture::Timeout => "timeout",
							wgpu::CurrentSurfaceTexture::Occluded => "occluded",
							wgpu::CurrentSurfaceTexture::Outdated => "outdated",
							wgpu::CurrentSurfaceTexture::Lost => "lost",
							_ => "refused",
						}));
					}
				};
				let target = current.texture.create_view(&Default::default());
				let place = cc_gpu::present::Placement { window: [frame.x, frame.y, frame.shown.width, frame.shown.height], at: [x, y] };
				PRESENTER.with(|p| {
					let mut p = p.borrow_mut();
					let presenter = p.get_or_insert_with(|| cc_gpu::present::Presenter::new(&renderer.gpu));
					presenter.present(&renderer.gpu, &texture, (frame.drawn.width, frame.drawn.height), layer.as_ref(), place, &target, stage.format, (width, height))
				})
				.map_err(|e| e.0)?;
				renderer.gpu.queue.present(current);
				// the picture was drawn into the canvas: its texture serves the next frames again (kept.rs `give_back`)
				cc_gpu::kept::give_back(&texture);
				Ok(())
			})?;
			let t4 = perf_now();
			TIMES.with(|t| *t.borrow_mut() = [t1 - t0, t2 - t1, t3 - t2, t4 - t3, t4 - t0]);
			Ok(())
		})
		.map_err(err)?;
	let skipped = RENDERER.with(|r| r.borrow().as_ref().map(|r| r.skipped.clone()).unwrap_or_default());
	let info = Painted::info(&report, &skipped, frame.shown);
	let text = info.to_json();
	LAST.with(|l| *l.borrow_mut() = info);
	Ok(text)
}

/// Diagnostic: the last frame's parts in ms. After `present`: list, draw, overlay layer, present, total; after
/// `paint`: list, draw, read-back, of it the wait for the map, finish on the CPU.
#[wasm_bindgen]
pub fn paint_times() -> String {
	TIMES.with(|t| Value::Arr(t.borrow().iter().map(|x| Value::Num(*x)).collect()).to_json())
}

/// Draws the session `view` with the WebGPU device and answers its picture: RGBA rows top first, of the size
/// `last_paint()` names. The session's draw list, bound as natively (list.rs), drawn by the same cc-gpu draw loop.
/// The read-back path: for the callers that need the pixels (the live stage draws with `present`).
#[wasm_bindgen]
pub async fn paint(view: String) -> Result<Vec<u8>, JsValue> {
	check_device()?;
	let err = |e: String| JsValue::from_str(&e);
	let t0 = perf_now();
	let (list, report, frame) = crate::route::page_list(&view).map_err(err)?;
	let target: Target = frame.drawn;
	let t1 = perf_now();
	// draw (synchronous), then let go of the renderer before awaiting the map
	let (texture, device, queue, skipped) = RENDERER
		.with(|r| -> Result<_, String> {
			let mut r = r.borrow_mut();
			let renderer = r.as_mut().ok_or("the viewport's WebGPU device is not started (start_gpu)")?;
			let tex = renderer.color_texture(&list, target).map_err(|e| e.0)?;
			Ok((tex, renderer.gpu.device.clone(), renderer.gpu.queue.clone(), renderer.skipped.clone()))
		})
		.map_err(err)?;
	let t2 = perf_now();
	let (rgba, wait) = read_back(&texture, &device, &queue, target).await.map_err(err)?;
	// read: the texture serves the next frames again (kept.rs `give_back`)
	cc_gpu::kept::give_back(&texture);
	let t3 = perf_now();
	let pixels = finish(&list, frame, rgba);
	let t4 = perf_now();
	TIMES.with(|t| *t.borrow_mut() = [t1 - t0, t2 - t1, t3 - t2, wait, t4 - t3]);
	LAST.with(|l| *l.borrow_mut() = Painted::info(&report, &skipped, frame.shown));
	Ok(pixels.rgba)
}

/// The last paint's record (JSON text): sign, width, height, the binding's report, programs drawn around.
#[wasm_bindgen]
pub fn last_paint() -> String {
	LAST.with(|l| l.borrow().to_json())
}

/// The rows of a colour texture the renderer drew (RGBA8, GL's row order), read back with the browser's asynchronous
/// map: `target.height` rows of `target.width * 4` bytes.
async fn read_back(texture: &wgpu::Texture, device: &wgpu::Device, queue: &wgpu::Queue, target: Target) -> Result<(Vec<u8>, f64), String> {
	let row = target.width * 4;
	let padded = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
	let buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("viewport read-back"), size: (padded * target.height) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
	let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
	enc.copy_texture_to_buffer(
		texture.as_image_copy(),
		wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(target.height) } },
		wgpu::Extent3d { width: target.width, height: target.height, depth_or_array_layers: 1 },
	);
	queue.submit([enc.finish()]);
	let waited = perf_now();
	completion(|done| buf.slice(..).map_async(wgpu::MapMode::Read, done))
		.await.map_err(|e| format!("the viewport's read-back failed: {e}"))?;
	let waited = perf_now() - waited;
	let mut rgba = Vec::with_capacity((row * target.height) as usize);
	{
		let data = buf.slice(..).get_mapped_range().map_err(|e| format!("{e:?}"))?;
		for y in 0..target.height {
			let s = (y * padded) as usize;
			rgba.extend_from_slice(&data[s..s + row as usize]);
		}
	}
	buf.unmap();
	Ok((rgba, waited))
}

/// One picture of a project document (JSON text) with the WebGPU device, as cozykernel draws it natively (cc-cli
/// pictures.rs): `picture` (JSON text) is `{ frame, width, height, toon?, view }` with `view` one of `{ shot: id|null }`,
/// `"timeline"`, `{ plan: [x, z, halfWidth, halfHeight] | null }` (the plan from above; null fits it to the drawn
/// records) and `{ camera: { eye, quaternion, fovDeg, near?, far? }, fade?: [ids], only?: [ids] }` (renderFrameBuffer's
/// view). Answers RGBA rows top first, `width x height`. Lane plan-picture: the page's entry for the pictures its
/// three.js rig draws today (`renderFrameBuffer`); the page does not call it yet.
#[wasm_bindgen]
pub async fn picture(doc: String, picture: String) -> Result<Vec<u8>, JsValue> {
	check_device()?;
	let err = |e: String| JsValue::from_str(&e);
	crate::list::bind();
	let doc = json::parse(&doc).map_err(|e| err(format!("the document is not JSON: {e:?}")))?;
	let ask = json::parse(&picture).map_err(|e| err(format!("the picture is not JSON: {e:?}")))?;
	let picture = crate::tool_picture::picture_of(&ask).map_err(err)?;
	let (list, _, _) = crate::export::export_list(&doc, &picture).map_err(|e| err(e.message().to_string()))?;
	let target = Target { width: picture.width, height: picture.height };
	let (texture, device, queue) = RENDERER
		.with(|r| -> Result<_, String> {
			let mut r = r.borrow_mut();
			let renderer = r.as_mut().ok_or("the viewport's WebGPU device is not started (start_gpu)")?;
			let tex = renderer.color_texture(&list, target).map_err(|e| e.0)?;
			Ok((tex, renderer.gpu.device.clone(), renderer.gpu.queue.clone()))
		})
		.map_err(err)?;
	let (mut rgba, _) = read_back(&texture, &device, &queue, target).await.map_err(err)?;
	cc_gpu::measure::flip_rows(&mut rgba, target.width, target.height);
	let mut pixels = cc_gpu::frame::Pixels { width: target.width, height: target.height, rgba };
	cc_gpu::graph::overlays::compose(&mut pixels, &list);
	Ok(pixels.rgba)
}

/// One panel of the lowvis viewer page (lowvis_viewer.rs) at frame `frame`, drawn `width` x `height` pixels with the
/// WebGPU device (`start_gpu` first) and the camera of the last `viewer.layout`: RGBA rows top first.
#[wasm_bindgen]
pub async fn viewer_paint(panel: u32, frame: u32, width: u32, height: u32) -> Result<Vec<u8>, JsValue> {
	check_device()?;
	let err = |e: String| JsValue::from_str(&e);
	let list = crate::lowvis_viewer::current_list(panel as usize, frame as usize).map_err(err)?;
	let target = Target { width: width.max(1), height: height.max(1) };
	let (texture, device, queue) = RENDERER
		.with(|r| -> Result<_, String> {
			let mut r = r.borrow_mut();
			let renderer = r.as_mut().ok_or("the viewport's WebGPU device is not started (start_gpu)")?;
			let tex = renderer.color_texture(&list, target).map_err(|e| e.0)?;
			Ok((tex, renderer.gpu.device.clone(), renderer.gpu.queue.clone()))
		})
		.map_err(err)?;
	let (mut rgba, _) = read_back(&texture, &device, &queue, target).await.map_err(err)?;
	cc_gpu::measure::flip_rows(&mut rgba, target.width, target.height);
	Ok(rgba)
}

/// Send fixes' before | after picture (fix_read.rs `side_by_side`, lane cast-fix): two stills' RGBA (rows bottom
/// first, as `capture_draw` answers) side by side with their labels; answers the width and height (two little-endian
/// u32) followed by the RGBA rows top first.
#[wasm_bindgen]
pub fn fix_side_by_side(before: &[u8], bw: u32, bh: u32, after: &[u8], aw: u32, ah: u32) -> Vec<u8> {
	let (rgba, w, h) = crate::fix_read::side_by_side(before, bw, bh, after, aw, ah);
	let mut out = Vec::with_capacity(8 + rgba.len());
	out.extend_from_slice(&w.to_le_bytes());
	out.extend_from_slice(&h.to_le_bytes());
	out.extend_from_slice(&rgba);
	out
}

/// The annotated picture of the view (annotate.rs `annotated`): `rgba` the view as painted (`width` x `height`, rows
/// top first), `request` JSON `{ world, projection, dpr, highlighted, marks }`; answers the width and height (two
/// little-endian u32) followed by the RGBA rows top first.
#[wasm_bindgen]
pub fn annotate_view(rgba: &[u8], width: u32, height: u32, request: &str) -> Result<Vec<u8>, JsValue> {
	let parsed = json::parse(request).map_err(|e| JsValue::from_str(&format!("the request is not JSON: {e:?}")))?;
	let (view, marks, highlighted, dpr) = crate::annotate::request_of(&parsed).map_err(|e| JsValue::from_str(&e))?;
	let (out, w, h) = crate::annotate::annotated(rgba, width, height, &view, &marks, highlighted, dpr);
	let mut answer = Vec::with_capacity(8 + out.len());
	answer.extend_from_slice(&w.to_le_bytes());
	answer.extend_from_slice(&h.to_le_bytes());
	answer.extend_from_slice(&out);
	Ok(answer)
}

/// The v4 render sheet (v4_sheet.rs): `pixels` holds each non-null cell's shot, in order (RGBA rows bottom first),
/// `request` JSON `{ args, shots: [{ width, height }] }` (args as `v4.sheetCheck` takes them, one shot size per
/// non-null cell); answers the sheet's width and height (two little-endian u32) followed by its RGBA rows, bottom first.
#[wasm_bindgen]
pub fn v4_sheet(pixels: &[u8], request: &str) -> Result<Vec<u8>, JsValue> {
	let parsed = json::parse(request).map_err(|e| JsValue::from_str(&format!("the request is not JSON: {e:?}")))?;
	let args = parsed.get("args").cloned().unwrap_or(Value::Null);
	let plan = crate::v4_sheet::check(&args).map_err(|e| JsValue::from_str(&e))?;
	let mut shots = Vec::new();
	let mut at = 0usize;
	for size in parsed.get("shots").and_then(Value::as_arr).unwrap_or(&[]) {
		let width = size.get("width").and_then(Value::as_f64).unwrap_or(0.0) as usize;
		let height = size.get("height").and_then(Value::as_f64).unwrap_or(0.0) as usize;
		let end = (at + width * height * 4).min(pixels.len());
		shots.push(crate::v4_sheet::Shot { width, height, data: &pixels[at..end] });
		at = end;
	}
	let (rgba, width, height) = crate::v4_sheet::sheet(&plan, &shots).map_err(|e| JsValue::from_str(&e))?;
	let mut answer = Vec::with_capacity(8 + rgba.len());
	answer.extend_from_slice(&(width as u32).to_le_bytes());
	answer.extend_from_slice(&(height as u32).to_le_bytes());
	answer.extend_from_slice(&rgba);
	Ok(answer)
}

/// font.js `paintLabel(data, width, height, x, y, text, options)` (cc-told font.rs, lowvis_studio.rs `paint_label`):
/// paints `data` (RGBA) in place; `options` JSON `{ scale, pad, color, background, alpha, bottomUp }`, each optional;
/// answers the strip it covered as JSON `{ x, y, width, height }`, clipped to the image.
#[wasm_bindgen]
pub fn paint_label(data: &mut [u8], width: u32, height: u32, x: f64, y: f64, text: &str, options: &str) -> String {
	let options = json::parse(options).unwrap_or(Value::Null);
	crate::lowvis_studio::paint_label(data, width as usize, height as usize, x, y, text, &options).to_json()
}

/// Width and height (two little-endian u32) followed by RGBA rows.
pub(crate) fn sized(rgba: Vec<u8>, width: usize, height: usize) -> Vec<u8> {
	let mut answer = Vec::with_capacity(8 + rgba.len());
	answer.extend_from_slice(&(width as u32).to_le_bytes());
	answer.extend_from_slice(&(height as u32).to_le_bytes());
	answer.extend_from_slice(&rgba);
	answer
}

fn request_of(request: &str) -> Result<Value, JsValue> {
	json::parse(request).map_err(|e| JsValue::from_str(&format!("the request is not JSON: {e:?}")))
}

fn size_of(v: Option<&Value>) -> usize {
	v.and_then(Value::as_f64).filter(|n| n.is_finite() && *n > 0.0).unwrap_or(0.0) as usize
}

/// verify_result's contact sheet (contact_sheet.rs `build`): `pixels` holds each render (RGBA rows bottom first), in
/// order; `request` JSON `{ shots: [{ width, height }], maxSide, columns, rows }`. Answers the sheet sized.
#[wasm_bindgen]
pub fn contact_sheet(pixels: &[u8], request: &str) -> Result<Vec<u8>, JsValue> {
	let parsed = request_of(request)?;
	let mut shots = Vec::new();
	let mut at = 0usize;
	for size in parsed.get("shots").and_then(Value::as_arr).unwrap_or(&[]) {
		let (width, height) = (size_of(size.get("width")), size_of(size.get("height")));
		let end = at + width * height * 4;
		if end > pixels.len() {
			return Err(JsValue::from_str("contact sheet: fewer pixels than the shots name"));
		}
		shots.push(crate::contact_sheet::Shot { width, height, data: &pixels[at..end] });
		at = end;
	}
	let max_side = parsed.get("maxSide").and_then(Value::as_f64).unwrap_or(crate::contact_sheet::MAX_SIDE);
	let (rgba, w, h) = crate::contact_sheet::build(&shots, max_side, size_of(parsed.get("columns")).max(1), size_of(parsed.get("rows")).max(1));
	Ok(sized(rgba, w, h))
}

/// studio-contact-sheet.js paintDots (v4_sheet.rs) on a bottom-up RGBA buffer, painted in place; `dots` JSON.
#[wasm_bindgen]
pub fn sheet_dots(data: &mut [u8], width: u32, height: u32, dots: &str) -> Result<(), JsValue> {
	let parsed = request_of(dots)?;
	crate::v4_sheet::paint_dots(data, width as usize, height as usize, parsed.as_arr().unwrap_or(&[])).map_err(|e| JsValue::from_str(&e))
}

/// verify_result's closeup (contact_sheet.rs `closeup`): `count` panes of `pane_width` x `pane_height` (RGBA rows
/// bottom first) side by side, rows top first, dividers drawn. Answers the RGBA rows.
#[wasm_bindgen]
pub fn closeup_sheet(pixels: &[u8], pane_width: u32, pane_height: u32, count: u32) -> Vec<u8> {
	let step = (pane_width * pane_height * 4) as usize;
	let panes: Vec<Vec<u8>> = (0..count as usize).map(|i| { let mut p = pixels.get(i * step..((i + 1) * step).min(pixels.len())).unwrap_or(&[]).to_vec(); p.resize(step, 0); p }).collect();
	crate::contact_sheet::closeup(&panes, pane_width as usize, pane_height as usize).0
}

/// cutOutBackground's pixel work (matte.rs `cut_out`): the decoded picture, the mask (none: grown), the signed paint
/// layer (none: none), `request` JSON `{ points, tolerance, shrink, feather, trim, paintWidth, paintHeight }`. Answers
/// width, height (two little-endian u32), heightScale and the removed share (two little-endian f64), then RGBA rows.
#[wasm_bindgen]
pub fn matte_cut(rgba: &[u8], width: u32, height: u32, mask: Option<Vec<u8>>, paint: Option<Vec<i8>>, request: &str) -> Result<Vec<u8>, JsValue> {
	let parsed = request_of(request)?;
	let f = |k: &str, d: f64| parsed.get(k).and_then(Value::as_f64).unwrap_or(d);
	let points = parsed.get("points").and_then(Value::as_arr).map(|ps| ps.iter().map(|p| (p.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN), p.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN))).collect());
	let ask = crate::matte::CutAsk {
		mask: mask.as_deref(),
		paint: paint.as_deref(),
		paint_width: f("paintWidth", width as f64) as usize,
		paint_height: f("paintHeight", height as f64) as usize,
		points,
		tolerance: f("tolerance", crate::matte::DEFAULT_TOLERANCE),
		shrink: f("shrink", 1.0),
		feather: f("feather", 1.0),
		trim: !matches!(parsed.get("trim"), Some(Value::Bool(false))),
	};
	let cut = crate::matte::cut_out(rgba, width as usize, height as usize, &ask).map_err(|e| JsValue::from_str(&e))?;
	let mut answer = Vec::with_capacity(24 + cut.data.len());
	answer.extend_from_slice(&(cut.width as u32).to_le_bytes());
	answer.extend_from_slice(&(cut.height as u32).to_le_bytes());
	answer.extend_from_slice(&cut.height_scale.to_le_bytes());
	answer.extend_from_slice(&cut.removed.to_le_bytes());
	answer.extend_from_slice(&cut.data);
	Ok(answer)
}

/// encodeMask's picture of a mask (matte.rs `mask_rgba`).
#[wasm_bindgen]
pub fn matte_mask_rgba(mask: &[u8], width: u32, height: u32) -> Vec<u8> {
	crate::matte::mask_rgba(mask, width as usize, height as usize)
}

/// decodeMask's mask of a picture (matte.rs `mask_of_rgba`).
#[wasm_bindgen]
pub fn matte_mask_of(rgba: &[u8]) -> Vec<u8> {
	crate::matte::mask_of_rgba(rgba)
}

/// The matte editor over a decoded picture and its preview (matte.rs `Editor`): answers its id.
#[wasm_bindgen]
pub fn matte_open(full: &[u8], width: u32, height: u32, preview: &[u8], preview_width: u32, preview_height: u32) -> u32 {
	crate::matte::open_editor(full.to_vec(), width as usize, height as usize, preview, preview_width as usize, preview_height as usize)
}

#[wasm_bindgen]
pub fn matte_close(editor: u32) {
	crate::matte::close_editor(editor)
}

/// The editor's preview as drawn (RGBA rows top first, the preview's size).
#[wasm_bindgen]
pub fn matte_view(editor: u32) -> Result<Vec<u8>, JsValue> {
	crate::matte::with_editor(editor, |e| e.view()).map_err(|e| JsValue::from_str(&e))
}

/// The editor's layer (1 marked for removal), one cell per full-resolution pixel.
#[wasm_bindgen]
pub fn matte_layer(editor: u32) -> Result<Vec<u8>, JsValue> {
	crate::matte::with_editor(editor, |e| e.layer().to_vec()).map_err(|e| JsValue::from_str(&e))
}

/// setMask(mask, width, height): false for a mask of another size.
#[wasm_bindgen]
pub fn matte_set_mask(editor: u32, mask: &[u8], width: u32, height: u32) -> Result<bool, JsValue> {
	crate::matte::with_editor(editor, |e| e.set_mask(mask, width as usize, height as usize)).map_err(|e| JsValue::from_str(&e))
}

/// The lens arithmetic of src/shot.js (shots.rs `lens`): `kind` 0 used gate height, 1 fov -> focal, 2 focal -> fov, 3
/// nearest prime; plain numbers so NaN and Infinity pass as the JS answered them.
#[wasm_bindgen]
pub fn shot_lens(kind: u32, value: f64, sensor_id: &str, aspect: f64) -> f64 {
	crate::shots::lens(kind, value, sensor_id, aspect)
}

/// The Top View the Studio agent reads (shots.rs `plan_picture`, the plan diagram drawn on the CPU): `request` JSON
/// as shots.rs takes it; answers RGBA rows top first, its `width x height`, without the texts (`plan_texts`).
#[wasm_bindgen]
pub fn plan_picture(request: &str) -> Result<Vec<u8>, JsValue> {
	let parsed = json::parse(request).map_err(|e| JsValue::from_str(&format!("the request is not JSON: {e:?}")))?;
	let (rgba, texts) = crate::shots::plan_picture(&parsed);
	PLAN_TEXTS.with(|t| *t.borrow_mut() = texts);
	Ok(rgba)
}

/// The texts of the last `plan_picture` (JSON text, shots.rs): `{ font, legend, labels }`, for the page to write.
#[wasm_bindgen]
pub fn plan_texts() -> String {
	PLAN_TEXTS.with(|t| t.borrow().to_json())
}
