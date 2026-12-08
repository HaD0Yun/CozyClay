//! Slot `composite` of the pass graph. Owner: lane bind-finish (PORT-BIND.md).
//!
//! createViewFinish (stage-finish-view.jsx) after the finished picture: the editor's layers (gizmo and poser layers;
//! cc-view gives such items `Layer::ViewOnly`), which the finish leaves out, drawn over it in the stage's own look
//! with the depth of the finished draw, so the set hides them where it is in front. Only for a list whose beauty
//! the graph drew itself (a viewport list, `PassLook::beauty_drawn` false); a traced picture has no editor layer.
//!
//! The furniture is drawn alone by the device's scene draw (one sample, transparent clear) and laid on `Frame.out`
//! premultiplied (src One, dst OneMinusSrcAlpha: what normal blending onto the finished picture gives for one
//! layer), where its depth is in front of the prepass depth or it wrote none (drawn without a depth test).
use super::prepass::editor_layer;
use super::Frame;
use crate::device::GpuRenderer;
use crate::finish;
use crate::frame::*;

const WGSL: &str = r#"
@group(0) @binding(0) var furniture: texture_2d<f32>;
@group(0) @binding(1) var furniture_depth: texture_depth_2d;
@group(0) @binding(2) var set_depth: texture_2d<f32>;
struct QuadOut { @builtin(position) position: vec4<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> QuadOut {
	var p = array<vec2<f32>, 3>(vec2(-1.0, -3.0), vec2(-1.0, 1.0), vec2(3.0, 1.0));
	var o: QuadOut;
	o.position = vec4<f32>(p[i], 0.0, 1.0);
	return o;
}
@fragment fn fs(q: QuadOut) -> @location(0) vec4<f32> {
	let at = vec2<i32>(floor(q.position.xy));
	let c = textureLoad(furniture, at, 0);
	if (c.a <= 0.0) { discard; }
	let d = textureLoad(furniture_depth, at, 0);
	let s = textureLoad(set_depth, at, 0).x;
	if (d < 1.0 && d > s) { discard; }
	return c;
}
"#;

pub fn run(r: &mut GpuRenderer, f: &mut Frame) -> Result<(), GpuError> {
	let Some(pl) = finish::pass_look(&f.list.look.passes) else { return Ok(()) };
	if pl.beauty_drawn || !f.list.items.iter().any(|it| it.visible && editor_layer(it)) {
		return Ok(());
	}
	let (Some(out), Some(set_depth)) = (f.out.as_ref(), f.prepass_depth.as_ref()) else { return Ok(()) };
	let mut furniture = f.list.clone();
	for it in furniture.items.iter_mut() {
		if !editor_layer(it) {
			it.visible = false;
		}
	}
	furniture.look.passes.clear();
	furniture.look.background = Background::None;
	furniture.look.samples = 1;
	let drawn = r.draw_scene(&furniture, f.target, &f.res)?;
	let gpu = &r.gpu;
	let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("finish composite"), source: wgpu::ShaderSource::Wgsl(WGSL.into()) });
	let blend = wgpu::BlendState {
		color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
		alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha, operation: wgpu::BlendOperation::Add },
	};
	let pipe = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
		label: Some("finish composite"),
		layout: None,
		vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
		fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL })] }),
		primitive: Default::default(),
		depth_stencil: None,
		multisample: Default::default(),
		multiview_mask: None,
		cache: None,
	});
	let view = |t: &wgpu::Texture| t.create_view(&Default::default());
	let (fc, fd, sd) = (view(&drawn.color), view(&drawn.depth), view(set_depth));
	let bind = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
		label: Some("finish composite"),
		layout: &pipe.get_bind_group_layout(0),
		entries: &[
			wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&fc) },
			wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&fd) },
			wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&sd) },
		],
	});
	let target = view(out);
	let mut enc = gpu.device.create_command_encoder(&Default::default());
	{
		let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
			label: Some("finish composite"),
			color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &target, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
			depth_stencil_attachment: None,
			timestamp_writes: None,
			occlusion_query_set: None,
			multiview_mask: None,
		});
		pass.set_pipeline(&pipe);
		pass.set_bind_group(0, &bind, &[]);
		pass.draw(0..3, 0..1);
	}
	gpu.queue.submit([enc.finish()]);
	let n = f.list.items.iter().filter(|it| it.visible && editor_layer(it)).count();
	f.log.push(("composite", format!("{n} editor items over the finished picture")));
	Ok(())
}
