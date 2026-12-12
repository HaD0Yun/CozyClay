//! The surface of the window and one stage frame on it: the session's picture drawn by cc-gpu (the page's own draw
//! list, `cc_viewport::route::page_list`), laid into the stage rectangle with the list's overlays over it.
//!
//! The page's path (web.rs `paint`, paint.rs `finish`) reads the colour texture back, flips its rows, lays the
//! overlays on the CPU and cuts the shown window out. Here the colour texture stays on the GPU: one small pass reads
//! the shown window of it (rows flipped) and the overlays (laid on the CPU into a transparent layer by the same
//! `graph::overlays::layer`) into the surface. Only the covered rectangle is uploaded.
use cc_gpu::device::GpuRenderer;
use cc_gpu::frame::{DrawList, Target};
use cc_gpu::Gpu;
use cc_viewport::paint::Frame;
use std::time::Instant;

#[path = "blit.rs"]
mod blit;

/// The window's surface and the renderer that draws on it.
pub struct Surfaced {
	pub surface: wgpu::Surface<'static>,
	pub renderer: GpuRenderer,
	config: Option<wgpu::SurfaceConfiguration>,
	blit: blit::Blit,
}

/// What one frame took, in milliseconds: building the list, drawing and submitting, waiting for the surface's next
/// texture (the display's pace, not the stage's work), and the frame's CPU work through presentation
/// without that wait.
#[derive(Debug, Clone, Copy, Default)]
pub struct Took {
	pub list_ms: f64,
	pub submit_ms: f64,
	pub acquire_ms: f64,
	pub total_ms: f64,
	pub scaled: bool,
	/// Bytes sent to the GPU for editor overlays in this frame.
	pub overlay_bytes: usize,
}

impl Surfaced {
	/// The device for `surface`: an adapter that can present to it, the default device, cc-gpu's renderer on it.
	pub fn new(instance: &wgpu::Instance, surface: wgpu::Surface<'static>) -> Result<Surfaced, String> {
		let adapter = cc_gpu::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
			power_preference: wgpu::PowerPreference::HighPerformance,
			force_fallback_adapter: false,
			compatible_surface: Some(&surface),
			apply_limit_buckets: false,
		}))
		.map_err(|e| format!("no GPU adapter for the window: {e}"))?;
		let (device, queue) = cc_gpu::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).map_err(|e| format!("no GPU device: {e}"))?;
		let blit = blit::Blit::new(&device);
		Ok(Surfaced { surface, blit, renderer: GpuRenderer::new(Gpu { adapter, device, queue }), config: None })
	}

	/// The surface sized to the window (physical pixels). A format that stores the bytes as given: the page's picture is
	/// sRGB-encoded already, as the page's canvas shows it.
	pub fn resize(&mut self, width: u32, height: u32) {
		if width == 0 || height == 0 {
			return;
		}
		let gpu = &self.renderer.gpu;
		let caps = self.surface.get_capabilities(&gpu.adapter);
		let Some(mut config) = self.surface.get_default_config(&gpu.adapter, width, height) else { return };
		config.format = plain_format(&caps.formats).unwrap_or(config.format.remove_srgb_suffix());
		// The web view already paces pointer / playback work. Queueing several old frames
		// behind another display sync makes the camera trail the pointer.
		config.present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
			wgpu::PresentMode::Mailbox
		} else if gpu.adapter.get_info().backend == wgpu::Backend::Metal && caps.present_modes.contains(&wgpu::PresentMode::Immediate) {
			wgpu::PresentMode::Immediate
		} else {
			wgpu::PresentMode::Fifo
		};
		config.alpha_mode = caps.alpha_modes.first().copied().unwrap_or(wgpu::CompositeAlphaMode::Auto);
		self.surface.configure(&gpu.device, &config);
		self.config = Some(config);
	}

	pub fn size(&self) -> Option<(u32, u32)> {
		self.config.as_ref().map(|c| (c.width, c.height))
	}

	/// Draws `list` (framed as `frame`) into `rect` (window pixels) of the surface; the rest of the surface cleared.
	/// `None` list: the surface only cleared (no session to show yet).
	pub fn frame(&mut self, drawn: Option<(&DrawList, Frame)>, rect: [f64; 4], list_ms: f64, navigation_dpr: f64) -> Result<Option<Took>, String> {
		let Some(config) = self.config.clone() else { return Err("the surface is not sized yet (resize)".into()) };
		let t = Instant::now();
		let mut scaled = false;
		let visible = drawn.and_then(|(list, frame)| {
			let v = viewport(rect, frame.shown.width, frame.shown.height, config.width, config.height)?;
			Some((list, frame, v))
		});
		let scene = match visible {
			Some((list, frame, viewport)) => {
				let target = navigation_target(frame.drawn, navigation_dpr);
				scaled = target.width != frame.drawn.width;
				let texture = self.renderer.picture(list, target).map_err(|e| e.0)?;
				let layer = cc_gpu::graph::overlays::layer(list, frame.drawn.width, frame.drawn.height);
				Some(blit::Picture { texture, layer, frame, viewport })
			}
			None => None,
		};
		let ta = Instant::now();
		let acquired = self.surface.get_current_texture();
		let acquire_ms = ta.elapsed().as_secs_f64() * 1000.0;
		let out = match acquired {
			wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
			wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
				self.surface.configure(&self.renderer.gpu.device, &config);
				return Ok(None);
			}
			// Hidden or minimized windows can temporarily have no drawable.
			wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => return Ok(None),
			wgpu::CurrentSurfaceTexture::Validation => return Err("the window surface rejected the frame".into()),
		};
		let view = out.texture.create_view(&wgpu::TextureViewDescriptor { format: Some(config.format), ..Default::default() });
		let gpu = &self.renderer.gpu;
		self.blit.draw(gpu, &view, config.format, scene.as_ref());
		let submit_ms = t.elapsed().as_secs_f64() * 1000.0 - acquire_ms;
		gpu.queue.present(out);
		// Let the surface pace presentation. Waiting here serializes every pointer move with the GPU.
		gpu.device.poll(wgpu::PollType::Poll).map_err(|e| format!("{e:?}"))?;
		let total_ms = list_ms + t.elapsed().as_secs_f64() * 1000.0 - acquire_ms;
		let overlay_bytes = scene.as_ref().and_then(|p| p.layer.as_ref()).map_or(0, |l| l.rgba.len());
		Ok(Some(Took { scaled, list_ms, submit_ms, acquire_ms, total_ms, overlay_bytes }))
	}
}

/// A surface format that keeps the bytes as written (no sRGB encode on store), when the surface offers one.
pub fn plain_format(formats: &[wgpu::TextureFormat]) -> Option<wgpu::TextureFormat> {
	formats.iter().copied().find(|f| matches!(f, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm))
}

/// Keep at least one 3D pixel per logical pixel when steering a high-density display.
/// Picking, overlays, stills and exports always use the original frame.
fn navigation_target(full: Target, dpr: f64) -> Target {
	if dpr <= 1.0 || !dpr.is_finite() {
		return full;
	}
	let scale = (1_440_000.0 / (full.width as f64 * full.height as f64)).sqrt().clamp(1.0 / dpr, 1.0);
	let axis = |n: u32| (n as f64 * scale).round().max(1.0) as u32;
	Target { width: axis(full.width), height: axis(full.height) }
}

/// The viewport `[x, y, width, height]` of the shown picture (`width` x `height`) placed at `rect`'s corner, cut to the
/// surface; `None` when nothing of it lies on the surface.
pub fn viewport(rect: [f64; 4], width: u32, height: u32, surface_w: u32, surface_h: u32) -> Option<[f32; 4]> {
	let (x, y) = (rect[0].round().max(0.0), rect[1].round().max(0.0));
	let w = (width as f64).min(surface_w as f64 - x);
	let h = (height as f64).min(surface_h as f64 - y);
	(w >= 1.0 && h >= 1.0).then_some([x as f32, y as f32, w as f32, h as f32])
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn only_dense_navigation_reduces_the_colour_target() {
		let full = Target { width: 2880, height: 1800 };
		let held = navigation_target(full, 2.0);
		assert_eq!((held.width, held.height), (1518, 949));
		assert_eq!(navigation_target(full, 1.0).width, 2880);
		assert_eq!(navigation_target(full, 1.25).width, 2304);
		assert_eq!(navigation_target(Target { width: 1200, height: 800 }, 2.0).width, 1200);
	}

	#[test]
	fn viewport_cuts_to_the_surface() {
		assert_eq!(viewport([10.0, 20.0, 100.0, 50.0], 100, 50, 1000, 800), Some([10.0, 20.0, 100.0, 50.0]));
		assert_eq!(viewport([950.0, 20.0, 100.0, 50.0], 100, 50, 1000, 800), Some([950.0, 20.0, 50.0, 50.0]));
		assert_eq!(viewport([1000.0, 0.0, 100.0, 50.0], 100, 50, 1000, 800), None);
		assert_eq!(viewport([-5.4, 0.0, 10.0, 10.0], 10, 10, 100, 100), Some([0.0, 0.0, 10.0, 10.0]));
	}

	#[test]
	fn plain_format_skips_srgb() {
		assert_eq!(plain_format(&[wgpu::TextureFormat::Bgra8UnormSrgb, wgpu::TextureFormat::Bgra8Unorm]), Some(wgpu::TextureFormat::Bgra8Unorm));
		assert_eq!(plain_format(&[wgpu::TextureFormat::Bgra8UnormSrgb]), None);
	}
}
