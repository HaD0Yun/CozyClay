//! Slot `shadow_maps` of the pass graph. Owner: lane bind-shadow (PORT-BIND.md, port/bind-shadow.md).
//!
//! three's WebGLShadowMap.render for every light of the list that casts (`frame::Light` with `shadow`), in the order
//! `device::light_records` numbers their shadows: each light's shadow camera after the draw's updateMatrices
//! (`shadow::casting_lights`: the stage key fitted to the set by stage-shadow-fit.js, every other one by three's
//! own), its depth map drawn with three's depth material (renderObject: shown items that cast, meshes, lines and
//! points, not sprites; the material's side inverted, double stays double; a map with alphaTest discards), one map
//! per directional and spot light, six faces per point light, as tiles of a `Depth32Float` 2D array
//! (`shadow::atlas_layout`), cleared to the far plane. Fills `f.res.shadow` (maps, the LessEqual comparison sampler
//! with linear filtering of three's PCF maps, `shadow::shadow_records`). Nothing when the list's look has shadows off
//! (three draws no map and the lit programs read none) or no light casts.
use super::{Frame, ShadowRes};
use crate::device::GpuRenderer;
use crate::frame::*;
use crate::order::{m64, mul, M};
use crate::shadow::{atlas_layout, casting_lights, is_sprite, tile_of, Casting, DEPTH_WGSL};
use std::collections::HashMap;
use wgpu::util::DeviceExt;

const SLOT: u64 = 256;
const STRIDE: u64 = 20;

/// The pass's pipelines and layouts.
struct Pipes {
	draw: wgpu::BindGroupLayout,
	map: wgpu::BindGroupLayout,
	layout: wgpu::PipelineLayout,
	module: wgpu::ShaderModule,
	pipelines: HashMap<(u8, u8, bool), wgpu::RenderPipeline>,
	white: wgpu::TextureView,
	sampler: wgpu::Sampler,
	compare: wgpu::Sampler,
}

fn pipes(device: &wgpu::Device, queue: &wgpu::Queue) -> Pipes {
	let vis = wgpu::ShaderStages::VERTEX_FRAGMENT;
	let draw = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
		label: Some("shadow draw"),
		entries: &[wgpu::BindGroupLayoutEntry { binding: 0, visibility: vis, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: None }, count: None }],
	});
	let map = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
		label: Some("shadow map texture"),
		entries: &[
			wgpu::BindGroupLayoutEntry { binding: 0, visibility: vis, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
			wgpu::BindGroupLayoutEntry { binding: 1, visibility: vis, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
		],
	});
	let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("shadow"), bind_group_layouts: &[Some(&draw), Some(&map)], immediate_size: 0 });
	let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("shadow depth"), source: wgpu::ShaderSource::Wgsl(DEPTH_WGSL.into()) });
	let white = device
		.create_texture_with_data(
			queue,
			&wgpu::TextureDescriptor { label: Some("white"), size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Rgba8Unorm, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] },
			wgpu::util::TextureDataOrder::LayerMajor,
			&[255, 255, 255, 255],
		)
		.create_view(&Default::default());
	let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
	// the map's depth texture under PCFShadowMap: compareFunction LessEqual, Linear min and mag filters, clamp to edge
	let compare = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("shadow compare"), compare: Some(wgpu::CompareFunction::LessEqual), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
	Pipes { draw, map, layout, module, pipelines: HashMap::new(), white, sampler, compare }
}

impl Pipes {
	/// The depth pipeline of a topology (0 triangles, 1 lines, 2 line strip, 3 points), a cull (0 none, 1 back) and a
	/// front face (three's frontFaceCW).
	fn pipeline(&mut self, device: &wgpu::Device, key: (u8, u8, bool)) -> &wgpu::RenderPipeline {
		let (layout, module) = (&self.layout, &self.module);
		self.pipelines.entry(key).or_insert_with(|| {
			let (topology, cull, front_cw) = key;
			device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
				label: Some("shadow depth"),
				layout: Some(layout),
				vertex: wgpu::VertexState { module, entry_point: Some("vs_depth"), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride: STRIDE, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2] })] },
				fragment: Some(wgpu::FragmentState { module, entry_point: Some("fs_depth"), compilation_options: Default::default(), targets: &[] }),
				primitive: wgpu::PrimitiveState {
					topology: match topology {
						1 => wgpu::PrimitiveTopology::LineList,
						2 => wgpu::PrimitiveTopology::LineStrip,
						3 => wgpu::PrimitiveTopology::PointList,
						_ => wgpu::PrimitiveTopology::TriangleList,
					},
					strip_index_format: (topology == 2).then_some(wgpu::IndexFormat::Uint32),
					// the clip y is mirrored (GL's row order, as the device draws): three's counter-clockwise front is
					// clockwise here
					front_face: if front_cw { wgpu::FrontFace::Ccw } else { wgpu::FrontFace::Cw },
					cull_mode: (cull == 1).then_some(wgpu::Face::Back),
					unclipped_depth: false,
					polygon_mode: wgpu::PolygonMode::Fill,
					conservative: false,
				},
				depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::LessEqual), stencil: Default::default(), bias: Default::default() }),
				multisample: Default::default(),
				multiview_mask: None,
				cache: None,
			})
		})
	}
}

/// One draw of a caster into one face: item, group range, the depth material's side rules, its map for alphaTest.
struct Caster {
	item: usize,
	model: M,
	range: Option<(u32, u32)>,
	topology: u8,
	cull: u8,
	front_cw: bool,
	map: Option<TextureId>,
	alpha_test: f32,
	uv: [[f32; 4]; 3],
}

/// renderObject's casters: shown items on the list's layer that cast, meshes, lines and points (a sprite is none), one
/// draw per material group (per instance of an instanced item); the depth material takes the material's side
/// inverted (FrontSide -> BackSide, BackSide -> FrontSide, DoubleSide stays), its map and alphaTest.
fn casters(list: &DrawList) -> Vec<Caster> {
	let mut out = vec![];
	let panes = crate::shadow::panes_cast(list);
	for (i, item) in list.items.iter().enumerate() {
		if !item.visible || !crate::shadow::casts(list, item, panes) || !(item.layer == Layer::Both || item.layer == list.layer) || is_sprite(list, item) {
			continue;
		}
		let Some(mesh) = list.meshes.get(item.mesh.0 as usize) else { continue };
		let topology = match mesh.topology.unwrap_or(Topology::Triangles) {
			Topology::Triangles => 0,
			Topology::Lines => 1,
			Topology::LineStrip => 2,
			Topology::Points => 3,
		};
		let world = m64(&item.transform);
		let models: Vec<M> = match list.ext.instances.iter().find(|x| x.item == i && !x.matrices.is_empty()) {
			Some(inst) => inst.matrices.iter().take(inst.count as usize).map(|m| mul(&world, &m64(m))).collect(),
			None => vec![world],
		};
		let groups: Vec<(Option<(u32, u32)>, usize)> = if mesh.groups.is_empty() || item.materials.len() <= 1 {
			vec![(None, 0)]
		} else {
			mesh.groups.iter().map(|&(start, count, m)| (Some((start, count)), m as usize)).collect()
		};
		for (range, mi) in groups {
			let Some(m) = item.materials.get(mi).and_then(|id| list.materials.get(id.0 as usize)) else { continue };
			let (base, map) = material_base(m);
			let side = match base.side {
				Side::Front => Side::Back,
				Side::Back => Side::Front,
				Side::Double => Side::Double,
			};
			let uv = crate::unlit::uv_transform(map.and_then(|t| list.textures.get(t.0 as usize)));
			for model in &models {
				let mut flip = side == Side::Back;
				if topology == 0 && crate::order::determinant(model) < 0.0 {
					flip = !flip;
				}
				out.push(Caster { item: i, model: *model, range, topology, cull: if side == Side::Double || topology != 0 { 0 } else { 1 }, front_cw: flip, map, alpha_test: base.alpha_test, uv });
			}
		}
	}
	out
}

fn material_base(m: &Material) -> (&MaterialBase, Option<TextureId>) {
	match m {
		Material::Standard { base, map, .. } | Material::Physical { base, map, .. } | Material::Basic { base, map, .. } | Material::Sprite { base, map, .. } => (base, *map),
		Material::Normal { base, .. } | Material::Matcap { base, .. } | Material::Line { base, .. } | Material::Program { base, .. } => (base, None),
	}
}

fn upload_texture(device: &wgpu::Device, queue: &wgpu::Queue, t: &Texture) -> wgpu::TextureView {
	// rows as three holds them (frame's rows are top down; GPU row 0 is v = 0), as device.rs uploads
	let mut rows = t.rgba.clone();
	crate::measure::flip_rows(&mut rows, t.width, t.height);
	let format = if t.srgb { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm };
	device
		.create_texture_with_data(
			queue,
			&wgpu::TextureDescriptor { label: Some("shadow map texture"), size: wgpu::Extent3d { width: t.width.max(1), height: t.height.max(1), depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] },
			wgpu::util::TextureDataOrder::LayerMajor,
			&rows,
		)
		.create_view(&Default::default())
}

pub fn run(r: &mut GpuRenderer, f: &mut Frame) -> Result<(), GpuError> {
	let list = f.list;
	if list.look.shadows == ShadowKind::Off {
		f.log.push(("shadow_maps", "shadows off in the look".into()));
		return Ok(());
	}
	let mut casting = casting_lights(list);
	if casting.is_empty() {
		return Ok(());
	}
	let (full, layers) = atlas_layout(&mut casting);
	let device = r.gpu.device.clone();
	let queue = r.gpu.queue.clone();
	let maps = crate::kept::target(&device, &wgpu::TextureDescriptor {
		label: Some("shadow maps"),
		size: wgpu::Extent3d { width: full, height: full, depth_or_array_layers: layers },
		mip_level_count: 1,
		sample_count: 1,
		dimension: wgpu::TextureDimension::D2,
		format: wgpu::TextureFormat::Depth32Float,
		usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
		view_formats: &[],
	});
	let casters = casters(list);
	// made once per device in the page, per draw natively (kept.rs `made`: a native device's identity cannot key a cache)
	let held = crate::kept::made(&device, "shadow pipes", 0, || std::cell::RefCell::new(pipes(&device, &queue)));
	let mut p = held.borrow_mut();
	draw_maps(&device, &queue, &mut p, list, &casting, &casters, &maps, full);
	let compare = p.compare.clone();
	let view = maps.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
	let faces: usize = casting.iter().map(|c| c.faces.len()).sum();
	f.log.push(("shadow_maps", format!("{} lights, {faces} faces, {} casters, {full} x {full} x {layers}", casting.len(), casters.len())));
	f.res.shadow = Some(ShadowRes { maps: view, sampler: compare, records: crate::shadow::shadow_records(&casting) });
	Ok(())
}

#[allow(clippy::too_many_arguments)]
fn draw_maps(device: &wgpu::Device, queue: &wgpu::Queue, p: &mut Pipes, list: &DrawList, casting: &[Casting], casters: &[Caster], maps: &wgpu::Texture, full: u32) {
	// one vertex buffer (position, uv) and index buffer per mesh that casts
	let mut buffers: HashMap<u32, (wgpu::Buffer, Option<wgpu::Buffer>, u32)> = HashMap::new();
	for c in casters {
		let id = list.items[c.item].mesh.0;
		// kept by content between frames (kept.rs)
		buffers.entry(id).or_insert_with(|| crate::kept::mesh(device, list, id as usize, crate::kept::Layout::PositionUv, upload));
	}
	// the maps of alphaTest materials
	let mut textures: HashMap<u32, wgpu::BindGroup> = HashMap::new();
	let white = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &p.map, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&p.white) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&p.sampler) }] });
	for c in casters.iter().filter(|c| c.alpha_test > 0.0) {
		let Some(t) = c.map else { continue };
		if textures.contains_key(&t.0) {
			continue;
		}
		let Some(tex) = list.textures.get(t.0 as usize) else { continue };
		let v = upload_texture(device, queue, tex);
		textures.insert(t.0, device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &p.map, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&v) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&p.sampler) }] }));
	}
	// every (face, caster) draw's uniform: model-view in f64 as JS (shadowCamera.matrixWorldInverse x matrixWorld), the
	// face's projection, the map's uv transform, alphaTest
	let n_faces: usize = casting.iter().map(|c| c.faces.len()).sum();
	let mut bytes = vec![0u8; (n_faces * casters.len()).max(1) * SLOT as usize];
	let mut k = 0usize;
	for c in casting {
		for (view, projection) in &c.faces {
			for cs in casters {
				let mut o: Vec<f32> = Vec::with_capacity(64);
				o.extend(mul(view, &cs.model).iter().map(|x| *x as f32));
				o.extend(projection.iter().map(|x| *x as f32));
				for row in cs.uv {
					o.extend_from_slice(&row);
				}
				o.extend_from_slice(&[cs.alpha_test, (cs.map.is_some() && cs.alpha_test > 0.0) as u8 as f32, 0.0, 0.0]);
				let at = k * SLOT as usize;
				for (j, x) in o.iter().enumerate() {
					bytes[at + j * 4..at + j * 4 + 4].copy_from_slice(&x.to_le_bytes());
				}
				k += 1;
			}
		}
	}
	let ubuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("shadow draws"), contents: &bytes, usage: wgpu::BufferUsages::UNIFORM });
	let draw_bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &p.draw, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &ubuf, offset: 0, size: wgpu::BufferSize::new(SLOT) }) }] });
	for cs in casters {
		p.pipeline(device, (cs.topology, cs.cull, cs.front_cw));
	}
	let mut enc = device.create_command_encoder(&Default::default());
	let layer_count = maps.depth_or_array_layers();
	// every layer cleared to the far plane (renderer.clear of each map), then each face drawn in its tile's viewport
	let layer_views: Vec<wgpu::TextureView> = (0..layer_count).map(|l| maps.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2), base_array_layer: l, array_layer_count: Some(1), ..Default::default() })).collect();
	let mut k = 0usize;
	let mut drawn_layers = vec![false; layer_count as usize];
	for c in casting {
		for face in 0..c.faces.len() {
			let (layer, x, y, size) = tile_of(c, full, face as u32);
			let first = !drawn_layers[layer as usize];
			drawn_layers[layer as usize] = true;
			let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
				label: Some("shadow map"),
				color_attachments: &[],
				depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &layer_views[layer as usize], depth_ops: Some(wgpu::Operations { load: if first { wgpu::LoadOp::Clear(1.0) } else { wgpu::LoadOp::Load }, store: wgpu::StoreOp::Store }), stencil_ops: None }),
				timestamp_writes: None,
				occlusion_query_set: None,
				multiview_mask: None,
			});
			pass.set_viewport(x as f32, y as f32, size as f32, size as f32, 0.0, 1.0);
			pass.set_scissor_rect(x, y, size, size);
			for cs in casters {
				let (vb, ib, n) = &buffers[&list.items[cs.item].mesh.0];
				let (start, end) = match cs.range {
					Some((s, count)) => (s.min(*n), s.saturating_add(count).min(*n)),
					None => (0, *n),
				};
				if end > start {
					pass.set_pipeline(&p.pipelines[&(cs.topology, cs.cull, cs.front_cw)]);
					pass.set_bind_group(0, &draw_bg, &[(k as u64 * SLOT) as u32]);
					pass.set_bind_group(1, cs.map.filter(|_| cs.alpha_test > 0.0).and_then(|t| textures.get(&t.0)).unwrap_or(&white), &[]);
					pass.set_vertex_buffer(0, vb.slice(..));
					match ib {
						Some(ib) => {
							pass.set_index_buffer(ib.slice(..), wgpu::IndexFormat::Uint32);
							pass.draw_indexed(start..end, 0, 0..1);
						}
						None => pass.draw(start..end, 0..1),
					}
				}
				k += 1;
			}
		}
	}
	// layers no face drew (none today: every layer holds a face) stay cleared
	for (l, done) in drawn_layers.iter().enumerate() {
		if !done {
			enc.begin_render_pass(&wgpu::RenderPassDescriptor { label: Some("shadow clear"), color_attachments: &[], depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &layer_views[l], depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }), timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
		}
	}
	queue.submit([enc.finish()]);
}

/// A casting mesh's vertex buffer (position, uv) and index buffer.
fn upload(device: &wgpu::Device, mesh: &Mesh) -> (wgpu::Buffer, Option<wgpu::Buffer>, u32) {
	let n = mesh.positions.len();
	let mut v: Vec<f32> = Vec::with_capacity(n.max(1) * 5);
	for i in 0..n {
		v.extend_from_slice(&mesh.positions[i]);
		v.extend_from_slice(mesh.uvs.get(i).unwrap_or(&[0.0, 0.0]));
	}
	if v.is_empty() {
		v.resize(5, 0.0);
	}
	let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
	let vb = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("shadow vertices"), contents: &bytes, usage: wgpu::BufferUsages::VERTEX });
	if mesh.indices.is_empty() {
		return (vb, None, n as u32);
	}
	let ib: Vec<u8> = mesh.indices.iter().map(|&i| if (i as usize) < n { i } else { 0 }).flat_map(|i| i.to_le_bytes()).collect();
	(vb, Some(device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("shadow indices"), contents: &ib, usage: wgpu::BufferUsages::INDEX })), mesh.indices.len() as u32)
}
