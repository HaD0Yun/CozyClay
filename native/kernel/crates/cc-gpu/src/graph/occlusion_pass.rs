//! Slot `occlusion` of the pass graph. Owner: lane bind-finish (PORT-BIND.md).
//!
//! stage-occlusion.js `installOcclusion`'s hook after the beauty draw, when the list carries its pass ([`PROGRAM`],
//! param `strength`: the stage look's `ao`, put on while ao > 0, stage-sky.jsx) and no finish look silences it (both
//! FINISH_LOOKS have `occlusion: false`): `occlusion::after_render` decides (a perspective camera, strength above 0)
//! and sizes the targets (half resolution past 960 px wide); then
//! - the prepass: the solid set (`occlusion::left_out` leaves out the rest; the editor's layers off) as depth only,
//!   double sided, one sample, into a depth texture (Depth32Float, GL's 0..1 window depth);
//! - `occlusionPass` into the raw target and `blurPass` into the smooth one (RGBA8, `occlusion::WGSL`);
//! - `compositePass` over the picture (the scene's resolved colour, or `Frame.out`), multiplied (src Zero, dst
//!   SrcColor; alpha kept).
//!
//! Rows are GL's (the quad's uv and the prepass's mirrored clip y agree with every target of the device).
use super::prepass::{editor_layer, target, Kind, Solid};
use super::Frame;
use crate::device::GpuRenderer;
use crate::finish;
use crate::frame::*;
use crate::occlusion;
use wgpu::util::DeviceExt;

/// The screen pass a list carries for stage-occlusion.js (param `strength`, the stage look's `ao`).
pub const PROGRAM: &str = "stage-occlusion.js";

/// The pass for a stage look's `ao` (normalizeLighting's), or none: stage-sky.jsx installs the hook only while ao > 0.
pub fn pass(ao: f64) -> Option<Pass> {
	(ao > 0.0).then(|| Pass { program: PROGRAM.into(), params: vec![("strength".into(), Param::Float(ao as f32))] })
}

fn base(m: &Material) -> &MaterialBase {
	match m {
		Material::Standard { base, .. }
		| Material::Physical { base, .. }
		| Material::Basic { base, .. }
		| Material::Normal { base, .. }
		| Material::Matcap { base, .. }
		| Material::Line { base, .. }
		| Material::Sprite { base, .. }
		| Material::Program { base, .. } => base,
	}
}

/// stage-occlusion.js `leftOut` for an item of the list. frame.rs carries no `beautyOnly` nor `cutoutTexture`: every
/// sprite the page draws is beautyOnly (port/bind-finish.md), and no picture card of the corpus carries a cutout.
fn left_out(list: &DrawList, item: &Item) -> bool {
	let topology = list.meshes.get(item.mesh.0 as usize).and_then(|m| m.topology).unwrap_or(Topology::Triangles);
	let materials: Vec<&Material> = item.materials.iter().filter_map(|m| list.materials.get(m.0 as usize)).collect();
	let sprite = !materials.is_empty() && materials.iter().all(|m| matches!(m, Material::Sprite { .. }));
	let see_through: Vec<bool> = materials.iter().map(|m| base(m).transparent || !base(m).depth_write).collect();
	let is_line = matches!(topology, Topology::Lines | Topology::LineStrip);
	let is_points = topology == Topology::Points;
	let is_mesh = !sprite && topology == Topology::Triangles;
	occlusion::left_out(sprite, false, sprite, is_points, is_line, is_mesh, &see_through)
}

fn entry(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
	wgpu::BindGroupEntry { binding, resource }
}

pub fn run(r: &mut GpuRenderer, f: &mut Frame) -> Result<(), GpuError> {
	let Some(p) = f.list.look.passes.iter().find(|p| p.program == PROGRAM) else { return Ok(()) };
	if finish::pass_look(&f.list.look.passes).is_some() {
		f.log.push(("occlusion", "not drawn: the finish look has occlusion false".into()));
		return Ok(());
	}
	let strength = p.params.iter().find(|(k, _)| k == "strength").map_or(0.0, |(_, v)| match v {
		Param::Float(x) => *x as f64,
		Param::Int(i) => *i as f64,
		_ => 0.0,
	});
	let cam = &f.list.camera.projection;
	let perspective = matches!(cam, Projection::Perspective { .. });
	let (near, far) = super::toon::near_far(cam);
	let projection = crate::order::projection_matrix(cam);
	let fog = match f.list.look.fog {
		Some(Fog::Linear { near, far, .. }) => Some([near as f64, far as f64]),
		_ => None,
	};
	let (w, h) = (f.target.width, f.target.height);
	let Some(run) = occlusion::after_render(strength, false, perspective, [w as f64, h as f64], &projection, near as f64, far as f64, fog) else { return Ok(()) };
	let Some(picture) = f.out.as_ref().or(f.scene.as_ref().map(|s| &s.color)) else { return Ok(()) };
	let gpu = &r.gpu;
	let device = &gpu.device;
	let half = Target { width: run.width, height: run.height };
	// the prepass: the solid set as depth only (the editor's layers off)
	let list = f.list;
	let solid = Solid::of(list, |_, it| !editor_layer(it) && !left_out(list, it));
	let depth = target(gpu, "occlusion prepass", half, 1, wgpu::TextureFormat::Depth32Float, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
	let raw = target(gpu, "occlusion raw", half, 1, wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
	let smooth = target(gpu, "occlusion smooth", half, 1, wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
	let view = |t: &wgpu::Texture| t.create_view(&Default::default());
	let (dv, rv, sv, pv) = (view(&depth), view(&raw), view(&smooth), view(picture));
	// struct Occlusion { projection, inverseProjection, size, fog, clip, strength, pad }
	let mut u: Vec<f32> = Vec::with_capacity(40);
	u.extend(run.projection.iter().map(|x| *x as f32));
	u.extend(run.inverse_projection.iter().map(|x| *x as f32));
	u.extend([run.width as f32, run.height as f32, run.fog[0] as f32, run.fog[1] as f32, run.clip[0] as f32, run.clip[1] as f32, run.strength as f32, 0.0]);
	let ubuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("occlusion uniforms"), contents: &u.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>(), usage: wgpu::BufferUsages::UNIFORM });
	let picture_format = picture.format();
	let made = crate::kept::made(device, "occlusion", format_word(picture_format), || {
		let sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("occlusion linear"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
		let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("occlusion"), source: wgpu::ShaderSource::Wgsl(occlusion::WGSL.into()) });
		let pipeline = |entry: &str, format: wgpu::TextureFormat, blend: Option<wgpu::BlendState>| {
			device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
				label: Some("occlusion"),
				layout: None,
				vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
				fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some(entry), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })] }),
				primitive: Default::default(),
				depth_stencil: None,
				multisample: Default::default(),
				multiview_mask: None,
				cache: None,
			})
		};
		let multiply = wgpu::BlendState {
			color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::Src, operation: wgpu::BlendOperation::Add },
			alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
		};
		let occlusion_pipe = pipeline("occlusionPass", wgpu::TextureFormat::Rgba8Unorm, None);
		let blur_pipe = pipeline("blurPass", wgpu::TextureFormat::Rgba8Unorm, None);
		let composite_pipe = pipeline("compositePass", picture_format, Some(multiply));
		(sampler, occlusion_pipe, blur_pipe, composite_pipe)
	});
	let (sampler, occlusion_pipe, blur_pipe, composite_pipe) = (&made.0, &made.1, &made.2, &made.3);
	let occlusion_bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &occlusion_pipe.get_bind_group_layout(0), entries: &[entry(0, wgpu::BindingResource::TextureView(&dv)), entry(3, ubuf.as_entire_binding())] });
	let blur_bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &blur_pipe.get_bind_group_layout(0), entries: &[entry(0, wgpu::BindingResource::TextureView(&dv)), entry(1, wgpu::BindingResource::TextureView(&rv)), entry(3, ubuf.as_entire_binding())] });
	let composite_bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &composite_pipe.get_bind_group_layout(0), entries: &[entry(1, wgpu::BindingResource::TextureView(&sv)), entry(2, wgpu::BindingResource::Sampler(sampler)), entry(3, ubuf.as_entire_binding())] });
	let mut enc = device.create_command_encoder(&Default::default());
	solid.draw(gpu, &mut enc, Kind::Depth, None, &dv, wgpu::LoadOp::Clear(1.0), 1);
	for (pipe, bg, out, load) in [(occlusion_pipe, &occlusion_bg, &rv, true), (blur_pipe, &blur_bg, &sv, true), (composite_pipe, &composite_bg, &pv, false)] {
		let ops = wgpu::Operations { load: if load { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load }, store: wgpu::StoreOp::Store };
		let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
			label: Some("occlusion"),
			color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: out, depth_slice: None, resolve_target: None, ops })],
			depth_stencil_attachment: None,
			timestamp_writes: None,
			occlusion_query_set: None,
			multiview_mask: None,
		});
		pass.set_pipeline(pipe);
		pass.set_bind_group(0, bg, &[]);
		pass.draw(0..3, 0..1);
	}
	gpu.queue.submit([enc.finish()]);
	f.log.push(("occlusion", format!("strength {} over {} solid entries at {} x {}", run.strength, solid.entries.len(), run.width, run.height)));
	Ok(())
}

/// A texture format as a cache variant (kept.rs `made`).
fn format_word(f: wgpu::TextureFormat) -> u64 {
	use std::hash::{Hash, Hasher};
	let mut h = std::collections::hash_map::DefaultHasher::new();
	f.hash(&mut h);
	h.finish()
}
