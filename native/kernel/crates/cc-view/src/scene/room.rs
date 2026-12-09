//! Port of `src/room.jsx` (191 lines at 251d40bb), lane screen-scene: the open stage floor (Room), the stage's
//! lights (StageLights) and keyLightColor; with the numbers they read from `src/stage-lighting.js` (createKeyLight,
//! normalizeLighting, hazeRange, stageLook: pure arithmetic of the picture group's file, ported here for the draw;
//! the join keeps one copy) and the background and fog StageAtmosphere (`src/stage-sky.jsx`) sets on the scene.
//! The deck's shader (its grid lines, makeDeckMaterial) is the picture group's: here it is a Material::Program with
//! the JS parameters.
//!
//! The fill and rim lights aim as the finish look sets them (stage-finish-surface.js `applySurfaceLook`,
//! `aimFillLight`): under a look with bands (toon) their targets stand at the lights themselves (no direction), under
//! any other look and with the look off at three's default target, the origin. The key's target is the origin (never
//! added to the scene); the scene's background reads as the flat sky colour.

use super::js::nullish;
use super::three_geometry::plane_geometry;
use super::three_object::{self as t, Graph, LightNode, Mat, Node, Rgb};
use cc_doc::json::Value;
use cc_doc::math;

/// JS `STAGE_SIZE`.
pub const STAGE_SIZE: f64 = 500.0;

fn color_or(v: Option<&Value>, fallback: Option<&str>) -> Option<String> {
	match v.and_then(Value::as_str) {
		Some(s) if s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()) => Some(s.to_string()),
		_ => fallback.map(str::to_string),
	}
}
fn finite_in(v: Option<&Value>, fallback: f64, min: f64, max: f64) -> f64 {
	match v {
		Some(Value::Num(n)) if n.is_finite() => n.max(min).min(max),
		_ => fallback,
	}
}

/// stage-lighting.js `createKeyLight(value)`.
#[derive(Debug, Clone)]
pub struct KeyLight {
	pub x: f64,
	pub y: f64,
	pub z: f64,
	pub intensity: f64,
	pub warmth: f64,
	pub color: Option<String>,
}
pub fn create_key_light(value: Option<&Value>) -> KeyLight {
	let src = value.filter(|v| matches!(v, Value::Obj(_)));
	let g = |k: &str| src.and_then(|s| s.get(k));
	KeyLight {
		x: finite_in(g("x"), 6.0, -30.0, 30.0),
		y: finite_in(g("y"), 9.0, 0.5, 30.0),
		z: finite_in(g("z"), 4.0, -30.0, 30.0),
		intensity: finite_in(g("intensity"), 0.9, 0.0, 4.0),
		warmth: finite_in(g("warmth"), 0.0, 0.0, 1.0),
		color: color_or(g("color"), None),
	}
}

/// stage-lighting.js `normalizeLighting(value)`: the fields the draw reads.
#[derive(Debug, Clone)]
pub struct Lighting {
	pub sky: Option<String>,
	pub ambient: f64,
	pub hemi_sky: String,
	pub hemi_ground: String,
	pub fill: f64,
	pub fog: f64,
	pub env_light: f64,
	pub hdr: Option<String>,
	pub hdr_background: bool,
}
pub fn normalize_lighting(value: Option<&Value>) -> Lighting {
	let src = value.filter(|v| matches!(v, Value::Obj(_)));
	let g = |k: &str| src.and_then(|s| s.get(k));
	// stage-hdr.js isHdrEnvironmentId: a built-in or an "hdr-<32 hex>" file
	let hdr = g("hdr").and_then(Value::as_str).filter(|s| s.starts_with("builtin:") || (s.len() == 36 && s.starts_with("hdr-"))).map(str::to_string);
	Lighting {
		sky: color_or(g("sky"), None),
		ambient: finite_in(g("ambient"), 1.0, 0.0, 3.0),
		hemi_sky: color_or(g("hemiSky"), Some("#ffffff")).unwrap(),
		hemi_ground: color_or(g("hemiGround"), Some("#5a5d64")).unwrap(),
		fill: finite_in(g("fill"), 1.0, 0.0, 3.0),
		fog: finite_in(g("fog"), 0.0, 0.0, 1.0),
		env_light: finite_in(g("envLight"), 0.0, 0.0, 2.0),
		hdr,
		hdr_background: g("hdrBackground").and_then(Value::as_bool).unwrap_or(true),
	}
}

/// stage-lighting.js `hazeRange(fog)`.
pub fn haze_range(fog: f64) -> (f64, f64) {
	let far = 1.0 - fog;
	(2.0 + 53.0 * far, 14.0 + 81.0 * far)
}

/// stageLook's numbers the draw uses.
#[derive(Debug, Clone)]
pub struct Look {
	pub sky: String,
	pub fog: (String, f64, f64),
	pub hemi: (String, String, f64),
	pub ambient: f64,
	pub fill: f64,
	pub rim: f64,
}

/// stage-lighting.js `stageLook({ lighting, keyLight, theme, grid })`.
pub fn stage_look(lighting: Option<&Value>, key_light: Option<&Value>, light_theme_ui: bool, grid: bool) -> Look {
	let normalized = normalize_lighting(lighting);
	let key = create_key_light(key_light);
	let mut l = normalized.clone();
	if l.sky.is_none() && l.hdr.is_some() && l.hdr_background {
		l.sky = Some("#232428".into());
	}
	let themed = l.sky.is_none();
	let light_theme = themed && light_theme_ui;
	let neutral = grid && themed && !light_theme;
	let sky = if themed { if light_theme_ui { "#e7e8eb".to_string() } else { "#232428".to_string() } } else { l.sky.clone().unwrap() };
	let haze = haze_range(l.fog);
	let base = if neutral { (30.0, 54.0) } else if themed { (18.0, 54.0) } else { haze_range(0.0) };
	let dim = key.intensity / 1.12;
	let lift = (0.35 + 0.65 * dim).min(1.0);
	let sky_light = 0.9 * lift * l.ambient;
	let hemi_share = (1.0 - l.env_light).max(0.0);
	Look {
		fog: (sky.clone(), base.0.min(haze.0), base.1.min(haze.1)),
		hemi: (if neutral { "#ffffff".into() } else { l.hemi_sky.clone() }, if neutral { "#3a3d42".into() } else if light_theme { "#d6d8de".into() } else { l.hemi_ground.clone() }, sky_light * hemi_share),
		ambient: (if neutral { 0.34 } else if light_theme { 0.32 } else { 0.18 }) * lift * l.ambient,
		fill: 0.36 * dim * l.fill,
		rim: 0.22 * dim * l.fill,
		sky,
	}
}

/// JS `keyLightColor(warmth)`: a CSS colour string.
pub fn key_light_color(warmth: Option<f64>) -> String {
	let w = warmth.unwrap_or(0.5).max(0.0).min(1.0);
	let base = t::color_hex(0xffffff);
	if w < 0.5 {
		return t::style_of(t::color_lerp(base, t::color_hex(0xe8f0ff), (0.5 - w) * 2.0));
	}
	if w > 0.5 {
		return t::style_of(t::color_lerp(base, t::color_hex(0xffc27a), (w - 0.5) * 2.0));
	}
	"#ffffff".to_string()
}

fn col(style: &str) -> Rgb {
	t::color_style(style).unwrap_or([1.0, 1.0, 1.0])
}

fn light(kind: &'static str, color: Rgb, intensity: f64) -> LightNode {
	LightNode { kind, color, intensity, ground: None, cast_shadow: false, distance: None, angle: None, penumbra: None, decay: None, target: None }
}

/// JS `StageLights`: hemisphere, ambient, the key (casts) and the two fill lights, in the scene root; `bands`: the
/// finish look drawn over them has bands (stage-finish-surface.js `aimFillLight(light, flat)`).
pub fn stage_lights(graph: &mut Graph, stage: &Value, light_theme_ui: bool, grid: bool, bands: bool) {
	let lighting = nullish(stage.get("lighting"));
	let key_raw = nullish(stage.get("keyLight"));
	let look = stage_look(lighting, key_raw, light_theme_ui, grid);
	let root = Graph::ROOT;
	let mut hemi = light("HemisphereLight", col(&look.hemi.0), look.hemi.2);
	hemi.ground = Some(col(&look.hemi.1));
	graph.add(root, Node { draws: super::three_object::Draws::Light(hemi), ..Node::group() }.at([0.0, 1.0, 0.0]));
	graph.add(root, Node { draws: super::three_object::Draws::Light(light("AmbientLight", [1.0, 1.0, 1.0], look.ambient)), ..Node::group() });
	// the key: the record's own numbers (App passes stage.keyLight as it is)
	let k = |name: &str, d: f64| key_raw.and_then(|v| v.get(name)).map_or(d, super::js::to_number);
	let warmth = key_raw.and_then(|v| v.get("warmth")).filter(|v| !v.is_null()).map(super::js::to_number);
	let color = match key_raw.and_then(|v| nullish(v.get("color"))).and_then(Value::as_str) {
		Some(c) => c.to_string(),
		None => key_light_color(warmth),
	};
	let mut key = light("DirectionalLight", col(&color), k("intensity", 1.12));
	key.cast_shadow = true;
	key.target = Some(t::IDENTITY);
	graph.add(root, Node { draws: super::three_object::Draws::Light(key), ..Node::group() }.at([k("x", 6.0), k("y", 9.0), k("z", 4.0)]));
	for (c, p, i) in [("#eef2f4", [-6.0, 4.0, -4.0], look.fill), ("#ffffff", [2.0, 3.0, 9.0], look.rim)] {
		let mut fill = light("DirectionalLight", col(c), i);
		fill.target = Some(if bands { t::compose(p, [0.0, 0.0, 0.0, 1.0], [1.0; 3]) } else { t::IDENTITY });
		graph.add(root, Node { draws: super::three_object::Draws::Light(fill), ..Node::group() }.at(p));
	}
}

/// JS `Room`: the 500 m deck, turned flat, receiving shadows.
pub fn room(graph: &mut Graph, light: bool) {
	let group = graph.add(Graph::ROOT, Node::group());
	let geometry = graph.geometry(plane_geometry(STAGE_SIZE, STAGE_SIZE));
	let material = Mat::new(
		"MeshPhysicalMaterial",
		"src/room.jsx#makeDeckMaterial",
		vec![
			("light", Value::Bool(light)),
			("roughness", Value::Num(1.0)),
			("metalness", Value::Num(0.0)),
			("specularIntensity", Value::Num(0.0)),
			("color", Value::str(if light { "#ffffff" } else { "#5b5d63" })),
			("emissive", Value::str(if light { "#ffffff" } else { "#000000" })),
			("emissiveIntensity", Value::Num(if light { 0.2 } else { 0.0 })),
			("polygonOffset", Value::Bool(true)),
			("polygonOffsetFactor", Value::Num(1.0)),
			("polygonOffsetUnits", Value::Num(1.0)),
		],
	);
	let mesh = Node::item("Mesh", geometry, vec![material]).rot([-math::PI / 2.0, 0.0, 0.0]).shadows(false, true).mark("noInk", Value::Bool(true));
	graph.add(group, mesh);
}

/// StageAtmosphere's scene background and fog: (background hex, fog colour hex, near, far).
pub fn atmosphere(stage: &Value, light_theme_ui: bool, grid: bool) -> (String, String, f64, f64) {
	let look = stage_look(nullish(stage.get("lighting")), nullish(stage.get("keyLight")), light_theme_ui, grid);
	let flat = t::hex_string(col(&look.sky));
	(flat.clone(), flat, look.fog.1, look.fog.2)
}
