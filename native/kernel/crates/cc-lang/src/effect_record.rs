//! The `object.effect` record as the page's tools store it: src/effects/effect-record.js (`EFFECT_PRESETS`,
//! `normalizeEffect`, `effectPresetSet`), the object row of `createSceneObject("effect")` and `normalizeSceneObject`
//! (src/scene-objects.js) and the deep merge of an `object.set` (src/commands/elements.js `mergeElementSet`), ported
//! one to one. Language lane `lang-effect`.
//!
//! The script's `effect(...)` (crate::run::effects) writes the record the page writes for the same effect made with
//! its tools: `object.add { kind: "effect", name, placement: { x, y, z, rot } }`, then `object.set { id, set: { effect:
//! { preset: kind, ...options }, rotation: { x, y, z } } }`. `EFFECT_PRESETS` is data made for one kind of effect each
//! (rules 1, 2), ported as it is; crate cc-gpu (effects.rs) holds the same table for the drawing, and
//! `tests/effects.rs` checks the two agree.

use cc_doc::math;
use cc_doc::Value;

/// `EFFECT_KIND`: the renderer of an effect record.
pub const EFFECT_KIND: &str = "effect";
/// `EFFECT_ENTRY.color`: the record colour of a new effect (its marker in the editor; the particles take `effect.color`).
pub const ENTRY_COLOR: &str = "#7fd4f0";
/// `SEED_MAX`.
pub const SEED_MAX: f64 = 2147483647.0;

/// One preset: (name, rate, life, size, grow, speed, spread, gravity, wind, color, opacity, additive, area, width).
struct Preset {
	name: &'static str,
	rate: f64,
	life: f64,
	size: f64,
	grow: f64,
	speed: f64,
	spread: f64,
	gravity: f64,
	wind: [f64; 3],
	color: &'static str,
	opacity: f64,
	additive: bool,
	area: [f64; 3],
	width: f64,
}

const ZERO: [f64; 3] = [0.0; 3];

/// `EFFECT_PRESETS`, in the JS's order (data, rule 2).
const PRESETS: [Preset; 9] = [
	Preset { name: "smoke", rate: 60.0, life: 2.8, size: 0.012, grow: 6.0, speed: 0.05, spread: 0.1, gravity: -0.3, wind: [0.02, 0.0, 0.0], color: "#7d8a99", opacity: 0.42, additive: false, area: ZERO, width: 0.0 },
	Preset { name: "exhale", rate: 120.0, life: 2.4, size: 0.035, grow: 8.0, speed: 0.9, spread: 0.35, gravity: -0.35, wind: [0.02, 0.0, 0.0], color: "#a3abb4", opacity: 0.3, additive: false, area: [0.01, 0.0, 0.01], width: 0.0 },
	Preset { name: "steam", rate: 26.0, life: 2.0, size: 0.03, grow: 4.0, speed: 0.1, spread: 0.2, gravity: -0.45, wind: [0.02, 0.0, 0.0], color: "#bcc5ce", opacity: 0.2, additive: false, area: [0.07, 0.0, 0.07], width: 0.0 },
	Preset { name: "fire", rate: 140.0, life: 0.75, size: 0.12, grow: 0.3, speed: 0.4, spread: 0.15, gravity: -2.2, wind: ZERO, color: "#ff7a1f", opacity: 1.0, additive: true, area: [0.22, 0.0, 0.22], width: 0.0 },
	Preset { name: "sparks", rate: 40.0, life: 1.0, size: 0.012, grow: 0.6, speed: 2.6, spread: 0.55, gravity: 6.0, wind: ZERO, color: "#ff9d33", opacity: 1.0, additive: true, area: [0.05, 0.0, 0.05], width: 0.0 },
	Preset { name: "dust", rate: 30.0, life: 7.0, size: 0.014, grow: 1.2, speed: 0.0, spread: 1.0, gravity: 0.01, wind: [0.04, 0.0, 0.01], color: "#a89a82", opacity: 0.55, additive: false, area: [3.0, 2.2, 3.0], width: 0.0 },
	Preset { name: "rain", rate: 1600.0, life: 1.2, size: 0.01, grow: 1.0, speed: 0.0, spread: 0.0, gravity: 9.8, wind: ZERO, color: "#9aabbd", opacity: 0.4, additive: false, area: [8.0, 5.0, 8.0], width: 0.0 },
	Preset { name: "snow", rate: 220.0, life: 8.0, size: 0.025, grow: 1.0, speed: 0.0, spread: 0.0, gravity: 9.8, wind: [0.1, 0.0, 0.0], color: "#ffffff", opacity: 0.85, additive: false, area: [8.0, 4.0, 8.0], width: 0.0 },
	Preset { name: "trail", rate: 0.0, life: 0.3, size: 0.0, grow: 1.0, speed: 0.0, spread: 0.0, gravity: 0.0, wind: ZERO, color: "#a7b8ca", opacity: 0.75, additive: false, area: ZERO, width: 0.5 },
];

/// `EFFECT_PRESET_NAMES`.
pub const KINDS: [&str; 9] = ["smoke", "exhale", "steam", "fire", "sparks", "dust", "rain", "snow", "trail"];

/// `LIMITS`, in the JS's key order.
pub const LIMITS: [(&str, f64, f64); 9] = [("rate", 0.0, 2000.0), ("life", 0.05, 12.0), ("size", 0.001, 5.0), ("grow", 0.05, 20.0), ("speed", 0.0, 60.0), ("spread", 0.0, 1.0), ("gravity", -30.0, 30.0), ("opacity", 0.0, 1.0), ("width", 0.0, 10.0)];
/// `VEC_LIMITS`.
pub const VEC_LIMITS: [(&str, f64, f64); 2] = [("wind", -20.0, 20.0), ("area", 0.0, 100.0)];

fn preset(name: &str) -> Option<&'static Preset> {
	PRESETS.iter().find(|p| p.name == name)
}

fn vec_value(v: [f64; 3]) -> Value {
	Value::obj(vec![("x", Value::num(v[0])), ("y", Value::num(v[1])), ("z", Value::num(v[2]))])
}

impl Preset {
	fn number(&self, key: &str) -> f64 {
		match key {
			"rate" => self.rate,
			"life" => self.life,
			"size" => self.size,
			"grow" => self.grow,
			"speed" => self.speed,
			"spread" => self.spread,
			"gravity" => self.gravity,
			"opacity" => self.opacity,
			_ => self.width,
		}
	}
	fn vector(&self, key: &str) -> [f64; 3] {
		if key == "wind" {
			self.wind
		} else {
			self.area
		}
	}
	/// `structuredClone(EFFECT_PRESETS[preset])`: the preset's fields in their written order.
	fn value(&self) -> Value {
		Value::obj(vec![
			("rate", Value::num(self.rate)),
			("life", Value::num(self.life)),
			("size", Value::num(self.size)),
			("grow", Value::num(self.grow)),
			("speed", Value::num(self.speed)),
			("spread", Value::num(self.spread)),
			("gravity", Value::num(self.gravity)),
			("wind", vec_value(self.wind)),
			("color", Value::str(self.color)),
			("opacity", Value::num(self.opacity)),
			("additive", Value::Bool(self.additive)),
			("area", vec_value(self.area)),
			("width", Value::num(self.width)),
		])
	}
}

/// JS `Number(value)` for a JSON value; `undefined` (None) is NaN.
fn js_number(v: Option<&Value>) -> f64 {
	match v {
		None => f64::NAN,
		Some(Value::Null) => 0.0,
		Some(Value::Bool(b)) => f64::from(u8::from(*b)),
		Some(Value::Num(n)) => *n,
		Some(Value::Str(s)) => {
			let t = s.trim();
			if t.is_empty() {
				0.0
			} else {
				t.parse::<f64>().ok().filter(|_| !t.contains(|c: char| c == '_' || c.is_alphabetic() && !matches!(c, 'e' | 'E'))).unwrap_or(f64::NAN)
			}
		}
		Some(Value::Arr(a)) if a.is_empty() => 0.0,
		Some(Value::Arr(a)) if a.len() == 1 => js_number(Some(&a[0])),
		Some(_) => f64::NAN,
	}
}

/// JS `Math.max(a, b)` / `Math.min(a, b)` (NaN wins; +0 above -0).
fn js_max(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a == b {
		if a == 0.0 && (a.is_sign_positive() || b.is_sign_positive()) {
			0.0
		} else {
			a
		}
	} else if a > b {
		a
	} else {
		b
	}
}
fn js_min(a: f64, b: f64) -> f64 {
	if a.is_nan() || b.is_nan() {
		f64::NAN
	} else if a == b {
		if a == 0.0 && (a.is_sign_negative() || b.is_sign_negative()) {
			-0.0
		} else {
			a
		}
	} else if a < b {
		a
	} else {
		b
	}
}

/// `clampTo([min, max], value, fallback)`.
fn clamp_to(min: f64, max: f64, value: Option<&Value>, fallback: f64) -> f64 {
	let n = js_number(value);
	if n.is_finite() {
		js_min(max, js_max(min, n))
	} else {
		fallback
	}
}

/// src/object-colors.js `normalizeObjectColor`: `#rgb` or `#rrggbb` (any case, trimmed) as lower-case `#rrggbb`.
pub fn normalize_object_color(value: Option<&Value>) -> Option<String> {
	let text = value?.as_str()?.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
	let hex = text.strip_prefix('#')?;
	if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
		return None;
	}
	match hex.len() {
		3 => Some(format!("#{}", hex.to_lowercase().chars().flat_map(|c| [c, c]).collect::<String>())),
		6 => Some(format!("#{}", hex.to_lowercase())),
		_ => None,
	}
}

/// `normalizeEffect(value)`: the stored effect, `value`'s preset filled in, its explicit fields clamped over it.
pub fn normalize_effect(value: Option<&Value>) -> Value {
	let given = value.filter(|v| v.as_obj().is_some());
	let get = |k: &str| given.and_then(|g| g.get(k));
	let name = get("preset").and_then(Value::as_str).filter(|p| KINDS.contains(p)).unwrap_or("smoke");
	let base = preset(name).expect("a preset name of KINDS");
	let mut out: Vec<(String, Value)> = vec![("preset".into(), Value::str(name))];
	for (key, min, max) in LIMITS {
		out.push((key.into(), Value::num(clamp_to(min, max, get(key), base.number(key)))));
	}
	for (key, min, max) in VEC_LIMITS {
		let v = get(key).filter(|v| v.as_obj().is_some());
		let b = base.vector(key);
		let axes = [("x", 0), ("y", 1), ("z", 2)].map(|(axis, i)| clamp_to(min, max, v.and_then(|v| v.get(axis)), b[i]));
		out.push((key.into(), vec_value(axes)));
	}
	out.push(("color".into(), Value::str(normalize_object_color(get("color")).unwrap_or_else(|| base.color.to_string()))));
	out.push(("additive".into(), Value::Bool(get("additive").and_then(Value::as_bool).unwrap_or(base.additive))));
	let seed = js_number(get("seed"));
	out.push(("seed".into(), Value::num(if seed.is_finite() { js_min(SEED_MAX, js_max(0.0, math::round(seed))) } else { 1.0 })));
	Value::Obj(out)
}

/// `mergeElementSet(document, patch)`: `patch` merged into `document`, objects key by key, anything else replaced.
pub fn merge_element_set(document: Option<&Value>, patch: &Value) -> Value {
	let mut next: Vec<(String, Value)> = document.and_then(Value::as_obj).map(<[(String, Value)]>::to_vec).unwrap_or_default();
	for (key, value) in patch.as_obj().unwrap_or(&[]) {
		let merged = if value.as_obj().is_some() {
			let before = next.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
			merge_element_set(before.as_ref(), value)
		} else {
			value.clone()
		};
		match next.iter_mut().find(|(k, _)| k == key) {
			Some(slot) => slot.1 = merged,
			None => next.push((key.clone(), merged)),
		}
	}
	Value::Obj(next)
}

/// The effect an `object.set { effect: given }` leaves on a record whose effect is `current`: `effectPresetSet` (a NEW
/// preset is written out in full first, keeping the seed), merged onto `current`, then `normalizeEffect`.
pub fn set_effect(current: &Value, given: &Value) -> Value {
	let new_preset = given.get("preset").and_then(Value::as_str).filter(|p| KINDS.contains(p)).filter(|p| current.get("preset").and_then(Value::as_str) != Some(*p));
	let patch = match new_preset.and_then(preset) {
		Some(p) => {
			let mut defaults = p.value();
			defaults.set("seed", current.get("seed").filter(|s| !s.is_null()).cloned().unwrap_or(Value::num(1.0)));
			merge_flat(defaults, given)
		}
		None => given.clone(),
	};
	normalize_effect(Some(&merge_element_set(Some(current), &patch)))
}

/// `{ ...a, ...b }` of two objects.
fn merge_flat(mut a: Value, b: &Value) -> Value {
	for (k, v) in b.as_obj().unwrap_or(&[]) {
		a.set(k, v.clone());
	}
	a
}

/// The effect a new record carries (`createSceneObject("effect")`: `normalizeEffect(undefined)`).
pub fn new_effect() -> Value {
	normalize_effect(None)
}

/// The effect the page stores for an effect made with its tools and these options (`{ preset, ...options }`, each
/// as its wire schema takes it): a new record's, then the one `object.set` sets.
pub fn stored_effect(given: &Value) -> Value {
	set_effect(&new_effect(), given)
}

/// The object row of an effect, as `normalizeSceneObject` orders it (`createSceneObject("effect")` placed, then set).
/// x, y, z and the three angles are the stored ones (the caller clamps and wraps them).
#[allow(clippy::too_many_arguments)]
pub fn effect_row(id: &str, name: &str, at: [f64; 3], rot: f64, rot_x: f64, rot_z: f64, effect: Value) -> Value {
	let n = Value::num;
	Value::obj(vec![
		("id", Value::str(id)),
		("name", Value::str(name)),
		("renderer", Value::str(EFFECT_KIND)),
		("x", n(at[0])),
		("y", n(at[1])),
		("z", n(at[2])),
		("rot", n(rot)),
		("rotX", n(rot_x)),
		("rotZ", n(rot_z)),
		("scaleX", n(1.0)),
		("scaleY", n(1.0)),
		("scaleZ", n(1.0)),
		("path", Value::Null),
		("color", Value::str(ENTRY_COLOR)),
		("parent", Value::Null),
		("attach", Value::Null),
		("hidden", Value::Bool(false)),
		("footprint", Value::obj(vec![("width", n(0.0)), ("depth", n(0.0))])),
		("height", n(0.0)),
		("supportY", n(0.0)),
		("effect", effect),
	])
}

/// The preset table as the JS writes it (`EFFECT_PRESETS[name]`), for the check against crate cc-gpu's copy.
pub fn preset_value(name: &str) -> Option<Value> {
	preset(name).map(Preset::value)
}
