//! The surface of the window and one stage frame on it: the session's picture drawn by cc-gpu (the page's own draw
//! list, `cc_viewport::route::page_list`), laid into the stage rectangle with the list's overlays over it.
//!
//! The page's path (web.rs `paint`, paint.rs `finish`) reads the colour texture back, flips its rows, lays the
//! overlays on the CPU and cuts the shown window out. Here the colour texture stays on the GPU: one small pass reads
//! the shown window of it (rows flipped) and the overlays (laid on the CPU into a transparent layer by the same
//! `compose`) into the surface. Only frames with overlays upload a layer.
use cc_gpu::device::GpuRenderer;
use cc_gpu::frame::{DrawList, Pixels, Target};
use cc_gpu::Gpu;
use cc_viewport::paint::Frame;
use std::time::Instant;

/// The window's surface and the renderer that draws on it.
pub struct Surfaced {
	pub surface: wgpu::Surface<'static>,
	pub renderer: GpuRenderer,
	config: Option<wgpu::SurfaceConfiguration>,
	blit: Option<(wgpu::RenderPipeline, wgpu::TextureFormat)>,
	sampler: wgpu::Sampler,
	/// the last overlay layer's texture and size (kept while the size holds)
	layer: Option<(wgpu::Texture, u32, u32)>,
	/// a 1 x 1 transparent layer for frames without overlays
	empty: Option<wgpu::Texture>,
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
		let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, ..Default::default() });
		Ok(Surfaced { surface, sampler, renderer: GpuRenderer::new(Gpu { adapter, device, queue }), config: None, blit: None, layer: None, empty: None })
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
		let scene = match drawn {
			Some((list, frame)) => {
				let target = navigation_target(frame.drawn, navigation_dpr);
				scaled = target.width != frame.drawn.width;
				Some((self.renderer.color_texture(list, target).map_err(|e| e.0)?, list, frame))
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
		let device = self.renderer.gpu.device.clone();
		let queue = self.renderer.gpu.queue.clone();
		let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("stage") });
		let place = scene.as_ref().and_then(|(_, _, frame)| viewport(rect, frame.shown.width, frame.shown.height, config.width, config.height));
		let blit = match (&scene, place) {
			(Some((tex, list, frame)), Some(v)) => Some((self.blit_inputs(&device, &queue, &mut enc, tex, list, *frame, config.format, [v[0], v[1]])?, v)),
			_ => None,
		};
		{
			let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("stage"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
				depth_stencil_attachment: None,
				timestamp_writes: None,
				occlusion_query_set: None,
				multiview_mask: None,
			});
			if let Some(((pipe, bind), v)) = &blit {
				pass.set_viewport(v[0], v[1], v[2], v[3], 0.0, 1.0);
				pass.set_scissor_rect(v[0] as u32, v[1] as u32, v[2] as u32, v[3] as u32);
				pass.set_pipeline(pipe);
				pass.set_bind_group(0, bind, &[]);
				pass.draw(0..3, 0..1);
			}
		}
		queue.submit([enc.finish()]);
		let submit_ms = t.elapsed().as_secs_f64() * 1000.0 - acquire_ms;
		queue.present(out);
		// Let the surface pace presentation. Waiting here serializes every pointer move with the GPU.
		device.poll(wgpu::PollType::Poll).map_err(|e| format!("{e:?}"))?;
		Ok(Some(Took { scaled, list_ms, submit_ms, acquire_ms, total_ms: list_ms + t.elapsed().as_secs_f64() * 1000.0 - acquire_ms }))
	}

	/// The blit's pipeline and bindings: the colour texture (sampled as drawn, or copied when the renderer's texture
	/// cannot be sampled), the overlay layer, and where the shown window lies.
	#[allow(clippy::too_many_arguments)]
	fn blit_inputs(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, tex: &wgpu::Texture, list: &DrawList, frame: Frame, format: wgpu::TextureFormat, origin: [f32; 2]) -> Result<(wgpu::RenderPipeline, wgpu::BindGroup), String> {
		let scene = if tex.usage().contains(wgpu::TextureUsages::TEXTURE_BINDING) {
			tex.clone()
		} else {
			let copy = device.create_texture(&wgpu::TextureDescriptor { label: Some("stage scene"), size: tex.size(), mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: tex.format(), usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
			enc.copy_texture_to_texture(tex.as_image_copy(), copy.as_image_copy(), tex.size());
			copy
		};
		let layer = self.layer_of(device, queue, list, frame);
		let pipe = self.pipeline(device, format);
		let u = window_uniform(frame, tex.format().is_srgb(), origin);
		let ubuf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("stage window"), size: 32, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
		queue.write_buffer(&ubuf, 0, &u.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>());
		let scene_view = scene.create_view(&Default::default());
		let layer_view = layer.create_view(&Default::default());
		let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: Some("stage"),
			layout: &pipe.get_bind_group_layout(0),
			entries: &[
				wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&scene_view) },
				wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&layer_view) },
				wgpu::BindGroupEntry { binding: 2, resource: ubuf.as_entire_binding() },
				wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.sampler) },
			],
		});
		Ok((pipe, bind))
	}

	/// The overlays of `list` laid on a transparent picture the size of the drawn target (graph/overlays.rs `compose`,
	/// the page's own), uploaded; a 1 x 1 transparent texture when the list has none.
	fn layer_of(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, list: &DrawList, frame: Frame) -> wgpu::Texture {
		let make = |w: u32, h: u32| device.create_texture(&wgpu::TextureDescriptor { label: Some("stage overlays"), size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
		let (w, h) = (frame.drawn.width, frame.drawn.height);
		if list.overlays.is_empty() {
			let empty = self.empty.get_or_insert_with(|| make(1, 1));
			queue.write_texture(empty.as_image_copy(), &[0, 0, 0, 0], wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: Some(1) }, wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 });
			return empty.clone();
		}
		let mut pixels = Pixels { width: w, height: h, rgba: vec![0; (w * h * 4) as usize] };
		cc_gpu::graph::overlays::compose(&mut pixels, list);
		if !matches!(&self.layer, Some((_, lw, lh)) if *lw == w && *lh == h) {
			self.layer = Some((make(w, h), w, h));
		}
		let tex = self.layer.as_ref().unwrap().0.clone();
		queue.write_texture(tex.as_image_copy(), &pixels.rgba, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 });
		tex
	}

	fn pipeline(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
		if let Some((p, f)) = &self.blit {
			if *f == format {
				return p.clone();
			}
		}
		let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("stage"), source: wgpu::ShaderSource::Wgsl(BLIT_WGSL.into()) });
		let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
			label: Some("stage"),
			layout: None,
			vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
			fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(format.into())] }),
			primitive: Default::default(),
			depth_stencil: None,
			multisample: Default::default(),
			multiview_mask: None,
			cache: None,
		});
		self.blit = Some((pipe.clone(), format));
		pipe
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

/// The blit's uniform: the shown window's corner in the drawn target, the drawn height (for the row flip), whether the
/// colour texture is sRGB (read as linear, encoded again), and the viewport's corner on the surface.
pub fn window_uniform(frame: Frame, srgb: bool, origin: [f32; 2]) -> [u32; 8] {
	[frame.x, frame.y, frame.drawn.height, srgb as u32, origin[0] as u32, origin[1] as u32, frame.drawn.width, 0]
}

/// The viewport `[x, y, width, height]` of the shown picture (`width` x `height`) placed at `rect`'s corner, cut to the
/// surface; `None` when nothing of it lies on the surface.
pub fn viewport(rect: [f64; 4], width: u32, height: u32, surface_w: u32, surface_h: u32) -> Option<[f32; 4]> {
	let (x, y) = (rect[0].round().max(0.0), rect[1].round().max(0.0));
	let w = (width as f64).min(surface_w as f64 - x);
	let h = (height as f64).min(surface_h as f64 - y);
	(w >= 1.0 && h >= 1.0).then_some([x as f32, y as f32, w as f32, h as f32])
}

/// One triangle over the viewport; each fragment reads its pixel of the shown window: the colour texture's rows are
/// GL's (bottom first), the overlay layer's top first. The layer holds the overlays blended over transparent black, so
/// over the picture it is `picture * (1 - a) + layer` (the page's `compose` over the picture, up to rounding).
pub const BLIT_WGSL: &str = r#"
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var layer: texture_2d<f32>;
struct Window { x: u32, y: u32, height: u32, srgb: u32, ox: u32, oy: u32, width: u32, pad: u32 };
@group(0) @binding(2) var<uniform> win: Window;
@group(0) @binding(3) var linear: sampler;
struct Out { @builtin(position) pos: vec4<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
	let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
	return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}
@fragment fn fs(o: Out) -> @location(0) vec4<f32> {
	let p = vec2<i32>(floor(o.pos.xy)) - vec2<i32>(i32(win.ox), i32(win.oy));
	let at = vec2<i32>(i32(win.x) + p.x, i32(win.y) + p.y);
	let sd = vec2<i32>(textureDimensions(scene)) - vec2<i32>(1);
	let src = vec2<i32>(at.x, i32(win.height) - 1 - at.y);
	var c: vec3<f32>;
	if (all(textureDimensions(scene) == vec2<u32>(win.width, win.height))) {
		c = textureLoad(scene, clamp(src, vec2<i32>(0), sd), 0).rgb;
	} else {
		let uv = (vec2<f32>(src) + vec2<f32>(0.5)) / vec2<f32>(f32(win.width), f32(win.height));
		c = textureSampleLevel(scene, linear, uv, 0.0).rgb;
	}
	if (win.srgb == 1u) {
		// an sRGB texture reads as linear: its stored bytes, as the page shows them, are the encoded values
		c = select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3<f32>(0.0031308));
	}
	let ld = vec2<i32>(textureDimensions(layer)) - vec2<i32>(1);
	let l = textureLoad(layer, clamp(at, vec2<i32>(0), ld), 0);
	return vec4<f32>(c * (1.0 - l.a) + l.rgb, 1.0);
}
"#;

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
