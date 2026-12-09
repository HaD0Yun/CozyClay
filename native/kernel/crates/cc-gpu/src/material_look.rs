//! Object looks to materials: presets, finishes, patterns, primitives.
//!
//! Lane `picture-surface` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/material-look.js 192 (lookMaterial)`
//! - `src/material-presets.js 82`
//! - `src/material-textures.js 157 (patternPixels)`
//! - `src/primitive-look.js 38 (depthRankProps)`
//!
//! Measured by: module cases material-look.jsonl, material-presets.jsonl, material-textures.jsonl; materials of each
//! object's meshes in the dumps.
//!
//! `lookMaterial` mints a three.js material; here [`look_mat`] gives every number it sets ([`LookMat`]), and
//! [`look_material`] the draw list's `Material` and the pattern tile. What `frame::Material` cannot hold (the
//! pattern's uniforms, the reflection strength on a bare stage, sheen roughness) stays in [`LookMat`] and is named in
//! `port/picture-surface.md` under "Interface needs".
use crate::frame::{Blend, Filter, Material, MaterialBase, Side, Texture, Wrap};
use crate::measure::{same_num, CaseResult};
use cc_doc::json::Value;

/// How much of what is behind it a clear glass pane covers where the Studio draws it as a plain pane.
pub const GLASS_PANE_OPACITY: f64 = 0.22;
/// object-colors.js GREY_BOX: the blockout grey.
pub const GREY_BOX: &str = "#c2c6c8";
/// material-textures.js PATTERN_SIZE.
pub const PATTERN_SIZE: usize = 256;

/// `physical` of a preset: MeshPhysicalMaterial fields.
#[derive(Debug, Clone, Copy, Default)]
pub struct Physical {
	pub transmission: Option<f64>,
	pub ior: Option<f64>,
	pub clearcoat: Option<f64>,
	pub clearcoat_roughness: Option<f64>,
	pub sheen: Option<f64>,
	pub sheen_roughness: Option<f64>,
}

/// One entry of MATERIAL_LOOKS (every field optional as in the JS).
#[derive(Debug, Clone, Copy)]
pub struct Preset {
	pub name: &'static str,
	pub roughness: f64,
	pub metalness: Option<f64>,
	pub color: Option<&'static str>,
	pub env: Option<f64>,
	pub physical: Option<Physical>,
	pub pattern: Option<&'static str>,
	pub tile: f64,
	pub grain: Option<&'static str>,
	pub contrast: Option<f64>,
	pub bump: Option<f64>,
	pub rough_var: Option<f64>,
	pub mask: Option<&'static str>,
}

const P: Preset = Preset { name: "", roughness: 0.0, metalness: None, color: None, env: None, physical: None, pattern: None, tile: 0.0, grain: None, contrast: None, bump: None, rough_var: None, mask: None };
const PH: Physical = Physical { transmission: None, ior: None, clearcoat: None, clearcoat_roughness: None, sheen: None, sheen_roughness: None };

/// material-presets.js MATERIAL_LOOKS, in its key order.
pub const MATERIAL_LOOKS: [Preset; 14] = [
	Preset { name: "clay", roughness: 0.82, ..P },
	Preset { name: "wood", roughness: 0.68, color: Some("#9a6b3f"), pattern: Some("wood"), tile: 0.5, grain: Some("long"), contrast: Some(0.32), bump: Some(0.0015), rough_var: Some(0.1), ..P },
	Preset { name: "straw", roughness: 0.88, color: Some("#c8a85c"), pattern: Some("straw"), tile: 0.6, grain: Some("hang"), contrast: Some(0.5), bump: Some(0.02), rough_var: Some(0.08), ..P },
	Preset { name: "stone", roughness: 0.9, color: Some("#8d8a83"), pattern: Some("stone"), tile: 1.0, contrast: Some(0.32), bump: Some(0.008), rough_var: Some(0.1), ..P },
	Preset { name: "brick", roughness: 0.88, color: Some("#a5503a"), pattern: Some("brick"), tile: 0.5, grain: Some("hang"), contrast: Some(0.22), bump: Some(0.008), rough_var: Some(0.08), mask: Some("#b9b3a8"), ..P },
	Preset { name: "concrete", roughness: 0.92, color: Some("#a7a49d"), pattern: Some("concrete"), tile: 1.2, contrast: Some(0.2), bump: Some(0.0015), rough_var: Some(0.08), ..P },
	Preset { name: "metal", roughness: 0.32, metalness: Some(1.0), color: Some("#c9ccd1"), env: Some(1.0), pattern: Some("brushed"), tile: 0.4, contrast: Some(0.06), bump: Some(0.0001), rough_var: Some(0.12), ..P },
	Preset { name: "glass", roughness: 0.04, color: Some("#f2f7f7"), env: Some(1.0), physical: Some(Physical { transmission: Some(1.0), ior: Some(1.5), ..PH }), ..P },
	Preset { name: "ceramic", roughness: 0.35, color: Some("#efece4"), env: Some(0.45), physical: Some(Physical { clearcoat: Some(1.0), clearcoat_roughness: Some(0.06), ..PH }), ..P },
	Preset { name: "plastic", roughness: 0.3, env: Some(0.35), ..P },
	Preset { name: "rubber", roughness: 0.92, color: Some("#2d2d2f"), pattern: Some("stipple"), tile: 0.15, contrast: Some(0.08), bump: Some(0.0003), rough_var: Some(0.06), ..P },
	Preset { name: "fabric", roughness: 0.95, pattern: Some("weave"), tile: 0.12, contrast: Some(0.22), bump: Some(0.0008), rough_var: Some(0.05), physical: Some(Physical { sheen: Some(1.0), sheen_roughness: Some(0.6), ..PH }), ..P },
	Preset { name: "paper", roughness: 0.88, color: Some("#ebe6da"), pattern: Some("paper"), tile: 0.25, contrast: Some(0.08), bump: Some(0.0002), ..P },
	Preset { name: "foliage", roughness: 0.62, color: Some("#4f7d34"), pattern: Some("leaves"), tile: 0.6, contrast: Some(0.45), bump: Some(0.015), rough_var: Some(0.15), physical: Some(Physical { sheen: Some(0.8), sheen_roughness: Some(0.45), ..PH }), ..P },
];

/// FINISH_ROUGHNESS: what a finish sets the roughness to.
pub const FINISH_ROUGHNESS: [(&str, f64); 3] = [("matte", 0.85), ("satin", 0.45), ("gloss", 0.12)];

pub fn preset(name: &str) -> Option<&'static Preset> {
	MATERIAL_LOOKS.iter().find(|p| p.name == name)
}

pub fn finish_roughness(finish: &str) -> Option<f64> {
	FINISH_ROUGHNESS.iter().find(|(k, _)| *k == finish).map(|(_, v)| *v)
}

/// `lookTint(color, preset)`.
pub fn look_tint(color: &str, preset: Option<&str>) -> String {
	look_tint_opt(Some(color), preset)
}

/// `lookTint` with the colour possibly absent (undefined or null).
pub fn look_tint_opt(color: Option<&str>, preset_name: Option<&str>) -> String {
	let own = preset_name.and_then(preset).and_then(|p| p.color);
	match own {
		// `!color`: absent or the empty string
		Some(own) if color.is_none_or(|c| c.is_empty() || c.to_lowercase() == GREY_BOX) => own.to_string(),
		_ => color.unwrap_or(GREY_BOX).to_string(),
	}
}

/// The record renderers that draw a preset (props.jsx Primitive).
pub const LOOK_RENDERERS: [&str; 6] = ["cube", "sphere", "capsule", "cylinder", "cone", "plane"];
pub const MATERIAL_FINISHES: [&str; 3] = ["matte", "satin", "gloss"];

/// `objectMaterialFields(record, renderer)`: `(key, name)` in LOOK_KEYS order.
pub fn object_material_fields(record: &Value, renderer: Option<&str>) -> Vec<(String, String)> {
	if !renderer.is_some_and(|r| LOOK_RENDERERS.contains(&r)) {
		return vec![];
	}
	let mut out = vec![];
	for (key, names) in [("material", MATERIAL_LOOKS.iter().map(|p| p.name).collect::<Vec<_>>()), ("finish", MATERIAL_FINISHES.to_vec())] {
		if let Some(v) = record.get(key).and_then(Value::as_str) {
			if names.contains(&v) {
				out.push((key.to_string(), v.to_string()));
			}
		}
	}
	out
}

/// three's `SRGBToLinear` (ColorManagement), in f64 as JS.
pub fn srgb_to_linear(c: f64) -> f64 {
	if c < 0.04045 {
		c * 0.0773993808
	} else {
		(c * 0.9478672986 + 0.0521327014).powf(2.4)
	}
}

/// `new THREE.Color(style)` for the styles records hold ("#rrggbb", "#rgb"), linear; None for a style this port does
/// not read (three then warns and keeps white).
pub fn color_of(style: &str) -> Option<[f64; 3]> {
	let s = style.trim();
	let hex = s.strip_prefix('#')?;
	let v: Vec<u32> = hex.chars().map(|c| c.to_digit(16)).collect::<Option<_>>()?;
	let bytes = match v.len() {
		6 => [v[0] * 16 + v[1], v[2] * 16 + v[3], v[4] * 16 + v[5]],
		// "#rgb": three reads each digit as digit / 15
		3 => {
			return Some([srgb_to_linear(v[0] as f64 / 15.0), srgb_to_linear(v[1] as f64 / 15.0), srgb_to_linear(v[2] as f64 / 15.0)]);
		}
		_ => return None,
	};
	Some(bytes.map(|b| srgb_to_linear(b as f64 / 255.0)))
}

/// What `lookMaterial` reads of a look.
#[derive(Debug, Clone, Default)]
pub struct LookInput {
	pub material: Option<String>,
	pub finish: Option<String>,
	pub color: Option<String>,
	pub size: Option<[f64; 3]>,
	/// three side: 0 front, 1 back, 2 double
	pub side: Option<u8>,
}

impl LookInput {
	/// From a look record (`{ material, finish, color, size, side }`; `{"undefined": true}` and null read as absent).
	pub fn from(v: &Value) -> LookInput {
		let s = |k: &str| v.get(k).and_then(Value::as_str).map(String::from);
		let size = v.get("size").and_then(Value::as_arr).filter(|a| a.len() == 3).and_then(|a| Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?]));
		LookInput { material: s("material"), finish: s("finish"), color: s("color"), size, side: v.get("side").and_then(Value::as_f64).map(|x| x as u8) }
	}
}

/// The uniforms `addPattern` hooks into a material (`lookTile`, `lookExtent`, `lookGrain`, `lookAmount`, `lookMask`).
#[derive(Debug, Clone, PartialEq)]
pub struct PatternUniforms {
	pub pattern: &'static str,
	pub tile: f64,
	pub extent: [f64; 3],
	pub grain: f64,
	pub amount: [f64; 4],
	pub mask: [f64; 3],
}

/// Every number `lookMaterial` sets on the material it mints.
#[derive(Debug, Clone)]
pub struct LookMat {
	pub preset: &'static str,
	/// MeshPhysicalMaterial (else MeshStandardMaterial)
	pub physical: bool,
	pub color: [f64; 3],
	pub roughness: f64,
	pub metalness: f64,
	pub side: Option<u8>,
	/// `extra` (depthRankProps): polygonOffset factor and units
	pub polygon_offset: Option<(f64, f64)>,
	pub transmission: f64,
	pub thickness: f64,
	pub ior: f64,
	pub clearcoat: f64,
	pub clearcoat_roughness: f64,
	pub sheen: f64,
	pub sheen_roughness: f64,
	pub sheen_color: [f64; 3],
	/// three's material version after construction (each accessor of MeshPhysicalMaterial that crosses 0 adds one)
	pub version: u32,
	pub pattern: Option<PatternUniforms>,
	/// `onBeforeRender = reflectWhenBare(env)`: the room's reflections at this strength while the scene has no
	/// environment
	pub env: Option<f64>,
}

/// `lookMaterial(look, extra)` as numbers.
pub fn look_mat(look: &LookInput, extra: Option<(f64, f64)>) -> LookMat {
	let name = look.material.as_deref().and_then(preset).map(|p| p.name).unwrap_or("clay");
	let preset = preset(name).unwrap();
	let size = look.size.unwrap_or([1.0, 1.0, 1.0]);
	let roughness = look.finish.as_deref().and_then(finish_roughness).unwrap_or(preset.roughness);
	let color = color_of(&look_tint_opt(look.color.as_deref(), Some(name))).unwrap_or([1.0, 1.0, 1.0]);
	let mut m = LookMat {
		preset: name,
		physical: preset.physical.is_some(),
		color,
		roughness,
		metalness: preset.metalness.unwrap_or(0.0),
		side: look.side,
		polygon_offset: extra,
		transmission: 0.0,
		thickness: 0.0,
		ior: 1.5,
		clearcoat: 0.0,
		clearcoat_roughness: 0.0,
		sheen: 0.0,
		sheen_roughness: 1.0,
		sheen_color: [0.0; 3],
		version: 0,
		pattern: None,
		env: preset.env,
	};
	if let Some(ph) = preset.physical {
		let mut ph = ph;
		if ph.transmission.is_some_and(|t| t != 0.0) {
			let min = size.iter().copied().fold(f64::INFINITY, f64::min);
			m.thickness = (0.002f64.max(min / 2.0)).min(0.5);
		}
		if ph.sheen.is_some_and(|s| s != 0.0) {
			m.sheen_color = [0, 1, 2].map(|i| color[i] + (1.0 - color[i]) * 0.25);
		}
		if ph.clearcoat.is_some_and(|c| c != 0.0) {
			if let Some(f) = look.finish.as_deref().filter(|f| !f.is_empty()) {
				ph.clearcoat = Some(if f == "matte" { 0.0 } else { 1.0 });
				ph.clearcoat_roughness = Some(roughness / 2.0);
			}
		}
		let mut bump = |v: Option<f64>| -> f64 {
			let v = v.unwrap_or(0.0);
			if v > 0.0 {
				m.version += 1;
			}
			v
		};
		let transmission = bump(ph.transmission);
		let clearcoat = bump(ph.clearcoat);
		let sheen = bump(ph.sheen);
		m.transmission = transmission;
		m.clearcoat = clearcoat;
		m.sheen = sheen;
		if let Some(v) = ph.ior {
			m.ior = v;
		}
		if let Some(v) = ph.clearcoat_roughness {
			m.clearcoat_roughness = v;
		}
		if let Some(v) = ph.sheen_roughness {
			m.sheen_roughness = v;
		}
	}
	if let Some(pattern) = preset.pattern {
		let grain = match preset.grain.unwrap_or("up") {
			"long" => 1.0,
			"hang" => 2.0,
			_ => 0.0,
		};
		m.pattern = Some(PatternUniforms {
			pattern,
			tile: preset.tile,
			extent: size,
			grain,
			amount: [preset.contrast.unwrap_or(0.0), preset.bump.unwrap_or(0.0), preset.rough_var.unwrap_or(0.0), if preset.mask.is_some() { 0.9 } else { 0.0 }],
			mask: color_of(preset.mask.unwrap_or("#000000")).unwrap(),
		});
	}
	m
}

fn base_of(m: &LookMat) -> MaterialBase {
	MaterialBase {
		opacity: 1.0,
		transparent: false,
		side: match m.side {
			Some(1) => Side::Back,
			Some(2) => Side::Double,
			_ => Side::Front,
		},
		blend: Blend::Normal,
		depth_test: true,
		depth_write: true,
		alpha_test: 0.0,
		vertex_colors: false,
		polygon_offset: m.polygon_offset.map(|(f, u)| (f as f32, u as f32)),
		tone_mapped: true,
		fog: true,
	}
}

/// The draw list's material of a [`LookMat`] (the pattern's uniforms and reflections have no field yet; see
/// [`LookMat`]).
pub fn material_of(m: &LookMat) -> Material {
	let f3 = |c: [f64; 3]| [c[0] as f32, c[1] as f32, c[2] as f32];
	let base = base_of(m);
	if m.physical {
		Material::Physical {
			base,
			color: f3(m.color),
			roughness: m.roughness as f32,
			metalness: m.metalness as f32,
			emissive: [0.0; 3],
			emissive_intensity: 1.0,
			flat_shading: false,
			map: None,
			clearcoat: m.clearcoat as f32,
			clearcoat_roughness: m.clearcoat_roughness as f32,
			transmission: m.transmission as f32,
			thickness: m.thickness as f32,
			ior: m.ior as f32,
			sheen: m.sheen as f32,
			sheen_color: f3(m.sheen_color),
		}
	} else {
		Material::Standard {
			base,
			color: f3(m.color),
			roughness: m.roughness as f32,
			metalness: m.metalness as f32,
			emissive: [0.0; 3],
			emissive_intensity: 1.0,
			flat_shading: false,
			map: None,
			normal_map: None,
			roughness_map: None,
			env_map_intensity: 1.0,
		}
	}
}

/// `lookMaterial(part).transmission`: what a sculpt part's look lets through (cc-shape's `castShadow` reads it). The
/// presets' own numbers, so no material is named in code; the binding of cc-shape's group steps to it is the join's
/// (port/bind-surface.md, "Deletions").
pub fn part_transmission(part: &Value) -> f64 {
	look_mat(&LookInput::from(part), None).transmission
}

/// The pattern tile as a texture (`patternTexture`: repeat, linear, mipmapped; rows as `frame::Texture` holds them,
/// so pattern row 0 is v = 0).
pub fn pattern_texture(name: &str) -> Option<Texture> {
	if !PATTERN_NAMES.contains(&name) {
		return None;
	}
	let mut rgba = pattern_pixels(name);
	crate::measure::flip_rows(&mut rgba, PATTERN_SIZE as u32, PATTERN_SIZE as u32);
	Some(Texture { width: PATTERN_SIZE as u32, height: PATTERN_SIZE as u32, rgba, srgb: false, wrap: [Wrap::Repeat, Wrap::Repeat], filter: Filter::Mipmap, repeat: [1.0, 1.0], offset: [0.0, 0.0], rotation: 0.0 })
}

/// `lookMaterial(look)`: the material of an object's look (`{ color, material, finish, size, side }`) and its pattern
/// tile (none or one).
pub fn look_material(look: &Value) -> (Material, Vec<Texture>) {
	let m = look_mat(&LookInput::from(look), None);
	let textures = m.pattern.as_ref().and_then(|p| pattern_texture(p.pattern)).into_iter().collect();
	(material_of(&m), textures)
}

/// The pattern's uniforms where the lit program reads them (lit.rs): `(slot, lane, value)` of the material params,
/// p14 lookExtent and lookTile, p15 lookGrain and lookAmount.xyz, p13.z lookAmount.w, lookMask in p10.z, p10.w,
/// p13.w; the tile (`pattern_texture`) is t5. `lit_draw` (device.rs) does not put them there yet
/// (port/picture-surface.md, "Interface needs").
pub fn pattern_params(p: &PatternUniforms) -> Vec<(usize, usize, f32)> {
	vec![
		(14, 0, p.extent[0] as f32),
		(14, 1, p.extent[1] as f32),
		(14, 2, p.extent[2] as f32),
		(14, 3, p.tile as f32),
		(15, 0, p.grain as f32),
		(15, 1, p.amount[0] as f32),
		(15, 2, p.amount[1] as f32),
		(15, 3, p.amount[2] as f32),
		(13, 2, p.amount[3] as f32),
		(10, 2, p.mask[0] as f32),
		(10, 3, p.mask[1] as f32),
		(13, 3, p.mask[2] as f32),
	]
}

/// `depthRankProps(rank)`: the polygon offset (factor, units) of a coplanar depth rank.
pub fn depth_rank(rank: u32) -> Option<(f32, f32)> {
	(rank > 0).then(|| (-(rank as f32), -(rank as f32)))
}

/// primitive-look.js PRIMITIVE_SIZE: a primitive's extent in its mesh frame at scale 1 (others are unit sized).
pub fn primitive_size(kind: &str) -> Option<[f64; 3]> {
	match kind {
		"capsule" => Some([0.7, 1.4, 0.7]),
		"plane" => Some([2.0, 2.0, 0.01]),
		_ => None,
	}
}

/// primitive-look.js `usePrimitiveLook(object, kind, side, depthRank)`'s look: the record's surface preset when it
/// names a material or a finish (JS truthiness) and auto colour is off, else None (props.jsx then draws its own clay
/// or auto-colour material). `side` is the one props.jsx passes (three: 0 front, 2 double for a plane).
pub fn primitive_look(object: &Value, kind: &str, side: u8) -> Option<LookInput> {
	let truthy = |v: Option<&Value>| match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	};
	if truthy(object.get("autoColor")) || !(truthy(object.get("material")) || truthy(object.get("finish"))) {
		return None;
	}
	let s = |k: &str| object.get(k).and_then(Value::as_str).map(String::from);
	Some(LookInput { material: s("material"), finish: s("finish"), color: s("color"), size: primitive_size(kind), side: Some(side) })
}

/// shared-sculpt.js `tintSculpt(instance, autoColor ? null : color)`: the record's colour (linear) that multiplies each
/// part material's own colour, or None when it leaves them as authored (auto colour on, no colour, or the default
/// grey `GREY_BOX`). A style `new THREE.Color` cannot read keeps white, as three does.
pub fn sculpt_tint(object: &Value) -> Option<[f64; 3]> {
	let auto = match object.get("autoColor") {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	};
	if auto {
		return None;
	}
	let color = object.get("color").and_then(Value::as_str).filter(|c| !c.is_empty() && *c != GREY_BOX)?;
	Some(color_of(color).unwrap_or([1.0; 3]))
}

/// The record's own opacity as props.jsx hands it to pose-fade.js (`applyPoseFade(group, fade, object.opacity ?? 1)`),
/// when it fades the object (below 1); None: drawn as authored. The pictures draw no pose fade (fade 1).
pub fn object_opacity(object: &Value) -> Option<f32> {
	object.get("opacity").and_then(Value::as_f64).filter(|o| *o < 1.0).map(|o| o as f32)
}

/// pose-fade.js `applyPoseFade` on one mesh material of a faded object: transparent, its own opacity times `own`,
/// no depth write.
pub fn fade_material(m: &mut Material, own: f32) {
	let b = match m {
		Material::Standard { base, .. } | Material::Physical { base, .. } | Material::Basic { base, .. } | Material::Normal { base, .. } | Material::Matcap { base, .. } | Material::Line { base, .. } | Material::Sprite { base, .. } | Material::Program { base, .. } => base,
	};
	b.transparent = true;
	b.opacity *= own;
	b.depth_write = false;
}

/// What a draw list holds for one `lookMaterial`: the material, and the strength at which it reflects the studio
/// room on a bare stage (`Extras::reflect_when_bare`), when it does.
#[derive(Debug, Clone)]
pub struct LookDraw {
	pub material: Material,
	pub reflect_when_bare: Option<f32>,
}

/// The draw list's material of a `lookMaterial` as the Studio draws it.
///
/// `minted`: the material lookMaterial returned is drawn itself (props.jsx's primitives, usePrimitiveLook). A sculpt
/// part is not: shared-sculpt.js draws each part with `material.clone()`, and three's `Material.copy` keeps the
/// numbers (sheen roughness too) but not `onBeforeCompile`, `customProgramCacheKey` or `onBeforeRender`, so the copy
/// has no pattern and never reflects the room (the JS frames' dumps: 0 of 42,216 sculpt part materials carry the
/// pattern program, 960 of 960 primitive look materials with a patterned preset do).
///
/// `lit`: [`material_of`] of `m` with what the producer set on the drawn material since (vertex colours, a glow's
/// emissive). `map`: the pattern's tile in the list (`patternTexture`), for a minted material whose preset has a
/// pattern. A material that needs what frame.rs's Standard and Physical cannot hold (the pattern, or a sheen
/// roughness other than three's default 1) is the pattern program ([`crate::stage_set::look_program`]), with the tile
/// or without.
pub fn look_draw(m: &LookMat, lit: Material, minted: bool, map: Option<crate::frame::TextureId>) -> LookDraw {
	let pattern = m.pattern.as_ref().filter(|_| minted).zip(map);
	let material = match pattern {
		Some((p, map)) => crate::stage_set::look_program(&lit, Some((p, map))),
		None if m.sheen > 0.0 && m.sheen_roughness != 1.0 => crate::stage_set::look_program(&lit, None),
		None => None,
	}
	.map(|mut p| {
		if let Material::Program { uniforms, .. } = &mut p {
			if m.sheen > 0.0 {
				uniforms.push(("sheenRoughness".into(), crate::frame::Param::Float(m.sheen_roughness as f32)));
			}
		}
		p
	})
	.unwrap_or(lit);
	LookDraw { material, reflect_when_bare: m.env.filter(|_| minted).map(|e| e as f32) }
}

// ---------------------------------------------------------------------------------------------------------------
// material-textures.js

fn imul(a: i32, b: i32) -> i32 {
	a.wrapping_mul(b)
}

fn hash(x: i32, y: i32, seed: i32) -> f64 {
	let mut h = imul(x, 0x27d4eb2d) ^ imul(y, 0x165667b1) ^ imul(seed, 0x9e3779b1u32 as i32);
	h = imul(h ^ ((h as u32) >> 15) as i32, 0x85ebca6bu32 as i32);
	h = imul(h ^ ((h as u32) >> 13) as i32, 0xc2b2ae35u32 as i32);
	((h ^ ((h as u32) >> 16) as i32) as u32) as f64 / 4294967296.0
}

fn wrap(i: f64, n: f64) -> f64 {
	// JS `%` on numbers is fmod (sign of the dividend)
	((i % n) + n) % n
}

fn smooth(t: f64) -> f64 {
	t * t * (3.0 - 2.0 * t)
}

fn step(a: f64, b: f64, x: f64) -> f64 {
	smooth(1f64.min(0f64.max((x - a) / (b - a))))
}

fn noise(u: f64, v: f64, px: i32, py: i32, seed: i32) -> f64 {
	let (pxf, pyf) = (px as f64, py as f64);
	let (x, y) = (u * pxf, v * pyf);
	let (ix, iy) = (x.floor(), y.floor());
	let (fx, fy) = (smooth(x - ix), smooth(y - iy));
	let (x0, x1, y0, y1) = (wrap(ix, pxf) as i32, wrap(ix + 1.0, pxf) as i32, wrap(iy, pyf) as i32, wrap(iy + 1.0, pyf) as i32);
	let (a, b, c, d) = (hash(x0, y0, seed), hash(x1, y0, seed), hash(x0, y1, seed), hash(x1, y1, seed));
	a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy
}

fn fbm(u: f64, v: f64, px: i32, py: i32, octaves: i32, seed: i32) -> f64 {
	let (mut sum, mut amp, mut total) = (0.0, 0.5, 0.0);
	for o in 0..octaves {
		sum += amp * noise(u, v, px << o, py << o, seed + o);
		total += amp;
		amp /= 2.0;
	}
	sum / total
}

/// JS `Math.hypot` of two: V8 scales by the larger magnitude and takes the square root of the sum of squares
/// (`max * sqrt(sum((x / max)^2))`), with a compensated sum. For two finite values this equals the correctly
/// scaled sum within an ulp; the port uses the same steps.
fn hypot2(a: f64, b: f64) -> f64 {
	let (a, b) = (a.abs(), b.abs());
	let max = a.max(b);
	if max == 0.0 {
		return 0.0;
	}
	// V8 (ieee754 MathHypot): Kahan summation of (x / max)^2
	let mut sum = 0.0f64;
	let mut compensation = 0.0f64;
	for x in [a, b] {
		let n = x / max;
		let summand = n * n - compensation;
		let preliminary = sum + summand;
		compensation = (preliminary - sum) - summand;
		sum = preliminary;
	}
	sum.sqrt() * max
}

struct Cell {
	f1: f64,
	f2: f64,
	id: f64,
}

fn cells(u: f64, v: f64, n: i32, seed: i32) -> Cell {
	let nf = n as f64;
	let (x, y) = (u * nf, v * nf);
	let (ix, iy) = (x.floor(), y.floor());
	let (mut f1, mut f2, mut id) = (9.0, 9.0, 0.0);
	for dy in -1..=1 {
		for dx in -1..=1 {
			let (cx, cy) = (ix + dx as f64, iy + dy as f64);
			let (wx, wy) = (wrap(cx, nf) as i32, wrap(cy, nf) as i32);
			let d = hypot2(cx + hash(wx, wy, seed) - x, cy + hash(wx, wy, seed + 1) - y) / nf;
			if d < f1 {
				f2 = f1;
				f1 = d;
				id = hash(wx, wy, seed + 2);
			} else if d < f2 {
				f2 = d;
			}
		}
	}
	Cell { f1, f2, id }
}

const PI: f64 = std::f64::consts::PI;

fn draw(name: &str, u: f64, v: f64) -> [f64; 4] {
	match name {
		"wood" => {
			let late = (0.5 + 0.5 * (2.0 * PI * (u * 10.0 + fbm(u, v, 2, 1, 3, 11) * 2.2)).sin()).powf(6.0);
			let (fibre, fleck) = (noise(u, v, 128, 4, 12), fbm(u, v, 16, 2, 2, 13));
			[0.5 - 0.45 * late + 0.25 * fibre + 0.2 * fleck, 0.6 * fibre - 0.5 * late, 0.5 + 0.4 * late - 0.2 * fibre, 0.0]
		}
		"straw" => {
			let strand = 0.6 * noise(u, v, 192, 3, 21) + 0.4 * noise(u, v, 96, 2, 22);
			let course = v * 4.0 + 0.12 * noise(u, v, 48, 1, 23);
			let cv = course - course.floor();
			let shade = step(0.55, 1.0, cv);
			[0.5 * strand - 0.45 * shade + 0.1 * fbm(u, v, 6, 2, 2, 24), 0.7 * (1.0 - cv) + 0.3 * strand, 0.5 + 0.2 * shade, 0.0]
		}
		"stone" => {
			let (lump, cell, grain) = (fbm(u, v, 4, 4, 5, 31), cells(u, v, 5, 32), noise(u, v, 128, 128, 33));
			let edge = cell.f2 - cell.f1;
			let crack = 1.0 - step(0.0, 0.012, edge);
			[0.35 * lump + 0.25 * cell.id + 0.12 * grain - 0.35 * crack, 0.5 * lump + 0.35 * step(0.0, 0.08, edge) + 0.1 * grain, 0.25 * lump + 0.15 * crack, 0.0]
		}
		"brick" => {
			let row = (v * 6.0).floor();
			let cv = v * 6.0 - row;
			let across = u * 2.0 + if row % 2.0 != 0.0 { 0.5 } else { 0.0 };
			let col = across.floor();
			let cu = across - col;
			let gap = (cu.min(1.0 - cu) / 2.0).min(cv.min(1.0 - cv) / 6.0);
			let joint = 0.01;
			let grit = noise(u, v, 96, 96, 42);
			let mortar = 1.0 - step(joint * 0.6, joint, gap);
			[0.35 * hash(wrap(col, 2.0) as i32, row as i32, 41) + 0.15 * grit + 0.15 * fbm(u, v, 8, 8, 3, 43), 0.85 * step(joint * 0.6, joint * 2.2, gap) + 0.15 * grit, 0.1 * grit + 0.15 * mortar, mortar]
		}
		"concrete" => {
			let (mottle, grit, pit) = (fbm(u, v, 3, 3, 5, 51), noise(u, v, 160, 160, 52), step(0.86, 0.95, noise(u, v, 48, 48, 53)));
			[0.3 * mottle + 0.1 * grit - 0.25 * pit, 0.4 * mottle + 0.25 * grit - 0.6 * pit, 0.2 * mottle, 0.0]
		}
		"brushed" => {
			let brush = 0.6 * noise(u, v, 3, 220, 61) + 0.4 * noise(u, v, 2, 110, 62);
			let smudge = fbm(u, v, 3, 3, 4, 63);
			[0.15 * brush + 0.1 * smudge, brush, 0.35 * brush + 0.4 * smudge, 0.0]
		}
		"stipple" => {
			let (fine, wear) = (noise(u, v, 128, 128, 71), fbm(u, v, 6, 6, 3, 72));
			[0.2 * wear + 0.1 * fine, fine, 0.3 * wear, 0.0]
		}
		"weave" => {
			let (x, y) = (u * 32.0, v * 32.0);
			let (i, j) = (x.floor(), y.floor());
			let (across, along) = ((PI * (x - i)).sin(), (PI * (y - j)).sin());
			let warp = (i + j) % 2.0 == 0.0;
			let height = if warp { across * (0.75 + 0.25 * along) } else { along * (0.75 + 0.25 * across) };
			[0.3 * height + 0.2 * if warp { hash(i as i32, 0, 81) } else { hash(0, j as i32, 82) } + 0.1 * noise(u, v, 256, 256, 83), height, -0.2 * height, 0.0]
		}
		"paper" => {
			let pulp = fbm(u, v, 8, 8, 4, 91);
			let fibre = noise(u, v, 64, 8, 92) * noise(u, v, 8, 64, 93);
			[0.12 * pulp + 0.1 * fibre, pulp + 0.5 * fibre, 0.1 * pulp, 0.0]
		}
		"leaves" => {
			let (big, small) = (cells(u, v, 6, 101), cells(u, v, 9, 104));
			let dome_big = 0f64.max(1.0 - big.f1 * 6.0 * 1.6);
			let dome_small = 0.9 * 0f64.max(1.0 - small.f1 * 9.0 * 1.6);
			let top = if dome_big >= dome_small { &big } else { &small };
			let dome = dome_big.max(dome_small);
			let gap = 1.0 - step(0.0, 0.15, dome);
			[0.45 * top.id + 0.2 * dome - 0.5 * gap + 0.05 * noise(u, v, 64, 64, 107), dome, 0.3 * top.id + 0.3 * gap, 0.0]
		}
		_ => unreachable!(),
	}
}

/// material-textures.js PATTERN_NAMES.
pub const PATTERN_NAMES: [&str; 10] = ["wood", "straw", "stone", "brick", "concrete", "brushed", "stipple", "weave", "paper", "leaves"];

/// JS `Math.round` (half up).
fn js_round(x: f64) -> f64 {
	(x + 0.5).floor()
}

/// `patternPixels(name)`: RGBA8 of PATTERN_SIZE x PATTERN_SIZE, row 0 at v = 0. An unknown name panics with the JS's
/// words (`unknown material pattern "<name>"`); [`pattern_pixels_checked`] answers them as an error.
pub fn pattern_pixels(name: &str) -> Vec<u8> {
	pattern_pixels_checked(name).unwrap_or_else(|e| panic!("{e}"))
}

pub fn pattern_pixels_checked(name: &str) -> Result<Vec<u8>, String> {
	if !PATTERN_NAMES.contains(&name) {
		return Err(format!("unknown material pattern \"{name}\""));
	}
	let n = PATTERN_SIZE;
	let count = n * n;
	// Float32Array: every value stored as f32
	let mut raw = vec![0f32; count * 4];
	for y in 0..n {
		for x in 0..n {
			let px = draw(name, (x as f64 + 0.5) / n as f64, (y as f64 + 0.5) / n as f64);
			for c in 0..4 {
				raw[(y * n + x) * 4 + c] = px[c] as f32;
			}
		}
	}
	let (mut albedo, mut rough, mut low, mut high) = (0f64, 0f64, f64::INFINITY, f64::NEG_INFINITY);
	for i in 0..count {
		albedo += raw[i * 4] as f64 / count as f64;
		rough += raw[i * 4 + 2] as f64 / count as f64;
		low = low.min(raw[i * 4 + 1] as f64);
		high = high.max(raw[i * 4 + 1] as f64);
	}
	let span = if high - low != 0.0 { high - low } else { 1.0 };
	let byte = |v: f64| js_round(255.0 * 1f64.min(0f64.max(v))) as u8;
	let mut out = vec![0u8; count * 4];
	for i in 0..count {
		out[i * 4] = byte(raw[i * 4] as f64 - albedo + 0.5);
		out[i * 4 + 1] = byte((raw[i * 4 + 1] as f64 - low) / span);
		out[i * 4 + 2] = byte(raw[i * 4 + 2] as f64 - rough + 0.5);
		out[i * 4 + 3] = byte(raw[i * 4 + 3] as f64);
	}
	Ok(out)
}

// ---------------------------------------------------------------------------------------------------------------
// The check

fn is_undef(v: &Value) -> bool {
	v.get("undefined").and_then(Value::as_bool) == Some(true)
}

fn opt_str(v: Option<&Value>) -> Option<&str> {
	v.filter(|v| !is_undef(v)).and_then(Value::as_str)
}

fn num_of(v: Option<&Value>) -> Option<f64> {
	let v = v?;
	if let Some(n) = v.as_f64() {
		return Some(n);
	}
	match v.get("number").and_then(Value::as_str).or(v.as_str()) {
		Some("Infinity") => Some(f64::INFINITY),
		Some("-Infinity") => Some(f64::NEG_INFINITY),
		Some("NaN") => Some(f64::NAN),
		_ => None,
	}
}

fn color_val(v: Option<&Value>) -> Option<[f64; 3]> {
	let a = v?.get("color")?.as_arr()?;
	(a.len() == 3).then(|| [a[0].as_f64().unwrap_or(f64::NAN), a[1].as_f64().unwrap_or(f64::NAN), a[2].as_f64().unwrap_or(f64::NAN)])
}

/// The props of the three material `lookMaterial` mints that this port sets or leaves at three's defaults, as
/// `(key, expected)`; a JSON-like small value so the check compares them key by key.
#[derive(Debug, Clone, PartialEq)]
enum Want {
	Num(f64),
	Rgb([f64; 3]),
	Str(&'static str),
	Bool(bool),
	Null,
}

fn wanted(m: &LookMat) -> Vec<(&'static str, Want)> {
	use Want::*;
	let mut w = vec![
		("type", Str(if m.physical { "MeshPhysicalMaterial" } else { "MeshStandardMaterial" })),
		("color", Rgb(m.color)),
		("roughness", Num(m.roughness)),
		("metalness", Num(m.metalness)),
		("side", Num(m.side.unwrap_or(0) as f64)),
		("opacity", Num(1.0)),
		("transparent", Bool(false)),
		("depthWrite", Bool(true)),
		("depthTest", Bool(true)),
		("blending", Num(1.0)),
		("polygonOffset", Bool(m.polygon_offset.is_some())),
		("polygonOffsetFactor", Num(m.polygon_offset.map_or(0.0, |p| p.0))),
		("polygonOffsetUnits", Num(m.polygon_offset.map_or(0.0, |p| p.1))),
		("emissive", Rgb([0.0; 3])),
		("emissiveIntensity", Num(1.0)),
		("envMapIntensity", Num(1.0)),
		("envMap", Null),
		("map", Null),
		("flatShading", Bool(false)),
		("vertexColors", Bool(false)),
		("toneMapped", Bool(true)),
		("fog", Bool(true)),
		("version", Num(m.version as f64)),
	];
	if m.physical {
		w.extend([
			("ior", Num(m.ior)),
			("thickness", Num(m.thickness)),
			("clearcoatRoughness", Num(m.clearcoat_roughness)),
			("sheenRoughness", Num(m.sheen_roughness)),
			("sheenColor", Rgb(m.sheen_color)),
			("specularIntensity", Num(1.0)),
			("specularColor", Rgb([1.0; 3])),
			("attenuationColor", Rgb([1.0; 3])),
			("attenuationDistance", Num(f64::INFINITY)),
			("iridescenceIOR", Num(1.3)),
			("anisotropyRotation", Num(0.0)),
		]);
	}
	w
}

/// The first difference of a serialized three material (`{ type, ...props }`) against what the port sets.
fn diff_material(m: &LookMat, rec: &Value, kind: &str) -> Option<String> {
	for (key, want) in wanted(m) {
		let got = if key == "type" { None } else { rec.get(key) };
		let same = match &want {
			Want::Str(s) => kind == *s,
			Want::Num(n) => num_of(got).is_some_and(|g| same_num(g, *n)),
			Want::Rgb(c) => color_val(got).is_some_and(|g| (0..3).all(|i| same_num(g[i], c[i]))),
			Want::Bool(b) => got.and_then(Value::as_bool) == Some(*b),
			Want::Null => got.is_some_and(Value::is_null),
		};
		if !same {
			let got = if key == "type" { kind.to_string() } else { got.map(|g| g.to_json()).unwrap_or("absent".into()) };
			return Some(format!("{key}: js {got}, port {want:?}"));
		}
	}
	None
}

fn check_presets(inputs: &crate::cases::Inputs, out: &mut Vec<CaseResult>) {
	let cases = match inputs.module_cases("material-presets") {
		Ok(c) => c,
		Err(e) => return out.push(CaseResult::differs("material-presets", e)),
	};
	for (i, c) in cases.iter().enumerate() {
		let case = format!("material-presets/{i} {}", c.fn_name);
		let args = c.args.as_arr().unwrap_or(&[]);
		let result = match c.fn_name.as_str() {
			"lookTint" => {
				let got = look_tint_opt(opt_str(args.first()).or_else(|| None), opt_str(args.get(1)));
				// a null colour reads as absent in `color ?? GREY_BOX`, as undefined does
				let want = c.out.as_ref().and_then(Value::as_str);
				if want == Some(got.as_str()) {
					None
				} else {
					Some(format!("js {want:?}, port {got:?}"))
				}
			}
			"objectMaterialFields" => {
				let got = object_material_fields(args.first().unwrap_or(&Value::Null), opt_str(args.get(1)));
				let want: Vec<(String, String)> = c.out.as_ref().and_then(Value::as_obj).unwrap_or(&[]).iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect();
				(got != want).then(|| format!("js {want:?}, port {got:?}"))
			}
			other => Some(format!("no port of {other}")),
		};
		out.push(match result {
			None => CaseResult::same(case),
			Some(why) => CaseResult::differs(case, why),
		});
	}
}

fn check_textures(inputs: &crate::cases::Inputs, out: &mut Vec<CaseResult>) {
	let cases = match inputs.module_cases("material-textures") {
		Ok(c) => c,
		Err(e) => return out.push(CaseResult::differs("material-textures", e)),
	};
	for (i, c) in cases.iter().enumerate() {
		let name = c.args.as_arr().and_then(|a| a.first()).and_then(Value::as_str).unwrap_or("");
		let case = format!("material-textures/{i} patternPixels({name})");
		let got = pattern_pixels_checked(name);
		let want = c.out.as_ref().and_then(crate::cases::typed_bytes);
		out.push(match (got, want, &c.threw) {
			(Err(e), _, Some(t)) if *t == e => CaseResult::same(case),
			(Ok(g), Some((_, w)), None) => {
				let diff = g.iter().zip(&w).filter(|(a, b)| a != b).count();
				if g.len() == w.len() && diff == 0 {
					CaseResult::same(case)
				} else {
					let worst = g.iter().zip(&w).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
					CaseResult::differs(case, format!("{diff} of {} bytes differ (largest {worst}); lengths {} vs {}", w.len(), g.len(), w.len()))
				}
			}
			(g, _, t) => CaseResult::differs(case, format!("port {:?}, js threw {t:?}", g.err())),
		});
	}
}

fn check_look(inputs: &crate::cases::Inputs, out: &mut Vec<CaseResult>) {
	let cases = match inputs.module_cases("material-look") {
		Ok(c) => c,
		Err(e) => return out.push(CaseResult::differs("material-look", e)),
	};
	for (i, c) in cases.iter().enumerate() {
		let case = format!("material-look/{i} {}", c.fn_name);
		let args = c.args.as_arr().unwrap_or(&[]);
		let look = args.first().map(LookInput::from).unwrap_or_default();
		let extra = args.get(1).filter(|e| !is_undef(e) && !e.is_null()).map(|e| (num_of(e.get("polygonOffsetFactor")).unwrap_or(0.0), num_of(e.get("polygonOffsetUnits")).unwrap_or(0.0)));
		let m = look_mat(&look, extra);
		let Some(rec) = c.out.as_ref().and_then(|o| o.get("material")) else {
			out.push(CaseResult::differs(case, format!("js threw {:?}", c.threw)));
			continue;
		};
		let kind = rec.get("type").and_then(Value::as_str).unwrap_or("");
		out.push(match diff_material(&m, rec, kind) {
			None => CaseResult::same(case),
			Some(why) => CaseResult::differs(case, why),
		});
	}
}

/// The materials of the objects' meshes in the dumps: a primitive with a preset (props.jsx `usePrimitiveLook`) and a
/// sculpt part (sculpt-geometry.js `lookMaterial(part)`), against the material the page held, on the props
/// `lookMaterial` sets that nothing after it changes (the finish's glass pane, glow's emissive and Pose mode's fade
/// change others; see port/picture-surface.md).
fn check_dumps(inputs: &crate::cases::Inputs, out: &mut Vec<CaseResult>) {
	use crate::trace::Owner;
	let mut docs: std::collections::HashMap<String, Option<Value>> = Default::default();
	for (doc, name) in inputs.captures() {
		// one capture a document is enough: every capture of a document holds the same looks
		if !name.ends_with("-f0") || name.starts_with("pass-") {
			continue;
		}
		if docs.contains_key(&doc) {
			continue;
		}
		let Ok(cap) = inputs.capture(&doc, &name) else { continue };
		let document = cap.document(inputs.corpus()).ok();
		docs.insert(doc.clone(), document.clone());
		let Some(document) = document else { continue };
		let Some(scene) = crate::trace::active_scene(&document) else { continue };
		let objects = scene.get("objects").and_then(Value::as_arr).unwrap_or(&[]);
		let Some(dump) = cap.dump.as_ref() else { continue };
		let (mut same, mut differ, mut first): (u32, u32, Option<String>) = (0, 0, None);
		let mut seen = std::collections::HashSet::new();
		for node in dump.nodes.iter().filter(|n| n.is_drawable() && (n.kind == "Mesh" || n.kind == "InstancedMesh")) {
			let Owner::Object(id) = &node.owner else { continue };
			let Some(object) = objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id.as_str())) else { continue };
			let renderer = object.get("renderer").and_then(Value::as_str).unwrap_or("");
			// sculpt-colours.js applySculptColours: a part with a gradient, and a scatter's instances, draw their colour
			// per vertex or instance: the material's colour turns white and vertexColors on (the shape group's step)
			let mut tinted = false;
			let look = if renderer == "sculpt" {
				let Some(part_id) = node.rec.get("userData").and_then(|u| u.get("sculptPart")).and_then(Value::as_str) else { continue };
				let parts = object.path(&["recipe", "parts"]).and_then(Value::as_arr).unwrap_or(&[]);
				let Some(part) = parts.iter().find(|p| p.get("id").and_then(Value::as_str) == Some(part_id)) else { continue };
				tinted = node.kind == "InstancedMesh" || part.get("shape").and_then(Value::as_str) == Some("scatter") || part.get("gradient").is_some_and(|g| !g.is_null() && g.as_bool() != Some(false));
				LookInput::from(part)
			} else if LOOK_RENDERERS.contains(&renderer) {
				let active = !object.get("autoColor").is_some_and(|a| !a.is_null() && a.as_bool() != Some(false) && a.as_str() != Some("")) && (object.get("material").and_then(Value::as_str).is_some_and(|s| !s.is_empty()) || object.get("finish").and_then(Value::as_str).is_some_and(|s| !s.is_empty()));
				if !active {
					continue;
				}
				let mut l = LookInput::from(object);
				l.size = primitive_size(renderer);
				l.side = Some(if renderer == "plane" { 2 } else { 0 });
				l
			} else {
				continue;
			};
			for uuid in &node.materials {
				if !seen.insert(uuid.clone()) {
					continue;
				}
				let Some(mat) = cap.material(uuid) else { continue };
				if !matches!(mat.kind.as_str(), "MeshStandardMaterial" | "MeshPhysicalMaterial") {
					continue;
				}
				// the coplanar depth rank (coplanar-depth.js) is the view group's: taken from the record
				let extra = mat.bool("polygonOffset").filter(|b| *b).map(|_| (mat.num("polygonOffsetFactor").unwrap_or(0.0), mat.num("polygonOffsetUnits").unwrap_or(0.0)));
				let mut m = look_mat(&look, extra);
				if tinted {
					m.color = [1.0; 3];
				}
				// shared-sculpt.js tintSculpt: the record's colour multiplies a sculpt's part colours (the exact grey leaves
				// them; auto-colour draws its own)
				if renderer == "sculpt" && !object.get("autoColor").is_some_and(|a| !a.is_null() && a.as_bool() != Some(false) && a.as_str() != Some("")) {
					if let Some(tint) = object.get("color").and_then(Value::as_str).filter(|c| !c.is_empty() && *c != GREY_BOX).and_then(color_of) {
						m.color = [0, 1, 2].map(|i| m.color[i] * tint[i]);
					}
				}
				let props = mat.rec.raw.get("props").cloned().unwrap_or(Value::Null);
				let why = diff_dumped(&m, &props, &mat.kind, mat.rec.raw.get("userData"), tinted);
				match why {
					None => same += 1,
					Some(w) => {
						differ += 1;
						first.get_or_insert(format!("{} {}: {w}", id, node.id));
					}
				}
			}
		}
		if same + differ == 0 {
			continue;
		}
		let case = format!("{doc}/{name} object materials ({} of {})", same, same + differ);
		out.push(match first {
			None => CaseResult::same(case),
			Some(w) => CaseResult::differs(case, w),
		});
	}
}

/// [`diff_material`] on a dumped material, leaving out what is set after `lookMaterial`: opacity, transparent and
/// depth write (the finish's glass pane, keeping the pane's own in userData.cozyGlass; Pose mode's fade), emissive
/// (glow), version (the finish recompiles), envMap (set on the first draw), and the accessors three keeps out of the
/// record.
fn diff_dumped(m: &LookMat, props: &Value, kind: &str, user_data: Option<&Value>, tinted: bool) -> Option<String> {
	if tinted && props.get("vertexColors").and_then(Value::as_bool) != Some(true) {
		return Some("vertexColors: js false, port true (a tinted part)".into());
	}
	let skip = ["vertexColors", "opacity", "transparent", "depthWrite", "emissive", "emissiveIntensity", "version", "envMap", "envMapIntensity"];
	for (key, want) in wanted(m).into_iter().filter(|(k, _)| !skip.contains(k)) {
		let got = if key == "type" { None } else { props.get(key) };
		let same = match &want {
			Want::Str(s) => kind == *s,
			Want::Num(n) => num_of(got).is_some_and(|g| same_num(g, *n)),
			Want::Rgb(c) => color_val(got).is_some_and(|g| (0..3).all(|i| same_num(g[i], c[i]))),
			Want::Bool(b) => got.and_then(Value::as_bool) == Some(*b),
			Want::Null => got.is_some_and(Value::is_null),
		};
		if !same {
			let got = if key == "type" { kind.to_string() } else { got.map(|g| g.to_json()).unwrap_or("absent".into()) };
			return Some(format!("{key}: js {got}, port {want:?}"));
		}
	}
	// the glass pane keeps the material's own transmission in userData.cozyGlass under a flat look
	if let Some(g) = user_data.and_then(|u| u.get("cozyGlass")) {
		if !num_of(g.get("transmission")).is_some_and(|t| same_num(t, m.transmission)) {
			return Some(format!("cozyGlass.transmission: js {}, port {}", g.to_json(), m.transmission));
		}
	}
	None
}

/// The module against the JS original's records (tests/traces.rs runs it).
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	let mut out = vec![];
	check_presets(inputs, &mut out);
	check_textures(inputs, &mut out);
	check_look(inputs, &mut out);
	check_dumps(inputs, &mut out);
	out
}
