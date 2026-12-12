//! Slot `effects` of the pass graph. Owner: lane bind-effects (PORT-BIND.md).
//!
//! The JS original: `src/effects/effect-meshes.js` (the two instanced meshes, their premultiplied blending), drawn by
//! three in the scene's transparent list. Here: every effect mesh of the list (an item whose material is the program
//! "effects/particles" or "effects/ribbons", `effect_meshes`) is drawn into the scene's colour after the scene pass
//! (`f.scene`: into the multisampled colour when there is one, resolved to `color`; the scene's depth loaded and
//! tested, not written), with program slot 4's WGSL (graph/effect_programs.rs) and its own pipeline, blended One,
//! OneMinusSrcAlpha on colour and alpha as the JS's `CustomBlending`. A transparent double-sided material is drawn
//! back faces first, then front faces (three's two passes). The effect meshes are drawn in the order three lists
//! them (order.rs), after every other item of the scene: three sorts them with the scene's other transparent items
//! (renderOrder 5); a transparent item three would draw after them is drawn before them here (port/bind-effects.md).
//!
//! The device draws an effect mesh only in the depth pass (its own distance, `passDepth`), never in the colour
//! picture: it names it in `GpuRenderer::skipped`, and this pass takes the name off when it drew the mesh.
use super::effect_programs::{self, PARTICLES, RIBBONS};
use super::Frame;
use crate::device::GpuRenderer;
use crate::frame::*;
use crate::order::{self, m64};
use std::cell::RefCell;
use std::collections::HashMap;
use wgpu::util::DeviceExt;

/// What the pass keeps on a device between frames: layouts, the module, pipelines by (format, samples, cull, depth
/// test), the atlas with its mipmaps.
struct Kept {
	device: wgpu::Device,
	frame: wgpu::BindGroupLayout,
	empty: wgpu::BindGroupLayout,
	material: wgpu::BindGroupLayout,
	lights: wgpu::BindGroupLayout,
	layout: wgpu::PipelineLayout,
	module: wgpu::ShaderModule,
	pipelines: HashMap<(wgpu::TextureFormat, u32, u8, bool), wgpu::RenderPipeline>,
	atlas: wgpu::TextureView,
	sampler: wgpu::Sampler,
}

thread_local! {
	static KEPT: RefCell<Vec<Kept>> = const { RefCell::new(Vec::new()) };
}

/// The module of the pass: the device's prelude, the output tail, the lights' group and slot 4's body.
fn source() -> String {
	format!("{}{}{}{}", crate::device::PRELUDE, crate::output::WGSL, crate::device::LIGHTS_PRELUDE, effect_programs::wgsl(4).unwrap_or(""))
}

fn kept(gpu: &crate::Gpu) -> Kept {
	let d = &gpu.device;
	let entry = |binding: u32, visibility: wgpu::ShaderStages, ty: wgpu::BindingType| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
	let uniform = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
	let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
	let frame = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("effects frame"), entries: &[entry(0, vf, uniform)] });
	let empty = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("effects object"), entries: &[] });
	let tex = wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
	let material = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
		label: Some("effects material"),
		entries: &[entry(0, vf, uniform), entry(1, vf, tex), entry(2, vf, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)), entry(3, vf, tex)],
	});
	let fs = wgpu::ShaderStages::FRAGMENT;
	let lights = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
		label: Some("effects lights"),
		entries: &[entry(0, fs, uniform), entry(1, fs, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None })],
	});
	let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("effects"), bind_group_layouts: &[Some(&frame), Some(&empty), Some(&material), Some(&lights)], immediate_size: 0 });
	let module = d.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("effects"), source: wgpu::ShaderSource::Wgsl(source().into()) });
	// the puff atlas with three's mipmaps (LinearMipmapLinearFilter, generateMipmaps), rows as the JS buffer holds them
	let mips = crate::effect_meshes::atlas_mips();
	let mut bytes = vec![];
	for (_, m) in &mips {
		bytes.extend_from_slice(m);
	}
	let atlas = d.create_texture_with_data(
		&gpu.queue,
		&wgpu::TextureDescriptor { label: Some("puff atlas"), size: wgpu::Extent3d { width: 128, height: 128, depth_or_array_layers: 1 }, mip_level_count: mips.len() as u32, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] },
		wgpu::util::TextureDataOrder::MipMajor,
		&bytes,
	);
	let sampler = d.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, mipmap_filter: wgpu::MipmapFilterMode::Linear, ..Default::default() });
	Kept { device: d.clone(), frame, empty, material, lights, layout, module, pipelines: HashMap::new(), atlas: atlas.create_view(&Default::default()), sampler }
}

impl Kept {
	fn pipeline(&mut self, format: wgpu::TextureFormat, samples: u32, cull: u8, depth_test: bool) -> &wgpu::RenderPipeline {
		let key = (format, samples, cull, depth_test);
		if !self.pipelines.contains_key(&key) {
			let premultiplied = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add };
			let p = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
				label: Some("effects"),
				layout: Some(&self.layout),
				vertex: wgpu::VertexState { module: &self.module, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
				fragment: Some(wgpu::FragmentState { module: &self.module, entry_point: Some("fs_main"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState { color: premultiplied, alpha: premultiplied }), write_mask: wgpu::ColorWrites::ALL })] }),
				primitive: wgpu::PrimitiveState {
					topology: wgpu::PrimitiveTopology::TriangleList,
					strip_index_format: None,
					// the device's row order (clip y mirrored): three's counter-clockwise front is clockwise here
					front_face: wgpu::FrontFace::Cw,
					cull_mode: match cull {
						1 => Some(wgpu::Face::Back),
						2 => Some(wgpu::Face::Front),
						_ => None,
					},
					unclipped_depth: false,
					polygon_mode: wgpu::PolygonMode::Fill,
					conservative: false,
				},
				depth_stencil: Some(wgpu::DepthStencilState {
					format: wgpu::TextureFormat::Depth32Float,
					depth_write_enabled: Some(false),
					depth_compare: Some(if depth_test { wgpu::CompareFunction::LessEqual } else { wgpu::CompareFunction::Always }),
					stencil: Default::default(),
					bias: Default::default(),
				}),
				multisample: wgpu::MultisampleState { count: samples, mask: !0, alpha_to_coverage_enabled: false },
				multiview_mask: None,
				cache: None,
			});
			self.pipelines.insert(key, p);
		}
		&self.pipelines[&key]
	}
}

/// The device's frame uniform for the colour picture (device.rs `frame_uniform` on the canvas-like target).
fn frame_bytes(list: &DrawList, view: &order::M, target: Target) -> Vec<u8> {
	let proj = order::projection_matrix(&list.camera.projection);
	let mut o = Vec::with_capacity(272);
	let m4 = |o: &mut Vec<u8>, m: &order::M| {
		for x in m {
			o.extend_from_slice(&(*x as f32).to_le_bytes());
		}
	};
	m4(&mut o, view);
	m4(&mut o, &proj);
	m4(&mut o, &m64(&list.camera.world));
	for x in [list.camera.world[12], list.camera.world[13], list.camera.world[14], 1.0, target.width as f32, target.height as f32, list.look.pixel_ratio, 0.0] {
		o.extend_from_slice(&x.to_le_bytes());
	}
	// stage-finish.js sets the renderer's tone mapping to the look's (`renderer.toneMapping = look.tone`) and its
	// exposure to the stage's times the look's before it draws the scene; the effect programs tone map themselves
	// (`#include <tonemapping_fragment>` in effectOut), so under a finish look they take its curve and exposure
	let (tone, exposure) = finish_tone(list);
	let tm = tone;
	let srgb = list.look.srgb_output as u32;
	let (kind, near, far, density, color) = match list.look.fog {
		Some(Fog::Linear { color, near, far }) => (1u32, near, far, 0.0, color),
		Some(Fog::Exp2 { color, density }) => (2u32, 0.0, 0.0, density, color),
		None => (0u32, 0.0, 0.0, 0.0, [0.0; 3]),
	};
	let color = if srgb == 1 { color.map(|c| crate::passes::linear_to_srgb_js(c as f64) as f32) } else { color };
	for x in [tm, srgb, kind, 0] {
		o.extend_from_slice(&x.to_le_bytes());
	}
	for x in [exposure, near, far, density, color[0], color[1], color[2], 1.0] {
		o.extend_from_slice(&x.to_le_bytes());
	}
	o
}

/// The tone curve (three's constant, `output::tone_mapping_number`) and exposure the effect programs draw with: the
/// list's own, or under a finish look whose pass says the list holds the stage's own tone (`beauty` false: the kernel's
/// lists, `finish::stage_pass`) the look's tone and the list's exposure times the look's (stage-finish.js
/// `renderer.toneMappingExposure = before.exposure * look.exposure`). A traced list holds the finish's already.
fn finish_tone(list: &DrawList) -> (u32, f32) {
	let own = (crate::output::tone_mapping_number(list.look.tone_mapping), list.look.exposure);
	let Some(pass) = list.look.passes.iter().find(|p| p.program == crate::finish::PASS_PROGRAM) else { return own };
	let param = |k: &str| pass.params.iter().find(|(n, _)| n == k).map(|(_, v)| v);
	if !matches!(param("beauty"), Some(Param::Bool(false))) {
		return own;
	}
	match (param("tone"), param("exposure")) {
		(Some(Param::Int(t)), Some(Param::Float(e))) => (*t as u32, list.look.exposure * e),
		(Some(Param::Int(t)), _) => (*t as u32, list.look.exposure),
		_ => own,
	}
}

/// An effect mesh of the list to draw in the colour picture: its item, material params, data texture and indices.
struct Mesh<'a> {
	item: usize,
	base: &'a MaterialBase,
	params: [[f32; 4]; 16],
	data: &'a Texture,
	indices: &'a [u32],
	particles: bool,
}

/// The effect meshes of `list` in the order three draws them (order.rs lists; an effect material is transparent).
fn meshes(list: &DrawList) -> Vec<Mesh<'_>> {
	let lists = order::lists(list, list.layer);
	let mut out = vec![];
	for e in lists.opaque.iter().chain(&lists.transmissive).chain(&lists.transparent) {
		let Some(Material::Program { base, program, uniforms }) = list.materials.get(e.material) else { continue };
		if program != PARTICLES && program != RIBBONS {
			continue;
		}
		if effect_programs::ufloat(uniforms, "passDepth", 0.0) > 0.5 {
			continue;
		}
		let Some(data) = effect_programs::utexture(uniforms, "instances").and_then(|t| list.textures.get(t.0 as usize)) else { continue };
		let Some(mesh) = list.meshes.get(list.items[e.item].mesh.0 as usize) else { continue };
		if mesh.indices.is_empty() {
			continue;
		}
		out.push(Mesh { item: e.item, base, params: effect_programs::params(program, base, uniforms, 1.0), data, indices: &mesh.indices, particles: program == PARTICLES });
	}
	out
}

pub fn run(r: &mut GpuRenderer, f: &mut Frame) -> Result<(), GpuError> {
	let list = f.list;
	let Some(scene) = f.scene.as_ref() else { return Ok(()) };
	// every effect material the device left to this pass is drawn here (one of no instances as nothing, as the JS's
	// count 0); one without its instance data keeps its own name in `skipped`
	r.skipped.retain(|(name, _)| !name.ends_with(effect_programs::EFFECTS_PASS));
	let todo = meshes(list);
	if todo.is_empty() {
		return Ok(());
	}
	let gpu = &r.gpu;
	let device = &gpu.device;
	let queue = &gpu.queue;
	let view = order::invert(&m64(&list.camera.world));
	let frame_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("effects frame"), contents: &frame_bytes(list, &view, f.target), usage: wgpu::BufferUsages::UNIFORM });
	let (info, data) = crate::device::light_records(list, &view);
	let info_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("effects light info"), contents: &info, usage: wgpu::BufferUsages::UNIFORM });
	let lights_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("effects lights"), contents: &data, usage: wgpu::BufferUsages::STORAGE });
	let (mut particles, mut quads) = (0usize, 0usize);
	KEPT.with(|k| -> Result<(), GpuError> {
		let mut k = k.borrow_mut();
		let at = match k.iter().position(|x| x.device == *device) {
			Some(i) => i,
			None => {
				k.push(kept(gpu));
				k.len() - 1
			}
		};
		let kept = &mut k[at];
		// pipelines first (the pass borrows them)
		for m in &todo {
			let cull = if m.base.side == Side::Double { [2u8, 1u8].to_vec() } else if m.base.side == Side::Back { vec![2] } else { vec![1] };
			for c in cull {
				kept.pipeline(scene.format, scene.samples, c, m.base.depth_test);
			}
		}
		let frame_bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("effects frame"), layout: &kept.frame, entries: &[wgpu::BindGroupEntry { binding: 0, resource: frame_buf.as_entire_binding() }] });
		let empty_bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &kept.empty, entries: &[] });
		let lights_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: Some("effects lights"),
			layout: &kept.lights,
			entries: &[wgpu::BindGroupEntry { binding: 0, resource: info_buf.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: lights_buf.as_entire_binding() }],
		});
		let mut draws = vec![];
		for m in &todo {
			let mut params = vec![0u8; 256];
			for (i, v) in m.params.iter().enumerate() {
				for (j, x) in v.iter().enumerate() {
					params[(i * 4 + j) * 4..(i * 4 + j) * 4 + 4].copy_from_slice(&x.to_le_bytes());
				}
			}
			let mbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("effects material"), contents: &params, usage: wgpu::BufferUsages::UNIFORM });
			// the data texture as the device uploads a list texture: rows flipped (frame rows are top first)
			let mut rows = m.data.rgba.clone();
			crate::measure::flip_rows(&mut rows, m.data.width, m.data.height);
			let tex = device.create_texture_with_data(
				queue,
				&wgpu::TextureDescriptor { label: Some("effect instances"), size: wgpu::Extent3d { width: m.data.width, height: m.data.height, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] },
				wgpu::util::TextureDataOrder::LayerMajor,
				&rows,
			);
			let tview = tex.create_view(&Default::default());
			let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
				label: Some("effects material"),
				layout: &kept.material,
				entries: &[
					wgpu::BindGroupEntry { binding: 0, resource: mbuf.as_entire_binding() },
					wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&kept.atlas) },
					wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&kept.sampler) },
					wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&tview) },
				],
			});
			let ib = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("effects indices"), contents: &m.indices.iter().flat_map(|i| i.to_le_bytes()).collect::<Vec<u8>>(), usage: wgpu::BufferUsages::INDEX });
			if m.particles {
				particles += m.indices.len() / 6;
			} else {
				quads += m.indices.len() / 6;
			}
			let _ = m.item;
			draws.push((bg, ib, m.indices.len() as u32, m.base.side, m.base.depth_test));
		}
		let color_view = scene.color.create_view(&Default::default());
		let msaa_view = scene.msaa.as_ref().map(|t| t.create_view(&Default::default()));
		let depth_view = scene.depth.create_view(&Default::default());
		let mut enc = device.create_command_encoder(&Default::default());
		{
			let (target, resolve_target) = match &msaa_view {
				Some(m) => (m, Some(&color_view)),
				None => (&color_view, None),
			};
			let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("effects"),
				color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: target, depth_slice: None, resolve_target, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
				depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &depth_view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }), stencil_ops: None }),
				timestamp_writes: None,
				occlusion_query_set: None,
				multiview_mask: None,
			});
			pass.set_bind_group(0, &frame_bg, &[]);
			pass.set_bind_group(1, &empty_bg, &[]);
			pass.set_bind_group(3, &lights_bg, &[]);
			for (bg, ib, n, side, depth_test) in &draws {
				pass.set_bind_group(2, bg, &[]);
				pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
				// three's renderObject: a transparent double-sided material draws its back faces, then its front faces
				let culls: &[u8] = match side {
					Side::Double => &[2, 1],
					Side::Back => &[2],
					Side::Front => &[1],
				};
				for c in culls {
					pass.set_pipeline(&kept.pipelines[&(scene.format, scene.samples, *c, *depth_test)]);
					pass.draw_indexed(0..*n, 0, 0..1);
				}
			}
		}
		queue.submit([enc.finish()]);
		Ok(())
	})?;
	f.log.push(("effects", format!("effects pass drew {particles} particles and {quads} ribbon quads")));
	Ok(())
}
