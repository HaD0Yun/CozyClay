//! Effects: emitters and their particles at a frame.
//!
//! Lane `picture-finish` (PORT-PICTURE.md). The JS original is the specification:
//! - `src/effects/simulate.js 260 (evaluateEffects)`
//! - `src/effects/emitter.js 60`
//! - `src/effects/state.js 59`
//! - `src/effects/effect-record.js 103`
//! - `src/effects/attach-history.js 66` (not ported: see `port/picture-finish.md`; the caller hands an attached
//!   emitter's world matrix through `EffectScene::live`)
//!
//! and what they read of `src/object-travel.js` (sceneObjectTravelMatrixAt, trackShown, trackLevel),
//! `src/object-hidden.js` (isEffectivelyHidden) and `src/stage-environment.js` (linearRgb).
//!
//! Measured by: module cases effects-simulate.jsonl, effects-state.jsonl.
//! The presets (EFFECT_PRESETS, LOOKS) are data made for one kind of effect each (rules 1, 2), ported as they are.
use cc_doc::json::Value;
use cc_doc::math;
use cc_doc::route;

/// Live particles drawn per scene; beyond it every emitter is thinned evenly.
pub const EFFECT_PARTICLE_CAP: usize = 2000;
/// Trail ribbon quads per scene, shared evenly by the trail emitters.
pub const EFFECT_SEGMENT_CAP: usize = 512;
const TRAIL_SUBSTEPS: usize = 4;
/// Edge travel per frame (m) under which a trail stretch counts as still.
const TRAIL_STILL_M: f64 = 0.002;
/// Edge speed (m/s) at which a swoosh is fully opaque; slower motion fades it.
const TRAIL_FULL_SPEED: f64 = 2.0;

pub const EFFECT_KIND: &str = "effect";
const EMPTY_KIND: &str = "empty";

/// One drawn particle (the `particle` callback's argument) or ribbon segment.
#[derive(Debug, Clone, PartialEq)]
pub enum Drawn {
	Particle { s: f64, k: f64, u: f64, bx: f64, by: f64, bz: f64, x: f64, y: f64, z: f64, size: f64, angle: f64, variant: f64, additive: bool, r: f64, g: f64, b: f64, alpha: f64, sx: f64, sy: f64, sz: f64 },
	/// `color` and `additive` are the emitter's (`em.rgb`, `em.effect.additive`), which the ribbon mesh writes.
	Segment { a0: [f64; 3], b0: [f64; 3], a1: [f64; 3], b1: [f64; 3], alpha0: f64, alpha1: f64, color: [f64; 3], additive: bool },
}

/// Per emitter (`evaluateEffects`'s answer, a Map by id).
#[derive(Debug, Clone, PartialEq)]
pub struct Stats {
	pub alive: f64,
	pub clamped: f64,
	pub emitter: [f64; 3],
	pub min: [f64; 3],
	pub max: [f64; 3],
}

// ---------- effect-record.js ----------

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct V3 {
	pub x: f64,
	pub y: f64,
	pub z: f64,
}
const fn vec(x: f64, y: f64, z: f64) -> V3 {
	V3 { x, y, z }
}
const ZERO: V3 = vec(0.0, 0.0, 0.0);

/// The stored effect (`object.effect`) as the simulation reads it. A field the record lacks reads as NaN, as
/// `undefined` does in the JS arithmetic.
#[derive(Debug, Clone, PartialEq)]
pub struct Effect {
	pub preset: String,
	pub rate: f64,
	pub life: f64,
	pub size: f64,
	pub grow: f64,
	pub speed: f64,
	pub spread: f64,
	pub gravity: f64,
	pub opacity: f64,
	pub width: f64,
	pub wind: V3,
	pub area: V3,
	pub color: String,
	pub additive: bool,
	pub seed: f64,
}

struct Preset {
	name: &'static str,
	rate: f64,
	life: f64,
	size: f64,
	grow: f64,
	speed: f64,
	spread: f64,
	gravity: f64,
	wind: V3,
	color: &'static str,
	opacity: f64,
	additive: bool,
	area: V3,
	width: f64,
}

/// EFFECT_PRESETS: each preset at its natural scale (data, rule 2).
#[rustfmt::skip]
const EFFECT_PRESETS: [Preset; 9] = [
	Preset { name: "smoke", rate: 60.0, life: 2.8, size: 0.012, grow: 6.0, speed: 0.05, spread: 0.1, gravity: -0.3, wind: vec(0.02, 0.0, 0.0), color: "#7d8a99", opacity: 0.42, additive: false, area: ZERO, width: 0.0 },
	Preset { name: "exhale", rate: 120.0, life: 2.4, size: 0.035, grow: 8.0, speed: 0.9, spread: 0.35, gravity: -0.35, wind: vec(0.02, 0.0, 0.0), color: "#a3abb4", opacity: 0.3, additive: false, area: vec(0.01, 0.0, 0.01), width: 0.0 },
	Preset { name: "steam", rate: 26.0, life: 2.0, size: 0.03, grow: 4.0, speed: 0.1, spread: 0.2, gravity: -0.45, wind: vec(0.02, 0.0, 0.0), color: "#bcc5ce", opacity: 0.2, additive: false, area: vec(0.07, 0.0, 0.07), width: 0.0 },
	Preset { name: "fire", rate: 140.0, life: 0.75, size: 0.12, grow: 0.3, speed: 0.4, spread: 0.15, gravity: -2.2, wind: ZERO, color: "#ff7a1f", opacity: 1.0, additive: true, area: vec(0.22, 0.0, 0.22), width: 0.0 },
	Preset { name: "sparks", rate: 40.0, life: 1.0, size: 0.012, grow: 0.6, speed: 2.6, spread: 0.55, gravity: 6.0, wind: ZERO, color: "#ff9d33", opacity: 1.0, additive: true, area: vec(0.05, 0.0, 0.05), width: 0.0 },
	Preset { name: "dust", rate: 30.0, life: 7.0, size: 0.014, grow: 1.2, speed: 0.0, spread: 1.0, gravity: 0.01, wind: vec(0.04, 0.0, 0.01), color: "#a89a82", opacity: 0.55, additive: false, area: vec(3.0, 2.2, 3.0), width: 0.0 },
	Preset { name: "rain", rate: 1600.0, life: 1.2, size: 0.01, grow: 1.0, speed: 0.0, spread: 0.0, gravity: 9.8, wind: ZERO, color: "#9aabbd", opacity: 0.4, additive: false, area: vec(8.0, 5.0, 8.0), width: 0.0 },
	Preset { name: "snow", rate: 220.0, life: 8.0, size: 0.025, grow: 1.0, speed: 0.0, spread: 0.0, gravity: 9.8, wind: vec(0.1, 0.0, 0.0), color: "#ffffff", opacity: 0.85, additive: false, area: vec(8.0, 4.0, 8.0), width: 0.0 },
	Preset { name: "trail", rate: 0.0, life: 0.3, size: 0.0, grow: 1.0, speed: 0.0, spread: 0.0, gravity: 0.0, wind: ZERO, color: "#a7b8ca", opacity: 0.75, additive: false, area: ZERO, width: 0.5 },
];

const SEED_MAX: f64 = 2147483647.0;

/// `Math.min(a, b)`: NaN when either is NaN, and -0 below +0.
pub(crate) fn js_min(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a == b {
		if a.is_sign_negative() { a } else { b }
	} else if a < b {
		a
	} else {
		b
	}
}

/// `Math.max(a, b)`: NaN when either is NaN, and +0 above -0.
pub(crate) fn js_max(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a == b {
		if a.is_sign_negative() { b } else { a }
	} else if a > b {
		a
	} else {
		b
	}
}

/// `Number(value)` for what a record holds (a number, a numeric string, a boolean, null), NaN otherwise.
fn number_of(v: Option<&Value>) -> f64 {
	match v {
		None => f64::NAN,
		Some(Value::Num(n)) => *n,
		Some(Value::Null) => 0.0,
		Some(Value::Bool(b)) => {
			if *b {
				1.0
			} else {
				0.0
			}
		}
		Some(Value::Str(s)) => string_to_number(s),
		Some(Value::Arr(a)) => array_to_number(a),
		Some(_) => f64::NAN,
	}
}

/// `Number(array)`: the number of its text (`String(array)`, the items joined by commas, null as nothing).
fn array_to_number(a: &[Value]) -> f64 {
	match a {
		[] => 0.0,
		[Value::Num(n)] => *n,
		[Value::Str(s)] => string_to_number(s),
		[Value::Null] => 0.0,
		[Value::Arr(inner)] => array_to_number(inner),
		_ => f64::NAN,
	}
}

/// JS StringToNumber: white space trimmed, empty is 0, `Infinity` with an optional sign, `0x` / `0o` / `0b`
/// integers, else a decimal literal (no `inf`, `nan` or digit separators), NaN otherwise.
fn string_to_number(s: &str) -> f64 {
	let t = s.trim();
	if t.is_empty() {
		return 0.0;
	}
	match t {
		"Infinity" | "+Infinity" => return f64::INFINITY,
		"-Infinity" => return f64::NEG_INFINITY,
		_ => {}
	}
	for (prefix, radix) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
		if let Some(digits) = t.strip_prefix(prefix) {
			if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
				return f64::NAN;
			}
			return digits.chars().fold(0.0, |n, c| n * radix as f64 + c.to_digit(radix).unwrap() as f64);
		}
	}
	if !t.chars().all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E')) || !t.chars().any(|c| c.is_ascii_digit()) {
		return f64::NAN;
	}
	t.parse::<f64>().unwrap_or(f64::NAN)
}

fn clamp_to(range: (f64, f64), value: Option<&Value>, fallback: f64) -> f64 {
	let n = number_of(value);
	if n.is_finite() {
		js_min(range.1, js_max(range.0, n))
	} else {
		fallback
	}
}

/// `normalizeObjectColor` (src/object-colors.js): `#rgb` / `#rrggbb` with or without `#`, folded to `#rrggbb`.
pub fn normalize_object_color(value: Option<&Value>) -> Option<String> {
	let text = value?.as_str()?.trim();
	let hex = text.strip_prefix('#').unwrap_or(text);
	if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
		return None;
	}
	match hex.len() {
		3 => Some(format!("#{}", hex.to_ascii_lowercase().chars().flat_map(|c| [c, c]).collect::<String>())),
		6 => Some(format!("#{}", hex.to_ascii_lowercase())),
		_ => None,
	}
}

/// `normalizeEffect`: `value`'s preset filled in, its explicit fields clamped over it.
pub fn normalize_effect(value: Option<&Value>) -> Effect {
	let given = value.filter(|v| matches!(v, Value::Obj(_)));
	let get = |k: &str| given.and_then(|g| g.get(k));
	let preset_name = get("preset").and_then(Value::as_str).filter(|p| EFFECT_PRESETS.iter().any(|x| x.name == *p)).unwrap_or("smoke");
	let base = EFFECT_PRESETS.iter().find(|x| x.name == preset_name).unwrap();
	let lim = |k: &str, r: (f64, f64), b: f64| clamp_to(r, get(k), b);
	let vec_of = |k: &str, r: (f64, f64), b: V3| {
		let v = get(k).filter(|v| matches!(v, Value::Obj(_) | Value::Arr(_)));
		let axis = |a: &str| v.and_then(|v| v.get(a));
		V3 { x: clamp_to(r, axis("x"), b.x), y: clamp_to(r, axis("y"), b.y), z: clamp_to(r, axis("z"), b.z) }
	};
	let seed = number_of(get("seed"));
	Effect {
		preset: preset_name.into(),
		rate: lim("rate", (0.0, 2000.0), base.rate),
		life: lim("life", (0.05, 12.0), base.life),
		size: lim("size", (0.001, 5.0), base.size),
		grow: lim("grow", (0.05, 20.0), base.grow),
		speed: lim("speed", (0.0, 60.0), base.speed),
		spread: lim("spread", (0.0, 1.0), base.spread),
		gravity: lim("gravity", (-30.0, 30.0), base.gravity),
		opacity: lim("opacity", (0.0, 1.0), base.opacity),
		width: lim("width", (0.0, 10.0), base.width),
		wind: vec_of("wind", (-20.0, 20.0), base.wind),
		area: vec_of("area", (0.0, 100.0), base.area),
		color: normalize_object_color(get("color")).unwrap_or_else(|| base.color.into()),
		additive: get("additive").and_then(Value::as_bool).unwrap_or(base.additive),
		seed: if seed.is_finite() { js_min(SEED_MAX, js_max(0.0, math::round(seed))) } else { 1.0 },
	}
}

/// The record's `effect` as stored (a preset given: read as it is, no clamp), else normalized (simulate.js emitterOf).
pub fn effect_of(record: &Value) -> Effect {
	let raw = record.get("effect");
	let has_preset = raw.and_then(|e| e.get("preset")).is_some_and(truthy);
	if !has_preset {
		return normalize_effect(raw);
	}
	let e = raw.unwrap();
	let n = |k: &str| e.get(k).map(|v| number_of(Some(v))).unwrap_or(f64::NAN);
	let v3 = |k: &str| {
		let v = e.get(k);
		let a = |x: &str| v.and_then(|v| v.get(x)).map(|v| number_of(Some(v))).unwrap_or(f64::NAN);
		V3 { x: a("x"), y: a("y"), z: a("z") }
	};
	Effect {
		preset: match e.get("preset") {
			Some(Value::Str(s)) => s.clone(),
			Some(v) => v.to_json(),
			None => String::new(),
		},
		rate: n("rate"),
		life: n("life"),
		size: n("size"),
		grow: n("grow"),
		speed: n("speed"),
		spread: n("spread"),
		gravity: n("gravity"),
		opacity: n("opacity"),
		width: n("width"),
		wind: v3("wind"),
		area: v3("area"),
		color: e.get("color").and_then(Value::as_str).unwrap_or("").into(),
		additive: e.get("additive").is_some_and(truthy),
		seed: n("seed"),
	}
}

fn truthy(v: &Value) -> bool {
	match v {
		Value::Null => false,
		Value::Bool(b) => *b,
		Value::Num(n) => *n != 0.0 && !n.is_nan(),
		Value::Str(s) => !s.is_empty(),
		_ => true,
	}
}

// ---------- the simulation's look per preset (simulate.js LOOK, LOOKS) ----------

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tint {
	None,
	Fire,
	Spark,
}

#[derive(Debug, Clone, Copy)]
struct Look {
	drag: f64,
	sway: f64,
	curl: f64,
	curl_rate: f64,
	jitter: f64,
	fade_in: f64,
	fade_out: f64,
	life_var: f64,
	size_var: f64,
	grow_pow: f64,
	spin: f64,
	streak: f64,
	flicker: f64,
	twinkle: f64,
	lift: f64,
	droop: f64,
	tint: Tint,
	clean: bool,
	volume: bool,
	top: bool,
}

const LOOK: Look = Look { drag: 1.5, sway: 0.0, curl: 0.0, curl_rate: 2.0, jitter: 0.0, fade_in: 0.05, fade_out: 1.0, life_var: 0.2, size_var: 0.3, grow_pow: 1.0, spin: 0.0, streak: 0.0, flicker: 0.0, twinkle: 0.0, lift: 0.0, droop: 0.0, tint: Tint::None, clean: false, volume: false, top: false };

/// LOOKS: the shape of each preset that is not authored (data, rule 2).
#[rustfmt::skip]
fn look_of(preset: &str) -> Look {
	match preset {
		"smoke" => Look { drag: 1.7, sway: 0.012, curl: 0.01, curl_rate: 2.2, jitter: 0.005, fade_in: 0.04, fade_out: 1.0, life_var: 0.25, size_var: 0.25, grow_pow: 0.8, spin: 0.6, ..LOOK },
		"exhale" => Look { drag: 3.2, sway: 0.02, curl: 0.03, curl_rate: 1.6, jitter: 0.03, fade_in: 0.03, fade_out: 1.5, life_var: 0.3, size_var: 0.35, grow_pow: 0.6, spin: 0.8, droop: 0.25, ..LOOK },
		"steam" => Look { drag: 1.8, sway: 0.03, curl: 0.025, curl_rate: 2.5, jitter: 0.015, fade_in: 0.12, fade_out: 1.8, life_var: 0.3, size_var: 0.35, grow_pow: 0.8, spin: 0.5, ..LOOK },
		"fire" => Look { drag: 3.0, sway: 0.01, curl: 0.03, curl_rate: 5.0, jitter: 0.03, fade_in: 0.06, fade_out: 2.2, life_var: 0.35, spin: 1.5, streak: 0.15, flicker: 0.35, lift: 0.5, tint: Tint::Fire, clean: true, ..LOOK },
		"sparks" => Look { drag: 0.8, jitter: 0.05, fade_in: 0.0, fade_out: 0.7, life_var: 0.5, size_var: 0.4, streak: 0.035, flicker: 0.5, tint: Tint::Spark, clean: true, ..LOOK },
		"dust" => Look { drag: 0.8, curl: 0.04, curl_rate: 0.7, jitter: 0.04, fade_in: 0.2, fade_out: 0.25, life_var: 0.3, size_var: 0.4, twinkle: 0.4, clean: true, volume: true, ..LOOK },
		"rain" => Look { drag: 1.4, fade_in: 0.04, fade_out: 0.0, life_var: 0.0, size_var: 0.2, streak: 0.035, clean: true, volume: true, top: true, ..LOOK },
		"snow" => Look { drag: 12.0, curl: 0.08, curl_rate: 1.3, jitter: 0.05, fade_in: 0.04, fade_out: 0.1, life_var: 0.0, size_var: 0.35, spin: 1.0, clean: true, volume: true, top: true, ..LOOK },
		// "trail" and any other name: LOOK
		_ => LOOK,
	}
}

// ---------- seeded numbers ----------

fn mix32(h: u32) -> u32 {
	let h = (h ^ (h >> 16)).wrapping_mul(0x7feb352d);
	let h = (h ^ (h >> 15)).wrapping_mul(0x846ca68b);
	h ^ (h >> 16)
}

/// JS ToInt32 / ToUint32 of a number, as bits.
fn to_u32(x: f64) -> u32 {
	if !x.is_finite() {
		return 0;
	}
	let t = x.trunc();
	let m = t.rem_euclid(4294967296.0);
	m as u32
}

/// Uniform [0, 1) for (seed, birth frame, particle, channel); pure.
fn rnd(seed: u32, s: f64, k: f64, c: f64) -> f64 {
	let a = mix32(seed.wrapping_add(to_u32(s).wrapping_mul(0x27d4eb2f)));
	let b = mix32(a ^ to_u32(k + 7.0).wrapping_mul(0x165667b1));
	mix32(b.wrapping_add(to_u32(c))) as f64 / 4294967296.0
}

fn hash_text(text: &str) -> u32 {
	let mut h: u32 = 0x811c9dc5;
	for unit in text.encode_utf16() {
		h = (h ^ unit as u32).wrapping_mul(0x01000193);
	}
	h
}

fn smooth(x: f64) -> f64 {
	if x >= 1.0 {
		1.0
	} else if x <= 0.0 {
		0.0
	} else {
		x * x * (3.0 - 2.0 * x)
	}
}

/// `linearRgb` (src/stage-environment.js): "#rrggbb" to linear RGB 0..1 (NaN where a pair is no hex).
pub fn linear_rgb(hex: &str) -> [f64; 3] {
	let to_linear = |c: f64| if c <= 0.04045 { c / 12.92 } else { math::pow((c + 0.055) / 1.055, 2.4) };
	let pair = |i: usize| -> f64 {
		// parseInt(hex.slice(i, i + 2), 16): the leading hex digits, NaN when there is none
		let s: String = hex.chars().skip(i).take(2).collect();
		let digits: String = s.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
		if digits.is_empty() {
			f64::NAN
		} else {
			u32::from_str_radix(&digits, 16).map(|v| v as f64).unwrap_or(f64::NAN)
		}
	};
	[1, 3, 5].map(|i| to_linear(pair(i) / 255.0))
}

// ---------- the take and the scene (object-travel.js, emitter.js) ----------

/// One record's compiled take track (`take.objectTracks.get(id)`): per frame arrays, any of them absent.
#[derive(Debug, Clone, Default)]
pub struct ObjectTrack {
	pub frame_count: f64,
	pub pos: Option<Vec<f64>>,
	pub quat: Option<Vec<f64>>,
	pub vis: Option<Vec<f64>>,
	pub lvl: Option<Vec<f64>>,
	pub hold: Option<Vec<f64>>,
	pub world: Option<Vec<f64>>,
}

/// The take the effects play against: `{ frameCount, fps, objectTracks }`. `frame_count` and `fps` NaN stand for
/// a take that lacks them (`finite(x, default)` then gives 1 and 24); `tracks` None for a take whose objectTracks is
/// no Map (none is read, and trackShown walks no parent).
#[derive(Debug, Clone)]
pub struct Take {
	pub frame_count: f64,
	pub fps: f64,
	pub tracks: Option<Vec<(String, ObjectTrack)>>,
}

impl Default for Take {
	fn default() -> Take {
		Take { frame_count: f64::NAN, fps: f64::NAN, tracks: None }
	}
}

impl Take {
	/// `objectTracks.get(id)`: a Map made of entries keeps the last entry of an id.
	fn track(&self, id: &str) -> Option<&ObjectTrack> {
		self.tracks.as_ref()?.iter().rev().find(|(k, _)| k == id).map(|(_, t)| t)
	}
	fn route_take(&self) -> route::Take {
		let finite = |x: f64, d: f64| if x.is_finite() { x } else { d };
		route::Take { frame_count: finite(self.frame_count, 1.0), fps: finite(self.fps, 24.0) }
	}
}

/// What `evaluateEffects` reads of the scene: the AUTHORED records by id (`lookup`, first place of an id kept, its
/// last record), the take, the ids that emit nothing (`hidden`, effectSceneOf; None as a scene without the set) and
/// for an attached record its world matrix at a frame (`live`, EffectsLayer's liveWorld).
pub struct EffectScene<'a> {
	pub lookup: Vec<(String, &'a Value)>,
	pub take: Take,
	pub hidden: Option<Vec<String>>,
	pub live: Option<&'a dyn Fn(&str, f64) -> Option<route::M4>>,
}

impl<'a> EffectScene<'a> {
	/// A Map of the records by id (`new Map(objects.map(o => [o.id, o]))`, a string id or not).
	pub fn lookup_of(objects: &'a [Value]) -> Vec<(String, &'a Value)> {
		let mut out: Vec<(String, &'a Value)> = Vec::new();
		for o in objects {
			let key = id_of(o);
			if let Some(slot) = out.iter_mut().find(|(k, _)| *k == key) {
				slot.1 = o;
			} else {
				out.push((key, o));
			}
		}
		out
	}
	fn get(&self, id: &str) -> Option<&'a Value> {
		self.lookup.iter().find(|(k, _)| k == id).map(|(_, v)| *v)
	}
}

/// `effectSceneOf(objects)`: the effect records, the lookup and the authored-hidden ids.
pub fn effect_scene_of(objects: &[Value]) -> (Vec<&Value>, Vec<String>) {
	let records: Vec<&Value> = objects.iter().filter(|o| is_effect(o)).collect();
	let hidden = records.iter().filter(|r| is_effectively_hidden(r, objects)).map(|r| id_of(r)).collect();
	(records, hidden)
}

fn is_effect(v: &Value) -> bool {
	v.get("renderer").and_then(Value::as_str) == Some(EFFECT_KIND)
}

/// A record's id as a Map key: a string id as it is, any other value marked apart from every string.
fn id_of(v: &Value) -> String {
	match v.get("id") {
		Some(Value::Str(s)) => s.clone(),
		Some(v) => format!("\u{0}{}", v.to_json()),
		None => "\u{0}undefined".into(),
	}
}

fn str_field<'v>(v: &'v Value, key: &str) -> Option<&'v str> {
	v.get(key).and_then(Value::as_str)
}

/// `isEffectivelyHidden(entity, objects, [])` (src/object-hidden.js).
pub fn is_effectively_hidden(entity: &Value, objects: &[Value]) -> bool {
	if !matches!(entity, Value::Obj(_)) {
		return false;
	}
	let mut by_id: Vec<(&str, &Value)> = Vec::new();
	for o in objects {
		if let Some(id) = str_field(o, "id") {
			if let Some(slot) = by_id.iter_mut().find(|(k, _)| *k == id) {
				slot.1 = o;
			} else {
				by_id.push((id, o));
			}
		}
	}
	let find = |id: &str| by_id.iter().find(|(k, _)| *k == id).map(|(_, v)| *v);
	let mut seen: Vec<String> = Vec::new();
	let mut current = Some(entity);
	while let Some(cur) = current.filter(|c| matches!(c, Value::Obj(_))) {
		let mut cur = cur;
		if let Some(id) = str_field(cur, "id").filter(|id| !id.is_empty()) {
			if seen.iter().any(|s| s == id) {
				break;
			}
			seen.push(id.to_string());
			if let Some(stored) = find(id) {
				cur = stored;
			}
		}
		if cur.get("hidden").and_then(Value::as_bool) == Some(true) {
			return true;
		}
		// a carrying character hidden: no characters are passed here (state.js effectSceneOf passes [])
		let Some(parent) = str_field(cur, "parent").filter(|p| !p.is_empty()) else { break };
		current = find(parent);
	}
	false
}

/// `trackFrame`: `Math.max(0, Math.min(frameCount - 1, Math.round(frame) || 0))`; None where the JS index is NaN (a
/// track without a frame count), which reads every array as undefined.
fn track_frame(track: &ObjectTrack, frame: f64) -> Option<usize> {
	let r = math::round(frame);
	let r = if r.is_nan() { 0.0 } else { r };
	if track.frame_count.is_nan() {
		return None;
	}
	Some(js_max(0.0, js_min(track.frame_count - 1.0, r)) as usize)
}

/// `array[trackFrame(..) * width + i]` of a track array: None for undefined.
fn track_at(a: &[f64], at: Option<usize>, width: usize, i: usize) -> Option<f64> {
	a.get(at? * width + i).copied()
}

fn vis_at(id: &str, frame: f64, take: &Take) -> Option<bool> {
	let track = take.track(id)?;
	let vis = track.vis.as_ref()?;
	Some(track_at(vis, track_frame(track, frame), 1, 0) == Some(1.0))
}

/// `trackShown(id, frame, take, objects)` (object-travel.js).
fn track_shown(scene: &EffectScene, id: &str, frame: f64) -> bool {
	let take = &scene.take;
	let own = vis_at(id, frame, take);
	if own == Some(false) {
		return false;
	}
	let mut driven = own == Some(true);
	if take.tracks.as_ref().is_some_and(|t| !t.is_empty()) {
		let mut seen = vec![id.to_string()];
		let mut parent = scene.get(id).and_then(|r| str_field(r, "parent")).map(String::from);
		while let Some(p) = parent.filter(|p| !seen.contains(p)) {
			seen.push(p.clone());
			let shown = vis_at(&p, frame, take);
			let only = scene.get(&p).and_then(|r| r.get("showOnlyInTake")).and_then(Value::as_bool) == Some(true);
			if shown == Some(false) || (shown.is_none() && only) {
				return false;
			}
			driven = driven || shown == Some(true);
			parent = scene.get(&p).and_then(|r| str_field(r, "parent")).map(String::from);
		}
	}
	driven || scene.get(id).and_then(|r| r.get("showOnlyInTake")).and_then(Value::as_bool) != Some(true)
}

/// `trackLevel(id, frame, take)`: the take's lvl track (0 dark, 1 as authored, up to 4), else 1.
fn track_level(id: &str, frame: f64, take: &Take) -> f64 {
	let value = match take.track(id) {
		Some(track) if track.lvl.is_some() => track_at(track.lvl.as_ref().unwrap(), track_frame(track, frame), 1, 0).unwrap_or(f64::NAN),
		_ => 1.0,
	};
	if value.is_finite() {
		js_min(4.0, js_max(0.0, value))
	} else {
		1.0
	}
}

fn held(id: &str, frame: f64, take: &Take) -> bool {
	let Some(track) = take.track(id) else { return false };
	let at = track_frame(track, frame);
	track.hold.as_ref().and_then(|h| track_at(h, at, 1, 0)) == Some(1.0) || track.world.as_ref().and_then(|w| track_at(w, at, 1, 0)) == Some(1.0)
}

fn num_or(r: &Value, key: &str, d: f64) -> f64 {
	// `record.x ?? 0`: only null and undefined fall back
	match r.get(key) {
		None | Some(Value::Null) => d,
		v => number_of(v),
	}
}

fn scale_of(r: &Value) -> [f64; 3] {
	[num_or(r, "scaleX", 1.0), num_or(r, "scaleY", 1.0), num_or(r, "scaleZ", 1.0)]
}

fn authored_matrix(r: &Value) -> route::M4 {
	route::compose([num_or(r, "x", 0.0), num_or(r, "y", 0.0), num_or(r, "z", 0.0)], num_or(r, "rotX", 0.0), num_or(r, "rot", 0.0), num_or(r, "rotZ", 0.0), scale_of(r), false)
}

/// three's Matrix4.compose(position, quaternion, scale).
fn compose_quat(p: [f64; 3], q: [f64; 4], s: [f64; 3]) -> route::M4 {
	let [x, y, z, w] = q;
	let (x2, y2, z2) = (x + x, y + y, z + z);
	let (xx, xy, xz) = (x * x2, x * y2, x * z2);
	let (yy, yz, zz) = (y * y2, y * z2, z * z2);
	let (wx, wy, wz) = (w * x2, w * y2, w * z2);
	[
		(1.0 - (yy + zz)) * s[0],
		(xy + wz) * s[0],
		(xz - wy) * s[0],
		0.0,
		(xy - wz) * s[1],
		(1.0 - (xx + zz)) * s[1],
		(yz + wx) * s[1],
		0.0,
		(xz + wy) * s[2],
		(yz - wx) * s[2],
		(1.0 - (xx + yy)) * s[2],
		0.0,
		p[0],
		p[1],
		p[2],
		1.0,
	]
}

fn track_matrix(r: &Value, frame: f64, take: &Take) -> Option<route::M4> {
	let track = take.track(&id_of(r))?;
	let pos = track.pos.as_ref()?;
	let quat = track.quat.as_ref();
	let f = track_frame(track, frame);
	let at = |a: &Vec<f64>, w: usize, i: usize| track_at(a, f, w, i).unwrap_or(f64::NAN);
	let q = quat.map(|q| [at(q, 4, 0), at(q, 4, 1), at(q, 4, 2), at(q, 4, 3)]).unwrap_or([f64::NAN; 4]);
	Some(compose_quat([at(pos, 3, 0), at(pos, 3, 1), at(pos, 3, 2)], q, scale_of(r)))
}

/// `ownTravelMatrix`: the record's compiled track or route sample as a matrix, or none.
fn own_travel_matrix(r: &Value, frame: f64, take: &Take) -> Option<route::M4> {
	if let Some(m) = track_matrix(r, frame, take) {
		return Some(m);
	}
	let path = r.get("path").filter(|p| truthy(p))?;
	let at = route::transform_at(Some(path), frame, take.route_take())?;
	let rot_x = num_or(r, "rotX", 0.0) - at.pitch;
	let rot = at.rot.unwrap_or_else(|| num_or(r, "rot", 0.0));
	let rot_z = num_or(r, "rotZ", 0.0) + at.bank;
	Some(route::compose([at.x, at.y, at.z], rot_x, rot, rot_z, scale_of(r), true))
}

fn attached(r: &Value) -> bool {
	r.get("attach").is_some_and(truthy)
}

/// `sceneObjectTravelMatrixAt(lookup, id, frame, take)` for a record that is no Empty (an effect never is, so the
/// Empty's ride on a routed descendant (`ridden`) never applies here).
fn travel_matrix_at(scene: &EffectScene, id: &str, frame: f64) -> Option<route::M4> {
	let object = scene.get(id)?;
	if attached(object) {
		return None;
	}
	debug_assert!(str_field(object, "renderer") != Some(EMPTY_KIND) || object.get("path").is_some());
	// ancestorsOf: parent first, stops at a cycle, a missing record or a carried one
	let mut chain: Vec<&Value> = Vec::new();
	let mut seen = vec![id.to_string()];
	let mut parent = str_field(object, "parent").map(String::from);
	while let Some(p) = parent.filter(|p| !seen.contains(p)) {
		seen.push(p.clone());
		let Some(rec) = scene.get(&p) else { break };
		if attached(rec) {
			break;
		}
		chain.push(rec);
		parent = str_field(rec, "parent").map(String::from);
	}
	let take = &scene.take;
	let mut moved = false;
	let mut motion = route::IDENTITY;
	for ancestor in chain.iter().rev() {
		let Some(own) = own_travel_matrix(ancestor, frame, take) else { continue };
		if held(&id_of(ancestor), frame, take) {
			motion = route::IDENTITY;
		}
		motion = route::mul(&route::mul(&motion, &own), &invert(&authored_matrix(ancestor)));
		moved = true;
	}
	let own = own_travel_matrix(object, frame, take);
	if !moved && own.is_none() {
		return None;
	}
	if let Some(o) = own {
		if held(id, frame, take) {
			return Some(o);
		}
	}
	Some(route::mul(&motion, &own.unwrap_or_else(|| authored_matrix(object))))
}

/// three's Matrix4.invert (r187: the gl-matrix form; a zero determinant gives the zero matrix).
pub(crate) fn invert(m: &route::M4) -> route::M4 {
	let [n11, n21, n31, n41, n12, n22, n32, n42, n13, n23, n33, n43, n14, n24, n34, n44] = *m;
	let t1 = n11 * n22 - n21 * n12;
	let t2 = n11 * n32 - n31 * n12;
	let t3 = n11 * n42 - n41 * n12;
	let t4 = n21 * n32 - n31 * n22;
	let t5 = n21 * n42 - n41 * n22;
	let t6 = n31 * n42 - n41 * n32;
	let t7 = n13 * n24 - n23 * n14;
	let t8 = n13 * n34 - n33 * n14;
	let t9 = n13 * n44 - n43 * n14;
	let t10 = n23 * n34 - n33 * n24;
	let t11 = n23 * n44 - n43 * n24;
	let t12 = n33 * n44 - n43 * n34;
	let det = t1 * t12 - t2 * t11 + t3 * t10 + t4 * t9 - t5 * t8 + t6 * t7;
	if det == 0.0 {
		return [0.0; 16];
	}
	let d = 1.0 / det;
	[
		(n22 * t12 - n32 * t11 + n42 * t10) * d,
		(n31 * t11 - n21 * t12 - n41 * t10) * d,
		(n24 * t6 - n34 * t5 + n44 * t4) * d,
		(n33 * t5 - n23 * t6 - n43 * t4) * d,
		(n32 * t9 - n12 * t12 - n42 * t8) * d,
		(n11 * t12 - n31 * t9 + n41 * t8) * d,
		(n34 * t3 - n14 * t6 - n44 * t2) * d,
		(n13 * t6 - n33 * t3 + n43 * t2) * d,
		(n12 * t11 - n22 * t9 + n42 * t7) * d,
		(n21 * t9 - n11 * t11 - n41 * t7) * d,
		(n14 * t5 - n24 * t3 + n44 * t1) * d,
		(n23 * t3 - n13 * t5 - n43 * t1) * d,
		(n22 * t8 - n12 * t10 - n32 * t7) * d,
		(n11 * t10 - n21 * t8 + n31 * t7) * d,
		(n24 * t2 - n14 * t4 - n34 * t1) * d,
		(n13 * t4 - n23 * t2 + n33 * t1) * d,
	]
}

/// three's Quaternion.setFromRotationMatrix (the upper 3 x 3 unscaled).
fn quat_from_rotation(m: &[[f64; 3]; 3]) -> [f64; 4] {
	let (m11, m12, m13) = (m[0][0], m[0][1], m[0][2]);
	let (m21, m22, m23) = (m[1][0], m[1][1], m[1][2]);
	let (m31, m32, m33) = (m[2][0], m[2][1], m[2][2]);
	let trace = m11 + m22 + m33;
	if trace > 0.0 {
		let s = 0.5 / (trace + 1.0).sqrt();
		[(m32 - m23) * s, (m13 - m31) * s, (m21 - m12) * s, 0.25 / s]
	} else if m11 > m22 && m11 > m33 {
		let s = 2.0 * (1.0 + m11 - m22 - m33).sqrt();
		[0.25 * s, (m12 + m21) / s, (m13 + m31) / s, (m32 - m23) / s]
	} else if m22 > m33 {
		let s = 2.0 * (1.0 + m22 - m11 - m33).sqrt();
		[(m12 + m21) / s, 0.25 * s, (m23 + m32) / s, (m13 - m31) / s]
	} else {
		let s = 2.0 * (1.0 + m33 - m11 - m22).sqrt();
		[(m13 + m31) / s, (m23 + m32) / s, 0.25 * s, (m21 - m12) / s]
	}
}

/// three's Matrix4.decompose (r187): position and quaternion (scale taken out, a negative affine determinant flips
/// x; a zero one gives the identity turn).
fn decompose(m: &route::M4) -> ([f64; 3], [f64; 4]) {
	let p = [m[12], m[13], m[14]];
	let det = m[0] * (m[5] * m[10] - m[9] * m[6]) - m[4] * (m[1] * m[10] - m[9] * m[2]) + m[8] * (m[1] * m[6] - m[5] * m[2]);
	if det == 0.0 {
		return (p, [0.0, 0.0, 0.0, 1.0]);
	}
	let len = |a: f64, b: f64, c: f64| (a * a + b * b + c * c).sqrt();
	let mut sx = len(m[0], m[1], m[2]);
	let sy = len(m[4], m[5], m[6]);
	let sz = len(m[8], m[9], m[10]);
	if det < 0.0 {
		sx = -sx;
	}
	let (ix, iy, iz) = (1.0 / sx, 1.0 / sy, 1.0 / sz);
	let r = [[m[0] * ix, m[4] * iy, m[8] * iz], [m[1] * ix, m[5] * iy, m[9] * iz], [m[2] * ix, m[6] * iy, m[10] * iz]];
	(p, quat_from_rotation(&r))
}

/// three's Quaternion.setFromEuler for order "XYZ", radians.
fn quat_from_euler_xyz(x: f64, y: f64, z: f64) -> [f64; 4] {
	let (c1, c2, c3) = (math::cos(x / 2.0), math::cos(y / 2.0), math::cos(z / 2.0));
	let (s1, s2, s3) = (math::sin(x / 2.0), math::sin(y / 2.0), math::sin(z / 2.0));
	[s1 * c2 * c3 + c1 * s2 * s3, c1 * s2 * c3 - s1 * c2 * s3, c1 * c2 * s3 + s1 * s2 * c3, c1 * c2 * c3 - s1 * s2 * s3]
}

/// An emitter's world place and turn at a frame, scale left out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
	pub p: [f64; 3],
	pub q: [f64; 4],
}

/// `emitterPoseAt(lookup, record, frame, take, live)`.
fn emitter_pose_at(scene: &EffectScene, record: &Value, frame: f64) -> Pose {
	let id = id_of(record);
	let world = if attached(record) { scene.live.and_then(|live| live(&id, frame)) } else { travel_matrix_at(scene, &id, frame) };
	if let Some(w) = world {
		let (p, q) = decompose(&w);
		return Pose { p, q };
	}
	let deg = math::PI / 180.0;
	Pose { p: [num_or(record, "x", 0.0), num_or(record, "y", 0.0), num_or(record, "z", 0.0)], q: quat_from_euler_xyz(num_or(record, "rotX", 0.0) * deg, num_or(record, "rot", 0.0) * deg, num_or(record, "rotZ", 0.0) * deg) }
}

/// `rotate(q, x, y, z)`: a vector turned by a unit quaternion.
pub fn rotate(q: [f64; 4], x: f64, y: f64, z: f64) -> [f64; 3] {
	let [qx, qy, qz, qw] = q;
	let ix = qw * x + qy * z - qz * y;
	let iy = qw * y + qz * x - qx * z;
	let iz = qw * z + qx * y - qy * x;
	let iw = -qx * x - qy * y - qz * z;
	[ix * qw + iw * -qx + iy * -qz - iz * -qy, iy * qw + iw * -qy + iz * -qx - ix * -qz, iz * qw + iw * -qz + ix * -qy - iy * -qx]
}

// ---------- simulate.js ----------

struct Emitter<'s, 'a> {
	id: String,
	record: &'a Value,
	scene: &'s EffectScene<'a>,
	effect: Effect,
	seed: u32,
	look: Look,
	trail: bool,
	rgb: [f64; 3],
	fall_life: f64,
	phase: [f64; 4],
	poses: std::cell::RefCell<Vec<(f64, Pose)>>,
	hidden: bool,
}

impl<'s, 'a> Emitter<'s, 'a> {
	fn of(record: &'a Value, scene: &'s EffectScene<'a>) -> Emitter<'s, 'a> {
		let effect = effect_of(record);
		let id = id_of(record);
		// effect.seed ^ hashText(record.id): ToInt32 of each
		// hashText of a non-string id walks no characters (its length is undefined)
		let seed = mix32(to_u32(effect.seed) ^ hash_text(record.get("id").and_then(Value::as_str).unwrap_or("")));
		let hidden = scene.hidden.as_ref().is_some_and(|h| h.contains(&id));
		let look = look_of(&effect.preset);
		let fall = effect.gravity / look.drag - effect.wind.y;
		let fall_life = if look.top && fall > 0.0 { effect.area.y / fall } else { f64::INFINITY };
		let phase = [0.0, 1.0, 2.0, 3.0].map(|c| 2.0 * math::PI * rnd(seed, 0.0, -1.0, 90.0 + c));
		Emitter { trail: effect.preset == "trail", rgb: linear_rgb(&effect.color), id, record, scene, seed, look, fall_life, phase, poses: Default::default(), hidden, effect }
	}
	fn pose(&self, s: f64) -> Pose {
		let at = js_max(0.0, s);
		if let Some((_, p)) = self.poses.borrow().iter().find(|(k, _)| *k == at) {
			return *p;
		}
		let p = emitter_pose_at(self.scene, self.record, at);
		self.poses.borrow_mut().push((at, p));
		p
	}
	/// Emission strength at frame s: 0 hidden, else the take level (1 without a track).
	fn level(&self, s: f64) -> f64 {
		let at = js_max(0.0, s);
		if self.hidden || !track_shown(self.scene, &self.id, at) {
			0.0
		} else {
			track_level(&self.id, at, &self.scene.take)
		}
	}
}

fn split_at(em: &Emitter, s: f64, per_frame: f64) -> f64 {
	if em.look.volume || !(em.effect.size > 0.0) {
		return 1.0;
	}
	let (a, b) = (em.pose(s).p, em.pose(s - 1.0).p);
	let need = math::hypot3(a[0] - b[0], a[1] - b[1], a[2] - b[2]) / (0.5 * em.effect.size);
	js_min(8.0, js_max(1.0, need / per_frame))
}

/// Every particle alive at `frame`, oldest birth first: visit(s, k, u, age, life, split).
fn for_each_live(em: &Emitter, frame: f64, fps: f64, mut visit: impl FnMut(f64, f64, f64, f64, f64, f64)) {
	let (effect, look, seed) = (&em.effect, &em.look, em.seed);
	let last = math::floor(frame);
	let mut s = math::floor(frame - effect.life * (1.0 + look.life_var) * fps) - 1.0;
	while s <= last {
		let per_frame = (effect.rate * em.level(s)) / fps;
		if per_frame > 0.0 {
			let split = split_at(em, s, per_frame);
			let count = math::floor(per_frame * split + rnd(seed, s, -1.0, 0.0));
			let mut k = 0.0;
			while k < count {
				let life = js_min(em.fall_life, effect.life * (1.0 + look.life_var * (2.0 * rnd(seed, s, k, 1.0) - 1.0)));
				let u = rnd(seed, s, k, 2.0);
				let age = (frame - s + u) / fps;
				if age >= 0.0 && age <= life {
					visit(s, k, u, age, life, split);
				}
				k += 1.0;
			}
		}
		s += 1.0;
	}
}

/// Particle (s, k) at `frame`; None when it is gone (under a volume's floor).
#[allow(clippy::too_many_arguments)]
fn particle_at(em: &Emitter, s: f64, k: f64, u: f64, age: f64, life: f64, split: f64, frame: f64, fps: f64) -> Option<Drawn> {
	let (effect, look, seed) = (&em.effect, &em.look, em.seed);
	let r = |c: f64| rnd(seed, s, k, c);
	let pose = em.pose(s);
	let a = age / life;
	let (mut ox, mut oy, mut oz) = ((r(3.0) - 0.5) * effect.area.x, (if look.top { effect.area.y } else { r(4.0) * effect.area.y }) + look.lift * effect.size, (r(5.0) - 0.5) * effect.area.z);
	if !look.volume {
		[ox, oy, oz] = rotate(pose.q, ox, oy, oz);
	}
	let before = em.pose(s - 1.0).p;
	let bx = pose.p[0] + (before[0] - pose.p[0]) * u + ox;
	let by = pose.p[1] + (before[1] - pose.p[1]) * u + oy;
	let bz = pose.p[2] + (before[2] - pose.p[2]) * u + oz;
	let cos_t = 1.0 - r(6.0) * (1.0 - math::cos((effect.spread * math::PI) / 2.0));
	let sin_t = js_max(0.0, 1.0 - cos_t * cos_t).sqrt();
	let phi = 2.0 * math::PI * r(7.0);
	let (mut dx, mut dy, mut dz) = (sin_t * math::cos(phi), cos_t, sin_t * math::sin(phi));
	if !look.volume {
		[dx, dy, dz] = rotate(pose.q, dx, dy, dz);
	}
	let speed = effect.speed * (0.75 + 0.5 * r(8.0));
	let drag = look.drag;
	let (tx, ty, tz) = (effect.wind.x, effect.wind.y - effect.gravity / drag, effect.wind.z);
	let v0x = dx * speed + if look.volume { tx } else { 0.0 };
	let v0y = (dy - look.droop) * speed + if look.volume { ty } else { 0.0 };
	let v0z = dz * speed + if look.volume { tz } else { 0.0 };
	let e = (-drag * age).exp();
	let f1 = (1.0 - e) / drag;
	let mut x = bx + tx * age + (v0x - tx) * f1;
	let mut y = by + ty * age + (v0y - ty) * f1;
	let mut z = bz + tz * age + (v0z - tz) * f1;
	let tau = (s + u) / fps;
	let time = frame / fps;
	let rise = age * age.sqrt();
	x += look.sway * (rise * math::sin(1.7 * tau + em.phase[0]) + 0.6 * age * math::sin(0.45 * time + em.phase[2]));
	z += look.sway * (rise * math::sin(1.3 * tau + em.phase[1]) + 0.6 * age * math::cos(0.37 * time + em.phase[3]));
	let curl = look.curl_rate * age + 2.0 * math::PI * r(9.0);
	x += look.curl * age * math::cos(curl) + look.jitter * age * (2.0 * r(10.0) - 1.0);
	y += look.jitter * 0.5 * age * (2.0 * r(11.0) - 1.0);
	z += look.curl * age * math::sin(curl) + look.jitter * age * (2.0 * r(12.0) - 1.0);
	if y < 0.0 || (look.volume && y < pose.p[1]) {
		return None;
	}
	let mut size = effect.size * (1.0 + look.size_var * (2.0 * r(13.0) - 1.0)) * (1.0 + (effect.grow - 1.0) * math::pow(a, look.grow_pow));
	let mut alpha = (effect.opacity / split) * (if look.fade_in > 0.0 { smooth(a / look.fade_in) } else { 1.0 }) * math::pow(js_max(0.0, 1.0 - a), look.fade_out);
	if look.twinkle != 0.0 {
		alpha *= 1.0 - look.twinkle * (0.5 + 0.5 * math::sin(3.0 * age + 2.0 * math::PI * r(17.0)));
	}
	let (mut bright, mut g, mut b, mut hot) = (1.0, 1.0, 1.0, 0.0);
	if look.tint == Tint::Fire {
		(bright, g, b, hot) = (1.2 * (1.0 - 0.35 * a), 1.0 - 0.3 * a, 1.0 - 0.85 * a, math::pow(1.0 - a, 3.0));
	}
	if look.tint == Tint::Spark {
		(bright, g, b, hot) = (1.6 * (1.0 - 0.4 * a), 1.0 - 0.3 * a, 1.0 - 0.6 * a, 0.5 * math::pow(1.0 - a, 2.0));
	}
	if look.flicker != 0.0 {
		let flick = rnd(seed, s, k, 1000.0 + math::floor(frame));
		bright *= 1.0 + look.flicker * (2.0 * flick - 1.0);
		size *= 1.0 + 0.3 * look.flicker * (flick - 0.5);
	}
	let (vx, vy, vz) = (tx + (v0x - tx) * e, ty + (v0y - ty) * e, tz + (v0z - tz) * e);
	Some(Drawn::Particle {
		s,
		k,
		u,
		bx,
		by,
		bz,
		x,
		y,
		z,
		size,
		alpha,
		angle: 2.0 * math::PI * r(14.0) + look.spin * (2.0 * r(15.0) - 1.0) * age,
		variant: if look.clean { 0.0 } else { 1.0 + math::floor(r(16.0) * 3.0) },
		r: em.rgb[0] * bright,
		g: (em.rgb[1] * g + 0.45 * hot) * bright,
		b: (em.rgb[2] * b + 0.12 * hot) * bright,
		additive: effect.additive,
		sx: vx * look.streak,
		sy: vy * look.streak,
		sz: vz * look.streak,
	})
}

fn catmull(p0: [f64; 3], p1: [f64; 3], p2: [f64; 3], p3: [f64; 3], t: f64) -> [f64; 3] {
	let mut out = [0.0; 3];
	for i in 0..3 {
		out[i] = 0.5 * (2.0 * p1[i] + (p2[i] - p0[i]) * t + (2.0 * p0[i] - 5.0 * p1[i] + 4.0 * p2[i] - p3[i]) * t * t + (3.0 * p1[i] - p0[i] - 3.0 * p2[i] + p3[i]) * t * t * t);
	}
	out
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
	math::hypot3(a[0] - b[0], a[1] - b[1], a[2] - b[2])
}

/// The trail ribbon at `frame` as quads, older end first; answers how many the cap dropped.
fn for_each_segment(em: &Emitter, frame: f64, fps: f64, cap: usize, mut visit: impl FnMut(Drawn)) -> f64 {
	let effect = &em.effect;
	let half = effect.width / 2.0;
	let span = effect.life * fps;
	let last = math::floor(frame);
	let first = math::floor(frame - span);
	let mut edges: Vec<(f64, [f64; 3], [f64; 3])> = Vec::new();
	let mut edge = |s: f64| -> ([f64; 3], [f64; 3]) {
		let at = js_min(last, s);
		if let Some(e) = edges.iter().find(|e| e.0 == at) {
			return (e.1, e.2);
		}
		let Pose { p, q } = em.pose(at);
		let off = rotate(q, 0.0, half, 0.0);
		let e = ([p[0] - off[0], p[1] - off[1], p[2] - off[2]], [p[0] + off[0], p[1] + off[1], p[2] + off[2]]);
		edges.push((at, e.0, e.1));
		e
	};
	let alpha_at = |s: f64, t: f64, level: f64| effect.opacity * level * math::pow(js_max(0.0, 1.0 - (frame - s - t) / span), 1.5);
	let (mut drawn, mut clamped) = (0usize, 0.0);
	let mut s = first;
	while s < last {
		let level = js_min(em.level(s), em.level(s + 1.0));
		let (e0, e1) = (edge(s), edge(s + 1.0));
		let mv = js_max(dist(e0.0, e1.0), dist(e0.1, e1.1));
		if !(level > 0.0) || mv < TRAIL_STILL_M {
			s += 1.0;
			continue;
		}
		let fast = js_min(1.0, (mv * fps) / TRAIL_FULL_SPEED);
		let (before, after) = (edge(s - 1.0), edge(s + 2.0));
		for j in 0..TRAIL_SUBSTEPS {
			let t0 = j as f64 / TRAIL_SUBSTEPS as f64;
			let t1 = (j + 1) as f64 / TRAIL_SUBSTEPS as f64;
			let alpha0 = alpha_at(s, t0, level) * fast;
			let alpha1 = alpha_at(s, t1, level) * fast;
			if alpha0 <= 0.0 && alpha1 <= 0.0 {
				continue;
			}
			if drawn >= cap {
				clamped += 1.0;
				continue;
			}
			drawn += 1;
			visit(Drawn::Segment {
				a0: catmull(before.0, e0.0, e1.0, after.0, t0),
				b0: catmull(before.1, e0.1, e1.1, after.1, t0),
				a1: catmull(before.0, e0.0, e1.0, after.0, t1),
				b1: catmull(before.1, e0.1, e1.1, after.1, t1),
				alpha0,
				alpha1,
				color: em.rgb,
				additive: effect.additive,
			});
		}
		s += 1.0;
	}
	clamped
}

/// `evaluateEffects(records, scene, frame, { only, particle, segment })`: per emitter its stats (a Map by id, in
/// first-seen order) and everything drawn, in the JS order.
pub fn evaluate_effects(records: &[&Value], scene: &EffectScene, frame: f64, only: Option<&str>) -> (Vec<(String, Stats)>, Vec<Drawn>) {
	let fps = if scene.take.fps > 0.0 { scene.take.fps } else { 24.0 };
	let emitters: Vec<Emitter> = records.iter().filter(|r| is_effect(r)).map(|r| Emitter::of(r, scene)).collect();
	let counts: Vec<usize> = emitters
		.iter()
		.map(|em| {
			let mut count = 0;
			if !em.trail {
				for_each_live(em, frame, fps, |_, _, _, _, _, _| count += 1);
			}
			count
		})
		.collect();
	let total: usize = counts.iter().sum();
	let trail_cap = EFFECT_SEGMENT_CAP / 1.max(emitters.iter().filter(|e| e.trail).count());
	let mut stats: Vec<(String, Stats)> = Vec::new();
	let mut drawn = Vec::new();
	for (index, em) in emitters.iter().enumerate() {
		let mut st = Stats { alive: 0.0, clamped: 0.0, emitter: em.pose(math::floor(frame)).p, min: [f64::INFINITY; 3], max: [f64::NEG_INFINITY; 3] };
		let slot = match stats.iter().position(|(k, _)| *k == em.id) {
			Some(i) => i,
			None => {
				stats.push((em.id.clone(), st.clone()));
				stats.len() - 1
			}
		};
		if only.is_some_and(|o| o != em.id) {
			stats[slot].1 = st;
			continue;
		}
		let grow = |st: &mut Stats, x: f64, y: f64, z: f64, pad: f64| {
			st.min[0] = js_min(st.min[0], x - pad);
			st.min[1] = js_min(st.min[1], y - pad);
			st.min[2] = js_min(st.min[2], z - pad);
			st.max[0] = js_max(st.max[0], x + pad);
			st.max[1] = js_max(st.max[1], y + pad);
			st.max[2] = js_max(st.max[2], z + pad);
		};
		if em.trail {
			st.clamped = for_each_segment(em, frame, fps, trail_cap, |sg| {
				st.alive += 1.0;
				if let Drawn::Segment { a0, b0, a1, b1, .. } = &sg {
					for p in [a0, b0, a1, b1] {
						grow(&mut st, p[0], p[1], p[2], 0.0);
					}
				}
				drawn.push(sg);
			});
			stats[slot].1 = st;
			continue;
		}
		let n = counts[index];
		let keep = if total > EFFECT_PARTICLE_CAP { (n * EFFECT_PARTICLE_CAP) / total } else { n };
		st.clamped = (n - keep) as f64;
		let mut order = 0usize;
		for_each_live(em, frame, fps, |s, k, u, age, life, split| {
			let i = order;
			order += 1;
			if keep < n && ((i + 1) * keep) / n == (i * keep) / n {
				return;
			}
			let Some(p) = particle_at(em, s, k, u, age, life, split, frame, fps) else { return };
			let Drawn::Particle { x, y, z, size, alpha, .. } = p else { return };
			if alpha < 5e-4 {
				return;
			}
			st.alive += 1.0;
			grow(&mut st, x, y, z, size / 2.0);
			drawn.push(p);
		});
		stats[slot].1 = st;
	}
	(stats, drawn)
}

/// `evaluateEffects(records, scene, frame)` over a scene made of the records alone, a take of `fps` and no hidden
/// set: what is drawn, in the JS order.
pub fn evaluate(records: &[Value], frame: f64, fps: f64) -> Vec<Drawn> {
	let scene = EffectScene { lookup: EffectScene::lookup_of(records), take: Take { fps, ..Take::default() }, hidden: None, live: None };
	let refs: Vec<&Value> = records.iter().collect();
	evaluate_effects(&refs, &scene, frame, None).1
}

/// `effectStateIn(scene, objectId, frame)`: what the agent measures of one emitter (state.js), or None for no effect.
pub fn effect_state_in(records: &[&Value], scene: &EffectScene, object_id: &str, frame: f64) -> Option<Value> {
	if !records.iter().any(|r| r.get("id").and_then(Value::as_str) == Some(object_id)) {
		return None;
	}
	let f = number_of(Some(&Value::Num(frame)));
	let at = js_max(0.0, math::round(if f.is_nan() { 0.0 } else { f }));
	let (stats, _) = evaluate_effects(records, scene, at, Some(object_id));
	let st = stats.into_iter().find(|(k, _)| k == object_id)?.1;
	let mm = |v: f64| {
		let r = math::round(v * 1000.0) / 1000.0;
		Value::Num(if r == 0.0 { 0.0 } else { r })
	};
	let arr = |a: [f64; 3]| Value::Arr(a.iter().map(|v| mm(*v)).collect());
	let mut fields = vec![("frame", Value::Num(at)), ("alive", Value::Num(st.alive)), ("emitter", arr(st.emitter))];
	fields.push(("bounds", if st.alive != 0.0 { Value::obj(vec![("min", arr(st.min)), ("max", arr(st.max))]) } else { Value::Null }));
	if st.clamped != 0.0 {
		fields.push(("clamped", Value::Num(st.clamped)));
	}
	Some(Value::obj(fields))
}

// ---------- the check ----------

/// The active scene's objects and frame count of a corpus document.
pub(crate) fn scene_objects(doc: &Value) -> (Vec<Value>, f64) {
	let scene = crate::trace::active_scene(doc);
	let objects = scene.and_then(|s| s.get("objects")).and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
	let fc = scene.and_then(|s| s.path(&["shotDocument", "frameCount"])).and_then(Value::as_f64).unwrap_or(360.0);
	(objects, fc)
}

/// A JS number as module-cases.mjs wrote it: a number, or `{ number: "Infinity" }` and the like.
pub(crate) fn js_num(v: &Value) -> Option<f64> {
	match v {
		Value::Num(n) => Some(*n),
		Value::Obj(_) => match v.get("number").and_then(Value::as_str)? {
			"Infinity" => Some(f64::INFINITY),
			"-Infinity" => Some(f64::NEG_INFINITY),
			"NaN" => Some(f64::NAN),
			_ => None,
		},
		_ => None,
	}
}

fn cmp_nums(what: &str, ours: &[f64], theirs: Option<&Value>) -> Option<String> {
	let t: Vec<f64> = theirs.and_then(Value::as_arr).map(|a| a.iter().filter_map(js_num).collect()).unwrap_or_default();
	crate::measure::first_num_diff(ours, &t).map(|d| format!("{what} {d}"))
}

fn cmp_num(what: &str, ours: f64, theirs: Option<&Value>) -> Option<String> {
	match theirs.and_then(js_num) {
		Some(t) if crate::measure::same_num(ours, t) => None,
		t => Some(format!("{what} {ours} vs {t:?}")),
	}
}

fn check_evaluate(objects: &[Value], frame: f64, out: &Value) -> Option<String> {
	let scene = EffectScene { lookup: EffectScene::lookup_of(objects), take: Take { fps: 24.0, frame_count: f64::NAN, tracks: None }, hidden: None, live: None };
	let records: Vec<&Value> = objects.iter().collect();
	let (stats, drawn) = evaluate_effects(&records, &scene, frame, None);
	let map = out.path(&["stats", "map"]).and_then(Value::as_arr).unwrap_or(&[]);
	if map.len() != stats.len() {
		return Some(format!("stats: {} emitters vs {}", stats.len(), map.len()));
	}
	for ((id, st), entry) in stats.iter().zip(map) {
		let e = entry.as_arr().unwrap_or(&[]);
		if e.first().and_then(Value::as_str) != Some(id.as_str()) {
			return Some(format!("stats id {id}"));
		}
		let v = e.get(1)?;
		let diff = cmp_num("alive", st.alive, v.get("alive"))
			.or_else(|| cmp_num("clamped", st.clamped, v.get("clamped")))
			.or_else(|| cmp_nums("emitter", &st.emitter, v.get("emitter")))
			.or_else(|| cmp_nums("min", &st.min, v.get("min")))
			.or_else(|| cmp_nums("max", &st.max, v.get("max")));
		if let Some(d) = diff {
			return Some(format!("{id}: {d}"));
		}
	}
	let particles = out.get("particles").and_then(Value::as_arr).unwrap_or(&[]);
	let segments = out.get("segments").and_then(Value::as_arr).unwrap_or(&[]);
	let ours_p: Vec<&Drawn> = drawn.iter().filter(|d| matches!(d, Drawn::Particle { .. })).collect();
	let ours_s: Vec<&Drawn> = drawn.iter().filter(|d| matches!(d, Drawn::Segment { .. })).collect();
	if ours_p.len() != particles.len() || ours_s.len() != segments.len() {
		return Some(format!("drawn: {} particles, {} segments vs {}, {}", ours_p.len(), ours_s.len(), particles.len(), segments.len()));
	}
	for (i, (d, t)) in ours_p.iter().zip(particles).enumerate() {
		let Drawn::Particle { s, k, u, bx, by, bz, x, y, z, size, angle, variant, additive, r, g, b, alpha, sx, sy, sz } = d else { continue };
		let ours = [*s, *k, *u, *bx, *by, *bz, *x, *y, *z, *size, *alpha, *angle, *variant, *r, *g, *b, *sx, *sy, *sz];
		let keys = ["s", "k", "u", "bx", "by", "bz", "x", "y", "z", "size", "alpha", "angle", "variant", "r", "g", "b", "sx", "sy", "sz"];
		for (key, o) in keys.iter().zip(ours) {
			if let Some(d) = cmp_num(key, o, t.get(key)) {
				return Some(format!("particle {i}: {d}"));
			}
		}
		if t.get("additive").and_then(Value::as_bool) != Some(*additive) {
			return Some(format!("particle {i}: additive"));
		}
	}
	for (i, (d, t)) in ours_s.iter().zip(segments).enumerate() {
		let Drawn::Segment { a0, b0, a1, b1, alpha0, alpha1, .. } = d else { continue };
		let diff = cmp_nums("a0", a0, t.get("a0"))
			.or_else(|| cmp_nums("b0", b0, t.get("b0")))
			.or_else(|| cmp_nums("a1", a1, t.get("a1")))
			.or_else(|| cmp_nums("b1", b1, t.get("b1")))
			.or_else(|| cmp_num("alpha0", *alpha0, t.get("alpha0")))
			.or_else(|| cmp_num("alpha1", *alpha1, t.get("alpha1")));
		if let Some(d) = diff {
			return Some(format!("segment {i}: {d}"));
		}
	}
	None
}

fn check_scene_of(objects: &[Value], out: &Value) -> Option<String> {
	let (records, hidden) = effect_scene_of(objects);
	let theirs = out.get("records").and_then(Value::as_arr).unwrap_or(&[]);
	if records.len() != theirs.len() || records.iter().zip(theirs).any(|(a, b)| *a != b) {
		return Some(format!("records: {} vs {}", records.len(), theirs.len()));
	}
	let lookup = EffectScene::lookup_of(objects);
	let map = out.path(&["lookup", "map"]).and_then(Value::as_arr).unwrap_or(&[]);
	if lookup.len() != map.len() || lookup.iter().zip(map).any(|((k, v), e)| e.as_arr().and_then(|e| e.first()).and_then(Value::as_str) != Some(k.as_str()) || e.as_arr().and_then(|e| e.get(1)) != Some(*v)) {
		return Some(format!("lookup: {} vs {}", lookup.len(), map.len()));
	}
	let set: Vec<&str> = out.path(&["hidden", "set"]).and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(Value::as_str).collect();
	if hidden.iter().map(String::as_str).collect::<Vec<_>>() != set {
		return Some(format!("hidden: {hidden:?} vs {set:?}"));
	}
	None
}

/// The module against the JS original's records (tests/traces.rs runs it): module cases effects-simulate
/// (`evaluateEffects(objects, { lookup, take: { fps: 24, objectTracks: {} } }, f)` per document) and effects-state
/// (`effectSceneOf(objects)`), numbers by the pass line.
pub fn check(inputs: &crate::cases::Inputs) -> Vec<crate::measure::CaseResult> {
	use crate::measure::CaseResult;
	let mut out = Vec::new();
	// effectSceneOf is called with the document's objects in plan order: the n-th case is the n-th document with an effect
	let plan = std::fs::read_to_string(inputs.corpus().join("plan.json")).ok().and_then(|t| cc_doc::json::parse(&t).ok());
	let ids: Vec<String> = plan.as_ref().and_then(|p| p.get("docs")).and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(|d| d.get("id").and_then(Value::as_str).map(String::from)).collect();
	let mut docs: Vec<(String, Vec<Value>)> = Vec::new();
	for id in &ids {
		let p = inputs.corpus().join("docs").join(format!("{id}.json"));
		let Some(doc) = std::fs::read_to_string(&p).ok().and_then(|t| cc_doc::json::parse(&t).ok()) else { continue };
		let (objects, _) = scene_objects(&doc);
		if objects.iter().any(is_effect) {
			docs.push((id.clone(), objects));
		}
	}
	match inputs.module_cases("effects-state") {
		Err(e) => out.push(CaseResult::differs("effects-state", e)),
		Ok(cases) => {
			for (i, c) in cases.iter().enumerate() {
				let name = format!("effects-state/{}#{i}", c.fn_name);
				let Some((doc, objects)) = docs.get(i) else {
					out.push(CaseResult::differs(name, "no document for the case"));
					continue;
				};
				let ids_given: Vec<&str> = c.args.as_arr().and_then(|a| a.first()).and_then(Value::as_arr).unwrap_or(&[]).iter().filter_map(Value::as_str).collect();
				let ids_doc: Vec<&str> = objects.iter().filter_map(|o| o.get("id").and_then(Value::as_str)).collect();
				let name = format!("effects-state/{doc}");
				if ids_given != ids_doc {
					out.push(CaseResult::differs(name, "the case's ids are not the document's"));
					continue;
				}
				match (c.fn_name.as_str(), &c.out) {
					("effectSceneOf", Some(o)) => match check_scene_of(objects, o) {
						None => out.push(CaseResult::same(name)),
						Some(d) => out.push(CaseResult::differs(name, d)),
					},
					_ => out.push(CaseResult::differs(name, format!("unknown case {} (threw {:?})", c.fn_name, c.threw))),
				}
			}
		}
	}
	match inputs.module_cases("effects-simulate") {
		Err(e) => out.push(CaseResult::differs("effects-simulate", e)),
		Ok(cases) => {
			for c in &cases {
				let args = c.args.as_arr().unwrap_or(&[]);
				let doc = args.first().and_then(Value::as_str).unwrap_or("");
				let frame = args.get(1).and_then(Value::as_f64).unwrap_or(f64::NAN);
				let name = format!("effects-simulate/{doc}@{frame}");
				let Some((_, objects)) = docs.iter().find(|(d, _)| d == doc) else {
					out.push(CaseResult::differs(name, "document not in the corpus"));
					continue;
				};
				match &c.out {
					Some(o) => match check_evaluate(objects, frame, o) {
						None => out.push(CaseResult::same(name)),
						Some(d) => out.push(CaseResult::differs(name, d)),
					},
					None => out.push(CaseResult::differs(name, format!("the JS threw {:?}", c.threw))),
				}
			}
		}
	}
	out
}

/// Generated scenes through the JS original (`effects-gen.jsonl`: every preset, stored and raw records, range ends,
/// routed and parented emitters, take tracks, hidden sets, `only`, caps): `evaluateEffects` stats, the drawn
/// particles (every `stride`-th, as recorded) and segments, and `effectStateIn` of the first emitter, numbers by the
/// pass line. A case whose JS threw is no case (the port does not throw). An attached emitter's live world matrix is
/// the generator's stand-in: three's makeRotationY(frame x 0.05) placed at (1, 1.5, -1).
pub fn check_generated(path: &std::path::Path) -> Vec<crate::measure::CaseResult> {
	use crate::measure::CaseResult;
	let text = match std::fs::read_to_string(path) {
		Ok(t) => t,
		Err(e) => return vec![CaseResult::differs("effects-gen", e.to_string())],
	};
	let live = |_: &str, frame: f64| -> Option<route::M4> {
		let (c, s) = (math::cos(frame * 0.05), math::sin(frame * 0.05));
		Some([c, 0.0, -s, 0.0, 0.0, 1.0, 0.0, 0.0, s, 0.0, c, 0.0, 1.0, 1.5, -1.0, 1.0])
	};
	let floats = |v: Option<&Value>| v.and_then(Value::as_arr).map(|a| a.iter().map(|x| js_num(x).unwrap_or(f64::NAN)).collect::<Vec<f64>>());
	let mut out = Vec::new();
	for (i, line) in text.lines().enumerate() {
		let name = format!("effects-gen#{i}");
		let Ok(c) = cc_doc::json::parse(line) else {
			out.push(CaseResult::differs(name, "line unreadable"));
			continue;
		};
		let Some(o) = c.get("out").filter(|o| !o.is_null()) else { continue };
		let objects: Vec<Value> = c.get("objects").and_then(Value::as_arr).map(|a| a.to_vec()).unwrap_or_default();
		let t = c.get("take");
		let tracks = t.and_then(|t| t.get("tracks")).and_then(Value::as_arr).map(|a| {
			a.iter()
				.filter_map(|e| {
					let e = e.as_arr()?;
					let id = e.first()?.as_str()?.to_string();
					let tr = e.get(1)?;
					let track = ObjectTrack { frame_count: tr.get("frameCount").and_then(js_num).unwrap_or(f64::NAN), pos: floats(tr.get("pos")), quat: floats(tr.get("quat")), vis: floats(tr.get("vis")), lvl: floats(tr.get("lvl")), hold: floats(tr.get("hold")), world: floats(tr.get("world")) };
					Some((id, track))
				})
				.collect::<Vec<_>>()
		});
		let take = Take { frame_count: t.and_then(|t| t.get("frameCount")).and_then(js_num).unwrap_or(f64::NAN), fps: t.and_then(|t| t.get("fps")).and_then(js_num).unwrap_or(f64::NAN), tracks };
		let hidden = c.get("hidden").and_then(Value::as_arr).map(|a| a.iter().filter_map(Value::as_str).map(String::from).collect());
		let scene = EffectScene { lookup: EffectScene::lookup_of(&objects), take, hidden, live: Some(&live) };
		let frame = c.get("frame").and_then(js_num).unwrap_or(f64::NAN);
		let only = c.get("only").and_then(Value::as_str);
		let records: Vec<&Value> = objects.iter().collect();
		let (stats, drawn) = evaluate_effects(&records, &scene, frame, only);
		let theirs = o.get("stats").and_then(Value::as_arr).unwrap_or(&[]);
		let mut diff = if theirs.len() != stats.len() { Some(format!("stats: {} emitters vs {}", stats.len(), theirs.len())) } else { None };
		for ((id, st), e) in stats.iter().zip(theirs) {
			if diff.is_some() {
				break;
			}
			let e = e.as_arr().unwrap_or(&[]);
			if e.first().and_then(Value::as_str) != Some(id.as_str()) {
				diff = Some(format!("stats id {id}"));
				break;
			}
			let Some(v) = e.get(1) else { break };
			diff = cmp_num("alive", st.alive, v.get("alive"))
				.or_else(|| cmp_num("clamped", st.clamped, v.get("clamped")))
				.or_else(|| cmp_nums("emitter", &st.emitter, v.get("emitter")))
				.or_else(|| cmp_nums("min", &st.min, v.get("min")))
				.or_else(|| cmp_nums("max", &st.max, v.get("max")))
				.map(|d| format!("{id}: {d}"));
		}
		let ours_p: Vec<&Drawn> = drawn.iter().filter(|d| matches!(d, Drawn::Particle { .. })).collect();
		let ours_s: Vec<&Drawn> = drawn.iter().filter(|d| matches!(d, Drawn::Segment { .. })).collect();
		let count = o.get("particleCount").and_then(js_num).unwrap_or(-1.0);
		let stride = o.get("stride").and_then(js_num).unwrap_or(1.0).max(1.0) as usize;
		let particles = o.get("particles").and_then(Value::as_arr).unwrap_or(&[]);
		let segments = o.get("segments").and_then(Value::as_arr).unwrap_or(&[]);
		if diff.is_none() && (ours_p.len() as f64 != count || ours_s.len() != segments.len()) {
			diff = Some(format!("drawn: {} particles, {} segments vs {count}, {}", ours_p.len(), ours_s.len(), segments.len()));
		}
		if diff.is_none() {
			for (j, (d, t)) in ours_p.iter().step_by(stride).zip(particles).enumerate() {
				let Drawn::Particle { s, k, u, bx, by, bz, x, y, z, size, angle, variant, additive, r, g, b, alpha, sx, sy, sz } = d else { continue };
				let ours = [*s, *k, *u, *bx, *by, *bz, *x, *y, *z, *size, *alpha, *angle, *variant, *r, *g, *b, *sx, *sy, *sz];
				let keys = ["s", "k", "u", "bx", "by", "bz", "x", "y", "z", "size", "alpha", "angle", "variant", "r", "g", "b", "sx", "sy", "sz"];
				diff = keys.iter().zip(ours).find_map(|(key, v)| cmp_num(key, v, t.get(key))).map(|d| format!("particle {}: {d}", j * stride));
				if diff.is_none() && t.get("additive").map(truthy) != Some(*additive) {
					diff = Some(format!("particle {}: additive", j * stride));
				}
				if diff.is_some() {
					break;
				}
			}
		}
		if diff.is_none() {
			for (j, (d, t)) in ours_s.iter().zip(segments).enumerate() {
				let Drawn::Segment { a0, b0, a1, b1, alpha0, alpha1, .. } = d else { continue };
				diff = cmp_nums("a0", a0, t.get("a0"))
					.or_else(|| cmp_nums("b0", b0, t.get("b0")))
					.or_else(|| cmp_nums("a1", a1, t.get("a1")))
					.or_else(|| cmp_nums("b1", b1, t.get("b1")))
					.or_else(|| cmp_num("alpha0", *alpha0, t.get("alpha0")))
					.or_else(|| cmp_num("alpha1", *alpha1, t.get("alpha1")))
					.map(|d| format!("segment {j}: {d}"));
				if diff.is_some() {
					break;
				}
			}
		}
		if diff.is_none() {
			if let Some(st) = c.get("state").filter(|s| !s.is_null()) {
				let id = st.get("id").and_then(Value::as_str).unwrap_or("");
				let theirs = st.get("out").cloned().unwrap_or(Value::Null);
				let ours = effect_state_in(&records, &scene, id, frame).unwrap_or(Value::Null);
				let flat = |v: &Value| -> Vec<f64> {
					let mut n = vec![v.get("frame").and_then(js_num).unwrap_or(f64::NAN), v.get("alive").and_then(js_num).unwrap_or(f64::NAN), v.get("clamped").and_then(js_num).unwrap_or(0.0)];
					for p in [&["emitter"][..], &["bounds", "min"], &["bounds", "max"]] {
						n.extend(v.path(p).and_then(Value::as_arr).unwrap_or(&[]).iter().map(|x| js_num(x).unwrap_or(f64::NAN)));
					}
					n
				};
				diff = crate::measure::first_num_diff(&flat(&ours), &flat(&theirs)).map(|d| format!("effectStateIn {d}"));
			}
		}
		out.push(match diff {
			None => CaseResult::same(name),
			Some(d) => CaseResult::differs(name, d),
		});
	}
	out
}
