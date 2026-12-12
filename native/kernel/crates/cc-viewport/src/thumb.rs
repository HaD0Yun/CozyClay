//! The sculpt and made card pictures in the page (PORT-BIND.md, lane page-app): `export.rs`'s `sculpt_thumb_list` and
//! `thumb_list` (the ports of `sculpt-thumb.js` and `made-thumb.js`) drawn by the pass graph on the page's WebGPU device
//! and answered as PNG bytes, the file the JS's `canvas.toDataURL("image/png")` holds. The page's glue is
//! `src/kernel/bind/export.js` (`renderSculptThumb`, `renderMadeThumb`), which App.jsx hands to the sculpt shelf and
//! the made shelf under the page switch. Natively the same lists are drawn by `export::tests::thumbs_check`.
use crate::export::{sculpt_thumb_list, thumb_list};
use cc_doc::json::Value;
use cc_gpu::frame::DrawList;

/// The word a card picture's record carries (`thumb_last`, the page's QA hook): only this file writes it.
pub const SIGN: &str = "kernel-thumb-cc-gpu";

/// The draw list of one card picture: `kind` "sculpt" (`input` is the recipe) or "made" (`input` is the card's
/// records). `None`: nothing to draw (made-thumb.js answers null for a card without records).
pub fn card_list(kind: &str, input: &Value) -> Result<Option<DrawList>, String> {
	match kind {
		"sculpt" => {
			if input.is_null() {
				return Err("a sculpt card picture needs a recipe".into());
			}
			Ok(Some(sculpt_thumb_list(input)))
		}
		"made" => {
			let records = input.as_arr().ok_or("a made card picture needs the card's records (an array)")?;
			Ok((!records.is_empty()).then(|| thumb_list(records, true)))
		}
		// a pose tile of the pose library (pose_thumb.rs, lane tr-cast): input { model, pose }
		"pose" => {
			let model = input.get("model").and_then(Value::as_str).ok_or("a pose card picture needs { model, pose }")?;
			crate::pose_thumb::pose_thumb_list(model, input.get("pose").unwrap_or(&Value::Null)).map(Some)
		}
		other => Err(format!("a card picture is \"sculpt\", \"made\" or \"pose\", not \"{other}\"")),
	}
}

/// The page's entry points (wasm-bindgen, built into the viewport module beside `web.rs` and `export.rs`).
#[cfg(target_arch = "wasm32")]
pub mod page {
	use super::*;
	use crate::export::THUMB_SIZE;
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
		/// The card pictures' own WebGPU device: opened on the first picture, kept for the page's life.
		static RENDERER: RefCell<Option<GpuRenderer>> = const { RefCell::new(None) };
		static LAST: RefCell<Value> = const { RefCell::new(Value::Null) };
	}

	fn err(e: impl Into<String>) -> JsValue {
		JsValue::from_str(&e.into())
	}

	async fn start() -> Result<(), JsValue> {
		if RENDERER.with(|r| r.borrow().is_some()) {
			return Ok(());
		}
		crate::list::bind();
		let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::BROWSER_WEBGPU, ..wgpu::InstanceDescriptor::new_without_display_handle_from_env() });
		let adapter = instance
			.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, force_fallback_adapter: false, compatible_surface: None, apply_limit_buckets: false })
			.await
			.map_err(|e| err(format!("no WebGPU adapter: {e}")))?;
		let (device, queue) = adapter.request_device(&wgpu::DeviceDescriptor::default()).await.map_err(|e| err(format!("no WebGPU device: {e}")))?;
		// a second start that raced this one keeps the first device
		RENDERER.with(|r| {
			let mut r = r.borrow_mut();
			if r.is_none() {
				*r = Some(GpuRenderer::new(Gpu { adapter, device, queue }));
			}
		});
		Ok(())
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

	/// One card picture as PNG bytes (256 x 256, rows top first, transparent where nothing is drawn): `kind` "sculpt"
	/// with the recipe (JSON text) or "made" with the card's records (JSON text of an array). An empty array answers
	/// no bytes (made-thumb.js's null). The record of the picture is `thumb_last()`.
	#[wasm_bindgen]
	pub async fn thumb_png(kind: String, input: String) -> Result<Vec<u8>, JsValue> {
		let value = json::parse(&input).map_err(|e| err(format!("the card is not JSON: {e:?}")))?;
		let Some(list) = card_list(&kind, &value).map_err(err)? else {
			LAST.with(|l| *l.borrow_mut() = Value::obj(vec![("sign", Value::str(SIGN)), ("kind", Value::str(&kind)), ("drawn", Value::Bool(false))]));
			return Ok(Vec::new());
		};
		start().await?;
		let target = Target { width: THUMB_SIZE, height: THUMB_SIZE };
		let (texture, device, queue) = RENDERER
			.with(|r| -> Result<_, String> {
				let mut r = r.borrow_mut();
				let renderer = r.as_mut().ok_or("the card pictures' WebGPU device is not started")?;
				let tex = renderer.color_texture(&list, target).map_err(|e| e.0)?;
				Ok((tex, renderer.gpu.device.clone(), renderer.gpu.queue.clone()))
			})
			.map_err(err)?;
		let (width, height) = (target.width, target.height);
		let row = width * 4;
		let padded = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
		let buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("card picture read-back"), size: (padded * height) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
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
		Mapped { state }.await.map_err(|e| err(format!("the card picture's read-back failed: {e}")))?;
		let mut rgba = Vec::with_capacity((row * height) as usize);
		{
			let data = buf.slice(..).get_mapped_range().map_err(|e| err(format!("{e:?}")))?;
			for y in 0..height {
				let s = (y * padded) as usize;
				rgba.extend_from_slice(&data[s..s + row as usize]);
			}
		}
		buf.unmap();
		// GL's rows (bottom first) to a picture's; a card picture has no overlay (thumb_list clears them)
		cc_gpu::measure::flip_rows(&mut rgba, width, height);
		let items = list.items.iter().filter(|i| i.visible).count();
		LAST.with(|l| {
			*l.borrow_mut() = Value::obj(vec![
				("sign", Value::str(SIGN)),
				("kind", Value::str(&kind)),
				("drawn", Value::Bool(true)),
				("width", Value::Num(width as f64)),
				("height", Value::Num(height as f64)),
				("items", Value::Num(items as f64)),
			])
		});
		Ok(cc_gpu::png::encode_rgba(width, height, &rgba))
	}

	/// The last card picture's record (JSON text): sign, kind, whether drawn, size, items drawn.
	#[wasm_bindgen]
	pub fn thumb_last() -> String {
		LAST.with(|l| l.borrow().to_json())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_card_is_named() {
		assert!(card_list("plan", &Value::Null).is_err());
		assert!(card_list("sculpt", &Value::Null).is_err());
		assert!(card_list("made", &Value::Null).is_err());
		assert!(card_list("made", &Value::Arr(Vec::new())).unwrap().is_none());
	}
}
