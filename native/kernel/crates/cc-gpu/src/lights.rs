//! Lights of the stage and of light objects.
//!
//! Lane `picture-light` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/stage-lighting.js 157` (normalizeLighting, createKeyLight, LIGHTING_RECIPES, applyLightingRecipe, hazeRange,
//!   stageLook) with what it reads: `studio-elements.js` limits of `stage.keyLight.*` and `stage.lighting.*`,
//!   `grid-view.js` (stageBackground, GRID_FOG), `stage-environment.js` environmentSpec
//! - `src/room.jsx 191 (StageLights: key, fill, rim, ambient, hemisphere; keyLightColor)`
//! - `src/scene-lights.jsx 156 (SceneLight: makeLight)` and `src/scene-light-place.js` (placeSceneLight, the per-frame
//!   numbers)
//! - `src/object-look.js 240 (light fields, flicker, caps)` with `object-colors.js` normalizeObjectColor and
//!   `material-presets.js` objectMaterialFields (what objectLookFields returns beside the light)
//! - `src/light-blockers.js 94` with `object-hidden.js` isEffectivelyHidden
//!
//! Measured by: module cases stage-lighting.jsonl, object-look.jsonl, light-blockers.jsonl; the lights of every dump
//! (nodes with light).
//!
//! The JS works on loose records; the port keeps them as `Value`s where the JS answers records (module checks compare
//! them field by field), and gives the draw list typed `frame::Light`s.
use crate::frame::{Light, Shadow};
use crate::measure::{same_num, CaseResult};
use crate::trace::{Node, Owner};
use cc_doc::json::Value;

// ---------------------------------------------------------------------------------------------------------------
// JS helpers shared by the lane's modules (numbers, colours, records)

/// A module case's argument as the JS saw it: `{undefined: true}` is a missing value.
pub fn arg(v: Option<&Value>) -> Option<&Value> {
	match v {
		Some(x) if x.get("undefined").and_then(Value::as_bool) == Some(true) && x.as_obj().map(|o| o.len()) == Some(1) => None,
		other => other,
	}
}

/// A number as module-cases.mjs writes it (`{number: "NaN"}` for a non-finite one).
pub fn num_of(v: &Value) -> Option<f64> {
	if let Some(x) = v.as_f64() {
		return Some(x);
	}
	match v.get("number").and_then(Value::as_str) {
		Some("NaN") => Some(f64::NAN),
		Some("Infinity") => Some(f64::INFINITY),
		Some("-Infinity") => Some(f64::NEG_INFINITY),
		_ => None,
	}
}

/// JS `Number(value)` of a string.
pub fn js_string_number(s: &str) -> f64 {
	let t = s.trim();
	if t.is_empty() {
		return 0.0;
	}
	let radix = |p: &str, r: u32| u64::from_str_radix(p, r).map(|x| x as f64).unwrap_or(f64::NAN);
	if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
		return radix(h, 16);
	}
	if let Some(h) = t.strip_prefix("0o").or_else(|| t.strip_prefix("0O")) {
		return radix(h, 8);
	}
	if let Some(h) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
		return radix(h, 2);
	}
	match t {
		"Infinity" | "+Infinity" => return f64::INFINITY,
		"-Infinity" => return f64::NEG_INFINITY,
		_ => {}
	}
	if t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-')) {
		t.parse::<f64>().unwrap_or(f64::NAN)
	} else {
		f64::NAN
	}
}

/// JS `Number(value)` (undefined: NaN).
pub fn js_number(v: Option<&Value>) -> f64 {
	match v {
		None => f64::NAN,
		Some(Value::Null) => 0.0,
		Some(Value::Bool(b)) => *b as u8 as f64,
		Some(Value::Num(x)) => *x,
		Some(Value::Str(s)) => js_string_number(s),
		Some(Value::Arr(a)) => match a.len() {
			0 => 0.0,
			1 => js_number(Some(&a[0])),
			_ => f64::NAN,
		},
		Some(o) => num_of(o).unwrap_or(f64::NAN),
	}
}

/// JS `ToInt32`.
pub fn to_int32(x: f64) -> i32 {
	if !x.is_finite() {
		return 0;
	}
	let t = x.trunc() % 4294967296.0;
	let t = if t < 0.0 { t + 4294967296.0 } else { t };
	(t as u64 as u32) as i32
}

/// JS `Math.round`.
pub fn js_round(x: f64) -> f64 {
	(x + 0.5).floor()
}

/// JS `Number(x.toFixed(digits))`: the nearest number of `digits` decimals, an exact tie away from zero.
pub fn to_fixed(x: f64, digits: usize) -> f64 {
	if !x.is_finite() || x.abs() >= 1e21 {
		return x;
	}
	let wide = format!("{:.*}", digits + 30, x.abs());
	let (head, tail) = wide.split_at(wide.len() - 30);
	let tie = tail.starts_with('5') && tail[1..].bytes().all(|b| b == b'0');
	let mut v: f64 = format!("{:.*}", digits, x.abs()).parse().unwrap();
	if tie {
		let h: f64 = head.parse().unwrap();
		v = h + 10f64.powi(-(digits as i32));
		v = format!("{:.*}", digits, v).parse().unwrap();
	}
	if x < 0.0 {
		-v
	} else {
		v
	}
}

/// three's `SRGBToLinear`.
pub fn srgb_to_linear(c: f64) -> f64 {
	if c < 0.04045 {
		c * 0.0773993808
	} else {
		(c * 0.9478672986 + 0.0521327014).powf(2.4)
	}
}

/// three's `LinearToSRGB`.
pub fn linear_to_srgb(c: f64) -> f64 {
	if c < 0.0031308 {
		c * 12.92
	} else {
		1.055 * c.powf(0.41666) - 0.055
	}
}

fn hex_digits(s: &str) -> Option<u32> {
	let h = s.strip_prefix('#')?;
	match h.len() {
		6 => u32::from_str_radix(h, 16).ok(),
		3 => {
			let d: Vec<char> = h.chars().collect();
			u32::from_str_radix(&format!("{0}{0}{1}{1}{2}{2}", d[0], d[1], d[2]), 16).ok()
		}
		_ => None,
	}
}

/// `new THREE.Color(style)` in the working (linear) colour space, for `#rrggbb`, `#rgb` and `rgb(r,g,b)`.
pub fn three_color(style: &str) -> Option<[f64; 3]> {
	let s = style.trim();
	if let Some(h) = hex_digits(s) {
		return Some([((h >> 16) & 255) as f64 / 255.0, ((h >> 8) & 255) as f64 / 255.0, (h & 255) as f64 / 255.0].map(srgb_to_linear));
	}
	let inner = s.strip_prefix("rgb(")?.strip_suffix(')')?;
	let parts: Vec<f64> = inner.split(',').map(|p| p.trim().parse::<i64>().map(|x| (x.min(255)) as f64 / 255.0)).collect::<Result<_, _>>().ok()?;
	(parts.len() == 3).then(|| [parts[0], parts[1], parts[2]].map(srgb_to_linear))
}

/// `color.getStyle()`: "rgb(r,g,b)" of the colour's sRGB values.
pub fn three_style(c: [f64; 3]) -> String {
	let b = c.map(|x| js_round(linear_to_srgb(x) * 255.0));
	format!("rgb({},{},{})", b[0], b[1], b[2])
}

const HEX6: fn(&str) -> bool = |s| s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit());

/// The two records compared field by field: numbers by `same_num`, objects by their keys (in any order); the first
/// difference as a path.
pub fn same_value(a: &Value, b: &Value, path: &str) -> Option<String> {
	if let (Some(x), Some(y)) = (num_of(a), num_of(b)) {
		return (!same_num(x, y)).then(|| format!("{path}: {x} vs {y}"));
	}
	match (a, b) {
		(Value::Obj(x), Value::Obj(y)) => {
			let present = |o: &[(String, Value)]| o.iter().filter(|(_, v)| v.get("undefined").is_none()).count();
			if present(x) != present(y) {
				let kx: Vec<&str> = x.iter().map(|(k, _)| k.as_str()).collect();
				let ky: Vec<&str> = y.iter().map(|(k, _)| k.as_str()).collect();
				return Some(format!("{path}: keys {kx:?} vs {ky:?}"));
			}
			for (k, v) in x {
				if v.get("undefined").is_some() {
					continue;
				}
				match b.get(k) {
					Some(w) => {
						if let Some(d) = same_value(v, w, &format!("{path}.{k}")) {
							return Some(d);
						}
					}
					None => return Some(format!("{path}.{k}: missing")),
				}
			}
			None
		}
		(Value::Arr(x), Value::Arr(y)) => {
			if x.len() != y.len() {
				return Some(format!("{path}: length {} vs {}", x.len(), y.len()));
			}
			x.iter().zip(y).enumerate().find_map(|(i, (v, w))| same_value(v, w, &format!("{path}[{i}]")))
		}
		_ => (a != b).then(|| format!("{path}: {} vs {}", short(a), short(b))),
	}
}

fn short(v: &Value) -> String {
	let s = v.to_json();
	if s.len() > 80 {
		format!("{}...", &s[..80])
	} else {
		s
	}
}

fn obj(fields: Vec<(&str, Value)>) -> Value {
	Value::obj(fields)
}
fn n(x: f64) -> Value {
	Value::Num(x)
}
fn s(x: &str) -> Value {
	Value::str(x)
}
fn opt_s(x: Option<&str>) -> Value {
	x.map(s).unwrap_or(Value::Null)
}
fn plain(v: Option<&Value>) -> Option<&Value> {
	v.filter(|x| matches!(x, Value::Obj(_)))
}

// ---------------------------------------------------------------------------------------------------------------
// stage-lighting.js

pub const LIGHTING_PRESETS: [&str; 8] = ["studio", "day", "overcast", "golden", "dusk", "night", "interior", "stage"];

/// `studio-elements.js` min and max of `stage.keyLight.<axis>` and `stage.lighting.<key>`.
fn limits(path: &str) -> (f64, f64) {
	match path {
		"stage.keyLight.x" | "stage.keyLight.z" => (-30.0, 30.0),
		"stage.keyLight.y" => (0.5, 30.0),
		"stage.keyLight.intensity" => (0.0, 4.0),
		"stage.keyLight.warmth" => (0.0, 1.0),
		"stage.lighting.ambient" | "stage.lighting.fill" => (0.0, 3.0),
		"stage.lighting.fog" | "stage.lighting.shadowSoftness" | "stage.lighting.ao" => (0.0, 1.0),
		"stage.lighting.exposure" => (0.2, 3.0),
		"stage.lighting.envLight" => (0.0, 2.0),
		_ => (f64::NAN, f64::NAN),
	}
}

fn finite_in(value: Option<&Value>, fallback: f64, (min, max): (f64, f64)) -> f64 {
	match value.and_then(Value::as_f64) {
		Some(x) if x.is_finite() => min.max(max.min(x)),
		_ => fallback,
	}
}

fn color_or<'a>(value: Option<&'a Value>, fallback: Option<&'a str>) -> Option<&'a str> {
	match value.and_then(Value::as_str) {
		Some(c) if HEX6(c) => Some(c),
		_ => fallback,
	}
}

const DEFAULT_KEY: [(&str, f64); 5] = [("x", 6.0), ("y", 9.0), ("z", 4.0), ("intensity", 0.9), ("warmth", 0.0)];
const LIGHTING_NUMBERS: [&str; 6] = ["fill", "fog", "exposure", "shadowSoftness", "envLight", "ao"];

fn default_lighting_num(key: &str) -> f64 {
	match key {
		"ambient" | "fill" | "exposure" => 1.0,
		_ => 0.0,
	}
}

/// `createKeyLight`.
pub fn create_key_light(value: Option<&Value>) -> Value {
	let src = plain(value);
	let mut f: Vec<(&str, Value)> = DEFAULT_KEY.iter().map(|(k, d)| (*k, n(finite_in(src.and_then(|o| o.get(k)), *d, limits(&format!("stage.keyLight.{k}")))))).collect();
	f.push(("color", opt_s(color_or(src.and_then(|o| o.get("color")), None))));
	obj(f)
}

/// `normalizeLighting`.
pub fn normalize_lighting(value: &Value) -> Value {
	normalize_lighting_opt(Some(value))
}

pub fn normalize_lighting_opt(value: Option<&Value>) -> Value {
	let src = plain(value);
	let get = |k: &str| src.and_then(|o| o.get(k));
	let number = |k: &str| n(finite_in(get(k), default_lighting_num(k), limits(&format!("stage.lighting.{k}"))));
	let preset = get("preset").and_then(Value::as_str).filter(|p| LIGHTING_PRESETS.contains(p)).unwrap_or("studio");
	let mut f: Vec<(String, Value)> = vec![
		("preset".into(), s(preset)),
		("sky".into(), opt_s(color_or(get("sky"), None))),
		("skyTop".into(), opt_s(color_or(get("skyTop"), None))),
		("ambient".into(), number("ambient")),
		("hemiSky".into(), opt_s(color_or(get("hemiSky"), Some("#ffffff")))),
		("hemiGround".into(), opt_s(color_or(get("hemiGround"), Some("#5a5d64")))),
	];
	for k in LIGHTING_NUMBERS {
		f.push((k.into(), number(k)));
	}
	if let Value::Obj(hdr) = crate::hdr::normalize_hdr_fields(src) {
		f.extend(hdr);
	}
	Value::Obj(f)
}

fn default_lighting() -> Value {
	normalize_lighting_opt(None)
}

/// One recipe: lighting fields over the default, and the key as authored.
fn recipe(lighting: &[(&str, Value)], key: Value) -> Value {
	let mut l = default_lighting();
	for (k, v) in lighting {
		l.set(k, v.clone());
	}
	obj(vec![("lighting", l), ("keyLight", key)])
}

fn key(x: f64, y: f64, z: f64, intensity: f64, color: &str) -> Value {
	obj(vec![("x", n(x)), ("y", n(y)), ("z", n(z)), ("intensity", n(intensity)), ("color", s(color))])
}

/// `LIGHTING_RECIPES`: eight looks tuned by eye (per-case data, rules 2 and 3; ported as data).
pub fn lighting_recipes() -> Value {
	let c = |x: &str| s(x);
	let studio_key = obj(vec![("x", n(6.0)), ("y", n(9.0)), ("z", n(4.0)), ("intensity", n(0.9)), ("warmth", n(0.0)), ("color", Value::Null)]);
	obj(vec![
		("studio", recipe(&[], studio_key)),
		("day", recipe(&[("sky", c("#bcd2e8")), ("skyTop", c("#4f86c6")), ("ambient", n(1.15)), ("hemiSky", c("#c4dcff")), ("hemiGround", c("#6b6253")), ("fill", n(0.7)), ("fog", n(0.12)), ("shadowSoftness", n(0.15)), ("envLight", n(1.0)), ("ao", n(0.8))], key(5.0, 14.0, 7.0, 2.1, "#fff3df"))),
		("overcast", recipe(&[("sky", c("#c2c7ce")), ("skyTop", c("#8f97a3")), ("ambient", n(1.9)), ("hemiSky", c("#e3e8ef")), ("hemiGround", c("#5c5f64")), ("fill", n(1.2)), ("fog", n(0.3)), ("exposure", n(1.05)), ("shadowSoftness", n(1.0)), ("envLight", n(1.0)), ("ao", n(1.0))], key(2.0, 14.0, 3.0, 0.55, "#e8ecf2"))),
		("golden", recipe(&[("sky", c("#f0a868")), ("skyTop", c("#6a8cc0")), ("ambient", n(0.75)), ("hemiSky", c("#9fb3d6")), ("hemiGround", c("#6e5136")), ("fill", n(0.45)), ("fog", n(0.3)), ("shadowSoftness", n(0.35)), ("envLight", n(1.0)), ("ao", n(0.8))], key(9.0, 3.2, 4.0, 1.9, "#ffad5c"))),
		("dusk", recipe(&[("sky", c("#8a6f8c")), ("skyTop", c("#18223f")), ("ambient", n(0.8)), ("hemiSky", c("#5b6c9c")), ("hemiGround", c("#29242e")), ("fill", n(0.35)), ("fog", n(0.4)), ("shadowSoftness", n(0.6)), ("envLight", n(1.0)), ("ao", n(0.8))], key(-9.0, 1.8, -4.0, 0.7, "#ff9466"))),
		("night", recipe(&[("sky", c("#0b1426")), ("skyTop", c("#020408")), ("ambient", n(0.6)), ("hemiSky", c("#34507f")), ("hemiGround", c("#0a0c12")), ("fill", n(0.25)), ("fog", n(0.45)), ("shadowSoftness", n(0.75)), ("envLight", n(1.0)), ("ao", n(0.8))], key(-6.0, 6.5, 0.5, 0.6, "#9db6e6"))),
		("interior", recipe(&[("sky", c("#2b2621")), ("ambient", n(0.7)), ("hemiSky", c("#ffe2bf")), ("hemiGround", c("#3d3128")), ("fill", n(0.55)), ("fog", n(0.35)), ("shadowSoftness", n(0.55)), ("envLight", n(1.0)), ("ao", n(0.9))], key(2.0, 4.5, 2.5, 1.35, "#ffd29c"))),
		("stage", recipe(&[("sky", c("#000000")), ("ambient", n(0.0)), ("hemiSky", c("#000000")), ("hemiGround", c("#000000")), ("fill", n(0.0)), ("fog", n(0.91)), ("shadowSoftness", n(0.2)), ("ao", n(0.6))], key(1.5, 9.0, 3.0, 2.6, "#fff0d8"))),
	])
}

/// `applyLightingRecipe(stage, preset, keep)`.
pub fn apply_lighting_recipe(stage: Option<&Value>, preset: &str, keep: &[String]) -> Result<Value, String> {
	let recipes = lighting_recipes();
	let chosen = recipes.get(preset).ok_or_else(|| format!("Unknown lighting preset: {preset}"))?;
	let before_l = normalize_lighting_opt(stage.and_then(|s| s.get("lighting")));
	let before_k = create_key_light(stage.and_then(|s| s.get("keyLight")));
	let mut lighting = chosen.get("lighting").unwrap().clone();
	lighting.set("preset", s(preset));
	for p in keep {
		if let Some(k) = p.strip_prefix("lighting.") {
			lighting.set(k, before_l.get(k).cloned().unwrap_or(Value::Null));
		}
	}
	if keep.iter().any(|p| p == "lighting.hdr") {
		for k in crate::hdr::HDR_FIELDS {
			lighting.set(k, before_l.get(k).cloned().unwrap_or(Value::Null));
		}
	}
	let mut key = before_k.clone();
	for (k, v) in chosen.get("keyLight").unwrap().as_obj().unwrap() {
		key.set(k, v.clone());
	}
	if keep.iter().any(|p| p == "keyLight.position") {
		for k in ["x", "y", "z"] {
			key.set(k, before_k.get(k).cloned().unwrap());
		}
	}
	if keep.iter().any(|p| p == "keyLight.intensity") {
		key.set("intensity", before_k.get("intensity").cloned().unwrap());
	}
	if keep.iter().any(|p| p == "keyLight.color") {
		key.set("color", before_k.get("color").cloned().unwrap());
		key.set("warmth", before_k.get("warmth").cloned().unwrap());
	}
	Ok(obj(vec![("lighting", normalize_lighting(&lighting)), ("keyLight", create_key_light(Some(&key)))]))
}

/// `hazeRange(fog)`: (near, far). `fog` is a JS number (undefined is NaN, null 0).
pub fn haze_range(fog: f64) -> (f64, f64) {
	let far = 1.0 - fog;
	(2.0 + 53.0 * far, 14.0 + 81.0 * far)
}

/// grid-view.js `stageBackground(theme)`.
pub fn stage_background(light_theme: bool) -> &'static str {
	if light_theme {
		"#e7e8eb"
	} else {
		"#232428"
	}
}
/// grid-view.js `GRID_FOG`.
pub const GRID_FOG: (f64, f64) = (30.0, 54.0);

// stage-environment.js environmentSpec
const SUN_SHARE: f64 = 0.8;
const SUN_SPREAD: f64 = 0.085;
fn env_linear(hex: &str) -> [f64; 3] {
	let to = |c: f64| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
	[1, 3, 5].map(|i| to(u32::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0) as f64 / 255.0))
}
fn luminance(c: [f64; 3]) -> f64 {
	0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}
fn mix3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
	[0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}
fn scale3(a: [f64; 3], k: f64) -> [f64; 3] {
	a.map(|x| x * k)
}
fn round3(a: [f64; 3]) -> Value {
	Value::Arr(a.iter().map(|x| n(to_fixed(*x, 5))).collect())
}
fn sky_blend(elevation: f64) -> f64 {
	if elevation <= 0.0 {
		0.0
	} else {
		1.0 - (1.0 - (elevation / 60.0).min(1.0)).powi(2)
	}
}

/// `environmentSpec(lighting, keyLight, sky)` (stage-environment.js): what the look's environment map is made of, or
/// null when envLight is 0.
pub fn environment_spec(l: &Value, key: &Value, sky: &str) -> Value {
	let f = |k: &str| l.get(k).and_then(Value::as_f64).unwrap_or(0.0);
	if !(f("envLight") > 0.0) {
		return Value::Null;
	}
	let horizon = env_linear(sky);
	let zenith = env_linear(l.get("skyTop").and_then(Value::as_str).unwrap_or(sky));
	let sky_light = env_linear(l.get("hemiSky").and_then(Value::as_str).unwrap_or("#ffffff"));
	let (mut weighted, mut weights) = (0.0, 0.0);
	for step in 0..90 {
		let elevation = step as f64 + 0.5;
		let cos = (elevation * std::f64::consts::PI / 180.0).cos();
		weighted += luminance(mix3(horizon, zenith, sky_blend(elevation))) * cos;
		weights += cos;
	}
	let mean = weighted / weights;
	let target = luminance(sky_light);
	let (low, high) = if mean > 1e-6 { (scale3(horizon, target / mean), scale3(zenith, target / mean)) } else { (sky_light, sky_light) };
	let k = |a: &str| key.get(a).and_then(Value::as_f64).unwrap_or(0.0);
	let len = {
		let h = k("x").hypot(k("y")).hypot(k("z"));
		if h == 0.0 {
			1.0
		} else {
			h
		}
	};
	let kc = env_linear(key.get("color").and_then(Value::as_str).unwrap_or("#ffffff"));
	let key_luma = {
		let x = luminance(kc);
		if x == 0.0 {
			1.0
		} else {
			x
		}
	};
	let share = SUN_SHARE * (1.0 - 0.6 * f("shadowSoftness"));
	obj(vec![
		("horizon", round3(low)),
		("zenith", round3(high)),
		("ground", round3(env_linear(l.get("hemiGround").and_then(Value::as_str).unwrap_or("#5a5d64")))),
		("sun", obj(vec![("direction", round3([k("x") / len, k("y") / len, k("z") / len])), ("color", round3(scale3(kc, (share * target) / (2.0 * SUN_SPREAD) / key_luma)))])),
	])
}

/// `stageLook({ lighting, keyLight, theme, grid })` as the record it answers.
pub fn stage_look(lighting: Option<&Value>, key_light: Option<&Value>, light_theme: bool, grid: bool) -> Value {
	let normalized = normalize_lighting_opt(lighting);
	let key = create_key_light(key_light);
	let mut l = normalized.clone();
	let has_hdr = !matches!(normalized.get("hdr"), Some(Value::Null) | None);
	if normalized.get("sky").map(Value::is_null).unwrap_or(true) && has_hdr && normalized.get("hdrBackground").and_then(Value::as_bool) == Some(true) {
		l.set("sky", s(stage_background(false)));
	}
	let lf = |k: &str| l.get(k).and_then(Value::as_f64).unwrap_or(0.0);
	let themed = l.get("sky").map(Value::is_null).unwrap_or(true);
	let light_t = themed && light_theme;
	let neutral = grid && themed && !light_t;
	let sky: String = if themed { stage_background(light_theme).into() } else { l.get("sky").and_then(Value::as_str).unwrap().into() };
	let haze = haze_range(lf("fog"));
	let base = if neutral { GRID_FOG } else if themed { (18.0, 54.0) } else { haze_range(0.0) };
	let dim = key.get("intensity").and_then(Value::as_f64).unwrap() / 1.12;
	let lift = 1f64.min(0.35 + 0.65 * dim);
	let sky_light = 0.9 * lift * lf("ambient");
	let hemi_share = 0f64.max(1.0 - lf("envLight"));
	let hdr = if has_hdr {
		obj(vec![("id", l.get("hdr").cloned().unwrap()), ("rotation", n(lf("hdrRotation"))), ("intensity", n(lf("hdrIntensity"))), ("background", l.get("hdrBackground").cloned().unwrap()), ("envIntensity", n(lf("envLight") * lf("hdrIntensity")))])
	} else {
		Value::Null
	};
	obj(vec![
		("sky", s(&sky)),
		("skyTop", l.get("skyTop").cloned().unwrap_or(Value::Null)),
		("fog", obj(vec![("color", s(&sky)), ("near", n(base.0.min(haze.0))), ("far", n(base.1.min(haze.1)))])),
		("captureFog", if lf("fog") > 0.0 { obj(vec![("near", n(haze.0)), ("far", n(haze.1))]) } else { Value::Null }),
		("hemi", obj(vec![("sky", s(if neutral { "#ffffff" } else { l.get("hemiSky").and_then(Value::as_str).unwrap() })), ("ground", s(if neutral { "#3a3d42" } else if light_t { "#d6d8de" } else { l.get("hemiGround").and_then(Value::as_str).unwrap() })), ("intensity", n(sky_light * hemi_share))])),
		("env", environment_spec(&l, &key, &sky)),
		("envIntensity", n((sky_light * lf("envLight")) / std::f64::consts::PI)),
		("hdr", hdr),
		("ao", n(lf("ao"))),
		("ambient", n((if neutral { 0.34 } else if light_t { 0.32 } else { 0.18 }) * lift * lf("ambient"))),
		("fill", n(0.36 * dim * lf("fill"))),
		("rim", n(0.22 * dim * lf("fill"))),
		("exposure", n(lf("exposure"))),
		("shadowRadius", n(1.0 + lf("shadowSoftness") * 7.0)),
		("shadowNormalBias", n(0.02 + lf("shadowSoftness") * 0.08)),
		("lightDeck", Value::Bool(light_t)),
	])
}

// ---------------------------------------------------------------------------------------------------------------
// room.jsx StageLights

/// `keyLightColor(warmth)`: the warmth slider as a CSS colour (three's lerp in linear light, then `getStyle`).
pub fn key_light_color(warmth: Option<f64>) -> String {
	let w = 0f64.max(1f64.min(warmth.unwrap_or(0.5)));
	let base = [1.0; 3];
	let lerp = |to: [f64; 3], t: f64| three_style([0, 1, 2].map(|i| base[i] + (to[i] - base[i]) * t));
	if w < 0.5 {
		lerp(three_color("#e8f0ff").unwrap(), (0.5 - w) * 2.0)
	} else if w > 0.5 {
		lerp(three_color("#ffc27a").unwrap(), (w - 0.5) * 2.0)
	} else {
		"#ffffff".into()
	}
}

/// One light as the page builds it, in f64 (three's numbers), before it becomes a `frame::Light`.
#[derive(Debug, Clone, PartialEq)]
pub struct LightRec {
	/// three's type: AmbientLight, HemisphereLight, DirectionalLight, PointLight, SpotLight
	pub kind: &'static str,
	pub color: [f64; 3],
	pub intensity: f64,
	pub ground: Option<[f64; 3]>,
	pub position: [f64; 3],
	pub target: Option<[f64; 3]>,
	pub distance: Option<f64>,
	pub decay: Option<f64>,
	pub angle: Option<f64>,
	pub penumbra: Option<f64>,
	pub cast_shadow: bool,
	/// mapSize, bias, normalBias, radius; camera near, far (perspective shadow cameras); for the key the radius and
	/// normal bias are the look's userData (the fit scales them per draw)
	pub shadow: Option<ShadowRec>,
	/// `userData.fillLight` (fill and rim) or `shadowRadius` (the key)
	pub role: &'static str,
	/// the record of a practical light
	pub object: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShadowRec {
	pub map_size: f64,
	pub bias: f64,
	pub normal_bias: f64,
	pub radius: f64,
	/// orthographic box (left, right, top, bottom) of a directional light's camera
	pub ortho: Option<[f64; 4]>,
	pub near: f64,
	pub far: f64,
	/// a spot's shadow camera field of view, degrees
	pub fov: Option<f64>,
}

impl LightRec {
	fn new(kind: &'static str, color: [f64; 3], intensity: f64) -> LightRec {
		LightRec { kind, color, intensity, ground: None, position: [0.0; 3], target: None, distance: None, decay: None, angle: None, penumbra: None, cast_shadow: false, shadow: None, role: "", object: None }
	}
	/// The draw list's light.
	pub fn to_light(&self) -> Light {
		let f3 = |v: [f64; 3]| v.map(|x| x as f32);
		let shadow = self.shadow.as_ref().filter(|_| self.cast_shadow).map(|s| Shadow {
			map_size: s.map_size as u32,
			bias: s.bias as f32,
			normal_bias: s.normal_bias as f32,
			radius: s.radius as f32,
			ortho: s.ortho.map(|o| o.map(|x| x as f32)).unwrap_or([-5.0, 5.0, 5.0, -5.0]),
			near: s.near as f32,
			far: s.far as f32,
		});
		match self.kind {
			"AmbientLight" => Light::Ambient { color: f3(self.color), intensity: self.intensity as f32 },
			"HemisphereLight" => {
				let p = self.position;
				let l = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
				Light::Hemisphere { sky: f3(self.color), ground: f3(self.ground.unwrap_or([0.0; 3])), intensity: self.intensity as f32, up: f3(p.map(|x| x / l)) }
			}
			"DirectionalLight" => Light::Directional { color: f3(self.color), intensity: self.intensity as f32, position: f3(self.position), target: f3(self.target.unwrap_or([0.0; 3])), shadow },
			"PointLight" => Light::Point { color: f3(self.color), intensity: self.intensity as f32, position: f3(self.position), distance: self.distance.unwrap_or(0.0) as f32, decay: self.decay.unwrap_or(2.0) as f32, shadow },
			_ => Light::Spot {
				color: f3(self.color),
				intensity: self.intensity as f32,
				position: f3(self.position),
				target: f3(self.target.unwrap_or([0.0; 3])),
				distance: self.distance.unwrap_or(0.0) as f32,
				angle: self.angle.unwrap_or(std::f64::consts::PI / 3.0) as f32,
				penumbra: self.penumbra.unwrap_or(0.0) as f32,
				decay: self.decay.unwrap_or(2.0) as f32,
				shadow,
			},
		}
	}
}

/// three's default shadow of a light that does not cast (LightShadow: map 512, the default cameras).
fn stock_shadow() -> ShadowRec {
	ShadowRec { map_size: 512.0, bias: 0.0, normal_bias: 0.0, radius: 1.0, ortho: Some([-5.0, 5.0, 5.0, -5.0]), near: 0.5, far: 500.0, fov: None }
}

/// `StageLights` of a scene's `stage` (lighting, keyLight) under a UI theme and the grid view, in the page's order:
/// hemisphere, ambient, key, fill, rim.
pub fn stage_light_recs(stage: &Value, light_theme: bool, neutral: bool) -> Vec<LightRec> {
	let key = create_key_light(stage.get("keyLight"));
	let look = stage_look(stage.get("lighting"), stage.get("keyLight"), light_theme, neutral);
	let lk = |p: &[&str]| look.path(p).and_then(Value::as_f64).unwrap_or(0.0);
	let kf = |a: &str| key.get(a).and_then(Value::as_f64).unwrap();
	let mut hemi = LightRec::new("HemisphereLight", three_color(look.path(&["hemi", "sky"]).and_then(Value::as_str).unwrap()).unwrap(), lk(&["hemi", "intensity"]));
	hemi.ground = three_color(look.path(&["hemi", "ground"]).and_then(Value::as_str).unwrap());
	hemi.position = [0.0, 1.0, 0.0];
	let ambient = LightRec::new("AmbientLight", [1.0; 3], lk(&["ambient"]));
	let key_style = key.get("color").and_then(Value::as_str).map(String::from).unwrap_or_else(|| key_light_color(Some(kf("warmth"))));
	let mut k = LightRec::new("DirectionalLight", three_color(&key_style).unwrap(), kf("intensity"));
	k.position = [kf("x"), kf("y"), kf("z")];
	k.target = Some([0.0; 3]);
	k.cast_shadow = true;
	k.role = "key";
	k.shadow = Some(ShadowRec { map_size: 2048.0, bias: 0.0, normal_bias: lk(&["shadowNormalBias"]), radius: lk(&["shadowRadius"]), ortho: Some([-5.0, 5.0, 5.0, -5.0]), near: 0.5, far: 500.0, fov: None });
	let fill_of = |color: &str, p: [f64; 3], i: f64| {
		let mut f = LightRec::new("DirectionalLight", three_color(color).unwrap(), i);
		f.position = p;
		f.target = Some([0.0; 3]);
		f.role = "fill";
		f.shadow = Some(stock_shadow());
		f
	};
	vec![hemi, ambient, k, fill_of("#eef2f4", [-6.0, 4.0, -4.0], lk(&["fill"])), fill_of("#ffffff", [2.0, 3.0, 9.0], lk(&["rim"]))]
}

/// stage-finish-surface.js `aimFillLight(light, flat)`, the lights' part of `applySurfaceLook`: under a look with bands a
/// fill light (fill and rim) has no direction (its target on itself), with them off its own aim (the origin) again.
pub fn aim_fill_light(r: &mut LightRec, flat: bool) {
	if r.role == "fill" {
		r.target = Some(if flat { r.position } else { [0.0; 3] });
	}
}

/// The stage's lights for a scene's `stage` (lighting, keyLight) as StageLights makes them (dark theme, no grid view:
/// the capture's). The key's shadow box is fitted per draw (`shadow_fit::fit_key_shadow`).
pub fn stage_lights(stage: &Value) -> Vec<Light> {
	stage_light_recs(stage, false, false).iter().map(LightRec::to_light).collect()
}

// ---------------------------------------------------------------------------------------------------------------
// object-look.js

pub const LIGHT_KIND: &str = "light";
pub const LIGHT_INTENSITY_SCALE: f64 = 0.35;
const DIRECTIONAL_MAX: f64 = 4.0;
pub const PRACTICAL_LIGHT_CAP: usize = 16;
pub const PRACTICAL_SHADOW_CAP: usize = 4;
const LIGHT_TYPES: [&str; 3] = ["point", "spot", "directional"];

fn light_defaults(kind: &str) -> Value {
	let (color, intensity, shadow) = match kind {
		"spot" => ("#ffe0b2", 40.0, true),
		"directional" => ("#fff4e0", 1.0, true),
		_ => ("#ffc787", 5.0, false),
	};
	obj(vec![("type", s(kind)), ("color", s(color)), ("intensity", n(intensity)), ("range", n(0.0)), ("angle", n(30.0)), ("softness", n(0.3)), ("shadow", Value::Bool(shadow)), ("flicker", n(0.0)), ("aim", Value::Null)])
}

/// object-colors.js `normalizeObjectColor`.
pub fn normalize_object_color(value: Option<&Value>) -> Option<String> {
	let t = value?.as_str()?.trim();
	let h = t.strip_prefix('#').unwrap_or(t);
	if !h.bytes().all(|b| b.is_ascii_hexdigit()) {
		return None;
	}
	match h.len() {
		3 => Some(format!("#{}", h.to_lowercase().chars().flat_map(|c| [c, c]).collect::<String>())),
		6 => Some(format!("#{}", h.to_lowercase())),
		_ => None,
	}
}

/// object-look.js `finite`: a number or a numeric string clamped, else the fallback.
fn ol_finite(value: Option<&Value>, fallback: f64, min: f64, max: f64) -> f64 {
	let x = match value {
		Some(Value::Num(x)) => *x,
		Some(Value::Str(t)) => js_string_number(t),
		Some(o) if num_of(o).is_some() => num_of(o).unwrap(),
		_ => f64::NAN,
	};
	if x.is_finite() {
		max.min(min.max(x))
	} else {
		fallback
	}
}

fn point_of(value: Option<&Value>) -> Option<Value> {
	let v = value.filter(|v| matches!(v, Value::Obj(_) | Value::Arr(_)))?;
	let p = ["x", "y", "z"].map(|k| js_number(arg(v.get(k))));
	p.iter().all(|x| x.is_finite()).then(|| obj(vec![("x", n(p[0])), ("y", n(p[1])), ("z", n(p[2]))]))
}

fn aim_of(value: Option<&Value>) -> Value {
	let value = arg(value);
	let id = value.and_then(|v| v.get("id")).and_then(Value::as_str).filter(|x| !x.is_empty() && x.encode_utf16().count() <= 80).map(|x| obj(vec![("id", s(x))]));
	let at = point_of(value);
	match (id, at) {
		(Some(i), Some(a)) => {
			let last = value.and_then(Value::as_obj).and_then(|o| o.last()).map(|(k, _)| k.as_str());
			if last == Some("id") {
				i
			} else {
				a
			}
		}
		(Some(i), None) => i,
		(None, Some(a)) => a,
		(None, None) => Value::Null,
	}
}

/// `normalizeObjectLight(value, typeHint)`.
pub fn normalize_object_light(value: Option<&Value>, type_hint: Option<&str>) -> Value {
	let src = plain(arg(value));
	let get = |k: &str| arg(src.and_then(|o| o.get(k)));
	let t = get("type").and_then(Value::as_str).filter(|t| LIGHT_TYPES.contains(t)).or(type_hint.filter(|t| LIGHT_TYPES.contains(t))).unwrap_or("point");
	let base = light_defaults(t);
	let b = |k: &str| base.get(k).and_then(Value::as_f64).unwrap();
	obj(vec![
		("type", s(t)),
		("color", s(&normalize_object_color(get("color")).unwrap_or_else(|| base.get("color").and_then(Value::as_str).unwrap().into()))),
		("intensity", n(ol_finite(get("intensity"), b("intensity"), 0.0, if t == "directional" { DIRECTIONAL_MAX } else { 1000.0 }))),
		("range", n(ol_finite(get("range"), b("range"), 0.0, 100.0))),
		("angle", n(ol_finite(get("angle"), b("angle"), 1.0, 89.0))),
		("softness", n(ol_finite(get("softness"), b("softness"), 0.0, 1.0))),
		("shadow", get("shadow").and_then(Value::as_bool).map(Value::Bool).unwrap_or_else(|| base.get("shadow").cloned().unwrap())),
		("flicker", n(ol_finite(get("flicker"), b("flicker"), 0.0, 1.0))),
		("aim", aim_of(get("aim"))),
	])
}

/// `normalizeObjectGlow(value)`.
pub fn normalize_object_glow(value: Option<&Value>) -> Value {
	let Some(src) = plain(arg(value)) else { return Value::Null };
	let get = |k: &str| arg(src.get(k));
	obj(vec![
		("color", s(&normalize_object_color(get("color")).unwrap_or_else(|| "#ff9a3c".into()))),
		("intensity", n(ol_finite(get("intensity"), 4.0, 0.0, 20.0))),
		("halo", n(ol_finite(get("halo"), 1.5, 0.0, 4.0))),
	])
}

/// material-presets.js `objectMaterialFields(record, renderer)` (what objectLookFields returns beside the light).
fn object_material_fields(record: &Value, renderer: Option<&str>) -> Vec<(String, Value)> {
	const RENDERERS: [&str; 6] = ["cube", "sphere", "capsule", "cylinder", "cone", "plane"];
	const PRESETS: [&str; 13] = ["clay", "wood", "straw", "stone", "brick", "concrete", "metal", "glass", "ceramic", "plastic", "rubber", "fabric", "paper"];
	const PRESETS_MORE: [&str; 1] = ["foliage"];
	const FINISHES: [&str; 3] = ["matte", "satin", "gloss"];
	if !renderer.map(|r| RENDERERS.contains(&r)).unwrap_or(false) {
		return vec![];
	}
	let mut out = vec![];
	if let Some(m) = record.get("material").and_then(Value::as_str).filter(|m| PRESETS.contains(m) || PRESETS_MORE.contains(m)) {
		out.push(("material".into(), s(m)));
	}
	if let Some(f) = record.get("finish").and_then(Value::as_str).filter(|f| FINISHES.contains(f)) {
		out.push(("finish".into(), s(f)));
	}
	out
}

/// `objectLookFields(record, entry)` with `entry.renderer`.
pub fn object_look_fields(record: &Value, renderer: Option<&str>) -> Value {
	let mut out: Vec<(String, Value)> = vec![];
	if renderer == Some(LIGHT_KIND) {
		let hint = record.path(&["light", "type"]).and_then(Value::as_str);
		out.push(("light".into(), normalize_object_light(record.get("light"), hint)));
	}
	let glow = normalize_object_glow(record.get("glow"));
	if !glow.is_null() {
		out.push(("glow".into(), glow));
	}
	if record.get("showOnlyInTake").and_then(Value::as_bool) == Some(true) {
		out.push(("showOnlyInTake".into(), Value::Bool(true)));
	}
	out.extend(object_material_fields(record, renderer));
	Value::Obj(out)
}

/// `lightLibraryEntry(kind)`: the record entry of the light renderer, or of a creatable kind (`point-light`, ...).
pub fn light_library_entry(kind: &str) -> Value {
	fn size(mut f: Vec<(&'static str, Value)>) -> Vec<(&'static str, Value)> {
		f.push(("footprint", obj(vec![("width", n(0.0)), ("depth", n(0.0))])));
		f.push(("height", n(0.0)));
		f
	}
	if kind == LIGHT_KIND {
		let mut f = size(vec![("kind", s(LIGHT_KIND)), ("label", s("Light")), ("group", s("Lights"))]);
		f.push(("color", s("#ffd38a")));
		return obj(f);
	}
	let menu = [("point-light", "Point light", "#ffc787", 1.5, "point"), ("spot-light", "Spot light", "#ffe0b2", 3.0, "spot"), ("directional-light", "Directional light", "#fff4e0", 6.0, "directional")];
	for (k, label, color, place_y, t) in menu {
		if k == kind {
			let mut f = size(vec![("kind", s(k)), ("renderer", s(LIGHT_KIND)), ("label", s(label)), ("group", s("Lights"))]);
			f.extend([("color", s(color)), ("placeY", n(place_y)), ("light", light_defaults(t))]);
			return obj(f);
		}
	}
	Value::Null
}

fn seed_of(id: &str) -> u32 {
	let mut hash: u32 = 0x811c9dc5;
	for c in id.chars() {
		hash ^= c as u32;
		hash = hash.wrapping_mul(0x01000193);
	}
	hash
}

fn lattice(seed: u32, cell: f64) -> f64 {
	let c = to_int32(cell) as u32;
	let mut h = (seed ^ c.wrapping_mul(0x27d4eb2d)).wrapping_mul(0x165667b1);
	h = (h ^ (h >> 15)).wrapping_mul(0x85ebca6b);
	h = (h ^ (h >> 13)).wrapping_mul(0xc2b2ae35);
	(h ^ (h >> 16)) as f64 / 0x7fffffff as f64 - 1.0
}

fn noise(seed: u32, t: f64) -> f64 {
	let cell = t.floor();
	let f = t - cell;
	let sm = f * f * (3.0 - 2.0 * f);
	lattice(seed, cell) * (1.0 - sm) + lattice(seed, cell + 1.0) * sm
}

/// `flickerAt(id, frame, amount, fps)`: the light's flicker multiplier at a frame (1 when steady).
pub fn flicker_at(id: &str, frame: f64, amount: Option<&Value>, fps: f64) -> f64 {
	let depth = ol_finite(amount, 0.0, 0.0, 1.0);
	if !(depth > 0.0) {
		return 1.0;
	}
	let seed = seed_of(id);
	let frame = if frame.is_nan() { 0.0 } else { frame };
	let t = frame / if fps > 0.0 { fps } else { 24.0 };
	let nz = 0.55 * noise(seed, t * 7.0) + 0.3 * noise(seed ^ 0x9e3779b9, t * 15.0) + 0.15 * noise(seed ^ 0x7f4a7c15, t * 31.0);
	0f64.max(1.0 + depth * 0.65 * nz)
}

fn is_light(o: &Value) -> bool {
	o.get("renderer").and_then(Value::as_str) == Some(LIGHT_KIND)
}
fn id_of(o: &Value) -> Value {
	o.get("id").cloned().unwrap_or(Value::Null)
}

/// `practicalShadows(objects)`: (casting, capped, unlit) ids.
pub fn practical_shadows(objects: &[Value]) -> (Vec<Value>, Vec<Value>, Vec<Value>) {
	let shown: Vec<&Value> = objects.iter().filter(|o| is_light(o) && o.get("hidden").and_then(Value::as_bool) != Some(true)).collect();
	let asking: Vec<&Value> = shown.iter().take(PRACTICAL_LIGHT_CAP).filter(|o| o.path(&["light", "shadow"]).and_then(Value::as_bool) == Some(true)).copied().collect();
	(
		asking.iter().take(PRACTICAL_SHADOW_CAP).map(|o| id_of(o)).collect(),
		asking.iter().skip(PRACTICAL_SHADOW_CAP).map(|o| id_of(o)).collect(),
		shown.iter().skip(PRACTICAL_LIGHT_CAP).map(|o| id_of(o)).collect(),
	)
}

/// `capPracticalLights(objects)`: the records as the stage draws them.
/// The same records (borrowed, as the JS answers the same array) when none is capped.
pub fn cap_practical_lights(objects: &[Value]) -> std::borrow::Cow<'_, [Value]> {
	let (_, capped, unlit) = practical_shadows(objects);
	if capped.is_empty() && unlit.is_empty() {
		return std::borrow::Cow::Borrowed(objects);
	}
	std::borrow::Cow::Owned(objects
		.iter()
		.map(|o| {
			let id = id_of(o);
			let flag = if unlit.contains(&id) { Some("lightCapped") } else if capped.contains(&id) { Some("shadowCapped") } else { None };
			match flag {
				Some(f) => {
					let mut x = o.clone();
					let mut l = o.get("light").cloned().filter(|l| matches!(l, Value::Obj(_))).unwrap_or(Value::Obj(vec![]));
					l.set("shadow", Value::Bool(false));
					x.set("light", l);
					x.set(f, Value::Bool(true));
					x
				}
				None => o.clone(),
			}
		})
		.collect())
}

// ---------------------------------------------------------------------------------------------------------------
// light-blockers.js

const CASTERS: [&str; 7] = ["cube", "sphere", "capsule", "cylinder", "cone", "sculpt", "mesh"];
const EPS: f64 = 1e-6;

fn fnum(o: &Value, k: &str, d: f64) -> f64 {
	match o.get(k) {
		None | Some(Value::Null) => d,
		Some(v) => js_number(Some(v)),
	}
}
/// `object.scaleX || 1`.
fn or_one(o: &Value, k: &str) -> f64 {
	let x = match o.get(k) {
		Some(Value::Num(x)) => *x,
		Some(Value::Str(t)) if !t.is_empty() => return js_string_number(t),
		_ => 0.0,
	};
	if x == 0.0 || x.is_nan() {
		1.0
	} else {
		x
	}
}

fn to_local(o: &Value, p: [f64; 3]) -> [f64; 3] {
	const DEG: f64 = std::f64::consts::PI / 180.0;
	let (mut x, mut y, mut z) = (p[0] - fnum(o, "x", 0.0), p[1] - fnum(o, "y", 0.0), p[2] - fnum(o, "z", 0.0));
	let turn = |angle: f64, a: f64, b: f64| {
		let (c, s) = ((angle * DEG).cos(), (angle * DEG).sin());
		(a * c + b * s, b * c - a * s)
	};
	(y, z) = turn(fnum(o, "rotX", 0.0), y, z);
	(z, x) = turn(fnum(o, "rot", 0.0), z, x);
	(x, y) = turn(fnum(o, "rotZ", 0.0), x, y);
	[x / or_one(o, "scaleX"), y / or_one(o, "scaleY"), z / or_one(o, "scaleZ")]
}

fn inside_shape(o: &Value, [x, y, z]: [f64; 3]) -> bool {
	let fp = |k: &str| o.path(&["footprint", k]).map(|v| js_number(Some(v))).unwrap_or(0.0);
	let half_w = fp("width") / 2.0;
	let half_d = fp("depth") / 2.0;
	let height = fnum(o, "height", 0.0);
	if !(half_w > EPS && half_d > EPS && height > EPS) || y <= EPS || y >= height - EPS {
		return false;
	}
	let (u, w) = (x / half_w, z / half_d);
	let ring = u * u + w * w;
	match o.get("renderer").and_then(Value::as_str) {
		Some("sphere") => ring + ((2.0 * y) / height - 1.0).powi(2) < 1.0 - EPS,
		Some("cylinder") => ring < 1.0 - EPS,
		Some("cone") => ring < (1.0 - y / height).powi(2) - EPS,
		Some("capsule") => {
			let off = 0f64.max((half_w - y).max(y - (height - half_w))) / half_w;
			ring + off * off < 1.0 - EPS
		}
		_ => u.abs() < 1.0 - EPS && w.abs() < 1.0 - EPS,
	}
}

/// object-hidden.js `isEffectivelyHidden(entity, objects)` (no characters given, as light-blockers.js calls it).
pub fn is_effectively_hidden(entity: &Value, objects: &[Value]) -> bool {
	if !matches!(entity, Value::Obj(_)) {
		return false;
	}
	// a Map of the records by id, the last of an id winning (as the JS's Map.set)
	let mut by_id: std::collections::HashMap<&str, &Value> = std::collections::HashMap::with_capacity(objects.len());
	for o in objects {
		if let Some(id) = o.get("id").and_then(Value::as_str) {
			by_id.insert(id, o);
		}
	}
	let find = |id: &str| by_id.get(id).copied();
	let mut seen: Vec<String> = vec![];
	let mut current = Some(entity);
	while let Some(c) = current.filter(|c| matches!(c, Value::Obj(_))) {
		let mut c = c;
		if let Some(id) = c.get("id").and_then(Value::as_str) {
			if seen.iter().any(|s| s == id) {
				break;
			}
			seen.push(id.into());
			if let Some(x) = find(id) {
				c = x;
			}
		}
		if c.get("hidden").and_then(Value::as_bool) == Some(true) {
			return true;
		}
		// no characters are given: a carrying character is never hidden here
		let Some(parent) = c.get("parent").and_then(Value::as_str) else { break };
		current = find(parent);
	}
	false
}

fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(x)) => *x != 0.0 && !x.is_nan(),
		Some(Value::Str(t)) => !t.is_empty(),
		Some(_) => true,
	}
}

/// `blockedLights(objects)`: (light, by) for every light that renders a shadow from inside a shadow-casting record.
pub fn blocked_lights(objects: &[Value]) -> Vec<(Value, Value)> {
	let (casting, _, _) = practical_shadows(objects);
	let solids: Vec<&Value> = objects.iter().filter(|o| o.get("renderer").and_then(Value::as_str).map(|r| CASTERS.contains(&r)).unwrap_or(false) && !truthy(o.get("glow")) && !truthy(o.get("attach")) && !is_effectively_hidden(o, objects)).collect();
	let mut out = vec![];
	for light in objects {
		if !casting.contains(&id_of(light)) || truthy(light.get("attach")) || light.path(&["light", "type"]).and_then(Value::as_str) == Some("directional") {
			continue;
		}
		let at = [fnum(light, "x", 0.0), fnum(light, "y", 0.0), fnum(light, "z", 0.0)];
		if let Some(by) = solids.iter().find(|o| id_of(o) != id_of(light) && inside_shape(o, to_local(o, at))) {
			out.push((light.clone(), (*by).clone()));
		}
	}
	out
}

// ---------------------------------------------------------------------------------------------------------------
// scene-lights.jsx makeLight and scene-light-place.js placeSceneLight

/// A shadow camera's far plane when the light has no range of its own (scene-light-place.js SHADOW_FAR).
pub const SHADOW_FAR: f64 = 40.0;
const DIRECTIONAL_SHADOW_HALF: f64 = 10.0;
const DIRECTIONAL_SHADOW_BEYOND: f64 = 20.0;
const DIRECTIONAL_REACH: f64 = 10.0;

/// The light of a light record at a frame, as `makeLight` builds it and `placeSceneLight` sets it: `world` is the
/// record's group's world matrix (column-major), `level` the take's level of the record at the frame (1 without a
/// level track), `aimed` the world point an aim at a record or character resolved to (None: not on stage), `fps` the
/// take's rate. A capped record (`lightCapped`) draws no light. The record is the drawn one (capPracticalLights).
pub fn object_light_rec(object: &Value, world: &[f64; 16], frame: f64, level: f64, fps: f64, aimed: Option<[f64; 3]>) -> Option<LightRec> {
	if !is_light(object) || truthy(object.get("lightCapped")) {
		return None;
	}
	let l = object.get("light")?;
	let t = l.get("type").and_then(Value::as_str).unwrap_or("point");
	let shadow = l.get("shadow").and_then(Value::as_bool) == Some(true);
	let id = object.get("id").and_then(Value::as_str).unwrap_or("");
	let gain = level * flicker_at(id, frame, l.get("flicker"), fps);
	let f = |k: &str| l.get(k).and_then(Value::as_f64).unwrap_or(0.0);
	let kind = match t {
		"spot" => "SpotLight",
		"directional" => "DirectionalLight",
		_ => "PointLight",
	};
	let color = three_color(l.get("color").and_then(Value::as_str).unwrap_or("#ffffff")).unwrap_or([1.0; 3]);
	let directional = kind == "DirectionalLight";
	let mut r = LightRec::new(kind, color, f("intensity") * if directional { 1.0 } else { LIGHT_INTENSITY_SCALE } * gain);
	r.object = Some(id.into());
	r.cast_shadow = shadow;
	r.position = [world[12], world[13], world[14]];
	if !directional {
		r.decay = Some(2.0);
		r.distance = Some(f("range"));
	}
	let size = if directional { 2048.0 } else if kind == "SpotLight" { 1024.0 } else { 512.0 };
	let mut sh = if shadow { ShadowRec { map_size: size, bias: -0.0004, normal_bias: 0.02, radius: 1.0, ortho: directional.then_some([-5.0, 5.0, 5.0, -5.0]), near: 0.03, far: SHADOW_FAR, fov: None } } else { ShadowRec { ortho: directional.then_some([-5.0, 5.0, 5.0, -5.0]), fov: None, ..stock_shadow() } };
	if !directional {
		sh.ortho = None;
		if !shadow {
			sh.near = 0.5;
			sh.far = 500.0;
		}
	}
	if shadow && kind == "PointLight" {
		sh.far = if f("range") > 0.0 { f("range") } else { SHADOW_FAR };
	}
	if kind == "SpotLight" {
		r.angle = Some(f("angle") * std::f64::consts::PI / 180.0);
		r.penumbra = Some(f("softness"));
	}
	if kind != "PointLight" {
		// the record's own -Y, or toward the aim
		let q = rotation_of(world);
		let down = rotate(&q, [0.0, -1.0, 0.0]);
		let aim = l.get("aim").filter(|a| !a.is_null());
		let point = match aim {
			None => None,
			Some(a) if a.get("id").is_none() => Some([js_number(a.get("x")), js_number(a.get("y")), js_number(a.get("z"))]),
			Some(_) => aimed,
		};
		let mut dir = match point {
			Some(p) => [p[0] - r.position[0], p[1] - r.position[1], p[2] - r.position[2]],
			None => down,
		};
		if dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2] < 1e-10 {
			dir = down;
		}
		let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
		let reach = if directional && point.is_some() { len } else { DIRECTIONAL_REACH };
		let d = dir.map(|x| x * (1.0 / if len > 0.0 { len } else { 1.0 }));
		let step = if directional { reach } else { 1.0 };
		r.target = Some([0, 1, 2].map(|i| r.position[i] + d[i] * step));
		if directional && shadow {
			let soft = f("softness");
			sh.radius = 1.0 + soft * 7.0;
			sh.normal_bias = 0.02 + soft * 0.08;
			sh.ortho = Some([-DIRECTIONAL_SHADOW_HALF, DIRECTIONAL_SHADOW_HALF, DIRECTIONAL_SHADOW_HALF, -DIRECTIONAL_SHADOW_HALF]);
			sh.near = 0.1;
			sh.far = reach + DIRECTIONAL_SHADOW_BEYOND;
		}
	}
	if kind == "SpotLight" {
		if shadow {
			// SpotLightShadow.updateMatrices (each shadow draw): fov from the cone (focus 1), far from the light's distance
			sh.fov = Some(180.0 / std::f64::consts::PI * 2.0 * r.angle.unwrap() * 1.0);
			if f("range") > 0.0 {
				sh.far = f("range");
			}
		} else {
			// never drawn into a map: the stock camera (fov 50, 0.5 .. 500)
			sh.fov = Some(50.0);
		}
	}
	r.shadow = Some(sh);
	Some(r)
}

/// A light object's light at `frame` (its world matrix from the producer; flicker, caps and shadows as the page). The
/// level of a take's lvl track and an aim at another record or a character are the producer's (`object_light_rec`);
/// here the level is 1 and such an aim falls back to the record's own -Y.
pub fn object_light(object: &Value, world: &crate::frame::Mat4, frame: u32, shadow_allowed: bool) -> Option<Light> {
	let w: [f64; 16] = world.map(|x| x as f64);
	let mut o = object.clone();
	if !shadow_allowed {
		if let Some(l) = o.get_mut("light") {
			l.set("shadow", Value::Bool(false));
		}
	}
	object_light_rec(&o, &w, frame as f64, 1.0, 24.0, None).map(|r| r.to_light())
}

/// The rotation of a column-major world matrix as a quaternion (three's `decompose`).
fn rotation_of(m: &[f64; 16]) -> [f64; 4] {
	let mut sx = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
	let sy = (m[4] * m[4] + m[5] * m[5] + m[6] * m[6]).sqrt();
	let sz = (m[8] * m[8] + m[9] * m[9] + m[10] * m[10]).sqrt();
	let det = crate::shadow_fit::det3(m);
	if det < 0.0 {
		sx = -sx;
	}
	let r = [m[0] / sx, m[1] / sx, m[2] / sx, m[4] / sy, m[5] / sy, m[6] / sy, m[8] / sz, m[9] / sz, m[10] / sz];
	crate::shadow_fit::quat_from_rotation(&r)
}

fn rotate(q: &[f64; 4], v: [f64; 3]) -> [f64; 3] {
	// three's Vector3.applyQuaternion
	let (vx, vy, vz) = (v[0], v[1], v[2]);
	let (qx, qy, qz, qw) = (q[0], q[1], q[2], q[3]);
	let tx = 2.0 * (qy * vz - qz * vy);
	let ty = 2.0 * (qz * vx - qx * vz);
	let tz = 2.0 * (qx * vy - qy * vx);
	[vx + qw * tx + qy * tz - qz * ty, vy + qw * ty + qz * tx - qx * tz, vz + qw * tz + qx * ty - qy * tx]
}

// ---------------------------------------------------------------------------------------------------------------
// The check

fn rec_out(r: Result<Value, String>, case: &crate::cases::ModuleCase) -> Option<String> {
	match (r, &case.out, &case.threw) {
		(Ok(v), Some(o), _) => same_value(&v, o, "out"),
		(Err(e), None, Some(t)) => (e != *t).then(|| format!("threw {e:?} vs {t:?}")),
		(Ok(v), None, Some(t)) => Some(format!("answered {} where the JS threw {t:?}", short(&v))),
		(Err(e), Some(_), _) => Some(format!("threw {e:?} where the JS answered")),
		(_, None, None) => Some("no record".into()),
	}
}

fn args(c: &crate::cases::ModuleCase) -> Vec<Option<&Value>> {
	let a = c.args.as_arr().unwrap_or(&[]);
	(0..4).map(|i| arg(a.get(i))).collect()
}

/// stage-lighting.js cases.
fn check_stage_lighting(inputs: &crate::cases::Inputs, out: &mut Vec<CaseResult>) {
	let cases = match inputs.module_cases("stage-lighting") {
		Ok(c) => c,
		Err(e) => return out.push(CaseResult::differs("stage-lighting", e)),
	};
	for (i, c) in cases.iter().enumerate() {
		let a = args(c);
		let r: Result<Value, String> = match c.fn_name.as_str() {
			"normalizeLighting" => Ok(normalize_lighting_opt(a[0])),
			"createKeyLight" => Ok(create_key_light(a[0])),
			"stageLook" => {
				let o = a[0].unwrap();
				Ok(stage_look(arg(o.get("lighting")), arg(o.get("keyLight")), o.get("theme").and_then(Value::as_str) == Some("light"), o.get("grid").and_then(Value::as_bool) == Some(true)))
			}
			"hazeRange" => {
				let (near, far) = haze_range(js_number(a[0]));
				Ok(obj(vec![("near", n(near)), ("far", n(far))]))
			}
			"applyLightingRecipe" => {
				let keep: Vec<String> = a[2].and_then(Value::as_arr).map(|k| k.iter().filter_map(Value::as_str).map(String::from).collect()).unwrap_or_default();
				apply_lighting_recipe(a[0], a[1].and_then(Value::as_str).unwrap_or(""), &keep)
			}
			"LIGHTING_RECIPES" => Ok(lighting_recipes()),
			other => Err(format!("no port of {other}")),
		};
		let why = rec_out(r, c);
		out.push(CaseResult { case: format!("stage-lighting #{i} {}", c.fn_name), differs: why });
	}
}

/// The documents of the corpus plan in plan order: (id, objects of the active scene, frameCount).
fn plan_scenes(inputs: &crate::cases::Inputs) -> Result<Vec<(String, Vec<Value>, f64)>, String> {
	let p = inputs.corpus.join("plan.json");
	let plan = cc_doc::json::parse(&std::fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?).map_err(|e| e.message)?;
	let mut out = vec![];
	for d in plan.get("docs").and_then(Value::as_arr).unwrap_or(&[]) {
		let id = d.get("id").and_then(Value::as_str).unwrap_or("").to_string();
		let path = inputs.corpus.join("docs").join(format!("{id}.json"));
		let doc = cc_doc::json::parse(&std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?).map_err(|e| e.message)?;
		let scene = crate::trace::active_scene(&doc).cloned().unwrap_or(Value::Null);
		let objects = scene.get("objects").and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
		let frames = scene.path(&["shotDocument", "frameCount"]).and_then(Value::as_f64).unwrap_or(360.0);
		out.push((id, objects, frames));
	}
	Ok(out)
}

/// object-look.js and light-blockers.js cases.
fn check_object_look(inputs: &crate::cases::Inputs, out: &mut Vec<CaseResult>) {
	let (cases, blockers) = match (inputs.module_cases("object-look"), inputs.module_cases("light-blockers")) {
		(Ok(a), Ok(b)) => (a, b),
		(a, b) => return out.push(CaseResult::differs("object-look", format!("{:?} {:?}", a.err(), b.err()))),
	};
	let scenes = match plan_scenes(inputs) {
		Ok(s) => s,
		Err(e) => return out.push(CaseResult::differs("object-look", e)),
	};
	// the list cases name their objects by id, one call per plan document in plan order
	let objects_for = |ids: &Value, k: usize| -> Option<Vec<Value>> {
		let want: Vec<Value> = ids.as_arr()?.to_vec();
		let (_, objs, _) = scenes.get(k)?;
		(objs.iter().map(id_of).collect::<Vec<_>>() == want).then(|| objs.clone())
	};
	let (mut k_ps, mut k_cap) = (0usize, 0usize);
	for (i, c) in cases.iter().enumerate() {
		let a = args(c);
		let r: Result<Value, String> = match c.fn_name.as_str() {
			"objectLookFields" => {
				let renderer = a[1].and_then(|e| e.get("renderer")).and_then(Value::as_str);
				Ok(object_look_fields(a[0].unwrap_or(&Value::Null), renderer))
			}
			// typeHint defaults to "point" when the case gives none
			"normalizeObjectLight" => Ok(normalize_object_light(a[0], a[1].map(|h| h.as_str().unwrap_or("")))),
			"normalizeObjectGlow" => Ok(normalize_object_glow(a[0])),
			"flickerAt" => {
				let id = match a[0] {
					Some(Value::Str(t)) => t.clone(),
					Some(v) => v.to_json(),
					None => "undefined".into(),
				};
				// fps defaults to 24 when the case gives none (flickerAt(id, frame, amount, fps = 24))
				let fps = if a[3].is_some() { js_number(a[3]) } else { 24.0 };
				Ok(n(flicker_at(&id, js_number(a[1]), a[2], fps)))
			}
			"lightLibraryEntry" => Ok(light_library_entry(a[0].and_then(Value::as_str).unwrap_or(""))),
			"practicalShadows" => {
				k_ps += 1;
				match objects_for(a[0].unwrap_or(&Value::Null), k_ps - 1) {
					Some(objs) => {
						let (c1, c2, c3) = practical_shadows(&objs);
						Ok(obj(vec![("casting", Value::Arr(c1)), ("capped", Value::Arr(c2)), ("unlit", Value::Arr(c3))]))
					}
					None => Err("the plan's document does not hold these ids".into()),
				}
			}
			"capPracticalLights" => {
				k_cap += 1;
				match objects_for(a[0].unwrap_or(&Value::Null), k_cap - 1) {
					Some(objs) => Ok(Value::Arr(cap_practical_lights(&objs).into_owned())),
					None => Err("the plan's document does not hold these ids".into()),
				}
			}
			other => Err(format!("no port of {other}")),
		};
		out.push(CaseResult { case: format!("object-look #{i} {}", c.fn_name), differs: rec_out(r, c) });
	}
	for (i, c) in blockers.iter().enumerate() {
		let a = args(c);
		let r = match objects_for(a[0].unwrap_or(&Value::Null), i) {
			Some(objs) => Ok(Value::Arr(blocked_lights(&objs).into_iter().map(|(l, b)| obj(vec![("light", l), ("by", b)])).collect())),
			None => Err("the plan's document does not hold these ids".into()),
		};
		out.push(CaseResult { case: format!("light-blockers #{i} {}", c.fn_name), differs: rec_out(r, c) });
	}
}

pub fn close_to(a: [f64; 3], b: &[f64]) -> bool {
	b.len() == 3 && (0..3).all(|i| same_num(a[i], b[i]))
}

/// One dumped light against the port's record of it; None when the same.
pub fn compare_light(r: &LightRec, node: &Node) -> Option<String> {
	let l = node.light.as_ref()?;
	let nums = |k: &str| crate::trace::nums(l.get(k));
	if node.kind != r.kind {
		return Some(format!("type {} vs {}", r.kind, node.kind));
	}
	if !close_to(r.color, &nums("color")) {
		return Some(format!("color {:?} vs {:?}", r.color, nums("color")));
	}
	if !same_num(r.intensity, l.num("intensity").unwrap_or(f64::NAN)) {
		return Some(format!("intensity {} vs {:?}", r.intensity, l.num("intensity")));
	}
	if let Some(g) = r.ground {
		if !close_to(g, &nums("groundColor")) {
			return Some(format!("groundColor {:?} vs {:?}", g, nums("groundColor")));
		}
	}
	let m = node.matrix_world;
	if !close_to(r.position, &[m[12], m[13], m[14]]) {
		return Some(format!("position {:?} vs {:?}", r.position, &m[12..15]));
	}
	if let Some(t) = r.target {
		if !close_to(t, &nums("target")) {
			return Some(format!("target {:?} vs {:?}", t, nums("target")));
		}
	}
	for (k, v) in [("distance", r.distance), ("decay", r.decay), ("angle", r.angle), ("penumbra", r.penumbra)] {
		if let Some(v) = v {
			if !same_num(v, l.num(k).unwrap_or(f64::NAN)) {
				return Some(format!("{k} {v} vs {:?}", l.num(k)));
			}
		}
	}
	if r.cast_shadow != node.cast_shadow {
		return Some(format!("castShadow {} vs {}", r.cast_shadow, node.cast_shadow));
	}
	match r.role {
		"key" => {
			let s = r.shadow.as_ref().unwrap();
			let ud = |k: &str| node.rec.raw.path(&["userData", k]).and_then(Value::as_f64).unwrap_or(f64::NAN);
			if !same_num(s.radius, ud("shadowRadius")) || !same_num(s.normal_bias, ud("shadowNormalBias")) {
				return Some(format!("userData shadowRadius {} {} vs {} {}", s.radius, s.normal_bias, ud("shadowRadius"), ud("shadowNormalBias")));
			}
			let ms = crate::trace::nums(l.raw.path(&["shadow", "mapSize"]));
			if ms.first() != Some(&2048.0) {
				return Some(format!("shadow mapSize {ms:?}"));
			}
		}
		"fill" => {
			if node.rec.raw.path(&["userData", "fillLight"]).and_then(Value::as_bool) != Some(true) {
				return Some("userData.fillLight missing".into());
			}
		}
		_ => {}
	}
	if r.role != "key" {
		if let (Some(s), Some(ds)) = (&r.shadow, l.get("shadow")) {
			let g = |k: &str| ds.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
			let cam = |k: &str| ds.path(&["camera", k]).and_then(Value::as_f64).unwrap_or(f64::NAN);
			let ms = crate::trace::nums(ds.get("mapSize"));
			let mut checks = vec![("mapSize", s.map_size, ms.first().copied().unwrap_or(f64::NAN)), ("bias", s.bias, g("bias")), ("normalBias", s.normal_bias, g("normalBias")), ("radius", s.radius, g("radius")), ("camera.near", s.near, cam("near")), ("camera.far", s.far, cam("far"))];
			if let Some(o) = s.ortho {
				checks.extend([("camera.left", o[0], cam("left")), ("camera.right", o[1], cam("right")), ("camera.top", o[2], cam("top")), ("camera.bottom", o[3], cam("bottom"))]);
			}
			if let Some(f) = s.fov {
				checks.push(("camera.fov", f, cam("fov")));
			}
			// a casting spot's camera takes its cone and distance in the draw (SpotLightShadow.updateMatrices) and the dump
			// is taken before it: the state then is the previous draw's, checked after the draw by `shadow`
			if node.kind == "SpotLight" && r.cast_shadow {
				checks.retain(|(k, _, _)| *k != "camera.fov" && *k != "camera.far");
			}
			for (k, a, b) in checks {
				if !same_num(a, b) {
					return Some(format!("shadow.{k} {a} vs {b}"));
				}
			}
		}
	}
	None
}

/// The page's practical light records of a capture's document, as the stage draws them, by id.
pub fn drawn_records_of(doc: &Value) -> Vec<Value> {
	let scene = crate::trace::active_scene(doc).cloned().unwrap_or(Value::Null);
	let objects: Vec<Value> = scene.get("objects").and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
	// the stored records normalized (objectLookFields), then capped as the stage draws them
	let normalized: Vec<Value> = objects
		.iter()
		.map(|o| {
			let mut x = o.clone();
			if is_light(o) {
				let hint = o.path(&["light", "type"]).and_then(Value::as_str);
				x.set("light", normalize_object_light(o.get("light"), hint));
			}
			x
		})
		.collect();
	let shown: Vec<Value> = normalized.iter().filter(|o| !is_effectively_hidden(o, &normalized)).cloned().collect();
	cap_practical_lights(&shown).into_owned()
}

/// Every dumped light against the port: the stage's five from the document's stage, the practical lights from their
/// records and their group's world matrix in the dump.
fn check_dumped(inputs: &crate::cases::Inputs, out: &mut Vec<CaseResult>) {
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
		if !docs.contains_key(&doc) {
			docs.insert(doc.clone(), cap.document(inputs.corpus()).unwrap_or(Value::Null));
		}
		let document = &docs[&doc];
		let scene = crate::trace::active_scene(document).cloned().unwrap_or(Value::Null);
		let stage = scene.get("stage").cloned().unwrap_or(Value::Null);
		// page state the document does not hold, read from the dump: the UI theme (its stage grey behind a themed
		// sky, `theme_of`) and the finish look's surface (bands aim the fill lights flat)
		let mut recs = stage_light_recs(&stage, theme_of(dump), false);
		let flat = dump.scene.raw.path(&["finishLook", "surface", "bands"]).is_some();
		for r in recs.iter_mut() {
			aim_fill_light(r, flat);
		}
		let mut fills = recs.iter().filter(|r| r.role == "fill");
		let records = drawn_records_of(document);
		let fps = scene.path(&["shotDocument", "fps"]).and_then(Value::as_f64).unwrap_or(24.0);
		for node in dump.nodes.iter().filter(|n| n.light.is_some()) {
			let case = format!("{doc}/{name} light {} {}", node.id, node.kind);
			let why = match &node.owner {
				Owner::None => {
					let want = match node.kind.as_str() {
						"AmbientLight" => recs.iter().find(|r| r.kind == "AmbientLight"),
						"HemisphereLight" => recs.iter().find(|r| r.kind == "HemisphereLight"),
						_ if node.cast_shadow => recs.iter().find(|r| r.role == "key"),
						_ => fills.next(),
					};
					match want {
						Some(r) => compare_light(r, node),
						None => Some("no stage light of this kind".into()),
					}
				}
				Owner::Object(id) => {
					let record = records.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id.as_str()));
					let parent = node.parent.and_then(|p| dump.nodes.iter().find(|n| n.id == p));
					match (record, parent) {
						(Some(o), Some(group)) => {
							// placeSceneLight reads the record's group (the light sits at its origin, makeLight): the
							// group's world matrix is the input, the light's own is what is compared
							let world = group.matrix_world;
							let aim_id = o.path(&["light", "aim", "id"]).and_then(Value::as_str);
							let aimed = aim_id.and_then(|a| aim_target_of(dump, &records, a));
							match object_light_rec(o, &world, cap.frame as f64, 1.0, fps, aimed) {
								Some(r) => compare_light(&r, node).map(|w| if aim_id.is_some() && aimed.is_none() && w.starts_with("target") { format!("{w} (aim at {} not resolved from the dump)", aim_id.unwrap()) } else { w }),
								None => Some("the port draws no light for this record".into()),
							}
						}
						(None, _) => Some(format!("record {id} not among the drawn records")),
						(_, None) => Some("no parent node".into()),
					}
				}
				Owner::Character(_) => Some("a light on a character".into()),
			};
			out.push(CaseResult { case, differs: why });
		}
	}
}

/// The UI theme a dump was drawn under (page state): light when its background or fog is the light theme's stage
/// grey (grid-view.js STAGE_BACKGROUND_LIGHT).
pub fn theme_of(dump: &crate::trace::Dump) -> bool {
	let grey = three_color(stage_background(true)).unwrap();
	let fog = crate::trace::nums(dump.scene.raw.path(&["fog", "color"]));
	let bg = crate::trace::nums(dump.scene.raw.path(&["background", "color"]));
	close_to(grey, &fog) || close_to(grey, &bg)
}

/// Where an aim at a record or a character resolves (`aimAtFor`): a record's pivot raised half its height in its world
/// frame (the dump's group node of that record), or a rig character's hips (stage-attach-frames.js: the frame of the
/// character's root bone, the first bone node the character owns in the dump); None when neither is on stage.
pub fn aim_target_of(dump: &crate::trace::Dump, records: &[Value], id: &str) -> Option<[f64; 3]> {
	let group = dump.nodes.iter().find(|n| n.rec.raw.path(&["userData", "sceneObjectId"]).and_then(Value::as_str) == Some(id) && n.light.is_none() && n.kind == "Group");
	if let Some(group) = group {
		let h = records.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id)).and_then(|o| o.get("height")).and_then(Value::as_f64).unwrap_or(0.0) / 2.0;
		let m = group.matrix_world;
		return Some([m[4] * h + m[12], m[5] * h + m[13], m[6] * h + m[14]]);
	}
	let hips = dump.nodes.iter().find(|n| n.kind == "Bone" && matches!(&n.owner, Owner::Character(c) if c.as_str() == Some(id)))?;
	let m = hips.matrix_world;
	Some([m[12], m[13], m[14]])
}

/// The module against the JS original's records (tests/traces.rs runs it): the module cases of stage-lighting.js,
/// object-look.js and light-blockers.js, and every light of every dump.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<CaseResult> {
	let mut out = vec![];
	check_stage_lighting(inputs, &mut out);
	check_object_look(inputs, &mut out);
	check_dumped(inputs, &mut out);
	out
}

#[cfg(test)]
mod place_tests {
	//! The place pass test/bus/verify-light-facts.mjs and verify-object-look.mjs ran on the three.js stage
	//! (scene-light-place.js placeSceneLight): a directional light's rays and shadow box, a spot's aim, the take's
	//! level and a light's flicker.
	use super::*;

	fn record(text: &str) -> Value {
		cc_doc::json::parse(text).unwrap()
	}
	fn at(x: f64, y: f64, z: f64) -> [f64; 16] {
		[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, z, 1.0]
	}
	fn near(a: [f64; 3], b: [f64; 3], eps: f64) -> bool {
		(0..3).all(|k| (a[k] - b[k]).abs() < eps)
	}

	#[test]
	fn a_directional_light_aims_its_rays_and_shadow_box() {
		let sun = record(r##"{"id":"sun","renderer":"light","light":{"type":"directional","color":"#ffffff","intensity":1.5,"range":0,"angle":30,"softness":1,"shadow":true,"flicker":0,"aim":{"x":0,"y":0,"z":0}}}"##);
		let r = object_light_rec(&sun, &at(4.0, 6.0, 2.0), 0.0, 1.0, 24.0, None).unwrap();
		assert!(near(r.target.unwrap(), [0.0; 3], 1e-9), "the target is the aim point: {:?}", r.target);
		assert_eq!(r.intensity, 1.5, "a directional light's unit is three.js's own");
		let s = r.shadow.unwrap();
		assert_eq!((s.ortho.unwrap()[1], s.far, s.radius), (10.0, (16.0f64 + 36.0 + 4.0).sqrt() + 20.0, 8.0));
		// an aim at an id turns to where it resolved; a missing id points down its -Y
		let follows = record(r##"{"id":"sun","renderer":"light","light":{"type":"directional","color":"#ffffff","intensity":1,"range":0,"angle":30,"softness":0,"shadow":true,"flicker":0,"aim":{"id":"hero"}}}"##);
		let r = object_light_rec(&follows, &at(4.0, 6.0, 2.0), 0.0, 1.0, 24.0, Some([1.0, 1.0, -1.0])).unwrap();
		assert!(near(r.target.unwrap(), [1.0, 1.0, -1.0], 1e-9));
		let r = object_light_rec(&follows, &at(4.0, 6.0, 2.0), 0.0, 1.0, 24.0, None).unwrap();
		assert!(near(r.target.unwrap(), [4.0, -4.0, 2.0], 1e-9), "a missing id points down its -Y: {:?}", r.target);
	}

	#[test]
	fn a_spot_aims_at_its_point_or_hangs_down() {
		let spot = |aim: &str| record(&format!(r##"{{"id":"lamp","renderer":"light","light":{{"type":"spot","color":"#ffe0b2","intensity":40,"range":0,"angle":30,"softness":0.3,"shadow":false,"flicker":0,"aim":{aim}}}}}"##));
		let r = object_light_rec(&spot("null"), &at(2.0, 4.0, 1.0), 0.0, 1.0, 24.0, None).unwrap();
		assert!(near(r.target.unwrap(), [2.0, 3.0, 1.0], 1e-9), "aim null points down the record's -Y");
		let r = object_light_rec(&spot(r#"{"x":2,"y":0,"z":5}"#), &at(2.0, 4.0, 1.0), 0.0, 1.0, 24.0, None).unwrap();
		let t = r.target.unwrap();
		let h = std::f64::consts::FRAC_1_SQRT_2;
		assert!(near([t[0] - 2.0, t[1] - 4.0, t[2] - 1.0], [0.0, -h, h], 1e-6), "an aim point turns the cone toward it: {t:?}");
		assert!((r.angle.unwrap() - 30.0 * std::f64::consts::PI / 180.0).abs() < 1e-12);
	}

	#[test]
	fn the_level_scales_a_light_and_a_flicker_wavers_by_frame() {
		let lamp = record(r##"{"id":"lamp","renderer":"light","light":{"type":"point","color":"#ff8800","intensity":4,"range":0,"angle":30,"softness":0,"shadow":false,"flicker":0,"aim":null}}"##);
		let full = object_light_rec(&lamp, &at(0.0, 2.0, 0.0), 0.0, 1.0, 24.0, None).unwrap();
		assert_eq!(full.intensity, 4.0 * LIGHT_INTENSITY_SCALE);
		assert_eq!(full.decay, Some(2.0), "physical falloff");
		for level in [0.5, 0.0, 2.0] {
			assert_eq!(object_light_rec(&lamp, &at(0.0, 2.0, 0.0), 0.0, level, 24.0, None).unwrap().intensity, full.intensity * level);
		}
		let flame = record(r##"{"id":"flame","renderer":"light","light":{"type":"point","color":"#ffffff","intensity":0.45,"range":0,"angle":30,"softness":0,"shadow":false,"flicker":0.6,"aim":null}}"##);
		let values: Vec<f64> = (0..6).map(|f| object_light_rec(&flame, &at(0.0, 1.0, 0.0), f as f64, 1.0, 24.0, None).unwrap().intensity).collect();
		let mut distinct = values.clone();
		distinct.sort_by(f64::total_cmp);
		distinct.dedup();
		assert!(distinct.len() > 3, "the flame wavers: {values:?}");
		assert_eq!(object_light_rec(&flame, &at(0.0, 1.0, 0.0), 3.0, 1.0, 24.0, None).unwrap().intensity, values[3], "frame 3 is frame 3 whenever it is drawn");
	}
}
