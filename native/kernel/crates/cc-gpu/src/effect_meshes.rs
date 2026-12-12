//! Effect meshes: the instanced particles and ribbons.
//!
//! Lane `picture-finish` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/effects/effect-meshes.js 251 (createEffectMeshes, puffAtlas, the particle and ribbon shaders)`
//! - `src/effects/EffectsLayer.jsx 123` (the scene the meshes are updated from: `page_scene`; the editor's marker is
//!   viewport furniture, the view group's)
//!
//! Measured by: the effect nodes of the dumps (instanced attributes iPos, iParams, iColor, iStreak, rA0..rColor), the
//! puff atlas texels and the global opacity of their materials; drawn (lane bind-effects, tests/bind-effects.rs): the
//! frames of the documents with effects against the JS run, the pass on and off.
//!
//! How an effect mesh rides in a draw list (graph/effect_programs.rs): one item whose mesh is [`quads`] (`count`
//! zero-sized quads, never culled), its material the program "effects/particles" or "effects/ribbons" with the
//! uniforms `count`, `globalOpacity`, `passDepth`, `passNear`, `passFar`, `passCurve`, `map` (the puff atlas) and
//! `instances` (the per-instance attributes as a [`data_texture`]). The graph's effects pass draws it in the colour
//! picture; the device draws its own distance in a depth pass.
use crate::effects::{self, Drawn, EffectScene, Take, EFFECT_PARTICLE_CAP, EFFECT_SEGMENT_CAP};
use crate::fragment::Fragment;
use crate::frame::{Blend, Filter, Item, Layer, Material, MaterialBase, MaterialId, Mesh, MeshId, Param, PickId, Side, Texture, TextureId, Topology, Wrap};
use crate::graph::effect_programs::{PARTICLES, RIBBONS};
use cc_doc::json::Value;
use cc_doc::math;

/// How much of what is behind an emissive (fire, sparks) particle it hides.
pub const EMISSIVE_COVER: f64 = 0.85;

/// The per-instance attributes of the particle mesh and their widths (`instancedQuads` layout).
pub const PARTICLE_LAYOUT: [(&str, usize); 4] = [("iPos", 3), ("iParams", 4), ("iColor", 4), ("iStreak", 4)];
/// The per-instance attributes of the ribbon mesh and their widths.
pub const RIBBON_LAYOUT: [(&str, usize); 6] = [("rA0", 3), ("rB0", 3), ("rA1", 3), ("rB1", 3), ("rAlpha", 2), ("rColor", 4)];

/// `puffAtlas()`: a 2 x 2 atlas of soft puffs (cell 0 a clean round falloff, cells 1-3 seeded wisps), 128 x 128 RGBA8,
/// rows in the JS buffer's order (row 0 first: `flipY` false, so row 0 is texture row 0, uv y 0). The atlas has no
/// inputs, so the same bytes every call: made once per thread and copied out (the export drew it again each frame).
pub fn puff_atlas() -> Vec<u8> {
	thread_local! {
		static MADE: std::cell::OnceCell<Vec<u8>> = const { std::cell::OnceCell::new() };
	}
	MADE.with(|m| m.get_or_init(make_puff_atlas).clone())
}

fn make_puff_atlas() -> Vec<u8> {
	let (size, cell) = (128usize, 64usize);
	let mut data = vec![0u8; size * size * 4];
	let hash = |x: f64, y: f64, v: f64| {
		let h = math::sin(x * 127.1 + y * 311.7 + v * 74.7) * 43758.5453;
		h - math::floor(h)
	};
	let noise = |x: f64, y: f64, v: f64| {
		let (ix, iy) = (math::floor(x), math::floor(y));
		let (fx, fy) = (x - ix, y - iy);
		let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
		let top = hash(ix, iy, v) + (hash(ix + 1.0, iy, v) - hash(ix, iy, v)) * sx;
		let bottom = hash(ix, iy + 1.0, v) + (hash(ix + 1.0, iy + 1.0, v) - hash(ix, iy + 1.0, v)) * sx;
		top + (bottom - top) * sy
	};
	for v in 0..4usize {
		let vf = v as f64;
		for y in 0..cell {
			for x in 0..cell {
				let nx = (x as f64 + 0.5) / cell as f64 * 2.0 - 1.0;
				let ny = (y as f64 + 0.5) / cell as f64 * 2.0 - 1.0;
				let r = math::hypot(nx, ny);
				let mut a = (-r * r * 4.2).exp() * (1.0 - 1f64.min(0f64.max((r - 0.82) / 0.18)));
				if v > 0 {
					let fbm = 0.55 * noise(nx * 3.0 + 5.0, ny * 3.0, vf) + 0.3 * noise(nx * 6.0, ny * 6.0 + 3.0, vf) + 0.15 * noise(nx * 12.0 + 1.0, ny * 12.0, vf);
					a *= 1f64.min(0f64.max(1.6 * fbm - 0.25));
				}
				let i = (((v >> 1) * cell + y) * size + (v & 1) * cell + x) * 4;
				let byte = math::round(255.0 * 1f64.min(a)) as u8;
				data[i..i + 4].fill(byte);
			}
		}
	}
	data
}

/// The instance buffers the JS `update` writes for what `effects::evaluate` drew (each the capacity long, zeros
/// past the count), and the two counts.
pub struct Instances {
	pub particles: Vec<(&'static str, Vec<f32>)>,
	pub ribbons: Vec<(&'static str, Vec<f32>)>,
	pub particle_count: usize,
	pub ribbon_count: usize,
}

/// `update(scene, frame, opacity)`'s writes: particles and segments in the order drawn, each mesh up to its cap.
pub fn instances(drawn: &[Drawn]) -> Instances {
	let mut p: Vec<(&'static str, Vec<f32>)> = PARTICLE_LAYOUT.iter().map(|(k, w)| (*k, vec![0f32; EFFECT_PARTICLE_CAP * w])).collect();
	let mut r: Vec<(&'static str, Vec<f32>)> = RIBBON_LAYOUT.iter().map(|(k, w)| (*k, vec![0f32; EFFECT_SEGMENT_CAP * w])).collect();
	let (mut n, mut m) = (0usize, 0usize);
	let set = |buf: &mut Vec<f32>, at: usize, vals: &[f64]| {
		for (i, v) in vals.iter().enumerate() {
			buf[at + i] = *v as f32;
		}
	};
	for d in drawn {
		match d {
			Drawn::Particle { x, y, z, size, angle, variant, additive, r: cr, g, b, alpha, sx, sy, sz, .. } => {
				if n >= EFFECT_PARTICLE_CAP {
					continue;
				}
				let add = if *additive { 1.0 } else { 0.0 };
				set(&mut p[0].1, n * 3, &[*x, *y, *z]);
				set(&mut p[1].1, n * 4, &[*size, *angle, *variant, 1.0 - add]);
				set(&mut p[2].1, n * 4, &[*cr, *g, *b, *alpha]);
				set(&mut p[3].1, n * 4, &[*sx, *sy, *sz, add]);
				n += 1;
			}
			Drawn::Segment { a0, b0, a1, b1, alpha0, alpha1, color, additive } => {
				if m >= EFFECT_SEGMENT_CAP {
					continue;
				}
				set(&mut r[0].1, m * 3, a0);
				set(&mut r[1].1, m * 3, b0);
				set(&mut r[2].1, m * 3, a1);
				set(&mut r[3].1, m * 3, b1);
				set(&mut r[4].1, m * 2, &[*alpha0, *alpha1]);
				set(&mut r[5].1, m * 4, &[color[0], color[1], color[2], if *additive { 1.0 } else { 0.0 }]);
				m += 1;
			}
		}
	}
	Instances { particles: p, ribbons: r, particle_count: n, ribbon_count: m }
}

/// The data texture of `count` instances whose attributes are `bufs` (in `layout` order, each `width` floats an
/// instance, as `instances` writes them): each instance's attributes one after another, [`STRIDE`] floats an instance,
/// [`PER_ROW`] instances a row, each float's four little-end bytes one texel (R the lowest), rows top first; the
/// effect program reads them back bit for bit (graph/effect_programs.rs).
///
/// [`STRIDE`]: crate::graph::effect_programs::STRIDE
/// [`PER_ROW`]: crate::graph::effect_programs::PER_ROW
pub fn data_texture(layout: &[(&str, usize)], bufs: &[Vec<f32>], count: usize) -> Texture {
	use crate::graph::effect_programs::{PER_ROW, STRIDE};
	let (stride, per_row) = (STRIDE as usize, PER_ROW as usize);
	let width = stride * per_row;
	let height = count.div_ceil(per_row).max(1);
	let mut rgba = vec![0u8; width * height * 4];
	for i in 0..count {
		let mut k = 0;
		for ((_, w), buf) in layout.iter().zip(bufs) {
			for j in 0..*w {
				let v = buf.get(i * w + j).copied().unwrap_or(0.0);
				let at = ((i / per_row) * width + (i % per_row) * stride + k) * 4;
				rgba[at..at + 4].copy_from_slice(&v.to_le_bytes());
				k += 1;
			}
		}
	}
	Texture { width: width as u32, height: height as u32, rgba, srgb: false, wrap: [Wrap::Clamp, Wrap::Clamp], filter: Filter::Nearest, repeat: [1.0, 1.0], offset: [0.0, 0.0], rotation: 0.0 }
}

/// Half the side of the box the two unindexed points of [`quads`] span: the mesh's bounding sphere is centred on the
/// origin (three's sphere of an InstancedMesh whose instance matrices are zero) and covers any view, so the item is
/// never culled (the JS sets `frustumCulled = false`).
const ANCHOR: f32 = 1.0e6;

/// `count` quads of PlaneGeometry(1, 1)'s indices (`4i + [0, 2, 1, 2, 3, 1]`) whose corners all sit at the origin:
/// the effect program places them from `vertex_index` and the data texture; any other program draws nothing.
pub fn quads(count: usize) -> Mesh {
	if count == 0 {
		return Mesh { topology: Some(Topology::Triangles), ..Default::default() };
	}
	let mut positions = vec![[0.0f32; 3]; count * 4];
	positions.push([-ANCHOR; 3]);
	positions.push([ANCHOR; 3]);
	let indices = (0..count as u32).flat_map(|i| [0, 2, 1, 2, 3, 1].map(|k| 4 * i + k)).collect();
	Mesh { positions, indices, topology: Some(Topology::Triangles), ..Default::default() }
}

/// The puff atlas as a list texture (frame::Texture lists rows top to bottom: the JS buffer's last row first, so the
/// GPU's row 0 is the JS buffer's row 0, uv y 0).
pub fn atlas_texture() -> Texture {
	let rgba: Vec<u8> = puff_atlas().chunks_exact(128 * 4).rev().flatten().copied().collect();
	Texture { width: 128, height: 128, rgba, srgb: false, wrap: [Wrap::Clamp, Wrap::Clamp], filter: Filter::Mipmap, repeat: [1.0, 1.0], offset: [0.0, 0.0], rotation: 0.0 }
}

/// The puff atlas and its mipmaps (`generateMipmaps`: each level the mean of 2 x 2 texels of the one before, rounded),
/// rows in the JS buffer's order, level 0 first.
pub fn atlas_mips() -> Vec<(u32, Vec<u8>)> {
	let mut levels = vec![(128u32, puff_atlas())];
	while levels.last().unwrap().0 > 1 {
		let (size, data) = levels.last().unwrap();
		let (s, half) = (*size as usize, (*size / 2) as usize);
		let mut next = vec![0u8; half * half * 4];
		for y in 0..half {
			for x in 0..half {
				for c in 0..4 {
					let at = |xx: usize, yy: usize| data[(yy * s + xx) * 4 + c] as u32;
					let sum = at(2 * x, 2 * y) + at(2 * x + 1, 2 * y) + at(2 * x, 2 * y + 1) + at(2 * x + 1, 2 * y + 1);
					next[(y * half + x) * 4 + c] = ((sum + 2) / 4) as u8;
				}
			}
		}
		levels.push((half as u32, next));
	}
	levels
}

/// `effectMaterial`: premultiplied custom blending (One, OneMinusSrcAlpha), lit, fogged, transparent, no depth
/// write, both sides. `Blend::Normal` stands for the custom blending: the effects pass blends premultiplied itself.
fn effect_base() -> MaterialBase {
	MaterialBase { opacity: 1.0, transparent: true, side: Side::Double, blend: Blend::Normal, depth_test: true, depth_write: false, alpha_test: 0.0, vertex_colors: false, polygon_offset: None, tone_mapped: true, fog: true }
}

/// The uniforms of an effect material: `globalOpacity`, the depth pass's own distance (render-passes.js `ownDepth`:
/// `passDepth`, `passNear`, `passFar`, `passCurve`, and `allowOverride` false while it is on), the instance count, the
/// atlas (`map`, particles) and the data texture (`instances`).
fn effect_uniforms(count: usize, opacity: f64, own_depth: Option<crate::passes::DepthRamp>, map: Option<TextureId>, data: TextureId) -> Vec<(String, Param)> {
	let mut u = vec![("count".into(), Param::Int(count as i32)), ("globalOpacity".into(), Param::Float(opacity as f32))];
	match own_depth {
		Some(r) => u.extend([("passDepth".into(), Param::Float(1.0)), ("passNear".into(), Param::Float(r.near)), ("passFar".into(), Param::Float(r.range)), ("passCurve".into(), Param::Float(r.curve)), ("allowOverride".into(), Param::Bool(false))]),
		None => u.extend([("passDepth".into(), Param::Float(0.0)), ("passNear".into(), Param::Float(0.1)), ("passFar".into(), Param::Float(40.0)), ("passCurve".into(), Param::Float(0.0))]),
	}
	if let Some(m) = map {
		u.push(("map".into(), Param::Texture(m)));
	}
	u.push(("instances".into(), Param::Texture(data)));
	u
}

/// The sides an effect material is drawn with: three draws a transparent double-sided material in two passes, back
/// faces then front faces. In the colour picture the effects pass does that itself; in a depth pass (`own`) the
/// device draws the item, and its two-pass path for a transparent double-sided material has no pipelines yet
/// (device.rs looks up the culled keys it never made: port/bind-effects.md), so the material is given as two, a
/// back-side and a front-side copy, drawn in that order (same item order, same sort keys).
fn sides(base: &MaterialBase, own: bool) -> Vec<MaterialBase> {
	if own && base.side == Side::Double {
		vec![MaterialBase { side: Side::Back, ..base.clone() }, MaterialBase { side: Side::Front, ..base.clone() }]
	} else {
		vec![base.clone()]
	}
}

/// The two instanced meshes for what `effects::evaluate` drew, with their materials (Program "effects/particles",
/// "effects/ribbons"), the puff atlas and the two data textures, for the colour picture.
pub fn effect_meshes(drawn: &[Drawn], opacity: f64) -> Fragment {
	effect_meshes_with(drawn, opacity, None)
}

/// [`effect_meshes`] for a pass: with `own_depth` (the depth pass's ramp) the materials draw their own distance
/// (render-passes.js `ownDepth(ramp)`), else the colour.
pub fn effect_meshes_with(drawn: &[Drawn], opacity: f64, own_depth: Option<crate::passes::DepthRamp>) -> Fragment {
	let inst = instances(drawn);
	let pbufs: Vec<Vec<f32>> = inst.particles.into_iter().map(|(_, v)| v).collect();
	let rbufs: Vec<Vec<f32>> = inst.ribbons.into_iter().map(|(_, v)| v).collect();
	let textures = vec![atlas_texture(), data_texture(&PARTICLE_LAYOUT, &pbufs, inst.particle_count), data_texture(&RIBBON_LAYOUT, &rbufs, inst.ribbon_count)];
	let item = |mesh: u32, material: u32| Item {
		mesh: MeshId(mesh),
		transform: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
		materials: vec![MaterialId(material)],
		pick: PickId(0),
		pick_sub: 0,
		visible: true,
		cast_shadow: false,
		receive_shadow: false,
		// userData.noInk: the editor's ink prepass outlines geometry; a puff of smoke is none
		outline: false,
		render_order: 5,
		layer: Layer::Both,
	};
	let mut f = Fragment { meshes: vec![quads(inst.particle_count), quads(inst.ribbon_count)], textures, ..Default::default() };
	let kinds = [(PARTICLES, inst.particle_count, Some(TextureId(0)), TextureId(1)), (RIBBONS, inst.ribbon_count, None, TextureId(2))];
	for (mesh, (program, count, map, data)) in kinds.into_iter().enumerate() {
		for base in sides(&effect_base(), own_depth.is_some()) {
			f.materials.push(Material::Program { base, program: program.into(), uniforms: effect_uniforms(count, opacity, own_depth, map, data) });
			f.items.push(item(mesh as u32, f.materials.len() as u32 - 1));
		}
	}
	f
}

/// The effects of a document's AUTHORED objects at `frame` under the Studio's take, as [`effect_meshes_with`] draws
/// them (EffectsLayer: `effectSceneOf(objects)` and `meshes.update(scene, frame, opacity)`). Empty when the document
/// has no effect record (EffectsLayer then mounts no meshes).
pub fn document_effects(objects: &[Value], take: Take, frame: f64, opacity: f64, own_depth: Option<crate::passes::DepthRamp>) -> Fragment {
	let (records, scene) = page_scene(objects, take);
	if records.is_empty() {
		return Fragment::default();
	}
	let (_, drawn) = effects::evaluate_effects(&records, &scene, frame, None);
	effect_meshes_with(&drawn, opacity, own_depth)
}

/// [`document_effects`] with an attached emitter's world matrix at a frame (`live`: EffectsLayer's liveWorld, the
/// caller's posed cast; cc-view scene/attach_history.rs), as the Studio's EffectsLayer evaluated them.
pub fn document_effects_live<'a>(objects: &'a [Value], take: Take, frame: f64, opacity: f64, own_depth: Option<crate::passes::DepthRamp>, live: &'a dyn Fn(&str, f64) -> Option<[f64; 16]>) -> Fragment {
	let (records, mut scene) = page_scene(objects, take);
	if records.is_empty() {
		return Fragment::default();
	}
	scene.live = Some(live);
	let (_, drawn) = effects::evaluate_effects(&records, &scene, frame, None);
	effect_meshes_with(&drawn, opacity, own_depth)
}

/// A capture's list (from_trace) with its effect meshes bound: from_trace draws an InstancedMesh as one item per
/// instance (zero matrices) and drops the per-instance attributes; here each effect node's items become one item of
/// [`quads`] with its own material (Program "effects/particles" or "effects/ribbons", the dump's base and uniforms:
/// `globalOpacity`, and in a depth pass `passDepth` and the ramp it drew its own distance with), the puff atlas and
/// the node's instance attributes as a data texture. Returns how many nodes it bound.
pub fn bind_trace(cap: &crate::trace::Capture, list: &mut crate::frame::DrawList, extra: &mut crate::from_trace::Extra) -> usize {
	let Some(dump) = &cap.dump else { return 0 };
	let mut atlas: Option<TextureId> = None;
	let mut bound = 0;
	for node in &dump.nodes {
		let Some(geo) = node.geometry.as_deref().and_then(|g| cap.geometry(g)) else { continue };
		let particles = geo.attribute("iPos").is_some();
		if !particles && geo.attribute("rA0").is_none() {
			continue;
		}
		let at: Vec<usize> = extra.item_nodes.iter().enumerate().filter(|(_, n)| **n == node.id).map(|(i, _)| i).collect();
		let Some(&first) = at.first() else { continue };
		let layout: &[(&str, usize)] = if particles { &PARTICLE_LAYOUT } else { &RIBBON_LAYOUT };
		let count = node.rec.num("count").unwrap_or(0.0).max(0.0) as usize;
		let bufs: Vec<Vec<f32>> = layout.iter().map(|(k, _)| geo.attribute(k).and_then(|a| a.data.values(&cap.run).ok()).unwrap_or_default().into_iter().map(|v| v as f32).collect()).collect();
		let old = list.items[first].materials.first().and_then(|m| list.materials.get(m.0 as usize)).cloned();
		let (base, theirs) = match old {
			Some(Material::Program { base, uniforms, .. }) => (base, uniforms),
			_ => (effect_base(), vec![]),
		};
		let f = |k: &str, d: f32| crate::graph::effect_programs::ufloat(&theirs, k, d);
		let own = (f("passDepth", 0.0) > 0.5).then(|| crate::passes::DepthRamp { near: f("passNear", 0.1), range: f("passFar", 40.0), curve: f("passCurve", 0.0), cover: 1.0 });
		let map = if particles {
			Some(*atlas.get_or_insert_with(|| {
				list.textures.push(atlas_texture());
				TextureId(list.textures.len() as u32 - 1)
			}))
		} else {
			None
		};
		list.textures.push(data_texture(layout, &bufs, count));
		let data = TextureId(list.textures.len() as u32 - 1);
		let mut uniforms = effect_uniforms(count, f("globalOpacity", 1.0) as f64, own, map, data);
		if own.is_none() && theirs.iter().any(|(k, v)| k == "allowOverride" && matches!(v, Param::Bool(false))) {
			uniforms.push(("allowOverride".into(), Param::Bool(false)));
		}
		list.meshes.push(quads(count));
		let mesh = MeshId(list.meshes.len() as u32 - 1);
		let mut items = vec![];
		for b in sides(&base, own.is_some()) {
			list.materials.push(Material::Program { base: b, program: if particles { PARTICLES } else { RIBBONS }.into(), uniforms: uniforms.clone() });
			let mut item = list.items[first].clone();
			item.mesh = mesh;
			item.materials = vec![MaterialId(list.materials.len() as u32 - 1)];
			item.transform = node.matrix_world.map(|x| x as f32);
			items.push(item);
		}
		for &i in at.iter().rev() {
			list.items.remove(i);
			extra.item_nodes.remove(i);
		}
		for (k, item) in items.into_iter().enumerate() {
			list.items.insert(first + k, item);
			extra.item_nodes.insert(first + k, node.id);
		}
		bound += 1;
	}
	bound
}

/// Adds a fragment (`effect_meshes`, `glow::object_glow`) to a list: its meshes, textures and materials appended, the
/// items' and the program uniforms' ids renumbered, every item drawn in both layers as given.
pub fn add_to(list: &mut crate::frame::DrawList, f: Fragment) {
	let (m0, t0, a0) = (list.meshes.len() as u32, list.textures.len() as u32, list.materials.len() as u32);
	list.meshes.extend(f.meshes);
	list.textures.extend(f.textures);
	for mut m in f.materials {
		let shift = |t: &mut Option<TextureId>| {
			if let Some(id) = t {
				*id = TextureId(id.0 + t0);
			}
		};
		match &mut m {
			Material::Standard { map, normal_map, roughness_map, .. } => {
				shift(map);
				shift(normal_map);
				shift(roughness_map);
			}
			Material::Physical { map, .. } | Material::Basic { map, .. } | Material::Sprite { map, .. } => shift(map),
			Material::Matcap { matcap, .. } => shift(matcap),
			Material::Program { uniforms, .. } => {
				for (_, p) in uniforms.iter_mut() {
					if let Param::Texture(id) = p {
						*id = TextureId(id.0 + t0);
					}
				}
			}
			Material::Normal { .. } | Material::Line { .. } => {}
		}
		list.materials.push(m);
	}
	for mut it in f.items {
		it.mesh = MeshId(it.mesh.0 + m0);
		it.materials = it.materials.iter().map(|m| MaterialId(m.0 + a0)).collect();
		list.items.push(it);
	}
	list.lights.extend(f.lights);
}

/// EffectsLayer's scene for a document: the effect records of its AUTHORED objects, the lookup, the
/// authored-hidden ids and the Studio's take (`{ frameCount, fps, objectTracks }`).
pub fn page_scene(objects: &[Value], take: Take) -> (Vec<&Value>, EffectScene<'_>) {
	let (records, hidden) = effects::effect_scene_of(objects);
	(records, EffectScene { lookup: EffectScene::lookup_of(objects), take, hidden: Some(hidden), live: None })
}

/// Round 4's first form of the particle and ribbon programs against a stand-in prelude, kept only because
/// tests/picture-finish.rs (`wgsl_compiles`, not this lane's file) compiles it; the drawn programs are
/// graph/effect_programs.rs `EFFECT_WGSL`. The join removes both (port/bind-effects.md).
pub const WGSL: &str = r#"
struct EffectCamera { view: mat4x4<f32>, projection: mat4x4<f32> };
struct EffectParams { globalOpacity: f32, passDepth: f32, passNear: f32, passFar: f32, passCurve: f32 };
@group(2) @binding(0) var<uniform> effectCamera: EffectCamera;
@group(2) @binding(1) var<uniform> effectParams: EffectParams;
@group(2) @binding(2) var effectMap: texture_2d<f32>;
@group(2) @binding(3) var effectSampler: sampler;

const RECIPROCAL_PI: f32 = 0.3183098861837907;
const PI: f32 = 3.141592653589793;
const EMISSIVE_COVER: f32 = 0.85;

fn effectLight(base: vec3<f32>, viewPos: vec3<f32>) -> vec3<f32> {
	let n = vec3<f32>(0.0, 0.0, 1.0);
	var irradiance = cc_ambient_irradiance();
	irradiance += cc_hemisphere_irradiance(n);
	for (var i = 0u; i < cc_dir_count(); i++) {
		irradiance += cc_dir_color(i) * (0.55 + 0.45 * dot(n, cc_dir_direction(i)));
	}
	for (var i = 0u; i < cc_point_count(); i++) {
		let toLight = cc_point_position(i) - viewPos; let d = length(toLight);
		irradiance += cc_point_color(i) * cc_distance_attenuation(d, cc_point_distance(i), cc_point_decay(i)) * (0.55 + 0.45 * dot(n, toLight / max(d, 1e-4)));
	}
	for (var i = 0u; i < cc_spot_count(); i++) {
		let toLight = cc_spot_position(i) - viewPos; let d = length(toLight); let l = toLight / max(d, 1e-4);
		let cone = cc_spot_attenuation(cc_spot_cone_cos(i), cc_spot_penumbra_cos(i), dot(l, cc_spot_direction(i)));
		irradiance += cc_spot_color(i) * cone * cc_distance_attenuation(d, cc_spot_distance(i), cc_spot_decay(i)) * (0.55 + 0.45 * dot(n, l));
	}
	return base * irradiance * RECIPROCAL_PI;
}

// Tone map and encode like every stage material, then fog (additive light fades into it instead), then premultiply.
fn effectOut(color: vec3<f32>, alpha: f32, additive: f32, fogDepth: f32) -> vec4<f32> {
	var rgb = cc_tone_and_encode(color);
	let fogF = cc_fog_factor(fogDepth);
	if (additive > 0.5) { rgb = rgb * (1.0 - fogF); } else { rgb = mix(rgb, cc_fog_color(), fogF); }
	return vec4<f32>(rgb * alpha, select(alpha, alpha * EMISSIVE_COVER, additive > 0.5));
}

// The depth pass's value for a fragment at this view position (the pass's own ramp), premultiplied.
fn effectDepth(viewPos: vec3<f32>, alpha: f32) -> vec4<f32> {
	return vec4<f32>(vec3<f32>(cc_depth_ramp(-viewPos.z, effectParams.passNear, effectParams.passFar, effectParams.passCurve)) * alpha, alpha);
}

struct ParticleOut {
	@builtin(position) position: vec4<f32>,
	@location(0) uv: vec2<f32>,
	@location(1) color: vec4<f32>,
	@location(2) lit: f32,
	@location(3) add: f32,
	@location(4) viewPos: vec3<f32>,
};

// GLSL mod(): x - y * floor(x / y)
fn glslMod(x: f32, y: f32) -> f32 { return x - y * floor(x / y); }

@vertex fn particleVertex(@location(0) position: vec3<f32>, @location(1) uv: vec2<f32>,
	@location(2) iPos: vec3<f32>, @location(3) iParams: vec4<f32>, @location(4) iColor: vec4<f32>, @location(5) iStreak: vec4<f32>) -> ParticleOut {
	let center = effectCamera.view * vec4<f32>(iPos, 1.0);
	let streak = (effectCamera.view * vec4<f32>(iStreak.xyz, 0.0)).xyz;
	let size = iParams.x; let len = length(streak.xy);
	var offset: vec2<f32>;
	if (len > size * 0.25) {
		let along = streak.xy / len;
		offset = along * position.y * (size + len) + vec2<f32>(-along.y, along.x) * position.x * size;
	} else {
		let c = cos(iParams.y); let s = sin(iParams.y);
		offset = size * vec2<f32>(c * position.x - s * position.y, s * position.x + c * position.y);
	}
	let mvPosition = center + vec4<f32>(offset, 0.0, 0.0);
	var out: ParticleOut;
	out.position = effectCamera.projection * mvPosition;
	out.uv = (uv + vec2<f32>(glslMod(iParams.z, 2.0), floor(iParams.z / 2.0))) * 0.5;
	out.color = iColor; out.lit = iParams.w; out.add = iStreak.w; out.viewPos = mvPosition.xyz;
	return out;
}

@fragment fn particleFragment(in: ParticleOut) -> @location(0) vec4<f32> {
	// the atlas's texture row 0 is the JS buffer's row 0 (uv y 0)
	let alpha = in.color.a * textureSample(effectMap, effectSampler, in.uv).r * effectParams.globalOpacity;
	if (alpha < 0.002) { discard; }
	if (effectParams.passDepth > 0.5) { return effectDepth(in.viewPos, alpha); }
	let base = select(in.color.rgb, effectLight(in.color.rgb, in.viewPos), in.lit > 0.5);
	return effectOut(base, alpha, in.add, -in.viewPos.z);
}

struct RibbonOut {
	@builtin(position) position: vec4<f32>,
	@location(0) alpha: f32,
	@location(1) across: f32,
	@location(2) color: vec3<f32>,
	@location(3) add: f32,
	@location(4) viewPos: vec3<f32>,
};

@vertex fn ribbonVertex(@location(0) position: vec3<f32>,
	@location(2) rA0: vec3<f32>, @location(3) rB0: vec3<f32>, @location(4) rA1: vec3<f32>, @location(5) rB1: vec3<f32>, @location(6) rAlpha: vec2<f32>, @location(7) rColor: vec4<f32>) -> RibbonOut {
	let along = position.x + 0.5; let across = position.y + 0.5;
	let world = mix(mix(rA0, rB0, across), mix(rA1, rB1, across), along);
	let mvPosition = effectCamera.view * vec4<f32>(world, 1.0);
	var out: RibbonOut;
	out.position = effectCamera.projection * mvPosition;
	out.alpha = mix(rAlpha.x, rAlpha.y, along); out.across = across; out.color = rColor.rgb; out.add = rColor.a; out.viewPos = mvPosition.xyz;
	return out;
}

@fragment fn ribbonFragment(in: RibbonOut) -> @location(0) vec4<f32> {
	let alpha = in.alpha * pow(sin(PI * in.across), 0.6) * effectParams.globalOpacity;
	if (alpha < 0.002) { discard; }
	if (effectParams.passDepth > 0.5) { return effectDepth(in.viewPos, alpha); }
	let base = select(effectLight(in.color, in.viewPos), in.color, in.add > 0.5);
	return effectOut(base, alpha, in.add, -in.viewPos.z);
}
"#;

// ---------- the check ----------

/// `objectTracksOf(motion, characters)` (src/domains/motion/object-tracks.js) for a saved document: every cast row's
/// installed take (`motionTake.spec.raw`, src/motion-v4/track/codec.js) in the scene's cast order, its object tracks by
/// id, a later row's track of the same id replacing an earlier one. The check's stand-in for the take the Studio
/// decodes (the body group decodes takes in the kernel, `cc_body`); a take that does not read is left out.
pub fn object_tracks_of(doc: &Value) -> Vec<(String, effects::ObjectTrack)> {
	let mut tracks: Vec<(String, effects::ObjectTrack)> = Vec::new();
	let scene = crate::trace::active_scene(doc);
	let cast = scene.and_then(|s| s.path(&["stage", "characters"]).or_else(|| s.get("characters"))).and_then(Value::as_arr).unwrap_or(&[]);
	let floats = |v: Option<&Value>| -> Option<Vec<f64>> {
		let b = crate::cases::b64_decode(v?.as_str()?)?;
		Some(b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f64).collect())
	};
	for c in cast {
		let Some(raw) = c.path(&["motionTake", "spec", "raw"]) else { continue };
		let Some(frames) = raw.get("frames").and_then(Value::as_f64) else { continue };
		let Some(objects) = raw.get("objects").and_then(Value::as_obj) else { continue };
		for (id, t) in objects {
			let vis = t.get("vis").and_then(Value::as_str).and_then(crate::cases::b64_decode).map(|b| b.iter().map(|x| *x as f64).collect());
			let track = effects::ObjectTrack { frame_count: frames, pos: floats(t.get("pos")), quat: floats(t.get("quat")), vis, lvl: None, hold: None, world: None };
			match tracks.iter_mut().find(|(k, _)| k == id) {
				Some(slot) => slot.1 = track,
				None => tracks.push((id.clone(), track)),
			}
		}
	}
	tracks
}

/// The module against the JS original's records (tests/traces.rs runs it): every dump's two effect nodes (geometry
/// with `iPos` / `rA0`) against what the port writes for that document at the capture's frame through EffectsLayer's
/// scene (the Studio's take: the plan's frame count, 24 fps, no object track), by count, by the instance attributes
/// up to the count (1e-5), by the global opacity, and the puff atlas texels exactly.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	use crate::measure::{first_num_diff, CaseResult};
	let mut out = Vec::new();
	let plan = std::fs::read_to_string(inputs.corpus().join("plan.json")).ok().and_then(|t| cc_doc::json::parse(&t).ok());
	let frame_count = |doc: &str| -> f64 {
		plan.as_ref().and_then(|p| p.get("docs")).and_then(Value::as_arr).and_then(|d| d.iter().find(|x| x.get("id").and_then(Value::as_str) == Some(doc))).and_then(|x| x.get("frameCount")).and_then(Value::as_f64).unwrap_or(f64::NAN)
	};
	let atlas = puff_atlas();
	let mut docs: Vec<(String, Option<Vec<Value>>)> = Vec::new();
	let mut doc_tracks: Vec<(String, Vec<(String, effects::ObjectTrack)>)> = Vec::new();
	for (doc, name) in inputs.captures() {
		let case = format!("{doc}/{name}");
		let Ok(cap) = inputs.capture(&doc, &name) else {
			out.push(CaseResult::differs(case, "capture unreadable"));
			continue;
		};
		let Some(dump) = &cap.dump else { continue };
		let nodes: Vec<&crate::trace::Node> = dump.nodes.iter().filter(|n| n.geometry.as_deref().and_then(|g| cap.geometry(g)).is_some_and(|g| g.attribute("iPos").is_some() || g.attribute("rA0").is_some())).collect();
		if !docs.iter().any(|(d, _)| *d == doc) {
			let parsed = cap.document(inputs.corpus()).ok();
			docs.push((doc.clone(), parsed.as_ref().map(|d| effects::scene_objects(d).0)));
			doc_tracks.push((doc.clone(), parsed.as_ref().map(object_tracks_of).unwrap_or_default()));
		}
		let objects = docs.iter().find(|(d, _)| *d == doc).and_then(|(_, o)| o.as_ref());
		let Some(objects) = objects else {
			out.push(CaseResult::differs(case, "document unreadable"));
			continue;
		};
		let any = objects.iter().any(|o| o.get("renderer").and_then(Value::as_str) == Some(effects::EFFECT_KIND));
		if !any {
			if !nodes.is_empty() {
				out.push(CaseResult::differs(case, "effect meshes drawn for a document without an effect"));
			}
			continue;
		}
		// The dump is of the capture's first scene call. When the page drew a pass of its own first (a viewport
		// prepass with an override material, after a switch of looks), the effect meshes are hidden in it and their
		// instance buffers are not recorded: that capture holds no effect data of its frame, and is not a case.
		if nodes.is_empty() && cap.calls.first().is_some_and(|c| c.override_kind.is_some()) {
			continue;
		}
		if nodes.len() != 2 {
			out.push(CaseResult::differs(case, format!("{} effect meshes in the dump", nodes.len())));
			continue;
		}
		let take = Take { frame_count: frame_count(&doc), fps: 24.0, tracks: Some(doc_tracks.iter().find(|(d, _)| *d == doc).map(|(_, t)| t.clone()).unwrap_or_default()) };
		let (records, scene) = page_scene(objects, take);
		let (_, drawn) = effects::evaluate_effects(&records, &scene, cap.frame as f64, None);
		let inst = instances(&drawn);
		let mut differs: Option<String> = None;
		for node in &nodes {
			let geo = cap.geometry(node.geometry.as_deref().unwrap()).unwrap();
			let particles = geo.attribute("iPos").is_some();
			let (layout, bufs, count) = if particles { (&PARTICLE_LAYOUT[..], &inst.particles, inst.particle_count) } else { (&RIBBON_LAYOUT[..], &inst.ribbons, inst.ribbon_count) };
			let theirs_count = node.rec.num("count").unwrap_or(-1.0);
			if theirs_count != count as f64 {
				differs = Some(format!("{} count {count} vs {theirs_count}", if particles { "particles" } else { "ribbons" }));
				break;
			}
			for ((key, width), (_, ours)) in layout.iter().zip(bufs.iter()) {
				let Some(attr) = geo.attribute(key) else {
					differs = Some(format!("{key} missing"));
					break;
				};
				let Ok(vals) = attr.data.values(&cap.run) else {
					differs = Some(format!("{key} blob unreadable"));
					break;
				};
				let n = count * width;
				let ours: Vec<f64> = ours[..n].iter().map(|v| *v as f64).collect();
				if let Some(d) = first_num_diff(&ours, vals.get(..n).unwrap_or(&[])) {
					differs = Some(format!("{key} {d}"));
					break;
				}
			}
			if differs.is_some() {
				break;
			}
			let material = node.materials.first().and_then(|m| cap.material(m));
			let opacity = material.and_then(|m| m.uniform("globalOpacity")).and_then(Value::as_f64);
			if opacity != Some(1.0) {
				differs = Some(format!("globalOpacity {opacity:?}"));
				break;
			}
			if particles {
				let tex = material.and_then(|m| m.uniform("map")).and_then(|u| u.get("texture")).map(crate::trace::TextureRec::from);
				let bytes = tex.and_then(|t| t.texels()).and_then(|(_, _, b)| b.bytes(&cap.run).ok());
				if bytes.as_deref() != Some(&atlas[..]) {
					differs = Some("puff atlas texels".into());
					break;
				}
			}
		}
		out.push(match differs {
			None => CaseResult::same(case),
			Some(d) => CaseResult::differs(case, d),
		});
	}
	out
}
