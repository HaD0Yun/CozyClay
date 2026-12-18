//! Shrink full-resolution colour textures directly into one bottom-up RGBA8 sheet.
//! The integer regions and rounding match cc-viewport's box_downscale_rgba.
use crate::{device::GpuRenderer, Gpu};
use wgpu::util::DeviceExt;

const FILTER: &str = r#"
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var<uniform> tile: vec2<u32>;

@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment fn fs(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let pixel = vec2<u32>(at.xy) % tile;
    let size = textureDimensions(picture);
    let lo = pixel * size / tile;
    let hi = max(lo + 1u, (pixel + 1u) * size / tile);
    var sum = vec4<u32>(0u);
    for (var y = lo.y; y < hi.y; y++) {
        for (var x = lo.x; x < hi.x; x++) {
            let c = textureLoad(picture, vec2<u32>(x, y), 0);
            sum += vec4<u32>(c * 255.0 + 0.5);
        }
    }
    let n = (hi.x - lo.x) * (hi.y - lo.y);
    return vec4<f32>((sum + n / 2u) / n) / 255.0;
}
"#;

pub struct Sheet {
	pub texture: wgpu::Texture,
	pipeline: wgpu::RenderPipeline,
	size: wgpu::Buffer,
	tile: [u32; 2],
	columns: u32,
}

impl Sheet {
	pub fn new(renderer: &mut GpuRenderer, tile: [u32; 2], columns: u32, rows: u32) -> Sheet {
		let d = &renderer.gpu.device;
		let label = Some("preview sheet");
		let format = wgpu::TextureFormat::Rgba8Unorm;
		let texture = d.create_texture(&wgpu::TextureDescriptor {
			label,
			size: wgpu::Extent3d { width: tile[0] * columns, height: tile[1] * rows, depth_or_array_layers: 1 },
			mip_level_count: 1,
			sample_count: 1,
			dimension: wgpu::TextureDimension::D2,
			format,
			usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
			view_formats: &[],
		});
		let pipeline = renderer.sheet_pipeline.get_or_insert_with(|| {
			let module = &d.create_shader_module(wgpu::ShaderModuleDescriptor { label, source: wgpu::ShaderSource::Wgsl(FILTER.into()) });
			d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
				label,
				layout: None,
				vertex: wgpu::VertexState { module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
				fragment: Some(wgpu::FragmentState { module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(format.into())] }),
				primitive: Default::default(),
				depth_stencil: None,
				multisample: Default::default(),
				multiview_mask: None,
				cache: None,
			})
		});
		let bytes = [tile[0].to_le_bytes(), tile[1].to_le_bytes()];
		let size = d.create_buffer_init(&wgpu::util::BufferInitDescriptor { label, contents: bytes.as_flattened(), usage: wgpu::BufferUsages::UNIFORM });
		Sheet { texture, pipeline: pipeline.clone(), size, tile, columns }
	}

	/// Append in reading order. The first pass clears unused cells to opaque black.
	pub fn place(&self, gpu: &Gpu, index: u32, picture: &wgpu::Texture) {
		let label = Some("preview tile");
		let [width, height] = self.tile;
		let x = index % self.columns * width;
		let y = self.texture.height() - (index / self.columns + 1) * height;
		let source = picture.create_view(&Default::default());
		let target = self.texture.create_view(&Default::default());
		let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
			label,
			layout: &self.pipeline.get_bind_group_layout(0),
			entries: &[
				wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&source) },
				wgpu::BindGroupEntry { binding: 1, resource: self.size.as_entire_binding() },
			],
		});
		let mut enc = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label });
		{
			let load = if index == 0 { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load };
			let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
				label,
				color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &target, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })],
				..Default::default()
			});
			pass.set_scissor_rect(x, y, width, height);
			pass.set_pipeline(&self.pipeline);
			pass.set_bind_group(0, &group, &[]);
			pass.draw(0..3, 0..1);
		}
		gpu.queue.submit([enc.finish()]);
	}
}

#[cfg(test)]
#[test]
fn filters_non_integral_tiles_and_preserves_blank_cells() {
	let Ok(gpu) = Gpu::headless() else { return };
	let mut renderer = GpuRenderer::new(gpu);
	let sheet = Sheet::new(&mut renderer, [2, 2], 2, 2);
	let gpu = &renderer.gpu;
	// A 5x3 source covers regions of 2x1, 3x1, 2x2 and 3x2. Include a
	// half-byte mean, different alpha values and a zero-alpha first pixel.
	let row = |n: u8| [n, 255 - n, 0, n];
	for i in 0..3 {
		let pixels = (0..15).map(|n| row((n + 20 * i) as u8)).collect::<Vec<_>>();
		let picture = gpu.device.create_texture_with_data(
			&gpu.queue,
			&wgpu::TextureDescriptor {
				label: None,
				size: wgpu::Extent3d { width: 5, height: 3, depth_or_array_layers: 1 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: wgpu::TextureDimension::D2,
				format: wgpu::TextureFormat::Rgba8Unorm,
				usage: wgpu::TextureUsages::TEXTURE_BINDING,
				view_formats: &[],
			},
			wgpu::util::TextureDataOrder::LayerMajor,
			pixels.as_flattened(),
		);
		sheet.place(gpu, i, &picture);
		picture.destroy();
	}
	let data = gpu.read_rgba(&sheet.texture, 4, 4);
	for (i, pixel) in data.chunks_exact(4).enumerate() {
		let (x, y) = (i % 4, i / 4);
		let index = (1 - y / 2) * 2 + x / 2;
		let mean = [0.5, 3., 8., 10.5][y % 2 * 2 + x % 2] + (20 * index) as f64;
		let expected = if index == 3 { [0, 0, 0, 255] } else { [mean.round() as u8, (255. - mean).round() as u8, 0, mean.round() as u8] };
		assert_eq!(pixel, expected, "at {x}, {y}");
	}
}
