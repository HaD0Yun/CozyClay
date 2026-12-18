//! Headless proof: one triangle drawn by the GPU, read back, written as a binary PPM, checked by its pixels.
//! `cargo run -j 2 -p cc-gpu --example triangle -- out.ppm`
use cc_gpu::Gpu;

const SHADER: &str = r#"
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
	var p = array<vec2<f32>, 3>(vec2(-0.5, -0.5), vec2(0.5, -0.5), vec2(0.0, 0.5));
	return vec4(p[i], 0.0, 1.0);
}
@fragment fn fs() -> @location(0) vec4<f32> { return vec4(1.0, 0.5, 0.0, 1.0); }
"#;

fn main() {
	let out = std::env::args().nth(1).unwrap_or_else(|| "triangle.ppm".into());
	let gpu = Gpu::headless().expect("device");
	let (w, h) = (64u32, 64u32);
	let tex = gpu.device.create_texture(&wgpu::TextureDescriptor {
		label: Some("target"),
		size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
		mip_level_count: 1,
		sample_count: 1,
		dimension: wgpu::TextureDimension::D2,
		format: wgpu::TextureFormat::Rgba8Unorm,
		usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
		view_formats: &[],
	});
	let view = tex.create_view(&Default::default());
	let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
		label: None,
		source: wgpu::ShaderSource::Wgsl(SHADER.into()),
	});
	let pipe = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
		label: None,
		layout: None,
		vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
		fragment: Some(wgpu::FragmentState {
			module: &module,
			entry_point: Some("fs"),
			compilation_options: Default::default(),
			targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())],
		}),
		primitive: Default::default(),
		depth_stencil: None,
		multisample: Default::default(),
		multiview_mask: None,
		cache: None,
	});
	let mut enc = gpu.device.create_command_encoder(&Default::default());
	{
		let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
			label: None,
			color_attachments: &[Some(wgpu::RenderPassColorAttachment {
				view: &view,
				depth_slice: None,
				resolve_target: None,
				ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
			})],
			depth_stencil_attachment: None,
			timestamp_writes: None,
			occlusion_query_set: None,
			multiview_mask: None,
		});
		pass.set_pipeline(&pipe);
		pass.draw(0..3, 0..1);
	}
	gpu.queue.submit([enc.finish()]);
	let px = gpu.read_rgba(&tex, w, h);
	let lit = px.chunks(4).filter(|p| p[0] == 255 && p[1] >= 127 && p[1] <= 128 && p[2] == 0).count();
	let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
	for p in px.chunks(4) {
		ppm.extend_from_slice(&p[..3]);
	}
	std::fs::write(&out, ppm).expect("write");
	let i = gpu.info();
	println!("{{\"backend\":\"{}\",\"adapter\":\"{}\",\"driver\":\"{}\",\"lit\":{lit},\"of\":{},\"out\":\"{out}\"}}", i.backend, i.name, i.driver, w * h);
	// A triangle of half width and height covers 1/8 of the frame: 512 of 4,096 pixels, give or take its edges.
	assert!(lit > 400 && lit < 620, "triangle pixels {lit}");
}
