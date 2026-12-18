//! Program slots (PORT-BIND.md): page `ShaderMaterial`s and `onBeforeCompile` changes the scene pass draws, each a
//! WGSL body (defining `vs_main` and `fs_main`) registered by name. The device asks `draw_of` for every
//! `frame::Material::Program` it has no built-in program for; a name no slot claims is drawn around and named in
//! `GpuRenderer::skipped`, as before the graph.
//!
//! | slot | program name(s) (`Material::Program::program`) | owner |
//! |---|---|---|
//! | 0 | the deck's grid (room.jsx `makeDeckMaterial`, `stage_set::DECK_PROGRAM`), lit | bind-stage |
//! | 1 | the grid floor view (grid-floor.jsx, `stage_set::GRID_PROGRAM`), unlit | bind-stage |
//! | 2 | a material's pattern (material-look.js `addPattern` over material-textures.js, `stage_set::PATTERN_PROGRAM`): drawn by the lit program itself (its pattern code, lit.rs, the uniforms in p10, p13..p15 and the tile in t5) | bind-stage |
//! | 3 | object glow halos (object-glow.js), in effect_programs.rs | bind-effects |
//! | 4 | effect programs (effect-meshes.js), in effect_programs.rs | bind-effects |
//! | 5 | `MeshMatcapMaterial` without a matcap texture (the view ghosts' slots, ghost-set.js): three's meshmatcap fragment, `matcapColor = mix(0.2, 0.8, uv.y)` of the view normal, times the diffuse colour, unlit | page-overlays |
//! | 6..15 | free: a lane adds a row here and a match arm below in the change that binds it | - |
//!
//! Slots 0..2 (lane bind-stage). The JS original is the specification:
//! - `src/room.jsx 191` (makeDeckMaterial: a MeshPhysicalMaterial whose outgoing light is darkened by the minor and
//!   major lines before `opaque_fragment`, polygon offset 1, 1)
//! - `src/grid-floor.jsx 96` (GRID_VERTEX, GRID_FRAGMENT: gl_FragColor written as it is, no tone mapping, colour
//!   space or fog chunk; transparent, no depth write)
//! - `src/material-look.js` (addPattern: the lookMap tile, lookTile, lookExtent, lookGrain, lookAmount, lookMask) over
//!   `src/material-textures.js 157` (`material_look::pattern_pixels`)
use crate::device::{DrawOf, Program};
use crate::frame::{DrawList, Material, MaterialBase, Param, Side, TextureId};
use crate::stage_set::{DECK_GRID_WGSL, DECK_PROGRAM, GRID_FLOOR_WGSL, GRID_PROGRAM, PATTERN_PROGRAM};
use std::sync::OnceLock;

/// Slot 0: the lit program, its outgoing light darkened by the deck's lines (gridInk in p7.w, p8.w). The lines are
/// taken before the lit fragment (derivatives in uniform control flow); the product is the same as the JS's
/// `outgoingLight *= ...` before `opaque_fragment`, which only sets the alpha.
const DECK_MAIN: &str = r#"
@vertex fn vs_main(v: VertexIn) -> VsOut { return vertex_standard(v, material.p[5].w > 0.5 && material.p[5].w < 1.5); }
@fragment fn fs_main(v: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
	let ink = vec2(material.p[7].w, material.p[8].w);
	let lines = 1.0 - max(deck_grid_lines(v.world_position.xz, 1.0, 1.0) * ink.x, deck_grid_lines(v.world_position.xz, 10.0, 1.6) * ink.y);
	let c = lit_fragment(v, front);
	return finish_output(vec4(c.rgb * lines, c.a), v.view_depth, material.p[3].w > 0.5, material.p[10].x > 0.5, false);
}
"#;

/// Slot 1: GridFloor's shader (p0..p3 the minor, major, axis x and axis z colours, p4.x fadeDistance).
const GRID_MAIN: &str = r#"
@vertex fn vs_main(v: VertexIn) -> VsOut { return vertex_standard(v, false); }
@fragment fn fs_main(v: VsOut) -> @location(0) vec4<f32> {
	let c = grid_floor(material.p[0].rgb, material.p[1].rgb, material.p[2].rgb, material.p[3].rgb, material.p[4].x, v.world_position, frame.camera_position.xyz);
	if (c.a <= 0.003) { discard; }
	return c;
}
"#;

/// Slot 5: three.js `meshmatcap.glsl` with no `matcap` map (p0: diffuse, opacity; p1.x tone mapped, p1.y fog):
/// `viewDir = normalize(vViewPosition)`, `x = normalize(vec3(viewDir.z, 0, -viewDir.x))`, `y = cross(viewDir, x)`,
/// `uv = vec2(dot(x, normal), dot(y, normal)) * 0.495 + 0.5`, the colour `diffuse * mix(0.2, 0.8, uv.y)`.
pub const MATCAP_PROGRAM: &str = "MeshMatcapMaterial";
const MATCAP_MAIN: &str = r#"
@vertex fn vs_main(v: VertexIn) -> VsOut { return vertex_standard(v, false); }
@fragment fn fs_main(v: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
	var n = normalize(v.view_normal);
	let view_dir = normalize(v.view_position);
	let x = normalize(vec3(view_dir.z, 0.0, -view_dir.x));
	let y = cross(view_dir, x);
	let uv = vec2(dot(x, n), dot(y, n)) * 0.495 + 0.5;
	let c = vec4(material.p[0].rgb * mix(0.2, 0.8, uv.y), material.p[0].a);
	return finish_output(c, v.view_depth, material.p[1].x > 0.5, material.p[1].y > 0.5, false);
}
"#;

/// The WGSL body of slot `i` (after `device::PRELUDE` and `output::WGSL`; a lit slot also after the lit program).
pub fn wgsl(i: u16) -> Option<&'static str> {
	static DECK: OnceLock<String> = OnceLock::new();
	static GRID: OnceLock<String> = OnceLock::new();
	match i {
		0 => Some(DECK.get_or_init(|| format!("{DECK_GRID_WGSL}{DECK_MAIN}")).as_str()),
		1 => Some(GRID.get_or_init(|| format!("{GRID_FLOOR_WGSL}{GRID_MAIN}")).as_str()),
		// drawn as Program::Lit (draw_of below); the body is the lit program's own entry points
		2 => Some(crate::device::LIT_MAIN),
		3 | 4 => super::effect_programs::wgsl(i),
		5 => Some(MATCAP_MAIN),
		_ => None,
	}
}

/// Slot `i` reads the lights (group 3).
pub fn is_lit(i: u16) -> bool {
	match i {
		0 | 2 => true,
		1 => false,
		3 | 4 => super::effect_programs::is_lit(i),
		_ => false,
	}
}

/// The draw of the page program `name` with its uniforms, when a slot claims it: `Some(Ok(draw))` with
/// `Program::Slot(i)`, `Some(Err(why))` for a claimed program the slot refuses, `None` when no slot claims it.
pub fn draw_of(name: &str, base: &MaterialBase, uniforms: &[(String, Param)], list: &DrawList) -> Option<Result<DrawOf, String>> {
	match name {
		DECK_PROGRAM => return Some(Ok(deck_draw(base, uniforms, list))),
		GRID_PROGRAM => return Some(Ok(grid_draw(base, uniforms))),
		PATTERN_PROGRAM => return Some(pattern_draw(base, uniforms, list)),
		MATCAP_PROGRAM => {
			let mut p = [[0f32; 4]; 16];
			let c = v3(uniforms, "diffuse", [1.0; 3]);
			p[0] = [c[0], c[1], c[2], f(uniforms, "opacity", base.opacity)];
			p[1] = [base.tone_mapped as u8 as f32, base.fog as u8 as f32, 0.0, 0.0];
			return Some(Ok(DrawOf::new(Program::Slot(5), base.clone(), p, [None; 6])));
		}
		_ => {}
	}
	super::effect_programs::draw_of(name, base, uniforms, list)
}

fn u<'a>(uniforms: &'a [(String, Param)], k: &str) -> Option<&'a Param> {
	uniforms.iter().find(|(n, _)| n == k).map(|(_, v)| v)
}
fn f(uniforms: &[(String, Param)], k: &str, d: f32) -> f32 {
	match u(uniforms, k) {
		Some(Param::Float(x)) => *x,
		Some(Param::Int(x)) => *x as f32,
		_ => d,
	}
}
fn b(uniforms: &[(String, Param)], k: &str, d: bool) -> bool {
	match u(uniforms, k) {
		Some(Param::Bool(x)) => *x,
		_ => d,
	}
}
fn v3(uniforms: &[(String, Param)], k: &str, d: [f32; 3]) -> [f32; 3] {
	match u(uniforms, k) {
		Some(Param::Vec3(c)) => *c,
		Some(Param::Floats(c)) if c.len() == 3 => [c[0], c[1], c[2]],
		_ => d,
	}
}
fn tex(uniforms: &[(String, Param)], k: &str) -> Option<TextureId> {
	match u(uniforms, k) {
		Some(Param::Texture(t)) => Some(*t),
		_ => None,
	}
}

/// The material params of the lit program for a Standard or Physical material (the layout of `device::lit_draw`,
/// device.rs "The shader interface") and its textures.
fn lit_params(m: &Material, list: &DrawList) -> ([[f32; 4]; 16], [Option<TextureId>; 6]) {
	let mut p = [[0f32; 4]; 16];
	let side = |b: &MaterialBase| match b.side {
		Side::Front => 0.0,
		Side::Back => 1.0,
		Side::Double => 2.0,
	};
	let uv_of = |map: &Option<TextureId>| crate::unlit::uv_transform(map.and_then(|t| list.textures.get(t.0 as usize)));
	let (base, textures) = match m {
		Material::Standard { base, color, roughness, metalness, emissive, emissive_intensity, flat_shading, map, normal_map, roughness_map, env_map_intensity } => {
			p[0] = [color[0], color[1], color[2], base.opacity];
			p[1] = [emissive[0], emissive[1], emissive[2], *emissive_intensity];
			p[2] = [*roughness, *metalness, *env_map_intensity, base.alpha_test];
			p[3] = [map.is_some() as u8 as f32, normal_map.is_some() as u8 as f32, roughness_map.is_some() as u8 as f32, base.tone_mapped as u8 as f32];
			p[5] = [1.5, 0.0, *flat_shading as u8 as f32, side(base)];
			let uv = uv_of(map);
			p[7] = uv[0];
			p[8] = uv[1];
			p[9] = uv[2];
			(base, [*map, *normal_map, *roughness_map, None, None, None])
		}
		Material::Physical { base, color, roughness, metalness, emissive, emissive_intensity, flat_shading, map, clearcoat, clearcoat_roughness, transmission, thickness, ior, sheen, sheen_color } => {
			p[0] = [color[0], color[1], color[2], base.opacity];
			p[1] = [emissive[0], emissive[1], emissive[2], *emissive_intensity];
			p[2] = [*roughness, *metalness, 1.0, base.alpha_test];
			p[3] = [map.is_some() as u8 as f32, 0.0, 0.0, base.tone_mapped as u8 as f32];
			p[4] = [*clearcoat, *clearcoat_roughness, *transmission, *thickness];
			p[5] = [*ior, *sheen, *flat_shading as u8 as f32, side(base)];
			p[6] = [sheen_color[0], sheen_color[1], sheen_color[2], 0.0];
			let uv = uv_of(map);
			p[7] = uv[0];
			p[8] = uv[1];
			p[9] = uv[2];
			(base, [*map, None, None, None, None, None])
		}
		_ => unreachable!("lit_params of an unlit material"),
	};
	p[10] = [base.fog as u8 as f32, base.vertex_colors as u8 as f32, 0.0, 0.0];
	(p, textures)
}

/// Slot 0: makeDeckMaterial's MeshPhysicalMaterial (roughness 1, metalness 0, specularIntensity 0, its colour and
/// glow) and its line ink. The lit program reads specularIntensity as 1 - p9.w (lit.rs), so every other draw keeps
/// three's default 1.
fn deck_draw(base: &MaterialBase, uniforms: &[(String, Param)], list: &DrawList) -> DrawOf {
	let m = Material::Physical {
		base: base.clone(),
		color: v3(uniforms, "color", [1.0; 3]),
		roughness: f(uniforms, "roughness", 1.0),
		metalness: f(uniforms, "metalness", 0.0),
		emissive: v3(uniforms, "emissive", [0.0; 3]),
		emissive_intensity: f(uniforms, "emissiveIntensity", 1.0),
		flat_shading: false,
		map: None,
		clearcoat: 0.0,
		clearcoat_roughness: 0.0,
		transmission: 0.0,
		thickness: 0.0,
		ior: 1.5,
		sheen: 0.0,
		sheen_color: [0.0; 3],
	};
	let (mut p, textures) = lit_params(&m, list);
	let ink = match u(uniforms, "gridInk") {
		Some(Param::Vec2(v)) => *v,
		_ => [0.0, 0.0],
	};
	p[7][3] = ink[0];
	p[8][3] = ink[1];
	p[9][3] = 1.0 - f(uniforms, "specularIntensity", 1.0);
	DrawOf::new(Program::Slot(0), base.clone(), p, textures)
}

/// Slot 1: GridFloor's uniforms.
fn grid_draw(base: &MaterialBase, uniforms: &[(String, Param)]) -> DrawOf {
	let mut p = [[0f32; 4]; 16];
	for (i, k) in ["minorColor", "majorColor", "axisXColor", "axisZColor"].iter().enumerate() {
		let c = v3(uniforms, k, [0.0; 3]);
		p[i] = [c[0], c[1], c[2], 1.0];
	}
	p[4] = [f(uniforms, "fadeDistance", 120.0), 0.0, 0.0, 0.0];
	DrawOf::new(Program::Slot(1), base.clone(), p, [None; 6])
}

/// Slot 2: the lit material `stage_set::pattern_material` wrote, with the pattern's uniforms where the lit program
/// reads them (`material_look::pattern_params`) and the tile in t5. Without `lookMap` (`stage_set::look_program`
/// with no pattern: a look material three copied, which keeps its numbers but not the pattern) the lit material
/// alone: lookTile 0 turns the pattern code off.
fn pattern_draw(base: &MaterialBase, uniforms: &[(String, Param)], list: &DrawList) -> Result<DrawOf, String> {
	let map = tex(uniforms, "lookMap");
	let m = if b(uniforms, "physical", false) {
		Material::Physical {
			base: base.clone(),
			color: v3(uniforms, "color", [1.0; 3]),
			roughness: f(uniforms, "roughness", 1.0),
			metalness: f(uniforms, "metalness", 0.0),
			emissive: v3(uniforms, "emissive", [0.0; 3]),
			emissive_intensity: f(uniforms, "emissiveIntensity", 1.0),
			flat_shading: b(uniforms, "flatShading", false),
			map: tex(uniforms, "map"),
			clearcoat: f(uniforms, "clearcoat", 0.0),
			clearcoat_roughness: f(uniforms, "clearcoatRoughness", 0.0),
			transmission: f(uniforms, "transmission", 0.0),
			thickness: f(uniforms, "thickness", 0.0),
			ior: f(uniforms, "ior", 1.5),
			sheen: f(uniforms, "sheen", 0.0),
			sheen_color: v3(uniforms, "sheenColor", [0.0; 3]),
		}
	} else {
		Material::Standard {
			base: base.clone(),
			color: v3(uniforms, "color", [1.0; 3]),
			roughness: f(uniforms, "roughness", 1.0),
			metalness: f(uniforms, "metalness", 0.0),
			emissive: v3(uniforms, "emissive", [0.0; 3]),
			emissive_intensity: f(uniforms, "emissiveIntensity", 1.0),
			flat_shading: b(uniforms, "flatShading", false),
			map: tex(uniforms, "map"),
			normal_map: tex(uniforms, "normalMap"),
			roughness_map: tex(uniforms, "roughnessMap"),
			env_map_intensity: f(uniforms, "envMapIntensity", 1.0),
		}
	};
	let (mut p, mut textures) = lit_params(&m, list);
	let amount = match u(uniforms, "lookAmount") {
		Some(Param::Vec4(a)) => a.map(|x| x as f64),
		_ => [0.0; 4],
	};
	let pu = crate::material_look::PatternUniforms { pattern: "", tile: f(uniforms, "lookTile", 0.0) as f64, extent: v3(uniforms, "lookExtent", [1.0; 3]).map(|x| x as f64), grain: f(uniforms, "lookGrain", 0.0) as f64, amount, mask: v3(uniforms, "lookMask", [0.0; 3]).map(|x| x as f64) };
	if let Some(map) = map {
		for (slot, lane, value) in crate::material_look::pattern_params(&pu) {
			p[slot][lane] = value;
		}
		textures[5] = Some(map);
	}
	Ok(DrawOf::new(Program::Lit, base.clone(), p, textures))
}
