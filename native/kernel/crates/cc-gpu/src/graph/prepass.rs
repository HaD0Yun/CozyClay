//! Slot `prepass` of the pass graph. Owner: lane bind-finish (PORT-BIND.md).
//!
//! stage-finish.js `render` before its quad, when the list's look has a finish (`finish::pass_look`):
//! - the beauty, when the scene pass drew the stage's own look (`PassLook::beauty_drawn` false: a list cc-view
//!   builds): the list again with the finish's tone (`look.tone`) and exposure (the stage's times `look.exposure`),
//!   the set's own lines and the editor's layers out of it, into `Frame.scene` (the effects pass runs again over it);
//! - the normal prepass: the solid set (`finish::hidden_in_prepass` leaves out the rest) with MeshNormalMaterial
//!   (double sided, no blending) into a 4-sample RGBA8 target cleared to transparent black, resolved
//!   (`Frame.normal`), and its depth (`Frame.prepass_depth`, R32Float, GL's 0..1 window depth of sample 0).
//!
//! [`Solid`] is the small scene draw both this pass and the mark pass use: items of the list in three's order
//! (`order::lists`), each with one override program, positions and normals only. Rows are in GL's order like every
//! target of the device (device.rs "Row order"): the clip y is mirrored, so three's counter-clockwise front is
//! clockwise here, and a mirrored world matrix turns it again.
use super::Frame;
use crate::device::GpuRenderer;
use crate::finish::{self, PassLook};
use crate::frame::*;
use crate::order;
use crate::Gpu;
use wgpu::util::DeviceExt;

/// The prepass's sample count (stage-finish.js: `samples: 4` on the prepass and mark targets).
pub const SAMPLES: u32 = 4;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SLOT: u64 = 256;

const WGSL: &str = r#"
struct View { projection: mat4x4<f32> };
struct Object { model_view: mat4x4<f32>, normal_matrix: mat3x3<f32>, flags: vec4<f32> };
@group(0) @binding(0) var<uniform> view: View;
@group(1) @binding(0) var<uniform> object: Object;
struct VertexIn { @location(0) position: vec3<f32>, @location(1) normal: vec3<f32> };
struct VsOut { @builtin(position) clip: vec4<f32>, @location(0) normal: vec3<f32> };
fn gl_to_wgpu_z(c: vec4<f32>) -> vec4<f32> { return vec4(c.x, -c.y, (c.z + c.w) * 0.5, c.w); }
@vertex fn vs(v: VertexIn) -> VsOut {
	var o: VsOut;
	// normal_vertex: normalMatrix * objectNormal, normalised (a geometry without normals reads (0, 0, 0))
	o.normal = object.normal_matrix * v.normal;
	o.clip = gl_to_wgpu_z(view.projection * (object.model_view * vec4(v.position, 1.0)));
	return o;
}
// meshnormal.glsl.js: normal_fragment_begin (DOUBLE_SIDED: by the face) and packNormalToRGB. A zero normal (a line
// drawn with the normal material) has no direction: WebGL's normalize gives NaN, stored as 0.
@fragment fn fs_normal(o: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
	if (dot(o.normal, o.normal) == 0.0) { return vec4(0.0, 0.0, 0.0, 1.0); }
	let facing = select(front, !front, object.flags.x > 0.5);
	let n = normalize(o.normal) * select(-1.0, 1.0, facing);
	return vec4(normalize(n) * 0.5 + 0.5, 1.0);
}
// LineBasicMaterial white, not tone mapped, into a plain target (the mark pass's lines)
@fragment fn fs_white(o: VsOut) -> @location(0) vec4<f32> { return vec4(1.0); }
"#;

const DEPTH_WGSL: &str = r#"
// The depth of sample 0 of a multisampled depth target, as a float texture.
@group(0) @binding(0) var msaa_depth: texture_depth_multisampled_2d;
struct QuadOut { @builtin(position) position: vec4<f32> };
@vertex fn vs_quad(@builtin(vertex_index) i: u32) -> QuadOut {
	var p = array<vec2<f32>, 3>(vec2(-1.0, -3.0), vec2(-1.0, 1.0), vec2(3.0, 1.0));
	var o: QuadOut;
	o.position = vec4<f32>(p[i], 0.0, 1.0);
	return o;
}
@fragment fn fs_depth(q: QuadOut) -> @location(0) vec4<f32> {
	return vec4(textureLoad(msaa_depth, vec2<i32>(floor(q.position.xy)), 0), 0.0, 0.0, 1.0);
}
"#;

/// What one draw of the solid set does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
	/// MeshNormalMaterial (double sided, no blending), depth test and write.
	Normal,
	/// MeshBasicMaterial with colorWrite false, double sided, polygon offset (1, 1): depth only.
	DepthOnly,
	/// MeshBasicMaterial with colorWrite false, double sided, no offset: depth only (stage-occlusion.js's prepass).
	Depth,
	/// LineBasicMaterial white, depth test, no depth write (marks).
	WhiteLines,
}

/// The small scene draw of the finish's passes.
pub struct Solid<'a> {
	pub list: &'a DrawList,
	/// list entries to draw (`order::Entry`), in three's order
	pub entries: Vec<order::Entry>,
}

impl<'a> Solid<'a> {
	/// Entries of `list` (three's lists for the list's layer, opaque then transmissive then transparent) that `keep`
	/// keeps, by item.
	pub fn of(list: &'a DrawList, keep: impl Fn(usize, &Item) -> bool) -> Solid<'a> {
		let lists = order::lists(list, list.layer);
		let entries = lists.opaque.iter().chain(&lists.transmissive).chain(&lists.transparent).filter(|e| keep(e.item, &list.items[e.item])).copied().collect();
		Solid { list, entries }
	}

	/// Records the draw of the entries with `kind` into `color` (a `samples`-sample target, or none) and `depth`,
	/// loaded or cleared as asked.
	#[allow(clippy::too_many_arguments)]
	pub fn draw(&self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, kind: Kind, color: Option<(&wgpu::TextureView, Option<&wgpu::TextureView>, wgpu::LoadOp<wgpu::Color>, wgpu::TextureFormat)>, depth: &wgpu::TextureView, depth_load: wgpu::LoadOp<f32>, samples: u32) {
		let device = &gpu.device;
		// the module, its layouts and its pipelines: made once per device in the page (kept.rs `made`)
		type Pipes = std::cell::RefCell<std::collections::HashMap<(u8, u8, Option<wgpu::TextureFormat>, u32), wgpu::RenderPipeline>>;
		let base = crate::kept::made(device, "finish solid", 0, || {
			let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("finish solid"), source: wgpu::ShaderSource::Wgsl(WGSL.into()) });
			let uniform = |binding: u32, dynamic: bool| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: dynamic, min_binding_size: None }, count: None };
			let view_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[uniform(0, false)] });
			let object_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[uniform(0, true)] });
			let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&view_layout), Some(&object_layout)], immediate_size: 0 });
			(module, view_layout, object_layout, layout, Pipes::default())
		});
		let (module, view_layout, object_layout, layout) = (&base.0, &base.1, &base.2, &base.3);
		let view = order::invert(&order::m64(&self.list.camera.world));
		let proj = order::projection_matrix(&self.list.camera.projection);
		let proj_bytes: Vec<u8> = proj.iter().flat_map(|x| (*x as f32).to_le_bytes()).collect();
		let view_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("finish view"), contents: &proj_bytes, usage: wgpu::BufferUsages::UNIFORM });
		// meshes, once each
		let mut buffers: std::collections::HashMap<u32, (wgpu::Buffer, Option<wgpu::Buffer>, u32)> = Default::default();
		let mut objects = vec![0u8; self.entries.len().max(1) * SLOT as usize];
		for (i, e) in self.entries.iter().enumerate() {
			let item = &self.list.items[e.item];
			let id = item.mesh.0;
			if !buffers.contains_key(&id) {
				buffers.insert(id, crate::kept::mesh(device, self.list, id as usize, crate::kept::Layout::PositionNormal, upload));
			}
			let world = order::m64(&item.transform);
			let mv = order::mul(&view, &world);
			let nm = order::normal_matrix(&mv);
			let mut o: Vec<u8> = mv.iter().flat_map(|x| (*x as f32).to_le_bytes()).collect();
			for c in 0..3 {
				for r in 0..3 {
					o.extend_from_slice(&(nm[c * 3 + r] as f32).to_le_bytes());
				}
				o.extend_from_slice(&0f32.to_le_bytes());
			}
			let mirrored = if order::determinant(&world) < 0.0 { 1.0f32 } else { 0.0 };
			for x in [mirrored, 0.0, 0.0, 0.0] {
				o.extend_from_slice(&x.to_le_bytes());
			}
			objects[i * SLOT as usize..i * SLOT as usize + o.len()].copy_from_slice(&o);
		}
		let object_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("finish objects"), contents: &objects, usage: wgpu::BufferUsages::UNIFORM });
		let view_bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: view_layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: view_buf.as_entire_binding() }] });
		let object_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
			label: None,
			layout: object_layout,
			entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &object_buf, offset: 0, size: wgpu::BufferSize::new(SLOT) }) }],
		});
		let mut pipelines = base.4.borrow_mut();
		let format = color.as_ref().map(|c| c.3);
		let kind_word = match kind {
			Kind::Normal => 0u8,
			Kind::DepthOnly => 1,
			Kind::Depth => 2,
			Kind::WhiteLines => 3,
		};
		let mut pipeline_for = |topology: u8| -> wgpu::RenderPipeline {
			pipelines
				.entry((kind_word, topology, format, samples))
				.or_insert_with(|| {
					let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
					// no blending (the normal material's NoBlending; the white lines are opaque)
					let (entry, write) = match kind {
						Kind::Normal => ("fs_normal", wgpu::ColorWrites::ALL),
						Kind::DepthOnly | Kind::Depth => ("fs_white", wgpu::ColorWrites::empty()),
						Kind::WhiteLines => ("fs_white", wgpu::ColorWrites::ALL),
					};
					let targets = format.map(|f| [Some(wgpu::ColorTargetState { format: f, blend: None, write_mask: write })]);
					device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
						label: Some("finish solid"),
						layout: Some(layout),
						vertex: wgpu::VertexState { module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 24, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs })] },
						fragment: targets.as_ref().map(|t| wgpu::FragmentState { module, entry_point: Some(entry), compilation_options: Default::default(), targets: t }),
						primitive: wgpu::PrimitiveState {
							topology: match topology {
								1 => wgpu::PrimitiveTopology::LineList,
								2 => wgpu::PrimitiveTopology::LineStrip,
								3 => wgpu::PrimitiveTopology::PointList,
								_ => wgpu::PrimitiveTopology::TriangleList,
							},
							strip_index_format: (topology == 2).then_some(wgpu::IndexFormat::Uint32),
							front_face: wgpu::FrontFace::Cw,
							cull_mode: None,
							..Default::default()
						},
						depth_stencil: Some(wgpu::DepthStencilState {
							format: DEPTH,
							depth_write_enabled: Some(kind != Kind::WhiteLines),
							depth_compare: Some(wgpu::CompareFunction::LessEqual),
							stencil: Default::default(),
							bias: if kind == Kind::DepthOnly { wgpu::DepthBiasState { constant: 1, slope_scale: 1.0, clamp: 0.0 } } else { Default::default() },
						}),
						multisample: wgpu::MultisampleState { count: samples, mask: !0, alpha_to_coverage_enabled: false },
						multiview_mask: None,
						cache: None,
					})
				})
				.clone()
		};
		let tops: Vec<u8> = self.entries.iter().map(|e| topology_of(&self.list.meshes[self.list.items[e.item].mesh.0 as usize])).collect();
		let pipes: Vec<wgpu::RenderPipeline> = tops.iter().map(|t| pipeline_for(*t)).collect();
		drop(pipelines);
		let color_attachment = color.as_ref().map(|(v, resolve, load, _)| wgpu::RenderPassColorAttachment { view: v, depth_slice: None, resolve_target: *resolve, ops: wgpu::Operations { load: *load, store: wgpu::StoreOp::Store } });
		let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
			label: Some("finish solid"),
			color_attachments: if color_attachment.is_some() { std::slice::from_ref(&color_attachment) } else { &[] },
			depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: depth, depth_ops: Some(wgpu::Operations { load: depth_load, store: wgpu::StoreOp::Store }), stencil_ops: None }),
			timestamp_writes: None,
			occlusion_query_set: None,
			multiview_mask: None,
		});
		pass.set_bind_group(0, &view_bg, &[]);
		for (i, e) in self.entries.iter().enumerate() {
			let item = &self.list.items[e.item];
			let mesh = &self.list.meshes[item.mesh.0 as usize];
			let (vb, ib, n) = &buffers[&item.mesh.0];
			let (start, end) = range(mesh, e.group, *n);
			if end <= start {
				continue;
			}
			pass.set_pipeline(&pipes[i]);
			pass.set_bind_group(1, &object_bg, &[i as u32 * SLOT as u32]);
			pass.set_vertex_buffer(0, vb.slice(..));
			match ib {
				Some(ib) => {
					pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
					pass.draw_indexed(start..end, 0, 0..1);
				}
				None => pass.draw(start..end, 0..1),
			}
		}
	}
}

fn topology_of(mesh: &Mesh) -> u8 {
	match mesh.topology.unwrap_or(Topology::Triangles) {
		Topology::Triangles => 0,
		Topology::Lines => 1,
		Topology::LineStrip => 2,
		Topology::Points => 3,
	}
}

fn upload(device: &wgpu::Device, mesh: &Mesh) -> (wgpu::Buffer, Option<wgpu::Buffer>, u32) {
	let n = mesh.positions.len();
	let mut v: Vec<f32> = Vec::with_capacity(n.max(1) * 6);
	for i in 0..n {
		v.extend_from_slice(&mesh.positions[i]);
		v.extend_from_slice(mesh.normals.get(i).unwrap_or(&[0.0, 0.0, 0.0]));
	}
	if v.is_empty() {
		v.resize(6, 0.0);
	}
	let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
	let vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("finish vertices"), contents: &bytes, usage: wgpu::BufferUsages::VERTEX });
	if mesh.indices.is_empty() {
		return (vb, None, n as u32);
	}
	let ib: Vec<u8> = mesh.indices.iter().map(|&i| if (i as usize) < n { i } else { 0 }).flat_map(|i| i.to_le_bytes()).collect();
	(vb, Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("finish indices"), contents: &ib, usage: wgpu::BufferUsages::INDEX })), mesh.indices.len() as u32)
}

/// The index range of a group (three's drawRange of `geometry.groups[g]`), or the whole mesh.
fn range(mesh: &Mesh, group: Option<usize>, n: u32) -> (u32, u32) {
	match group.and_then(|g| mesh.groups.get(g)) {
		Some(&(start, count, _)) => (start.min(n), start.saturating_add(count).min(n)),
		None => (0, n),
	}
}

/// A target of the frame's size.
pub fn target(gpu: &Gpu, label: &str, size: Target, samples: u32, format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::Texture {
	crate::kept::target(&gpu.device, &wgpu::TextureDescriptor { label: Some(label), size: wgpu::Extent3d { width: size.width, height: size.height, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: samples, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[] })
}

/// Whether the set's own line `item` is: line geometry (three's `isLine`: Line, LineSegments; a fat line is a mesh)
/// drawn with a line material.
pub fn is_own_line(list: &DrawList, item: &Item) -> bool {
	let line_geometry = list.meshes.get(item.mesh.0 as usize).is_some_and(|m| matches!(m.topology, Some(Topology::Lines) | Some(Topology::LineStrip)));
	let line_material = item.materials.iter().all(|m| matches!(list.materials.get(m.0 as usize), Some(Material::Line { .. })));
	finish::own_line(line_geometry && line_material)
}

/// stage-finish.js `seeThrough`: a mesh whose every material is transmissive or a glass pane under a flat look
/// (`userData.cozyGlass`, which frame.rs cannot carry: stage-finish-surface.js leaves such a pane as a physical
/// material with no transmission, transparent, at GLASS_PANE_OPACITY and not writing depth, and that state is read).
fn see_through(list: &DrawList, item: &Item) -> Vec<bool> {
	item.materials
		.iter()
		.map(|m| match list.materials.get(m.0 as usize) {
			Some(Material::Physical { base, transmission, .. }) => *transmission > 0.0 || (base.transparent && !base.depth_write && *transmission == 0.0 && (base.opacity as f64 - crate::material_look::GLASS_PANE_OPACITY).abs() < 1e-6),
			_ => false,
		})
		.collect()
}

/// Whether the finish leaves `item` out of the line prepass and the mark pass's solid set (stage-finish.js `noLine`).
/// `beauty_drawn`: the list is a beauty the finish already drew (a traced draw), whose own lines are the ones the
/// finish's walk did not see (they came on after it, so the JS draws them in its prepass too); otherwise the set's
/// own lines are left out (they are the marks).
pub fn no_line(list: &DrawList, item: &Item, pl: &PassLook) -> bool {
	let is_mesh = list.meshes.get(item.mesh.0 as usize).is_some_and(|m| m.topology.unwrap_or(Topology::Triangles) == Topology::Triangles);
	// a sprite: every sprite the page draws is `beautyOnly` (glow halos, effect cards); frame.rs carries no such flag
	let sprite = item.materials.iter().all(|m| matches!(list.materials.get(m.0 as usize), Some(Material::Sprite { .. })));
	let no_ink = pl.outlines && !item.outline;
	let line = !pl.beauty_drawn && is_own_line(list, item);
	finish::hidden_in_prepass(is_mesh, line, false, no_ink, sprite, &see_through(list, item))
}

/// Whether `item` is on an editor layer (the gizmo and poser layers the finish turns off: cc-view gives such items
/// `Layer::ViewOnly`).
pub fn editor_layer(item: &Item) -> bool {
	item.layer == Layer::ViewOnly
}

/// The beauty list of a stage-look list: the finish's tone and exposure, the own lines and the editor's layers out;
/// without the meshes and textures (kept.rs `shell`: drawn with the list's own, `Copied::shared`).
pub fn beauty_list(list: &DrawList, pl: &PassLook) -> DrawList {
	let mut out = crate::kept::shell(list);
	out.look.tone_mapping = pl.look.tone;
	out.look.exposure = list.look.exposure * pl.look.exposure;
	for it in out.items.iter_mut() {
		if editor_layer(it) {
			it.visible = false;
		}
	}
	let lines: Vec<usize> = list.items.iter().enumerate().filter(|(_, it)| is_own_line(list, it)).map(|(i, _)| i).collect();
	for i in lines {
		out.items[i].visible = false;
	}
	out
}

pub fn run(r: &mut GpuRenderer, f: &mut Frame) -> Result<(), GpuError> {
	let Some(pl) = finish::pass_look(&f.list.look.passes) else { return Ok(()) };
	let mut log = String::new();
	if !pl.beauty_drawn {
		// the frame's meshes and textures with other items and look: the frame's keys (kept.rs)
		let beauty = crate::kept::Copied::shared(f.list, beauty_list(f.list, &pl));
		f.scene = Some(r.draw_scene(&beauty, f.target, &f.res)?);
		let before = f.log.len();
		super::effects::run(r, f)?;
		f.log.truncate(before);
		log.push_str(&format!("beauty in the {} look's tone; ", pl.name));
	}
	let gpu = &r.gpu;
	let solid = Solid::of(f.list, |_, it| !no_line(f.list, it, &pl) && (pl.beauty_drawn || !editor_layer(it)));
	let normal_ms = target(gpu, "finish prepass", f.target, SAMPLES, wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureUsages::RENDER_ATTACHMENT);
	let normal = target(gpu, "finish normal", f.target, 1, wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC);
	let depth_ms = target(gpu, "finish prepass depth", f.target, SAMPLES, DEPTH, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
	let depth = target(gpu, "finish depth", f.target, 1, wgpu::TextureFormat::R32Float, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC);
	let (nv, rv, dv) = (normal_ms.create_view(&Default::default()), normal.create_view(&Default::default()), depth_ms.create_view(&Default::default()));
	let mut enc = gpu.device.create_command_encoder(&Default::default());
	solid.draw(gpu, &mut enc, Kind::Normal, Some((&nv, Some(&rv), wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), wgpu::TextureFormat::Rgba8Unorm)), &dv, wgpu::LoadOp::Clear(1.0), SAMPLES);
	resolve_depth(gpu, &mut enc, &dv, &depth.create_view(&Default::default()));
	gpu.queue.submit([enc.finish()]);
	log.push_str(&format!("normal prepass of {} entries", solid.entries.len()));
	f.normal = Some(normal);
	f.prepass_depth = Some(depth);
	f.log.push(("prepass", log));
	Ok(())
}

/// Sample 0 of a multisampled depth target into an R32Float target (the depth texture the finish reads).
pub fn resolve_depth(gpu: &Gpu, enc: &mut wgpu::CommandEncoder, msaa: &wgpu::TextureView, out: &wgpu::TextureView) {
	let device = &gpu.device;
	let made = crate::kept::made(device, "finish depth", 0, || {
		let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("finish depth"), source: wgpu::ShaderSource::Wgsl(DEPTH_WGSL.into()) });
		let layout_bg = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
			label: None,
			entries: &[wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: true }, count: None }],
		});
		let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&layout_bg)], immediate_size: 0 });
		let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
			label: Some("finish depth"),
			layout: Some(&layout),
			vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_quad"), compilation_options: Default::default(), buffers: &[] },
			fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_depth"), compilation_options: Default::default(), targets: &[Some(wgpu::TextureFormat::R32Float.into())] }),
			primitive: Default::default(),
			depth_stencil: None,
			multisample: Default::default(),
			multiview_mask: None,
			cache: None,
		});
		(layout_bg, pipe)
	});
	let (layout_bg, pipe) = (&made.0, &made.1);
	let bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: layout_bg, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(msaa) }] });
	let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
		label: Some("finish depth"),
		color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: out, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::WHITE), store: wgpu::StoreOp::Store } })],
		depth_stencil_attachment: None,
		timestamp_writes: None,
		occlusion_query_set: None,
		multiview_mask: None,
	});
	pass.set_pipeline(pipe);
	pass.set_bind_group(0, &bg, &[]);
	pass.draw(0..3, 0..1);
}
