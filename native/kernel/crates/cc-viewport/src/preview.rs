//! Agent previews use an offscreen texture, never the editor's canvas.
//! Reuse the stage when available. A headless page or a retry can still
//! use the export device, whose reset never destroys the stage.
use crate::export::page::{export_start, Mapped, RENDERER};
use cc_gpu::device::GpuRenderer;
use cc_gpu::frame::{DrawList, Target};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::JsValue;

fn err(e: impl Into<String>) -> JsValue {
	JsValue::from_str(&e.into())
}

pub(crate) async fn pixels(list: &DrawList, width: u32, height: u32) -> Result<Vec<u8>, JsValue> {
	render(|renderer| renderer.color_texture(list, Target { width, height }).map_err(|e| err(e.0))).await
}

/// A still or a whole sheet submits on one device. Release the renderer
/// before waiting for the final texture so the stage can keep drawing.
pub(crate) async fn render(mut picture: impl FnMut(&mut GpuRenderer) -> Result<wgpu::Texture, JsValue>) -> Result<Vec<u8>, JsValue> {
	let mut draw = |renderer: &mut GpuRenderer| {
		let texture = picture(renderer)?;
		Ok::<_, JsValue>((texture, renderer.gpu.device.clone(), renderer.gpu.queue.clone()))
	};
	// Once export_start has opened a device (also the recovery path), use it.
	let stage = if RENDERER.with(|r| r.borrow().is_none()) { crate::web::with_stage_renderer(&mut draw) } else { None };
	let (texture, device, queue) = match stage {
		Some(answer) => answer?,
		None => {
			if RENDERER.with(|r| r.borrow().is_none()) {
				export_start().await?;
			}
			RENDERER.with(|slot| draw(slot.borrow_mut().as_mut().ok_or_else(|| err("the export renderer is not available"))?))?
		}
	};
	let row = texture.width() * 4;
	let height = texture.height();
	let padded = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
	let buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("preview read-back"), size: (padded * height) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
	let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
	enc.copy_texture_to_buffer(
		texture.as_image_copy(),
		wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(height) } },
		texture.size(),
	);
	queue.submit([enc.finish()]);
	let state: Rc<RefCell<(Option<Result<(), wgpu::BufferAsyncError>>, Option<std::task::Waker>)>> = Rc::new(RefCell::new((None, None)));
	let tell = state.clone();
	buf.slice(..).map_async(wgpu::MapMode::Read, move |r| {
		let mut s = tell.borrow_mut();
		s.0 = Some(r);
		if let Some(w) = s.1.take() {
			w.wake();
		}
	});
	let result = Mapped { state }.await.map_err(|e| err(format!("the preview's read-back failed: {e}"))).and_then(|()| {
		let data = buf.slice(..).get_mapped_range().map_err(|e| err(format!("{e:?}")))?;
		let mut bytes = Vec::with_capacity((row * height) as usize);
		for y in 0..height {
			let s = (y * padded) as usize;
			bytes.extend_from_slice(&data[s..s + row as usize]);
		}
		Ok(bytes)
	});
	buf.unmap();
	buf.destroy();
	texture.destroy();
	result
}
