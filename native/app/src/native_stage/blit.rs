//! Present a possibly scaled 3D drawing with full-resolution editor overlays.
use cc_gpu::present::{Layer, LayerTexture};
use cc_gpu::Gpu;
use cc_viewport::paint::Frame;

pub(super) struct Picture {
	pub texture: cc_gpu::kept::Picture,
	pub layer: Option<Layer>,
	pub frame: Frame,
	pub viewport: [f32; 4],
}

pub(super) struct Blit {
	pipeline: Option<(wgpu::RenderPipeline, wgpu::TextureFormat)>,
	sampler: wgpu::Sampler,
	window: wgpu::Buffer,
	overlay: LayerTexture,
}

impl Blit {
	pub(super) fn new(device: &wgpu::Device) -> Self {
		let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, ..Default::default() });
		let window = device.create_buffer(&wgpu::BufferDescriptor {
			label: Some("stage window"),
			size: 48,
			usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
			mapped_at_creation: false,
		});
		Self { pipeline: None, sampler, window, overlay: LayerTexture::new(device) }
	}

	pub(super) fn draw(&mut self, gpu: &Gpu, view: &wgpu::TextureView, format: wgpu::TextureFormat, picture: Option<&Picture>) {
		let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("stage") });
		let blit = picture.map(|p| (self.prepare(gpu, &mut enc, p, format), p.viewport));
		{
			let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("stage"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment {
					view,
					depth_slice: None,
					resolve_target: None,
					ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
				})],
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
		gpu.queue.submit([enc.finish()]);
	}

	/// The blit's pipeline and bindings: the colour texture (sampled as drawn, or copied when the renderer's texture
	/// cannot be sampled), the overlay layer, and where the shown window lies.
	fn prepare(
		&mut self,
		gpu: &Gpu,
		enc: &mut wgpu::CommandEncoder,
		picture: &Picture,
		format: wgpu::TextureFormat,
	) -> (wgpu::RenderPipeline, wgpu::BindGroup) {
		let tex = &picture.texture;
		let device = &gpu.device;
		let scene_view = if tex.usage().contains(wgpu::TextureUsages::TEXTURE_BINDING) {
			tex.create_view(&Default::default())
		} else {
			let copy = device.create_texture(&wgpu::TextureDescriptor {
				label: Some("stage scene"),
				size: tex.size(),
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: tex.format(),
				usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
				view_formats: &[],
			});
			enc.copy_texture_to_texture(tex.as_image_copy(), copy.as_image_copy(), tex.size());
			copy.create_view(&Default::default())
		};
		let bounds = self.overlay.upload(gpu, picture.layer.as_ref());
		let pipe = self.pipeline(device, format);
		let [x, y, _, _] = picture.viewport;
		let u = window_uniform(picture.frame, tex.format().is_srgb(), [x, y], bounds);
		gpu.queue.write_buffer(&self.window, 0, u.map(u32::to_le_bytes).as_flattened());
		let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: Some("stage"),
			layout: &pipe.get_bind_group_layout(0),
			entries: &[
				wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&scene_view) },
				wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(self.overlay.view()) },
				wgpu::BindGroupEntry { binding: 2, resource: self.window.as_entire_binding() },
				wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.sampler) },
			],
		});
		(pipe, bind)
	}

	fn pipeline(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
		if let Some((p, f)) = &self.pipeline {
			if *f == format {
				return p.clone();
			}
		}
		let module =
			device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("stage"), source: wgpu::ShaderSource::Wgsl(BLIT_WGSL.into()) });
		let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
			label: Some("stage"),
			layout: None,
			vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
			fragment: Some(wgpu::FragmentState {
				module: &module,
				entry_point: Some("fs"),
				compilation_options: Default::default(),
				targets: &[Some(format.into())],
			}),
			primitive: Default::default(),
			depth_stencil: None,
			multisample: Default::default(),
			multiview_mask: None,
			cache: None,
		});
		self.pipeline = Some((pipe.clone(), format));
		pipe
	}
}

/// The blit's uniform: the shown window's corner in the drawn target, the drawn height (for the row flip), whether the
/// colour texture is sRGB (read as linear, encoded again), and the viewport and overlay corners.
fn window_uniform(frame: Frame, srgb: bool, origin: [f32; 2], bounds: [i32; 4]) -> [u32; 12] {
	let [x, y, w, h] = bounds.map(|v| v as u32);
	[frame.x, frame.y, frame.drawn.height, srgb as u32, origin[0] as u32, origin[1] as u32, frame.drawn.width, 0, x, y, w, h]
}

/// One triangle over the viewport; each fragment reads its pixel of the shown window: the colour texture's rows are
/// GL's (bottom first), the overlay layer's top first. The layer holds the overlays blended over transparent black, so
/// over the picture it is `picture * (1 - a) + layer` (the page's `compose` over the picture, up to rounding).
const BLIT_WGSL: &str = r#"
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var layer: texture_2d<f32>;
struct Window { x: u32, y: u32, height: u32, srgb: u32, ox: u32, oy: u32, width: u32, pad: u32, bounds: vec4<i32> };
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
	let offset = at - win.bounds.xy;
	if (all(offset >= vec2<i32>(0)) && all(offset < win.bounds.zw)) {
		let l = textureLoad(layer, offset, 0);
		c = c * (1.0 - l.a) + l.rgb;
	}
	return vec4<f32>(c, 1.0);
}
"#;

#[cfg(test)]
#[path = "blit_tests.rs"]
mod tests;
