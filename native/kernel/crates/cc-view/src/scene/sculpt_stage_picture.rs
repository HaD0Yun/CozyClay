//! Sculpt mode's turntable picture (lane sm-picture): what `src/sculpt-stage.jsx` `SculptTurntable` and
//! `src/sculpt-part-outline.jsx` `SculptPartOutline` put in the main pane besides the camera, at 148f70a2 (the JS is
//! the specification; the camera is camera/sculpt_turntable.rs, lane page-modes).
//!
//! - Isolation by layer: each frame the target's own nodes on layer 0 join SCULPT_LAYER and the sculpt camera sees
//!   that layer alone, so every other record, the cast, the set, the editor furniture and the document's lights drop
//!   out of the main pane (three.js tests a light's layers against the camera's too). The scene's background, fog
//!   and environment are the scene's, not a node's, and stay.
//! - The turntable furniture on SCULPT_LAYER: a hemisphere light (#ffffff / #3a3c42, 0.9), a key light (1.6) aimed
//!   at the framing's target from (+2.5, floor + 5, +3.5) casting a 1024 shadow over the floor's square of the
//!   stage's first frame (`shadow_half`), a floor disc (radius max(0.9, 1.1 x the framing's radius), 96 segments,
//!   standard, roughness 0.95) and its rim ring (0.985 ..
//!   1 of it, basic), both in the UI theme's tones and without ink (`noInk`), and the clay lump (an icosahedron of
//!   0.32, detail 5, #c99a6e, roughness 0.9) kneading while a run works with no sculpt yet.
//! - The flash: the parts an edit touched glow warm (emissive sin(age / 1400 ms x pi) x 0.55 x (1, 0.62, 0.25)) and
//!   fade; the others are set to no glow while a flash runs (each part owns its material).
//! - The outline of the selected part: per part mesh two shells pushed out along the normals (the vertex shader's
//!   `transformed += normal * width`): back faces 0.02 out in the selection colour (the rim), and front faces 0.002
//!   out, 0.3 opaque, no depth write (the tint); never inked, never culled.
//!
//! - The camera: the turntable's (its lens widened over the dock by `fitVisiblePane`), as DualRender then leaves it
//!   in the editor slot each frame: `updateVisibleViewOffsets` sets its view offset to centre the picture in the part
//!   of the canvas no chrome (outliner, inspector, top bar, dock) covers, the widened lens kept.
//!
//! Per-case numbers of the JS (rule 1/2 data, ported as they are): the tones, light numbers, floor and lump sizes,
//! the flash's 1400 ms and colour, the outline's widths and fallback colour.
use super::three_object::{self as t, M4, V3};
use crate::camera::viewport_visible_rect::{update_visible_view_offset, visible_view_offset, Chrome, DomRect};
use crate::types::{CamState, Setup};
use super::SceneDraw;
use crate::handles::sculpt_pick::{sculpt_part_mesh_ids, SculptPart};
use cc_doc::json::Value;
use cc_doc::math;
use cc_gpu::frame::*;

/// sculpt-mode.js SCULPT_LAYER.
pub const SCULPT_LAYER: u32 = 6;
/// How long a changed part glows after an edit lands (ms).
pub const FLASH_MS: f64 = 1400.0;
/// TURNTABLE_TONES: (floor, ring) for the dark and the light UI theme.
pub const TONES_DARK: (u32, u32) = (0x2c2e34, 0x4a4d56);
pub const TONES_LIGHT: (u32, u32) = (0xd6d8de, 0xb4b7c0);
/// sculpt-part-outline.jsx: the dark theme's selection colour, standing in until the stylesheet is read; the widths.
pub const OUTLINE_COLOR: u32 = 0xe8a33d;
pub const RIM_WIDTH: f64 = 0.02;
pub const TINT_WIDTH: f64 = 0.002;
/// ClayLump.
pub const LUMP_COLOR: u32 = 0xc99a6e;
pub const LUMP_RADIUS: f64 = 0.32;

/// `sculptFraming(...)` as the page computed it: the orbit's target, the floor's height and the framed radius.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Framing {
	pub target: V3,
	pub floor_y: f64,
	pub radius: f64,
}

impl Default for Framing {
	/// The empty turntable's (EMPTY_TARGET, EMPTY_SIZE): what the page shows before it sends its own.
	fn default() -> Framing {
		Framing { target: [0.0, 0.6, 0.0], floor_y: 0.0, radius: 0.5 * (1.0f64 + 1.44 + 1.0).sqrt() }
	}
}

/// `changedParts.ids`: "all", or these part ids.
#[derive(Debug, Clone, PartialEq)]
pub enum FlashIds {
	All,
	Some(Vec<String>),
}

/// A flash that started at `started` (ms, the page's clock).
#[derive(Debug, Clone, PartialEq)]
pub struct Flash {
	pub started: f64,
	pub ids: FlashIds,
}

/// What the stage draws with, as the component's props and state hold it.
#[derive(Debug, Clone)]
pub struct Stage {
	/// The sculpt object on the turntable (None: a run that has no sculpt yet, or no target).
	pub target: Option<String>,
	pub light: bool,
	pub busy: bool,
	pub framing: Framing,
	pub selected: Option<SculptPart>,
	/// The panel's `--select` colour as the stylesheet gives it ("" before it is read).
	pub select_css: String,
	/// The flash running (None: none, or it ended: `flash.nonce = null`).
	pub flash: Option<Flash>,
	/// The page's clock now (ms).
	pub now: f64,
	/// The framing radius of the first frame the stage drew (None until then): the key's shadow box keeps the floor
	/// radius of that frame (see [`shadow_half`]).
	pub first_radius: Option<f64>,
}

/// `Math.max(0.9, framing.radius * 1.1)`.
pub fn floor_radius(f: &Framing) -> f64 {
	0.9f64.max(f.radius * 1.1)
}

/// The half size of the key's square shadow box. three.js computes a shadow camera's projection when it makes the
/// shadow map (WebGLShadowMap.render: `shadow.map === null` ... `shadow.camera.updateProjectionMatrix()`), at the first
/// frame the key draws, and the component's later `shadow-camera-*` props set the bounds without recomputing it; so
/// the box keeps the floor radius of the stage's first frame (the empty turntable's when the target arrives a render
/// later, as App's Sculpt target does) while the stage stays mounted.
pub fn shadow_half(stage: &Stage) -> f64 {
	floor_radius(&Framing { radius: stage.first_radius.unwrap_or(stage.framing.radius), ..stage.framing })
}

/// The outline's colour: `--select` when it is `#rrggbb`, else OUTLINE_COLOR.
pub fn outline_color(css: &str) -> u32 {
	let s = css.trim();
	match s.strip_prefix('#') {
		Some(h) if h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()) => u32::from_str_radix(h, 16).unwrap_or(OUTLINE_COLOR),
		_ => OUTLINE_COLOR,
	}
}

/// The flash's glow `age` ms after it started (0 from FLASH_MS on).
pub fn flash_glow(age: f64) -> f64 {
	if age < FLASH_MS {
		math::sin((age / FLASH_MS).min(1.0) * math::PI) * 0.55
	} else {
		0.0
	}
}

/// Whether the flash ended (`if (age >= FLASH_MS) flash.nonce = null`, after the frame that set no glow).
pub fn flash_ended(flash: &Flash, now: f64) -> bool {
	now - flash.started >= FLASH_MS
}

/// Whether the canvas needs frames: the lump kneads, a flash runs (its rAF runs FLASH_MS + 100 ms).
pub fn animating(stage: &Stage) -> bool {
	(stage.busy && stage.target.is_none()) || stage.flash.as_ref().is_some_and(|f| stage.now - f.started < FLASH_MS + 100.0)
}

/// The turntable's camera `cam` as DualRender draws the main pane with it: dualview.jsx `updateVisibleViewOffsets`
/// for the editor slot (aspect of the main pane, the chrome's visible view offset set or cleared, the projection
/// recomputed with the lens as it is).
/// `canvas`: the viewport canvas's rect (`gl.domElement.getBoundingClientRect()`), `setup.canvas` when not given.
pub fn main_pane_camera(cam: &CamState, setup: &Setup, canvas: Option<[f64; 4]>, chrome: &Chrome) -> CamState {
	let mut c = cam.clone();
	if c.kind != "PerspectiveCamera" || setup.main_pane[3] <= 0.0 {
		return c;
	}
	let aspect = setup.main_pane[2] / setup.main_pane[3];
	update_visible_view_offset(&mut c, visible_view_offset(Some(DomRect::from_rect(canvas.unwrap_or(setup.canvas))), chrome, aspect), aspect);
	c
}

// ------------------------------------------------------------------------------------------------ isolation

/// The items of `draw` the sculpt camera sees: the target's own nodes (`sceneObjectId`) that are on layer 0 (its
/// editor chrome is not).
pub fn isolated_items(draw: &SceneDraw, target: Option<&str>) -> Vec<usize> {
	let Some(id) = target else { return Vec::new() };
	draw.info.iter().enumerate().filter(|(_, info)| info.layers & 1 != 0 && info.owner.get("sceneObjectId").and_then(Value::as_str) == Some(id)).map(|(i, _)| i).collect()
}

/// `draw` with only the items `keep` (their meshes, and the extras that point at items, renumbered) and no lights
/// nor overlays: the picture the sculpt camera's layer holds before the turntable's furniture joins it.
pub fn isolate(draw: &SceneDraw, keep: &[usize]) -> SceneDraw {
	let src = &draw.list;
	let mut meshes: Vec<Mesh> = Vec::new();
	let mut mesh_of: Vec<Option<u32>> = vec![None; src.meshes.len()];
	let mut items = Vec::with_capacity(keep.len());
	let mut at: Vec<Option<usize>> = vec![None; src.items.len()];
	for (n, &i) in keep.iter().enumerate() {
		let mut item = src.items[i].clone();
		let m = item.mesh.0 as usize;
		if let Some(slot) = mesh_of.get_mut(m) {
			let id = *slot.get_or_insert_with(|| {
				meshes.push(src.meshes[m].clone());
				meshes.len() as u32 - 1
			});
			item.mesh = MeshId(id);
		}
		items.push(item);
		at[i] = Some(n);
	}
	let mut ext = src.ext.clone();
	ext.instances = src.ext.instances.iter().filter_map(|x| at.get(x.item).copied().flatten().map(|n| Instances { item: n, ..x.clone() })).collect();
	ext.sprite_centers = src.ext.sprite_centers.iter().filter_map(|(i, c)| at.get(*i).copied().flatten().map(|n| (n, *c))).collect();
	ext.not_culled = src.ext.not_culled.iter().filter_map(|i| at.get(*i).copied().flatten()).collect();
	ext.light_shadows.clear();
	let list = DrawList { meshes, textures: src.textures.clone(), materials: src.materials.clone(), items, lights: Vec::new(), camera: src.camera.clone(), look: src.look.clone(), overlays: Vec::new(), layer: src.layer, ext };
	SceneDraw { list, info: keep.iter().map(|&i| draw.info[i].clone()).collect(), light_owners: Vec::new(), lights: Vec::new(), background: draw.background.clone(), fog: draw.fog.clone() }
}

// ------------------------------------------------------------------------------------------------ the furniture

fn base(opacity: f32, transparent: bool, side: Side, depth_write: bool) -> MaterialBase {
	MaterialBase { opacity, transparent, side, blend: Blend::Normal, depth_test: true, depth_write, alpha_test: 0.0, vertex_colors: false, polygon_offset: None, tone_mapped: true, fog: true }
}
fn rgb(c: [f64; 3]) -> Rgb {
	[c[0] as f32, c[1] as f32, c[2] as f32]
}
fn f32m(m: &M4) -> Mat4 {
	let mut o = [0f32; 16];
	for (a, b) in o.iter_mut().zip(m) {
		*a = *b as f32;
	}
	o
}
fn item(mesh: MeshId, transform: Mat4, material: MaterialId) -> Item {
	Item { mesh, transform, materials: vec![material], pick: PickId(0), pick_sub: 0, visible: true, cast_shadow: false, receive_shadow: false, outline: false, render_order: 0, layer: Layer::Both }
}
fn push_mesh(list: &mut DrawList, m: Mesh) -> MeshId {
	list.meshes.push(m);
	MeshId(list.meshes.len() as u32 - 1)
}
fn push_material(list: &mut DrawList, m: Material) -> MaterialId {
	list.materials.push(m);
	MaterialId(list.materials.len() as u32 - 1)
}
fn standard(color: u32, roughness: f32) -> Material {
	Material::Standard { base: base(1.0, false, Side::Front, true), color: rgb(t::color_hex(color)), roughness, metalness: 0.0, emissive: [0.0; 3], emissive_intensity: 1.0, flat_shading: false, map: None, normal_map: None, roughness_map: None, env_map_intensity: 1.0 }
}
fn three_mesh(g: &super::three_geometry::Geometry) -> Mesh {
	Mesh { positions: g.position.clone(), normals: g.normal.clone(), uvs: g.uv.clone(), colors: Vec::new(), indices: g.index.clone().unwrap_or_default(), topology: Some(Topology::Triangles), groups: Vec::new() }
}
fn shape_mesh(g: &cc_shape::buffer::Geometry) -> Mesh {
	let v3 = |name: &str| -> Vec<Vec3> { g.attribute(name).filter(|a| a.size >= 3).map(|a| a.array.chunks_exact(a.size).map(|c| [c[0], c[1], c[2]]).collect()).unwrap_or_default() };
	let uvs = g.attribute("uv").filter(|a| a.size >= 2).map(|a| a.array.chunks_exact(a.size).map(|c| [c[0], c[1]]).collect()).unwrap_or_default();
	Mesh { positions: v3("position"), normals: v3("normal"), uvs, colors: Vec::new(), indices: g.index.clone().unwrap_or_default(), topology: Some(Topology::Triangles), groups: Vec::new() }
}

/// The turntable's lights, floor disc, ring and (while a run works with no sculpt) the clay lump, added to `list`.
pub fn furniture(list: &mut DrawList, stage: &Stage) {
	let f = stage.framing;
	let r = floor_radius(&f);
	let (floor, ring) = if stage.light { TONES_LIGHT } else { TONES_DARK };
	list.lights.push(Light::Hemisphere { sky: rgb(t::color_hex(0xffffff)), ground: rgb(t::color_hex(0x3a3c42)), intensity: 0.9, up: [0.0, 1.0, 0.0] });
	let position = [(f.target[0] + 2.5) as f32, (f.floor_y + 5.0) as f32, (f.target[2] + 3.5) as f32];
	let aim = [f.target[0] as f32, f.target[1] as f32, f.target[2] as f32];
	// three.js DirectionalLightShadow: camera near 0.5, far 500, bias 0, normalBias 0, radius 1; the JS's map size and
	// the square of the first frame (shadow_half)
	let h = shadow_half(stage) as f32;
	let shadow = Shadow { map_size: 1024, bias: 0.0, normal_bias: 0.0, radius: 1.0, ortho: [-h, h, h, -h], near: 0.5, far: 500.0 };
	// cc-gpu fits the first casting directional light of a list to the set as the Room's key (stage-shadow-fit.js
	// followSet, shadow.rs casting_lights); the turntable has no Room key and three.js keeps this key's own box, so
	// that slot is held by a light that adds nothing (intensity 0, no colour) and the key keeps its box
	list.lights.push(Light::Directional { color: [0.0; 3], intensity: 0.0, position, target: aim, shadow: Some(shadow.clone()) });
	list.lights.push(Light::Directional { color: [1.0, 1.0, 1.0], intensity: 1.6, position, target: aim, shadow: Some(shadow) });
	let flat = t::q_from_euler([-math::PI / 2.0, 0.0, 0.0], t::Order::Xyz);
	let at = |dy: f64| f32m(&t::compose([f.target[0], f.floor_y + dy, f.target[2]], flat, [1.0, 1.0, 1.0]));
	if stage.busy && stage.target.is_none() {
		// ClayLump's useFrame at the clock's time (s)
		let time = stage.now / 1000.0;
		let squash = math::sin(time * 3.2) * 0.12;
		let mesh = push_mesh(list, shape_mesh(&cc_shape::three_polyhedron::icosahedron_geometry(LUMP_RADIUS, 5)));
		let m = push_material(list, standard(LUMP_COLOR, 0.9));
		let q = t::q_from_euler([0.0, time * 0.8, 0.0], t::Order::Xyz);
		let mut lump = item(mesh, f32m(&t::compose([f.target[0], f.floor_y + LUMP_RADIUS * (1.0 - squash), f.target[2]], q, [1.0 + squash, 1.0 - squash, 1.0 + squash * 0.6])), m);
		lump.cast_shadow = true;
		lump.outline = true;
		list.items.push(lump);
	}
	let disc = push_mesh(list, three_mesh(&super::three_geometry::circle_geometry(r, 96)));
	let disc_m = push_material(list, standard(floor, 0.95));
	let mut d = item(disc, at(0.001), disc_m);
	d.receive_shadow = true;
	list.items.push(d);
	let ring_mesh = push_mesh(list, three_mesh(&super::three_geometry::ring_geometry(r * 0.985, r, 96, 1)));
	let ring_m = push_material(list, Material::Basic { base: base(1.0, false, Side::Front, true), color: rgb(t::color_hex(ring)), map: None });
	list.items.push(item(ring_mesh, at(0.002), ring_m));
}

// ------------------------------------------------------------------------------------------------ flash and outline

/// The flash's glow on the target's part items (`parts`: per item of `list`, the sculpt part its mesh carries):
/// each part's material copied with its emissive set, the hit parts warm, the others none.
pub fn flash(list: &mut DrawList, parts: &[(usize, String)], stage: &Stage) {
	let Some(flash) = &stage.flash else { return };
	let glow = flash_glow(stage.now - flash.started);
	for (i, part) in parts {
		let hit = match &flash.ids {
			FlashIds::All => true,
			FlashIds::Some(ids) => ids.contains(part),
		};
		let e = if hit { [glow as f32, (glow * 0.62) as f32, (glow * 0.25) as f32] } else { [0.0; 3] };
		let mats = list.items[*i].materials.clone();
		let mut own = Vec::with_capacity(mats.len());
		for m in mats {
			let mut copy = list.materials[m.0 as usize].clone();
			match &mut copy {
				// `child.material.emissive.setRGB(...)`: the colour only, the intensity as it is
				Material::Standard { emissive, .. } | Material::Physical { emissive, .. } => *emissive = e,
				_ => {
					own.push(m);
					continue;
				}
			}
			own.push(push_material(list, copy));
		}
		list.items[*i].materials = own;
	}
}

/// The selected part's shells over its items (`parts` as for [`flash`]): rim then tint per mesh.
pub fn outline(list: &mut DrawList, parts: &[(usize, String)], stage: &Stage) {
	let ids = sculpt_part_mesh_ids(stage.selected.as_ref());
	if ids.is_empty() {
		return;
	}
	let color = rgb(t::color_hex(outline_color(&stage.select_css)));
	let mut rim = None;
	let mut tint = None;
	for (i, part) in parts {
		if !ids.contains(part) {
			continue;
		}
		let rim = *rim.get_or_insert_with(|| push_material(list, Material::Basic { base: base(1.0, false, Side::Back, true), color, map: None }));
		let tint = *tint.get_or_insert_with(|| push_material(list, Material::Basic { base: base(0.3, true, Side::Front, false), color, map: None }));
		let source = list.items[*i].clone();
		let mesh = list.meshes[source.mesh.0 as usize].clone();
		for (material, width) in [(rim, RIM_WIDTH), (tint, TINT_WIDTH)] {
			let mut shell = Mesh { positions: mesh.positions.clone(), normals: mesh.normals.clone(), uvs: Vec::new(), colors: Vec::new(), indices: mesh.indices.clone(), topology: mesh.topology, groups: Vec::new() };
			if shell.normals.len() == shell.positions.len() {
				for (p, n) in shell.positions.iter_mut().zip(&mesh.normals) {
					for k in 0..3 {
						p[k] = (p[k] as f64 + n[k] as f64 * width) as f32;
					}
				}
			}
			let id = push_mesh(list, shell);
			let mut s = item(id, source.transform, material);
			s.visible = source.visible;
			list.items.push(s);
			let n = list.items.len() - 1;
			list.ext.not_culled.push(n);
		}
	}
}
