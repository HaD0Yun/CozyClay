//! The stage set: floor, grid, sky, haze.
//!
//! Lane `picture-light` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/room.jsx 191 (Room: the floor and its material, makeDeckMaterial with the grid drawn in its shader)`
//! - `src/grid-floor.jsx 96 (GridFloor: the grid view's shader plane)`
//! - `src/stage-sky.jsx 157 (StageAtmosphere: sky colours, the gradient sky, background, haze fog, stageCapture,
//!   exposure, environment intensity and rotation)`
//! - `src/stage-capture.jsx` as `capture.rs` ports it (the capture's fog range)
//!
//! Measured by: the floor and grid nodes, scene.background, scene.fog, backgroundIntensity, environmentIntensity, the
//! rotations, stageCapture and the exposure of every dump.
use crate::fragment::Fragment;
use crate::frame::{Blend, Filter, Item, Layer, Material, MaterialBase, MaterialId, Mesh, MeshId, Param, PickId, Side, Texture, Topology, Wrap};
use crate::lights::{close_to, normalize_lighting_opt, stage_look, three_color};
use crate::measure::{same_num, CaseResult};
use cc_doc::json::Value;

pub const STAGE_SIZE: f64 = 500.0;
const FLOOR: &str = "#5b5d63";
const FLOOR_LIGHT: &str = "#ffffff";
const FLOOR_LIGHT_GLOW: f64 = 0.2;
const TILE_M: f64 = 10.0;
/// GRID_INK: (minor, major) per theme.
const GRID_INK_DARK: (f64, f64) = (0.22, 0.42);
const GRID_INK_LIGHT: (f64, f64) = (0.38, 0.5);
/// grid-view.js GRID_COLORS / GRID_COLORS_LIGHT: minor, major, axis x, axis z.
const GRID_COLORS: [&str; 4] = ["#3d4046", "#4c5058", "#b3454f", "#3f6bb0"];
const GRID_COLORS_LIGHT: [&str; 4] = ["#c1c4ca", "#a4a9b2", "#b3454f", "#3f6bb0"];
const SKY_ROWS: usize = 128;

/// The program names the stage set's own shaders are registered under (frame::Material::Program), drawn by the
/// program slots 0 and 1 of `graph::programs`.
pub const DECK_PROGRAM: &str = "room.jsx makeDeckMaterial";
pub const GRID_PROGRAM: &str = "grid-floor.jsx GridFloor";
/// A lit material with a preset's pattern (material-look.js `addPattern`, onBeforeCompile "cozyclay-look-1"), drawn
/// by program slot 2: the material's own numbers by their three names, `physical` (MeshPhysicalMaterial), and the
/// pattern's uniforms by their JS names (`lookMap` the tile as a texture of the list, `lookTile`, `lookExtent`,
/// `lookGrain`, `lookAmount`, `lookMask`). [`pattern_material`] writes it, `graph::programs` reads it.
pub const PATTERN_PROGRAM: &str = "material-look.js addPattern";

/// The deck's grid lines (room.jsx onBeforeCompile), the WGSL a lit program adds before three's opaque tail: the
/// outgoing light darkened by the minor (1 m, 1 px) and major (TILE_M, 1.6 px) lines. `grid_xz` is the world x/z.
pub const DECK_GRID_WGSL: &str = r#"
fn deck_grid_lines(grid_xz: vec2<f32>, spacing: f32, width: f32) -> f32 {
	let cell = grid_xz / spacing;
	let per_px = fwidth(cell);
	let dist = abs(fract(cell - 0.5) - 0.5) / max(per_px, vec2(1e-5));
	let line = 1.0 - clamp(min(dist.x, dist.y) - (width - 1.0) * 0.5, 0.0, 1.0);
	let fade = 1.0 - smoothstep(0.08, 0.2, max(per_px.x, per_px.y));
	return line * fade;
}
fn deck_grid(outgoing: vec3<f32>, grid_xz: vec2<f32>, ink: vec2<f32>) -> vec3<f32> {
	return outgoing * (1.0 - max(deck_grid_lines(grid_xz, 1.0, 1.0) * ink.x, deck_grid_lines(grid_xz, 10.0, 1.6) * ink.y));
}
"#;

/// grid-floor.jsx GRID_FRAGMENT as WGSL: the grid view's lines, axes and radial fade (unlit, no fog).
pub const GRID_FLOOR_WGSL: &str = r#"
fn grid_floor_line(coord: vec2<f32>) -> f32 {
	let wrapped = abs(fract(coord - 0.5) - 0.5) / fwidth(coord);
	return 1.0 - min(min(wrapped.x, wrapped.y), 1.0);
}
// minor, major, axis x, axis z colours; fade distance; world position; camera position. Alpha <= 0.003 discards.
fn grid_floor(minor_c: vec3<f32>, major_c: vec3<f32>, axis_x: vec3<f32>, axis_z: vec3<f32>, fade_distance: f32, world: vec3<f32>, camera: vec3<f32>) -> vec4<f32> {
	let minor = grid_floor_line(world.xz);
	let major = grid_floor_line(world.xz / 10.0);
	let radial = clamp(1.0 - length(world.xz - camera.xz) / fade_distance, 0.0, 1.0);
	let axis_x_band = 1.0 - min(abs(world.z) / fwidth(world.z), 1.0);
	let axis_z_band = 1.0 - min(abs(world.x) / fwidth(world.x), 1.0);
	var color = minor_c;
	var alpha = minor * 0.55;
	if (major > 0.0) { color = major_c; alpha = max(alpha, major * 0.9); }
	if (axis_x_band > 0.0) { color = axis_x; alpha = max(alpha, axis_x_band); }
	if (axis_z_band > 0.0) { color = axis_z; alpha = max(alpha, axis_z_band); }
	alpha = alpha * radial;
	return vec4(color, alpha);
}
"#;

fn base(transparent: bool, depth_write: bool, fog: bool, polygon_offset: Option<(f32, f32)>) -> MaterialBase {
	MaterialBase { opacity: 1.0, transparent, side: Side::Front, blend: Blend::Normal, depth_test: true, depth_write, alpha_test: 0.0, vertex_colors: false, polygon_offset, tone_mapped: true, fog }
}

/// three's `PlaneGeometry(size, size)`: four corners, +z normals, the uv grid, two triangles.
pub fn plane_geometry(size: f64) -> Mesh {
	let h = (size / 2.0) as f32;
	Mesh {
		positions: vec![[-h, h, 0.0], [h, h, 0.0], [-h, -h, 0.0], [h, -h, 0.0]],
		normals: vec![[0.0, 0.0, 1.0]; 4],
		uvs: vec![[0.0, 1.0], [1.0, 1.0], [0.0, 0.0], [1.0, 0.0]],
		colors: vec![],
		indices: vec![0, 2, 1, 2, 3, 1],
		topology: Some(Topology::Triangles),
		groups: vec![],
	}
}

/// The world matrix of a mesh at `y` turned -90 degrees about x (`rotation={[-Math.PI / 2, 0, 0]}`), as three composes
/// it from the Euler's quaternion.
pub fn floor_matrix(y: f64) -> [f64; 16] {
	let half = -std::f64::consts::PI / 2.0 / 2.0;
	let (x, w) = (half.sin(), half.cos());
	let x2 = x + x;
	let xx = x * x2;
	let wx = w * x2;
	[1.0, 0.0, 0.0, 0.0, 0.0, 1.0 - xx, wx, 0.0, 0.0, -wx, 1.0 - xx, 0.0, 0.0, y, 0.0, 1.0]
}

/// Whether a stage's floor is the light theme's (`Room light`, App.jsx): the light UI theme on a stage of the theme's
/// own sky (no sky colour and no HDR backdrop).
pub fn light_deck(stage: &Value, light_theme: bool) -> bool {
	let l = normalize_lighting_opt(stage.get("lighting"));
	let sky = !l.get("sky").map(Value::is_null).unwrap_or(true);
	let hdr_backdrop = !l.get("hdr").map(Value::is_null).unwrap_or(true) && l.get("hdrBackground").and_then(Value::as_bool) == Some(true);
	light_theme && !sky && !hdr_backdrop
}

/// The deck's material numbers (makeDeckMaterial): colour, emissive, emissive intensity, grid ink (minor, major).
pub struct Deck {
	pub color: [f64; 3],
	pub emissive: [f64; 3],
	pub emissive_intensity: f64,
	pub ink: (f64, f64),
}

pub fn deck(light: bool) -> Deck {
	Deck {
		color: three_color(if light { FLOOR_LIGHT } else { FLOOR }).unwrap(),
		emissive: three_color(if light { FLOOR_LIGHT } else { "#000000" }).unwrap(),
		emissive_intensity: if light { FLOOR_LIGHT_GLOW } else { 0.0 },
		ink: if light { GRID_INK_LIGHT } else { GRID_INK_DARK },
	}
}

fn f3(c: [f64; 3]) -> [f32; 3] {
	c.map(|x| x as f32)
}

/// The stage set of a scene's `stage` for a picture: the floor (Room) or, in the grid view (`grid`), the grid plane
/// (GridFloor, viewport only), under the dark UI theme (the capture's; `stage_set_for` takes the theme).
pub fn stage_set(stage: &Value, grid: bool) -> Fragment {
	stage_set_for(stage, grid, false, stage.get("floor").and_then(Value::as_bool) != Some(false))
}

/// The stage set under a UI theme; `floor`: the stage shows its floor (App.jsx `floor`).
pub fn stage_set_for(stage: &Value, grid: bool, light_theme: bool, floor: bool) -> Fragment {
	let mut f = Fragment::default();
	let m32 = |m: [f64; 16]| m.map(|x| x as f32);
	let item = |mesh: u32, material: u32, transform: [f32; 16], receive: bool, layer: Layer| Item { mesh: MeshId(mesh), transform, materials: vec![MaterialId(material)], pick: PickId(0), pick_sub: 0, visible: true, cast_shadow: false, receive_shadow: receive, outline: false, render_order: 0, layer };
	let light = light_deck(stage, light_theme);
	if grid {
		f.meshes.push(plane_geometry(STAGE_SIZE));
		f.materials.push(grid_material(light));
		f.items.push(item(0, 0, m32(floor_matrix(0.001)), false, Layer::ViewOnly));
	} else if floor {
		f.meshes.push(plane_geometry(STAGE_SIZE));
		f.materials.push(deck_material(light));
		f.items.push(item(0, 0, m32(floor_matrix(0.0)), true, Layer::Both));
	}
	f
}

/// makeDeckMaterial(light) as the deck program's material (slot 0 of `graph::programs` draws it).
pub fn deck_material(light: bool) -> Material {
	let d = deck(light);
	Material::Program {
		base: base(false, true, true, Some((1.0, 1.0))),
		program: DECK_PROGRAM.into(),
		uniforms: vec![
			("color".into(), Param::Vec3(f3(d.color))),
			("roughness".into(), Param::Float(1.0)),
			("metalness".into(), Param::Float(0.0)),
			("specularIntensity".into(), Param::Float(0.0)),
			("emissive".into(), Param::Vec3(f3(d.emissive))),
			("emissiveIntensity".into(), Param::Float(d.emissive_intensity as f32)),
			("gridInk".into(), Param::Vec2([d.ink.0 as f32, d.ink.1 as f32])),
			("tileM".into(), Param::Float(TILE_M as f32)),
			// userData the surface look reads (stage-finish-surface.js): the deck's own fill gain, the stock lamp falloff
			("surfaceFill".into(), Param::Float(1.0)),
			("surfaceLampStock".into(), Param::Bool(true)),
		],
	}
}

/// GridFloor's material (slot 1 of `graph::programs` draws it): transparent, no depth write, no fog.
pub fn grid_material(light: bool) -> Material {
	let colors = if light { GRID_COLORS_LIGHT } else { GRID_COLORS };
	let c = |i: usize| Param::Vec3(f3(three_color(colors[i]).unwrap()));
	Material::Program { base: base(true, false, false, None), program: GRID_PROGRAM.into(), uniforms: vec![("minorColor".into(), c(0)), ("majorColor".into(), c(1)), ("axisXColor".into(), c(2)), ("axisZColor".into(), c(3)), ("fadeDistance".into(), Param::Float(120.0))] }
}

/// A lit material (`Standard` or `Physical`) with a preset's pattern as the pattern program's material: its numbers
/// by their three names and the pattern's uniforms (`addPattern`), the tile `map` a texture of the list. Any other
/// material is not patterned by the JS (lookMaterial mints only these two kinds): `None`.
pub fn pattern_material(lit: &Material, p: &crate::material_look::PatternUniforms, map: crate::frame::TextureId) -> Option<Material> {
	look_program(lit, Some((p, map)))
}

/// The pattern program's material for a lit material with a pattern and its tile, or with none (`pattern` None: the
/// lit material's numbers alone, no lookMap and lookTile 0, so the lit program draws no pattern). The second form
/// carries what frame.rs's Standard and Physical cannot (a preset's sheenRoughness, `material_look::look_draw`).
pub fn look_program(lit: &Material, pattern: Option<(&crate::material_look::PatternUniforms, crate::frame::TextureId)>) -> Option<Material> {
	let v3 = |c: [f32; 3]| Param::Vec3(c);
	let fl = |x: f32| Param::Float(x);
	let tex = |t: &Option<crate::frame::TextureId>| t.map(Param::Texture);
	let mut u: Vec<(String, Param)> = vec![];
	let mut put = |k: &str, v: Param| u.push((k.into(), v));
	let base = match lit {
		Material::Standard { base, color, roughness, metalness, emissive, emissive_intensity, flat_shading, map, normal_map, roughness_map, env_map_intensity } => {
			put("physical", Param::Bool(false));
			put("color", v3(*color));
			put("roughness", fl(*roughness));
			put("metalness", fl(*metalness));
			put("emissive", v3(*emissive));
			put("emissiveIntensity", fl(*emissive_intensity));
			put("flatShading", Param::Bool(*flat_shading));
			put("envMapIntensity", fl(*env_map_intensity));
			for (k, t) in [("map", map), ("normalMap", normal_map), ("roughnessMap", roughness_map)] {
				if let Some(t) = tex(t) {
					put(k, t);
				}
			}
			base
		}
		Material::Physical { base, color, roughness, metalness, emissive, emissive_intensity, flat_shading, map, clearcoat, clearcoat_roughness, transmission, thickness, ior, sheen, sheen_color } => {
			put("physical", Param::Bool(true));
			put("color", v3(*color));
			put("roughness", fl(*roughness));
			put("metalness", fl(*metalness));
			put("emissive", v3(*emissive));
			put("emissiveIntensity", fl(*emissive_intensity));
			put("flatShading", Param::Bool(*flat_shading));
			if let Some(t) = tex(map) {
				put("map", t);
			}
			put("clearcoat", fl(*clearcoat));
			put("clearcoatRoughness", fl(*clearcoat_roughness));
			put("transmission", fl(*transmission));
			put("thickness", fl(*thickness));
			put("ior", fl(*ior));
			put("sheen", fl(*sheen));
			put("sheenColor", v3(*sheen_color));
			base
		}
		_ => return None,
	};
	if let Some((p, map)) = pattern {
		let e = p.extent.map(|x| x as f32);
		put("lookMap", Param::Texture(map));
		put("lookTile", fl(p.tile as f32));
		put("lookExtent", v3(e));
		put("lookGrain", fl(p.grain as f32));
		put("lookAmount", Param::Vec4(p.amount.map(|x| x as f32)));
		put("lookMask", v3(p.mask.map(|x| x as f32)));
	}
	Some(Material::Program { base: base.clone(), program: PATTERN_PROGRAM.into(), uniforms: u })
}

/// The pattern tile of `name` in `list` (added once; `material-look.js patternTexture` shares one tile per pattern):
/// its id, or `None` for a name material-textures.js does not draw.
pub fn pattern_texture_in(list: &mut crate::frame::DrawList, made: &mut Vec<(&'static str, crate::frame::TextureId)>, name: &'static str) -> Option<crate::frame::TextureId> {
	if let Some((_, id)) = made.iter().find(|(n, _)| *n == name) {
		return Some(*id);
	}
	let t = crate::material_look::pattern_texture(name)?;
	list.textures.push(t);
	let id = crate::frame::TextureId(list.textures.len() as u32 - 1);
	made.push((name, id));
	Some(id)
}

/// The stage set's programs and the patterns put on a recorded draw (a capture's dump as `from_trace::draw_list`
/// reads it): three draws the deck and a patterned material through their `onBeforeCompile` changes, which the record
/// keeps only as the material's `programKey` ("deck-grid-light" / "deck-grid-dark", "cozyclay-look-1"); the
/// converter reads them as plain lit materials. Here the deck's material becomes [`deck_material`] of the key's theme,
/// and a patterned material keeps its recorded numbers and takes its preset's pattern (`lookMaterial` of the sculpt
/// part or the primitive the node draws, from the capture's document `doc`). Answers how many materials changed
/// (deck, pattern).
pub fn bind_capture(cap: &crate::trace::Capture, doc: Option<&Value>, list: &mut crate::frame::DrawList, extra: &crate::from_trace::Extra) -> (u32, u32) {
	use crate::material_look::{look_mat, primitive_size, LookInput, LOOK_RENDERERS};
	use crate::trace::Owner;
	let Some(dump) = cap.dump.as_ref() else { return (0, 0) };
	let objects = doc.and_then(crate::trace::active_scene).and_then(|s| s.get("objects")).and_then(Value::as_arr).unwrap_or(&[]);
	let mut swapped: Vec<(MaterialId, MaterialId)> = vec![];
	let mut made: Vec<(&'static str, crate::frame::TextureId)> = vec![];
	let (mut decks, mut patterns) = (0, 0);
	for i in 0..list.items.len() {
		let Some(node) = extra.item_nodes.get(i).and_then(|id| dump.nodes.iter().find(|n| n.id == *id)) else { continue };
		for j in 0..list.items[i].materials.len() {
			let old = list.items[i].materials[j];
			if let Some((_, new)) = swapped.iter().find(|(o, _)| *o == old) {
				list.items[i].materials[j] = *new;
				continue;
			}
			let Some(rec) = node.materials.get(j).and_then(|u| cap.material(u)) else { continue };
			let key = rec.rec.raw.get("programKey").and_then(Value::as_str).unwrap_or("");
			let made_material = if key == "deck-grid-light" || key == "deck-grid-dark" {
				decks += 1;
				Some(deck_material(key == "deck-grid-light"))
			} else if key == "cozyclay-look-1" {
				let Owner::Object(id) = &node.owner else { continue };
				let Some(object) = objects.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id.as_str())) else { continue };
				let renderer = object.get("renderer").and_then(Value::as_str).unwrap_or("");
				let look = if renderer == "sculpt" {
					let Some(part_id) = node.rec.get("userData").and_then(|u| u.get("sculptPart")).and_then(Value::as_str) else { continue };
					let parts = object.path(&["recipe", "parts"]).and_then(Value::as_arr).unwrap_or(&[]);
					let Some(part) = parts.iter().find(|p| p.get("id").and_then(Value::as_str) == Some(part_id)) else { continue };
					LookInput::from(part)
				} else if LOOK_RENDERERS.contains(&renderer) {
					let mut l = LookInput::from(object);
					l.size = primitive_size(renderer);
					l
				} else {
					continue;
				};
				let lm = look_mat(&look, None);
				let Some(p) = lm.pattern else { continue };
				let Some(map) = pattern_texture_in(list, &mut made, p.pattern) else { continue };
				let mut m = pattern_material(&list.materials[old.0 as usize], &p, map);
				// the preset's sheenRoughness, which frame.rs's Physical does not carry (device.rs reads it)
				if let Some(Material::Program { uniforms, .. }) = &mut m {
					if lm.sheen > 0.0 {
						uniforms.push(("sheenRoughness".into(), Param::Float(lm.sheen_roughness as f32)));
					}
				}
				if m.is_some() {
					patterns += 1;
				}
				m
			} else {
				None
			};
			if let Some(m) = made_material {
				list.materials.push(m);
				let new = MaterialId(list.materials.len() as u32 - 1);
				swapped.push((old, new));
				list.items[i].materials[j] = new;
			}
		}
	}
	(decks, patterns)
}

/// What the sky shows behind the set.
#[derive(Debug, Clone, PartialEq)]
pub enum Backdrop {
	/// a flat colour (linear)
	Color([f64; 3]),
	/// gradientSky(sky, skyTop): a 1 x SKY_ROWS sRGB equirectangular texture, rows from straight down
	Gradient(Vec<u8>),
	/// the HDR map itself (stage-hdr-map.js), equirectangular half floats
	Hdr(String),
}

/// StageAtmosphere's settings of the scene and renderer.
#[derive(Debug, Clone, PartialEq)]
pub struct Atmosphere {
	/// the background a perspective camera sees
	pub background: Backdrop,
	/// the background of other cameras, and the fog colour (linear)
	pub flat: [f64; 3],
	pub background_intensity: f64,
	/// the fog of the canvas (look.fog), before a capture pushes its own range
	pub fog: (f64, f64),
	/// scene.userData.stageCapture.fog: the haze's range an export uses
	pub capture_fog: Option<(f64, f64)>,
	pub exposure: f64,
	/// the environment: none, the look's map (environmentSpec) or an HDR map; and its intensity and turn (radians)
	pub environment: Option<Value>,
	pub environment_intensity: f64,
	pub rotation_y: f64,
}

/// `gradientSky(bottom, top)`: RGBA8 rows, sRGB.
pub fn gradient_sky(bottom: &str, top: &str) -> Vec<u8> {
	let rgb = |h: &str| [1, 3, 5].map(|i| u32::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f64);
	let (from, to) = (rgb(bottom), rgb(top));
	let mut data = vec![0u8; SKY_ROWS * 4];
	for row in 0..SKY_ROWS {
		let elevation = ((row as f64 + 0.5) / SKY_ROWS as f64 - 0.5) * 180.0;
		let t = if elevation <= 0.0 { 0.0 } else { 1.0 - (1.0 - (elevation / 60.0).min(1.0)).powi(2) };
		for c in 0..3 {
			data[row * 4 + c] = crate::lights::js_round(from[c] + (to[c] - from[c]) * t) as u8;
		}
		data[row * 4 + 3] = 255;
	}
	data
}

/// The gradient sky as a texture (linear filtering, clamped).
pub fn gradient_texture(bottom: &str, top: &str) -> Texture {
	// three draws a DataTexture with flipY false: row 0 at v = 0 (straight down); frame::Texture rows run top to bottom
	let data = gradient_sky(bottom, top);
	let mut rgba = Vec::with_capacity(data.len());
	for row in (0..SKY_ROWS).rev() {
		rgba.extend_from_slice(&data[row * 4..row * 4 + 4]);
	}
	Texture { width: 1, height: SKY_ROWS as u32, rgba, srgb: true, wrap: [Wrap::Clamp, Wrap::Clamp], filter: Filter::Linear, repeat: [1.0, 1.0], offset: [0.0, 0.0], rotation: 0.0 }
}

/// StageAtmosphere for a scene's stage under a UI theme and the grid view. An HDR map loads at once only for a
/// built-in (a stored file needs the page's asset store, which no recorded document holds); until then the look's own
/// sky lights, as in the page.
pub fn atmosphere(stage: &Value, light_theme: bool, grid: bool) -> Atmosphere {
	let look = stage_look(stage.get("lighting"), stage.get("keyLight"), light_theme, grid);
	let lf = |p: &[&str]| look.path(p).and_then(Value::as_f64);
	let sky = look.get("sky").and_then(Value::as_str).unwrap().to_string();
	let sky_top = look.get("skyTop").and_then(Value::as_str).map(String::from);
	let hdr = look.get("hdr").filter(|h| !h.is_null()).filter(|h| h.get("id").and_then(Value::as_str).map(crate::hdr::is_builtin_hdr_id).unwrap_or(false)).cloned();
	let hf = |k: &str| hdr.as_ref().and_then(|h| h.get(k)).and_then(Value::as_f64);
	let backdrop = hdr.as_ref().filter(|h| h.get("background").and_then(Value::as_bool) == Some(true));
	let backdrop_intensity = if backdrop.is_some() { hf("intensity").unwrap_or(1.0) } else { 1.0 };
	let flat = match backdrop {
		Some(h) => {
			let id = h.get("id").and_then(Value::as_str).unwrap();
			let (_, horizon, _) = crate::hdr::builtin_map(id).expect("built-in");
			horizon.map(|v| v * backdrop_intensity)
		}
		None => three_color(&sky).unwrap(),
	};
	let background = match (backdrop, &sky_top) {
		(Some(h), _) => Backdrop::Hdr(h.get("id").and_then(Value::as_str).unwrap().into()),
		(None, Some(top)) => Backdrop::Gradient(gradient_sky(&sky, top)),
		(None, None) => Backdrop::Color(flat),
	};
	let capture_fog = look.get("captureFog").filter(|c| !c.is_null()).map(|c| (c.get("near").and_then(Value::as_f64).unwrap(), c.get("far").and_then(Value::as_f64).unwrap()));
	let environment = if hdr.is_some() { hdr.as_ref().map(|h| h.get("id").cloned().unwrap()) } else { look.get("env").filter(|e| !e.is_null()).cloned() };
	Atmosphere {
		background,
		flat,
		background_intensity: backdrop_intensity,
		fog: (lf(&["fog", "near"]).unwrap(), lf(&["fog", "far"]).unwrap()),
		capture_fog,
		exposure: lf(&["exposure"]).unwrap(),
		environment,
		environment_intensity: if hdr.is_some() { hf("envIntensity").unwrap() } else { lf(&["envIntensity"]).unwrap() },
		rotation_y: if hdr.is_some() { hf("rotation").unwrap() * std::f64::consts::PI / 180.0 } else { 0.0 },
	}
}

/// The UI theme of a dump (page state the document does not hold) for the set: light when its hemisphere's ground is
/// the light theme's (stage-lighting.js `#d6d8de`), the one look output the floor and sky do not show.
pub fn theme_of(dump: &crate::trace::Dump) -> bool {
	let ground = three_color("#d6d8de").unwrap();
	dump.nodes.iter().filter(|n| n.kind == "HemisphereLight").any(|n| close_to(ground, &crate::trace::nums(n.light.as_ref().and_then(|l| l.get("groundColor")))))
}

fn diff3(what: &str, a: [f64; 3], b: &[f64]) -> Option<String> {
	(!close_to(a, b)).then(|| format!("{what} {a:?} vs {b:?}"))
}
fn diff1(what: &str, a: f64, b: Option<f64>) -> Option<String> {
	(!same_num(a, b.unwrap_or(f64::NAN))).then(|| format!("{what} {a} vs {b:?}"))
}

fn check_floor(cap: &crate::trace::Capture, dump: &crate::trace::Dump, frag: &Fragment) -> Option<String> {
	// the deck: a stage plane (no owner, userData.noInk) of the deck material (userData surfaceLampStock); other ink-less
	// planes of the set (shadow cards of the page's own) are not the floor
	let deck_material = |n: &crate::trace::Node| n.materials.first().and_then(|m| cap.material(m)).map(|m| m.rec.raw.path(&["userData", "surfaceLampStock"]).and_then(Value::as_bool) == Some(true)).unwrap_or(false);
	let floors: Vec<&crate::trace::Node> = dump.nodes.iter().filter(|n| n.shown && n.rec.raw.path(&["userData", "noInk"]).and_then(Value::as_bool) == Some(true) && n.geometry.as_deref().and_then(|g| cap.geometry(g)).map(|g| g.rec_kind() == "PlaneGeometry").unwrap_or(false) && n.owner == crate::trace::Owner::None && deck_material(n)).collect();
	let mine = frag.items.iter().filter(|i| i.layer != Layer::ViewOnly).count();
	// the viewport's occlusion prepass (stage-occlusion.js leftOut) hides the deck for its own depth draw: the record of
	// such a draw holds the deck as a hidden ink-less mesh of the stage
	if viewport_draw(dump) && floors.is_empty() && mine == 1 && dump.nodes.iter().any(|n| !n.visible && n.kind == "Mesh" && n.owner == crate::trace::Owner::None && n.rec.raw.path(&["userData", "noInk"]).and_then(Value::as_bool) == Some(true)) {
		return None;
	}
	if floors.len() != mine {
		return Some(format!("floor nodes {mine} vs {}", floors.len()));
	}
	let Some(node) = floors.first() else { return None };
	let item = &frag.items[0];
	let want = frag.world_positions();
	let g = cap.geometry(node.geometry.as_deref().unwrap()).unwrap();
	let pos = g.attribute("position").and_then(|a| a.data.values(&cap.run).ok()).unwrap_or_default();
	let m = node.matrix_world;
	for (i, p) in pos.chunks_exact(3).enumerate() {
		let w = [m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12], m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13], m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14]];
		if let Some(d) = diff3(&format!("floor vertex {i}"), want[0].get(i).map(|v| v.map(|x| x as f64)).unwrap_or([f64::NAN; 3]), &w) {
			return Some(d);
		}
	}
	for (i, x) in item.transform.iter().enumerate() {
		if !same_num(*x as f64, m[i]) {
			return Some(format!("floor matrix [{i}] {x} vs {}", m[i]));
		}
	}
	if node.receive_shadow != item.receive_shadow || node.cast_shadow {
		return Some("floor shadow flags".into());
	}
	let mat = cap.material(&node.materials[0])?;
	if mat.kind != "MeshPhysicalMaterial" {
		return Some(format!("floor material {}", mat.kind));
	}
	let Material::Program { uniforms, base, .. } = &frag.materials[0] else { return Some("floor material kind".into()) };
	let u = |k: &str| uniforms.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
	let v3 = |k: &str| match u(k) {
		Some(Param::Vec3(v)) => v.map(|x| x as f64),
		_ => [f64::NAN; 3],
	};
	let v1 = |k: &str| match u(k) {
		Some(Param::Float(v)) => v as f64,
		_ => f64::NAN,
	};
	let color = crate::trace::nums(mat.prop("color").and_then(|c| c.get("color")));
	let emissive = crate::trace::nums(mat.prop("emissive").and_then(|c| c.get("color")));
	// the draw list holds f32: the same within f32 (1e-7) is what the uniform carries
	let close_f32 = |a: [f64; 3], b: &[f64]| b.len() == 3 && (0..3).all(|i| (a[i] - b[i]).abs() <= 1e-6);
	if !close_f32(v3("color"), &color) {
		return Some(format!("floor color {:?} vs {color:?}", v3("color")));
	}
	if !close_f32(v3("emissive"), &emissive) {
		return Some(format!("floor emissive {:?} vs {emissive:?}", v3("emissive")));
	}
	for (k, a) in [("roughness", v1("roughness")), ("metalness", v1("metalness")), ("specularIntensity", v1("specularIntensity")), ("emissiveIntensity", v1("emissiveIntensity"))] {
		if let Some(d) = diff1(&format!("floor {k}"), a, mat.num(k)) {
			return Some(d);
		}
	}
	if base.polygon_offset != Some((mat.num("polygonOffsetFactor").unwrap_or(0.0) as f32, mat.num("polygonOffsetUnits").unwrap_or(0.0) as f32)) || mat.bool("polygonOffset") != Some(true) {
		return Some("floor polygon offset".into());
	}
	let ud = |k: &str| mat.rec.raw.path(&["userData", k]).cloned();
	if ud("surfaceFill").and_then(|v| v.as_f64()) != Some(1.0) || ud("surfaceLampStock").and_then(|v| v.as_bool()) != Some(true) {
		return Some("floor userData surfaceFill / surfaceLampStock".into());
	}
	None
}

trait GeomKind {
	fn rec_kind(&self) -> String;
}
impl GeomKind for crate::trace::GeometryRec {
	fn rec_kind(&self) -> String {
		// PlaneGeometry of the stage: four corners at +-STAGE_SIZE / 2 (the dump keeps the type in the raw record only)
		let n = self.attribute("position").map(|a| a.count).unwrap_or(0);
		if n == 4 {
			"PlaneGeometry".into()
		} else {
			String::new()
		}
	}
}

/// A record whose first scene draw is the viewport's (its occlusion prepass at the pane's size, PORT-PICTURE.md: the
/// 12 `off-f0` captures), not the capture's 1920 x 1080 draw.
fn viewport_draw(dump: &crate::trace::Dump) -> bool {
	dump.target.as_ref().map(|t| t.num("width") != Some(crate::capture::CAPTURE_W as f64) && t.bool("xr") == Some(false) && t.bool("depthTexture") == Some(true)).unwrap_or(false)
}

fn check_atmosphere(cap: &crate::trace::Capture, dump: &crate::trace::Dump, a: &Atmosphere) -> Option<String> {
	let s = &dump.scene;
	let perspective = dump.camera.str("type") == Some("PerspectiveCamera");
	// the background a camera sees (onBeforeRender): a perspective camera the map, gradient or flat colour
	let bg = s.get("background");
	match (&a.background, perspective) {
		(Backdrop::Color(_), _) | (_, false) => {
			let c = match (&a.background, perspective) {
				(Backdrop::Color(c), true) => *c,
				_ => a.flat,
			};
			let got = crate::trace::nums(bg.and_then(|b| b.get("color")));
			if let Some(d) = diff3("background", c, &got) {
				return Some(d);
			}
		}
		(Backdrop::Gradient(data), true) => {
			let t = bg.and_then(|b| b.get("texture")).map(crate::trace::TextureRec::from);
			let Some((w, h, blob)) = t.as_ref().and_then(|t| t.texels()) else { return Some("background: no gradient texture".into()) };
			let px = blob.bytes(&cap.run).unwrap_or_default();
			if (w, h) != (1, SKY_ROWS as u32) || px != *data {
				return Some(format!("background gradient {w}x{h} differs (first byte {} vs {:?})", data[0], px.first()));
			}
			let t = t.unwrap();
			if t.rec.str("colorSpace") != Some("srgb") || t.rec.num("mapping") != Some(303.0) {
				return Some("background gradient colour space or mapping".into());
			}
		}
		(Backdrop::Hdr(id), true) => {
			let t = bg.and_then(|b| b.get("texture")).map(crate::trace::TextureRec::from);
			let Some((w, h, blob)) = t.as_ref().and_then(|t| t.texels()) else { return Some("background: no HDR texture".into()) };
			let (map, _, _) = crate::hdr::builtin_map(id).ok()?;
			let got = blob.values(&cap.run).unwrap_or_default();
			if (w, h) != (map.width, map.height) || got.len() != map.data.len() || got.iter().zip(&map.data).any(|(x, y)| x != y) {
				return Some(format!("background HDR map {id} differs"));
			}
		}
	}
	let fog = s.get("fog");
	if let Some(d) = diff3("fog color", a.flat, &crate::trace::nums(fog.and_then(|f| f.get("color")))) {
		return Some(d);
	}
	// a capture draws with its own range: the haze's, else the room's horizon (capture.rs); the viewport's canvas
	// draw keeps the look's range
	let (near, far) = if viewport_draw(dump) { a.fog } else { crate::capture::capture_fog(a.capture_fog) };
	let fnum = |k: &str| fog.and_then(|f| f.get(k)).and_then(Value::as_f64);
	if let Some(d) = diff1("fog near", near, fnum("near")).or_else(|| diff1("fog far", far, fnum("far"))) {
		return Some(d);
	}
	let sc = s.get("stageCapture").and_then(|c| c.get("fog"));
	match (a.capture_fog, sc.filter(|f| !f.is_null())) {
		(None, None) => {}
		(Some((n, f)), Some(v)) => {
			if let Some(d) = diff1("stageCapture.fog.near", n, v.get("near").and_then(Value::as_f64)).or_else(|| diff1("stageCapture.fog.far", f, v.get("far").and_then(Value::as_f64))) {
				return Some(d);
			}
		}
		(x, y) => return Some(format!("stageCapture.fog {x:?} vs {:?}", y.map(|v| v.to_json()))),
	}
	if let Some(d) = diff1("backgroundIntensity", a.background_intensity, s.num("backgroundIntensity")).or_else(|| diff1("environmentIntensity", a.environment_intensity, s.num("environmentIntensity"))) {
		return Some(d);
	}
	for k in ["backgroundRotation", "environmentRotation"] {
		let e = s.get(k).and_then(|r| r.get("euler")).and_then(Value::as_arr).map(|x| x.iter().filter_map(Value::as_f64).collect::<Vec<_>>()).unwrap_or_default();
		if !(e.len() == 3 && same_num(e[0], 0.0) && same_num(e[1], a.rotation_y) && same_num(e[2], 0.0)) {
			return Some(format!("{k} {e:?} vs y {}", a.rotation_y));
		}
	}
	if a.environment.is_some() != s.get("environment").map(|e| !e.is_null()).unwrap_or(false) {
		return Some(format!("environment present {} vs {}", a.environment.is_some(), !a.environment.is_some()));
	}
	// the exposure is the tone curve's while no finish look sets its own (stage-finish.js FINISH_LOOKS)
	if s.get("finishLook").map(Value::is_null).unwrap_or(true) {
		if let Some(d) = diff1("toneMappingExposure", a.exposure, dump.renderer.num("toneMappingExposure")) {
			return Some(d);
		}
	}
	None
}

/// The module against the JS original's records (tests/traces.rs runs it): per capture, the floor (or grid) nodes
/// and their material, and the sky, background, fog, intensities, rotations, stageCapture and exposure. Pass captures
/// (`pass-*`) swap the background and fog for their own (render-passes.js, picture-core): only their floor is checked.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<CaseResult> {
	let mut out = vec![];
	let mut docs: std::collections::HashMap<String, Value> = Default::default();
	for (doc, name) in inputs.captures() {
		let cap = match inputs.capture(&doc, &name) {
			Ok(c) => c,
			Err(e) => {
				out.push(CaseResult::differs(format!("{doc}/{name}"), e));
				continue;
			}
		};
		let Some(dump) = &cap.dump else { continue };
		let document = docs.entry(doc.clone()).or_insert_with(|| cap.document(inputs.corpus()).unwrap_or(Value::Null));
		let stage = crate::trace::active_scene(document).and_then(|s| s.get("stage")).cloned().unwrap_or(Value::Null);
		let light = theme_of(dump);
		let floor = stage.get("floor").and_then(Value::as_bool) != Some(false);
		let frag = stage_set_for(&stage, false, light, floor);
		let why = check_floor(&cap, dump, &frag).map(|w| if viewport_draw(dump) { format!("{w} (the record is the viewport's occlusion draw, not the capture's)") } else { w });
		out.push(CaseResult { case: format!("{doc}/{name} floor"), differs: why });
		if cap.pass.is_some() || name.starts_with("pass-") {
			continue;
		}
		let a = atmosphere(&stage, light, false);
		out.push(CaseResult { case: format!("{doc}/{name} sky and haze"), differs: check_atmosphere(&cap, dump, &a) });
	}
	out
}
