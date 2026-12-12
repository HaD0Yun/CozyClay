//! A frame's picture put on a surface that is shown as it is drawn (the page's WebGPU canvas, a window's surface):
//! what the read-back path does on the CPU after `color_texture` (rows flipped to top first, the overlays laid on,
//! the shown window cut out and put where the main pane lies) done by one draw on the GPU, so no pixel comes back to
//! the CPU.
//!
//! The picture texture holds RGBA8 bytes in GL's row order (`color_texture`). The overlays come as one layer
//! (`graph::overlays::layer`): what `graph::overlays::compose` lays on the picture, laid on a transparent picture of
//! their bounding box, which holds premultiplied colour; laying that layer on the picture is the same "over" the
//! read-back path does overlay by overlay. The target takes premultiplied colour (a canvas configured
//! "premultiplied"); pixels outside the shown window are left transparent, as the page's 2D canvas left them.
use crate::frame::GpuError;
use crate::Gpu;
use std::collections::HashMap;

/// The overlays of a frame laid on a transparent picture of their bounding box: `x`, `y` its top left corner in the
/// drawn picture (rows top first), `rgba` premultiplied, rows top first.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
	pub x: u32,
	pub y: u32,
	pub width: u32,
	pub height: u32,
	pub rgba: Vec<u8>,
}

/// Where the picture goes: the window of the drawn picture that is shown (`window`: x, y, width, height in the drawn
/// picture's pixels, rows top first) and the target pixel its top left corner lands on (`at`, may be negative).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
	pub window: [u32; 4],
	pub at: [i32; 2],
}

/// The pixels of a target of `size` the window covers, as a scissor rectangle (x, y, width, height), or none.
pub fn covered(place: &Placement, size: (u32, u32)) -> Option<[u32; 4]> {
	let x0 = place.at[0].max(0) as i64;
	let y0 = place.at[1].max(0) as i64;
	let x1 = (place.at[0] as i64 + place.window[2] as i64).min(size.0 as i64);
	let y1 = (place.at[1] as i64 + place.window[3] as i64).min(size.1 as i64);
	(x1 > x0 && y1 > y0).then(|| [x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32])
}

const WGSL: &str = r#"
struct Place {
	// shown window in the drawn picture: x, y, width, height
	window: vec4<i32>,
	// target pixel of the window's top left; the drawn picture's width and height
	at: vec4<i32>,
	// the overlay layer in the drawn picture: x, y, width, height (width 0: none)
	layer: vec4<i32>,
};
@group(0) @binding(0) var<uniform> place: Place;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var layer: texture_2d<f32>;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
	let x = f32((i << 1u) & 2u);
	let y = f32(i & 2u);
	return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

@fragment fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
	let q = vec2<i32>(floor(at.xy)) - place.at.xy;
	if (q.x < 0 || q.y < 0 || q.x >= place.window.z || q.y >= place.window.w) {
		return vec4<f32>(0.0);
	}
	let s = q + place.window.xy;
	if (s.x >= place.at.z || s.y >= place.at.w) {
		return vec4<f32>(0.0);
	}
	// GL's row order: the drawn picture's top row is the texture's last
	var c = textureLoad(picture, vec2<i32>(s.x, place.at.w - 1 - s.y), 0);
	let l = s - place.layer.xy;
	if (l.x >= 0 && l.y >= 0 && l.x < place.layer.z && l.y < place.layer.w) {
		let o = textureLoad(layer, l, 0);
		c = vec4<f32>(o.rgb + c.rgb * (1.0 - o.a), o.a + c.a * (1.0 - o.a));
	}
	return vec4<f32>(c.rgb * c.a, c.a);
}
"#;

/// What presenting keeps from one frame to the next on one device: the pipelines by target format, the layout, the
/// placement's uniform and the overlay texture (grown when a layer needs more).
pub struct Presenter {
	device: wgpu::Device,
	module: wgpu::ShaderModule,
	layout: wgpu::BindGroupLayout,
	pipeline_layout: wgpu::PipelineLayout,
	pipelines: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
	uniform: wgpu::Buffer,
	overlay: (wgpu::Texture, u32, u32),
}

impl Presenter {
	pub fn new(gpu: &Gpu) -> Presenter {
		let d = &gpu.device;
		let module = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("present"), source: wgpu::ShaderSource::Wgsl(WGSL.into()) });
		let texture = |binding: u32| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None };
		let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
			label: Some("present"),
			entries: &[wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }, texture(1), texture(2)],
		});
		let pipeline_layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("present"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
		let uniform = d.create_buffer(&wgpu::BufferDescriptor { label: Some("present place"), size: 48, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
		let overlay = (overlay_texture(d, 1, 1), 1, 1);
		Presenter { device: d.clone(), module, layout, pipeline_layout, pipelines: HashMap::new(), uniform, overlay }
	}

	fn pipeline(&mut self, format: wgpu::TextureFormat) -> &wgpu::RenderPipeline {
		let (d, module, layout) = (&self.device, &self.module, &self.pipeline_layout);
		self.pipelines.entry(format).or_insert_with(|| {
			d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
				label: Some("present"),
				layout: Some(layout),
				vertex: wgpu::VertexState { module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
				fragment: Some(wgpu::FragmentState { module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
				primitive: Default::default(),
				depth_stencil: None,
				multisample: Default::default(),
				multiview_mask: None,
				cache: None,
			})
		})
	}

	/// Draws `picture` (RGBA8 unorm, GL rows, `drawn` pixels) with `layer` laid on into `target` (a view of a texture
	/// of `format` and `size`), the window placed by `place`; the rest of the target is cleared to transparent.
	#[allow(clippy::too_many_arguments)]
	pub fn present(&mut self, gpu: &Gpu, picture: &wgpu::Texture, drawn: (u32, u32), layer: Option<&Layer>, place: Placement, target: &wgpu::TextureView, format: wgpu::TextureFormat, size: (u32, u32)) -> Result<(), GpuError> {
		if picture.format() != wgpu::TextureFormat::Rgba8Unorm {
			return Err(GpuError(format!("a picture of {:?} is not presented (RGBA8 only)", picture.format())));
		}
		let layer = layer.filter(|l| l.width > 0 && l.height > 0 && l.rgba.len() == (l.width * l.height * 4) as usize);
		if let Some(l) = layer {
			if l.width > self.overlay.1 || l.height > self.overlay.2 {
				let (w, h) = (l.width.max(self.overlay.1), l.height.max(self.overlay.2));
				self.overlay.0.destroy();
				self.overlay = (overlay_texture(&gpu.device, w, h), w, h);
			}
			gpu.queue.write_texture(
				self.overlay.0.as_image_copy(),
				&l.rgba,
				wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(l.width * 4), rows_per_image: Some(l.height) },
				wgpu::Extent3d { width: l.width, height: l.height, depth_or_array_layers: 1 },
			);
		}
		let (lx, ly, lw, lh) = layer.map_or((0, 0, 0, 0), |l| (l.x as i32, l.y as i32, l.width as i32, l.height as i32));
		let words: [i32; 12] = [place.window[0] as i32, place.window[1] as i32, place.window[2] as i32, place.window[3] as i32, place.at[0], place.at[1], drawn.0 as i32, drawn.1 as i32, lx, ly, lw, lh];
		gpu.queue.write_buffer(&self.uniform, 0, &words.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>());
		let picture_view = picture.create_view(&Default::default());
		let overlay_view = self.overlay.0.create_view(&Default::default());
		let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: Some("present"),
			layout: &self.layout,
			entries: &[
				wgpu::BindGroupEntry { binding: 0, resource: self.uniform.as_entire_binding() },
				wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&picture_view) },
				wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&overlay_view) },
			],
		});
		let scissor = covered(&place, size);
		let pipeline = self.pipeline(format).clone();
		let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("present") });
		{
			let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("present"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: target, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
				depth_stencil_attachment: None,
				timestamp_writes: None,
				occlusion_query_set: None,
				multiview_mask: None,
			});
			if let Some([x, y, w, h]) = scissor {
				pass.set_scissor_rect(x, y, w, h);
				pass.set_pipeline(&pipeline);
				pass.set_bind_group(0, &bind, &[]);
				pass.draw(0..3, 0..1);
			}
		}
		gpu.queue.submit([enc.finish()]);
		Ok(())
	}
}

fn overlay_texture(d: &wgpu::Device, width: u32, height: u32) -> wgpu::Texture {
	d.create_texture(&wgpu::TextureDescriptor {
		label: Some("present overlays"),
		size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
		mip_level_count: 1,
		sample_count: 1,
		dimension: wgpu::TextureDimension::D2,
		format: wgpu::TextureFormat::Rgba8Unorm,
		usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
		view_formats: &[],
	})
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The read-back path's picture on the CPU (rows flipped, layer laid "over", the window cut and placed on a
	/// transparent target, premultiplied as the target takes it), to hold the GPU's against.
	fn on_cpu(gl_rows: &[u8], drawn: (u32, u32), layer: Option<&Layer>, place: Placement, size: (u32, u32)) -> Vec<u8> {
		let mut out = vec![0u8; (size.0 * size.1 * 4) as usize];
		for ty in 0..size.1 as i64 {
			for tx in 0..size.0 as i64 {
				let (qx, qy) = (tx - place.at[0] as i64, ty - place.at[1] as i64);
				if qx < 0 || qy < 0 || qx >= place.window[2] as i64 || qy >= place.window[3] as i64 {
					continue;
				}
				let (sx, sy) = (qx + place.window[0] as i64, qy + place.window[1] as i64);
				if sx >= drawn.0 as i64 || sy >= drawn.1 as i64 {
					continue;
				}
				let i = (((drawn.1 as i64 - 1 - sy) * drawn.0 as i64 + sx) * 4) as usize;
				let mut c: [f32; 4] = std::array::from_fn(|k| gl_rows[i + k] as f32 / 255.0);
				if let Some(l) = layer {
					let (lx, ly) = (sx - l.x as i64, sy - l.y as i64);
					if lx >= 0 && ly >= 0 && lx < l.width as i64 && ly < l.height as i64 {
						let j = ((ly * l.width as i64 + lx) * 4) as usize;
						let o: [f32; 4] = std::array::from_fn(|k| l.rgba[j + k] as f32 / 255.0);
						c = [o[0] + c[0] * (1.0 - o[3]), o[1] + c[1] * (1.0 - o[3]), o[2] + c[2] * (1.0 - o[3]), o[3] + c[3] * (1.0 - o[3])];
					}
				}
				let t = ((ty * size.0 as i64 + tx) * 4) as usize;
				for k in 0..3 {
					out[t + k] = (c[k] * c[3] * 255.0).round() as u8;
				}
				out[t + 3] = (c[3] * 255.0).round() as u8;
			}
		}
		out
	}

	#[test]
	fn the_gpu_puts_the_picture_where_the_read_back_path_put_it() {
		let gpu = match Gpu::headless() {
			Ok(g) => g,
			Err(_) => return,
		};
		let drawn = (37u32, 23u32);
		// opaque picture bytes, and a transparent corner
		let mut gl_rows: Vec<u8> = (0..drawn.0 * drawn.1 * 4).map(|i| if i % 4 == 3 { 255 } else { (i * 31 % 253) as u8 }).collect();
		gl_rows[3] = 128;
		let tex = gpu.device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: drawn.0, height: drawn.1, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, view_formats: &[] });
		gpu.queue.write_texture(tex.as_image_copy(), &gl_rows, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(drawn.0 * 4), rows_per_image: Some(drawn.1) }, wgpu::Extent3d { width: drawn.0, height: drawn.1, depth_or_array_layers: 1 });
		// a premultiplied layer of 5 x 4 at (6, 3)
		let rgba: Vec<u8> = (0..5 * 4).flat_map(|i| { let a = (i * 13 % 256) as u8; [a / 2, a / 3, a, a] }).collect();
		let layer = Layer { x: 6, y: 3, width: 5, height: 4, rgba };
		let size = (40u32, 30u32);
		let target = gpu.device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[] });
		let mut p = Presenter::new(&gpu);
		for place in [Placement { window: [0, 0, 37, 23], at: [0, 0] }, Placement { window: [2, 1, 30, 20], at: [5, 7] }, Placement { window: [4, 2, 40, 30], at: [-3, -2] }] {
			for l in [None, Some(&layer)] {
				p.present(&gpu, &tex, drawn, l, place, &target.create_view(&Default::default()), wgpu::TextureFormat::Rgba8Unorm, size).unwrap();
				let got = gpu.read_rgba(&target, size.0, size.1);
				let want = on_cpu(&gl_rows, drawn, l, place, size);
				let worst = got.iter().zip(&want).map(|(a, b)| (*a as i32 - *b as i32).abs()).max().unwrap();
				assert!(worst <= 1, "{place:?} layer {}: worst {worst}", l.is_some());
				// where the layer is not, an opaque picture's bytes are its own
				if l.is_none() && place.at == [0, 0] {
					let i = ((22 - 5) * 37 + 9) * 4;
					assert_eq!(&got[((5 * 40 + 9) * 4) as usize..((5 * 40 + 9) * 4 + 4) as usize], &gl_rows[i as usize..i as usize + 4]);
				}
			}
		}
		// a picture of another format is not presented
		let half = gpu.device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: 4, height: 4, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba16Float, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] });
		assert!(p.present(&gpu, &half, (4, 4), None, Placement { window: [0, 0, 4, 4], at: [0, 0] }, &target.create_view(&Default::default()), wgpu::TextureFormat::Rgba8Unorm, size).is_err());
	}

	#[test]
	fn the_window_is_clipped_to_the_target() {
		let p = Placement { window: [0, 0, 100, 50], at: [10, 20] };
		assert_eq!(covered(&p, (64, 64)), Some([10, 20, 54, 44]));
		let p = Placement { window: [5, 5, 30, 30], at: [-10, -5] };
		assert_eq!(covered(&p, (64, 64)), Some([0, 0, 20, 25]));
		let p = Placement { window: [0, 0, 10, 10], at: [70, 0] };
		assert_eq!(covered(&p, (64, 64)), None);
	}
}
