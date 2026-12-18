//! The stage's look as the page's stage tools store it: a one to one port of `createKeyLight`, `normalizeLighting`,
//! `LIGHTING_RECIPES` and `applyLightingRecipe` (src/stage-lighting.js), `normalizeHdrFields` (src/stage-hdr.js), the
//! stage fields of `createSceneStage` (src/scenes.js) that `normalizeStage` keeps (src/commands/elements/stage.js
//! `STAGE_FIELDS`), and `mergeElementSet` / `storedElementSet` of src/commands/elements.js for the stage kind.
//! Language lane `lang-span`: the record the word `stage(...)` writes (crate::run::stage_word).
//!
//! What the page does for `stage.applyLighting { preset, keep }` then `stage.set { ... }` (or `patch_elements` with a
//! stage target) is done here on the document's `scene.stage`, key for key; the other stage keys (`characters`,
//! `figureBody`, `hasCharSheet`, the kernel block) are not touched, as `normalizeStage` returns only its fields.

use cc_doc::Value;

/// `STAGE_FIELDS`: the first key of each stage element's document path, in the element table's order.
pub const STAGE_FIELDS: [&str; 10] = ["keyLight", "environmentImage", "environment", "style", "floor", "hasEnvSheet", "shotAspect", "cameraPresetId", "sensorId", "lighting"];
/// `LIGHTING_PRESETS`.
pub const LIGHTING_PRESETS: [&str; 8] = ["studio", "day", "overcast", "golden", "dusk", "night", "interior", "stage"];
/// `LIGHTING_KEEP_PATHS`.
pub const LIGHTING_KEEP_PATHS: [&str; 15] = [
	"keyLight.position",
	"keyLight.intensity",
	"keyLight.color",
	"lighting.sky",
	"lighting.skyTop",
	"lighting.ambient",
	"lighting.hemiSky",
	"lighting.hemiGround",
	"lighting.fill",
	"lighting.fog",
	"lighting.exposure",
	"lighting.shadowSoftness",
	"lighting.envLight",
	"lighting.ao",
	"lighting.hdr",
];
/// The shot aspects `createSceneStage` keeps (the element `stage.camera`, stored as `shotAspect`).
pub const SHOT_ASPECTS: [&str; 7] = ["16:9", "2.39:1", "9:16", "1:1", "4:3", "12:7", "fal 480P"];
/// `SENSOR_FORMATS` ids (src/shot.js); the default is `DEFAULT_SENSOR_FORMAT`.
pub const SENSOR_IDS: [&str; 4] = ["super16", "super35", "fullFrame", "65mm"];
const DEFAULT_SENSOR: &str = "fullFrame";
/// `HDR_BUILTINS` ids (src/stage-hdr.js).
pub const HDR_BUILTINS: [&str; 3] = ["builtin:night-street", "builtin:overcast-field", "builtin:studio-softbox"];

/// The numeric stage elements and their ranges (src/studio-elements.js), as `createKeyLight` and `normalizeLighting`
/// clamp them: (path under the stage, min, max).
pub const KEY_NUMBERS: [(&str, f64, f64); 5] = [("x", -30.0, 30.0), ("y", 0.5, 30.0), ("z", -30.0, 30.0), ("intensity", 0.0, 4.0), ("warmth", 0.0, 1.0)];
pub const LIGHTING_NUMBERS: [(&str, f64, f64); 7] = [("ambient", 0.0, 3.0), ("fill", 0.0, 3.0), ("fog", 0.0, 1.0), ("exposure", 0.2, 3.0), ("shadowSoftness", 0.0, 1.0), ("envLight", 0.0, 2.0), ("ao", 0.0, 1.0)];
/// `hdrRotation` and `hdrIntensity` (normalizeHdrFields: the rotation wraps, the intensity clamps 0..4).
pub const HDR_ROTATION: (f64, f64) = (-180.0, 180.0);
pub const HDR_INTENSITY: (f64, f64) = (0.0, 4.0);

const DEFAULT_KEY: [(&str, f64); 5] = [("x", 6.0), ("y", 9.0), ("z", 4.0), ("intensity", 0.9), ("warmth", 0.0)];

fn n(v: f64) -> Value {
	Value::Num(v)
}
fn s(t: &str) -> Value {
	Value::str(t)
}
fn plain(v: Option<&Value>) -> Option<&Value> {
	v.filter(|v| v.as_obj().is_some())
}
/// `typeof value === "number" && Number.isFinite(value) ? clamp : fallback`.
fn finite(v: Option<&Value>, fallback: f64, min: f64, max: f64) -> f64 {
	match v {
		Some(Value::Num(x)) if x.is_finite() => min.max(max.min(*x)),
		_ => fallback,
	}
}
/// `color(value, fallback)`: a `#rrggbb` text as given, else the fallback.
fn color(v: Option<&Value>, fallback: Value) -> Value {
	match v {
		Some(Value::Str(t)) if is_hex(t) => Value::str(t.as_str()),
		_ => fallback,
	}
}
pub fn is_hex(t: &str) -> bool {
	t.len() == 7 && t.starts_with('#') && t[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// `createKeyLight(value)`.
pub fn create_key_light(value: Option<&Value>) -> Value {
	let source = plain(value);
	let get = |k: &str| source.and_then(|o| o.get(k));
	let mut f: Vec<(&str, Value)> = Vec::new();
	for ((axis, min, max), (_, default)) in KEY_NUMBERS.iter().zip(DEFAULT_KEY.iter()) {
		f.push((axis, n(finite(get(axis), *default, *min, *max))));
	}
	f.push(("color", color(get("color"), Value::Null)));
	Value::obj(f)
}

/// `isHdrEnvironmentId`: a built-in name or a stored file's id `hdr-<32 hex>`.
pub fn is_hdr_id(t: &str) -> bool {
	HDR_BUILTINS.contains(&t) || (t.len() == 36 && t.starts_with("hdr-") && t[4..].chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')))
}

/// `wrapDegrees` of src/stage-hdr.js: into [-180, 180).
fn wrap_degrees(v: f64) -> f64 {
	(((v + 180.0) % 360.0) + 360.0) % 360.0 - 180.0
}

/// JS `x.toFixed(digits)`: the nearest decimal, an exact tie to the larger magnitude (as cc-gpu looks.rs).
fn to_fixed(x: f64, digits: usize) -> String {
	if !x.is_finite() {
		return format!("{x}");
	}
	let neg = x < 0.0;
	let a = x.abs();
	let mut text = format!("{a:.digits$}");
	let exact = format!("{a:.prec$}", prec = digits + 40);
	let tail = &exact[exact.len() - 40..];
	if tail.starts_with('5') && tail[1..].bytes().all(|b| b == b'0') {
		let scale = 10f64.powi(digits as i32);
		let up = ((a * scale).floor() + 1.0) / scale;
		text = format!("{up:.digits$}");
	}
	if neg {
		format!("-{text}")
	} else {
		text
	}
}

/// `normalizeHdrFields(source)`: the four HDR fields, in their order.
fn hdr_fields(source: Option<&Value>) -> Vec<(&'static str, Value)> {
	let get = |k: &str| source.and_then(|o| o.get(k));
	let num = |k: &str| match get(k) {
		Some(Value::Num(x)) if x.is_finite() => Some(*x),
		_ => None,
	};
	let hdr = match get("hdr") {
		Some(Value::Str(t)) if is_hdr_id(t) => Value::str(t.as_str()),
		_ => Value::Null,
	};
	let rotation = num("hdrRotation").map(|r| {
		let v: f64 = to_fixed(wrap_degrees(r), 3).parse().unwrap_or(0.0);
		if v == 0.0 {
			0.0
		} else {
			v
		}
	});
	vec![
		("hdr", hdr),
		("hdrRotation", n(rotation.unwrap_or(0.0))),
		("hdrIntensity", n(num("hdrIntensity").map(|i| HDR_INTENSITY.0.max(HDR_INTENSITY.1.min(i))).unwrap_or(1.0))),
		("hdrBackground", match get("hdrBackground") {
			Some(Value::Bool(b)) => Value::Bool(*b),
			_ => Value::Bool(true),
		}),
	]
}

/// `DEFAULT_LIGHTING` as (key, value), in `normalizeLighting`'s order.
fn default_lighting() -> Vec<(&'static str, Value)> {
	let mut f = vec![
		("preset", s("studio")),
		("sky", Value::Null),
		("skyTop", Value::Null),
		("ambient", n(1.0)),
		("hemiSky", s("#ffffff")),
		("hemiGround", s("#5a5d64")),
		("fill", n(1.0)),
		("fog", n(0.0)),
		("exposure", n(1.0)),
		("shadowSoftness", n(0.0)),
		("envLight", n(0.0)),
		("ao", n(0.0)),
	];
	f.extend(hdr_fields(None));
	f
}
fn default_of(key: &str) -> Value {
	default_lighting().into_iter().find(|(k, _)| *k == key).map(|(_, v)| v).unwrap_or(Value::Null)
}

/// `normalizeLighting(value)`.
pub fn normalize_lighting(value: Option<&Value>) -> Value {
	let source = plain(value);
	let get = |k: &str| source.and_then(|o| o.get(k));
	let range = |k: &str| LIGHTING_NUMBERS.iter().find(|(key, _, _)| *key == k).map(|(_, a, b)| (*a, *b)).unwrap_or((f64::MIN, f64::MAX));
	let number = |k: &str| {
		let (min, max) = range(k);
		n(finite(get(k), default_of(k).as_f64().unwrap_or(0.0), min, max))
	};
	let preset = match get("preset") {
		Some(Value::Str(t)) if LIGHTING_PRESETS.contains(&t.as_str()) => s(t),
		_ => s("studio"),
	};
	let mut f = vec![
		("preset", preset),
		("sky", color(get("sky"), Value::Null)),
		("skyTop", color(get("skyTop"), Value::Null)),
		("ambient", number("ambient")),
		("hemiSky", color(get("hemiSky"), default_of("hemiSky"))),
		("hemiGround", color(get("hemiGround"), default_of("hemiGround"))),
	];
	for k in ["fill", "fog", "exposure", "shadowSoftness", "envLight", "ao"] {
		f.push((k, number(k)));
	}
	f.extend(hdr_fields(source));
	Value::obj(f)
}

/// One `LIGHTING_RECIPES` entry: the lighting fields over `DEFAULT_LIGHTING`, and the key light's.
struct Recipe {
	lighting: &'static [(&'static str, Rec)],
	key: &'static [(&'static str, Rec)],
}
#[derive(Clone, Copy)]
enum Rec {
	N(f64),
	C(&'static str),
	Z,
}
use Rec::{C, N, Z};
fn recipe(name: &str) -> Option<Recipe> {
	Some(match name {
		"studio" => Recipe { lighting: &[], key: &[("x", N(6.0)), ("y", N(9.0)), ("z", N(4.0)), ("intensity", N(0.9)), ("warmth", N(0.0)), ("color", Z)] },
		"day" => Recipe {
			lighting: &[("sky", C("#bcd2e8")), ("skyTop", C("#4f86c6")), ("ambient", N(1.15)), ("hemiSky", C("#c4dcff")), ("hemiGround", C("#6b6253")), ("fill", N(0.7)), ("fog", N(0.12)), ("shadowSoftness", N(0.15)), ("envLight", N(1.0)), ("ao", N(0.8))],
			key: &[("x", N(5.0)), ("y", N(14.0)), ("z", N(7.0)), ("intensity", N(2.1)), ("color", C("#fff3df"))],
		},
		"overcast" => Recipe {
			lighting: &[("sky", C("#c2c7ce")), ("skyTop", C("#8f97a3")), ("ambient", N(1.9)), ("hemiSky", C("#e3e8ef")), ("hemiGround", C("#5c5f64")), ("fill", N(1.2)), ("fog", N(0.3)), ("exposure", N(1.05)), ("shadowSoftness", N(1.0)), ("envLight", N(1.0)), ("ao", N(1.0))],
			key: &[("x", N(2.0)), ("y", N(14.0)), ("z", N(3.0)), ("intensity", N(0.55)), ("color", C("#e8ecf2"))],
		},
		"golden" => Recipe {
			lighting: &[("sky", C("#f0a868")), ("skyTop", C("#6a8cc0")), ("ambient", N(0.75)), ("hemiSky", C("#9fb3d6")), ("hemiGround", C("#6e5136")), ("fill", N(0.45)), ("fog", N(0.3)), ("shadowSoftness", N(0.35)), ("envLight", N(1.0)), ("ao", N(0.8))],
			key: &[("x", N(9.0)), ("y", N(3.2)), ("z", N(4.0)), ("intensity", N(1.9)), ("color", C("#ffad5c"))],
		},
		"dusk" => Recipe {
			lighting: &[("sky", C("#8a6f8c")), ("skyTop", C("#18223f")), ("ambient", N(0.8)), ("hemiSky", C("#5b6c9c")), ("hemiGround", C("#29242e")), ("fill", N(0.35)), ("fog", N(0.4)), ("shadowSoftness", N(0.6)), ("envLight", N(1.0)), ("ao", N(0.8))],
			key: &[("x", N(-9.0)), ("y", N(1.8)), ("z", N(-4.0)), ("intensity", N(0.7)), ("color", C("#ff9466"))],
		},
		"night" => Recipe {
			lighting: &[("sky", C("#0b1426")), ("skyTop", C("#020408")), ("ambient", N(0.6)), ("hemiSky", C("#34507f")), ("hemiGround", C("#0a0c12")), ("fill", N(0.25)), ("fog", N(0.45)), ("shadowSoftness", N(0.75)), ("envLight", N(1.0)), ("ao", N(0.8))],
			key: &[("x", N(-6.0)), ("y", N(6.5)), ("z", N(0.5)), ("intensity", N(0.6)), ("color", C("#9db6e6"))],
		},
		"interior" => Recipe {
			lighting: &[("sky", C("#2b2621")), ("ambient", N(0.7)), ("hemiSky", C("#ffe2bf")), ("hemiGround", C("#3d3128")), ("fill", N(0.55)), ("fog", N(0.35)), ("shadowSoftness", N(0.55)), ("envLight", N(1.0)), ("ao", N(0.9))],
			key: &[("x", N(2.0)), ("y", N(4.5)), ("z", N(2.5)), ("intensity", N(1.35)), ("color", C("#ffd29c"))],
		},
		"stage" => Recipe {
			lighting: &[("sky", C("#000000")), ("ambient", N(0.0)), ("hemiSky", C("#000000")), ("hemiGround", C("#000000")), ("fill", N(0.0)), ("fog", N(0.91)), ("shadowSoftness", N(0.2)), ("ao", N(0.6))],
			key: &[("x", N(1.5)), ("y", N(9.0)), ("z", N(3.0)), ("intensity", N(2.6)), ("color", C("#fff0d8"))],
		},
		_ => return None,
	})
}
fn rec_value(r: Rec) -> Value {
	match r {
		N(x) => n(x),
		C(t) => s(t),
		Z => Value::Null,
	}
}
/// `{ ...a, ...b }` for objects: b's keys over a's, a's order first.
fn spread(a: &Value, b: &[(String, Value)]) -> Value {
	let mut out = a.clone();
	for (k, v) in b {
		out.set(k, v.clone());
	}
	out
}

/// `applyLightingRecipe(stage, preset, keep)`: the stage's `{ lighting, keyLight }` after one recipe.
pub fn apply_lighting_recipe(stage: &Value, preset: &str, keep: &[String]) -> Option<(Value, Value)> {
	let chosen = recipe(preset)?;
	let before_lighting = normalize_lighting(stage.get("lighting"));
	let before_key = create_key_light(stage.get("keyLight"));
	let mut lighting = Value::obj(default_lighting());
	for (k, v) in chosen.lighting {
		lighting.set(k, rec_value(*v));
	}
	lighting.set("preset", s(preset));
	for path in keep {
		if let Some(k) = path.strip_prefix("lighting.") {
			lighting.set(k, before_lighting.get(k).cloned().unwrap_or(Value::Null));
		}
	}
	if keep.iter().any(|k| k == "lighting.hdr") {
		for k in ["hdr", "hdrRotation", "hdrIntensity", "hdrBackground"] {
			lighting.set(k, before_lighting.get(k).cloned().unwrap_or(Value::Null));
		}
	}
	let mut key = spread(&before_key, &chosen.key.iter().map(|(k, v)| (k.to_string(), rec_value(*v))).collect::<Vec<_>>());
	let kept = |p: &str| keep.iter().any(|k| k == p);
	if kept("keyLight.position") {
		for k in ["x", "y", "z"] {
			key.set(k, before_key.get(k).cloned().unwrap_or(Value::Null));
		}
	}
	if kept("keyLight.intensity") {
		key.set("intensity", before_key.get("intensity").cloned().unwrap_or(Value::Null));
	}
	if kept("keyLight.color") {
		key.set("color", before_key.get("color").cloned().unwrap_or(Value::Null));
		key.set("warmth", before_key.get("warmth").cloned().unwrap_or(Value::Null));
	}
	Some((normalize_lighting(Some(&lighting)), create_key_light(Some(&key))))
}

/// `mergeElementSet(document, patch)`: objects merge member by member, anything else replaces.
pub fn merge(document: Option<&Value>, patch: &Value) -> Value {
	let mut next = match document {
		Some(d) if d.as_obj().is_some() => d.clone(),
		_ => Value::obj(Vec::<(&str, Value)>::new()),
	};
	for (k, v) in patch.as_obj().unwrap_or(&[]) {
		let value = if v.as_obj().is_some() { merge(next.get(k), v) } else { v.clone() };
		next.set(k, value);
	}
	next
}

/// The stage fields `normalizeStage` keeps, from a stage (merged with a set): `createSceneStage`'s rules for each.
pub fn normalize_stage(source: &Value) -> Vec<(&'static str, Value)> {
	let get = |k: &str| source.get(k);
	let text = |k: &str| match get(k) {
		Some(Value::Str(t)) => s(t),
		_ => s(""),
	};
	vec![
		("keyLight", create_key_light(get("keyLight"))),
		("environmentImage", match get("environmentImage") {
			Some(Value::Str(t)) if t.starts_with("data:image/") => s(t),
			_ => Value::Null,
		}),
		("environment", text("environment")),
		("style", text("style")),
		("floor", match get("floor") {
			Some(Value::Bool(b)) => Value::Bool(*b),
			_ => Value::Bool(true),
		}),
		("hasEnvSheet", Value::Bool(matches!(get("hasEnvSheet"), Some(Value::Bool(true))))),
		("shotAspect", match get("shotAspect") {
			Some(Value::Str(t)) if SHOT_ASPECTS.contains(&t.as_str()) => s(t),
			_ => s("16:9"),
		}),
		("cameraPresetId", match get("cameraPresetId") {
			Some(Value::Str(t)) if !t.is_empty() => s(t),
			_ => Value::Null,
		}),
		("sensorId", match get("sensorId").or(get("sensorFormat")) {
			Some(Value::Str(t)) if SENSOR_IDS.contains(&t.as_str()) => s(t),
			_ => s(DEFAULT_SENSOR),
		}),
		("lighting", normalize_lighting(get("lighting"))),
	]
}

/// One `stage(...)` line as the page's two tools take it: the recipe (`stage.applyLighting { preset, keep }`) and
/// the set (`stage.set`, in the page's nested form, `{ keyLight: { x }, lighting: { fog }, floor }`).
#[derive(Clone, Debug, PartialEq)]
pub struct StageSet {
	pub preset: Option<(String, Vec<String>)>,
	pub set: Value,
	pub line: u32,
}

/// The leaves of a set that the stage did not keep as given (a value the page's normalizer drops, as `hdr` of an
/// unknown id): (path, given, stored).
fn dropped(set: &Value, now: &Value, path: &str, out: &mut Vec<String>) {
	for (k, v) in set.as_obj().unwrap_or(&[]) {
		let at = if path.is_empty() { k.clone() } else { format!("{path}.{k}") };
		let stored = now.get(k).cloned().unwrap_or(Value::Null);
		if v.as_obj().is_some() {
			dropped(v, &stored, &at, out);
		} else if v.to_json() != stored.to_json() {
			out.push(format!("stage: {at} {} is not kept by the stage; it holds {}", v.to_json(), stored.to_json()));
		}
	}
}

/// The stage after the lines, in their order: each line's recipe first, then its set; returns the fields
/// `normalizeStage` writes (to be stored over the stage's own), whether any differs from the stage before, and a
/// note for each given value the stage did not keep (the page answers those as dropped paths).
pub fn apply_told(stage: &Value, sets: &[StageSet]) -> (Vec<(&'static str, Value)>, bool, Vec<String>) {
	let mut notes = Vec::new();
	let mut now = stage.clone();
	for one in sets {
		now = apply_one(&now, one);
		dropped(&one.set, &now, "", &mut notes);
	}
	let fields = normalize_stage(&now);
	let changed = fields.iter().any(|(k, v)| stage.get(k).map(|w| w.to_json()) != Some(v.to_json()));
	(fields, changed, notes)
}

fn apply_one(stage: &Value, one: &StageSet) -> Value {
	let mut now = stage.clone();
	if let Some((preset, keep)) = &one.preset {
		if let Some((lighting, key)) = apply_lighting_recipe(&now, preset, keep) {
			let mut merged = now.clone();
			merged.set("lighting", lighting);
			merged.set("keyLight", key);
			for (k, v) in normalize_stage(&merged) {
				now.set(k, v);
			}
		}
	}
	if one.set.as_obj().is_some_and(|o| !o.is_empty()) {
		let merged = merge(Some(&now), &one.set);
		for (k, v) in normalize_stage(&merged) {
			now.set(k, v);
		}
	}
	now
}

/// `apply_told` without the notes.
pub fn apply(stage: &Value, sets: &[StageSet]) -> (Vec<(&'static str, Value)>, bool) {
	let (fields, changed, _) = apply_told(stage, sets);
	(fields, changed)
}

/// The `stage(...)` line that writes this stage's fields again from the default stage, or none when they are the
/// default's (the listing of `inspect`): a recipe when the lighting names one, then each field that differs from
/// what the recipe (or the default stage) gives.
pub fn source_line(stage: &Value) -> Option<String> {
	let base = Value::obj(normalize_stage(&Value::obj(Vec::<(&str, Value)>::new())));
	let preset = stage.path(&["lighting", "preset"]).and_then(Value::as_str).filter(|p| *p != "studio").map(str::to_string);
	let from = match &preset {
		Some(p) => apply(&base, &[StageSet { preset: Some((p.clone(), vec![])), set: Value::Null, line: 0 }]).0,
		None => normalize_stage(&base),
	};
	let from = Value::obj(from);
	let mut args: Vec<String> = Vec::new();
	if let Some(p) = &preset {
		args.push(format!("preset=\"{p}\""));
	}
	let lit = |v: &Value| match v {
		Value::Null => "None".to_string(),
		Value::Bool(b) => if *b { "true".into() } else { "false".into() },
		Value::Num(x) => cc_doc::json::fmt_number(*x),
		other => other.to_json(),
	};
	let key_now = stage.get("keyLight");
	let key_from = from.get("keyLight");
	let k = |v: Option<&Value>, f: &str| v.and_then(|o| o.get(f)).cloned().unwrap_or(Value::Null);
	if ["x", "y", "z"].iter().any(|f| k(key_now, f).to_json() != k(key_from, f).to_json()) {
		args.push(format!("keyLight=({}, {}, {})", lit(&k(key_now, "x")), lit(&k(key_now, "y")), lit(&k(key_now, "z"))));
	}
	for f in ["intensity", "warmth", "color"] {
		if k(key_now, f).to_json() != k(key_from, f).to_json() {
			args.push(format!("{f}={}", lit(&k(key_now, f))));
		}
	}
	let l_now = stage.get("lighting");
	let l_from = from.get("lighting");
	for f in ["sky", "skyTop", "ambient", "hemiSky", "hemiGround", "fill", "fog", "exposure", "shadowSoftness", "envLight", "ao", "hdr", "hdrRotation", "hdrIntensity", "hdrBackground"] {
		if k(l_now, f).to_json() != k(l_from, f).to_json() {
			args.push(format!("{f}={}", lit(&k(l_now, f))));
		}
	}
	for f in ["floor", "environment", "style", "hasEnvSheet", "shotAspect", "cameraPresetId", "sensorId"] {
		let a = stage.get(f).cloned().unwrap_or(Value::Null);
		if a.to_json() != from.get(f).cloned().unwrap_or(Value::Null).to_json() {
			args.push(format!("{f}={}", lit(&a)));
		}
	}
	if stage.get("environmentImage").is_some_and(|v| !v.is_null()) {
		args.push("# environmentImage: a picture the script does not hold".to_string());
	}
	if args.is_empty() {
		return None;
	}
	let comment = args.iter().position(|a| a.starts_with('#'));
	let tail = comment.map(|i| format!("  {}", args.remove(i))).unwrap_or_default();
	if args.is_empty() {
		return None;
	}
	Some(format!("stage({}){tail}", args.join(", ")))
}

/// What the eval tells of the stage after a `stage(...)` line (rule 6): the look the pictures now draw, read back
/// from the stored fields.
pub fn told(stage: &Value) -> String {
	let num = |v: Option<&Value>| v.and_then(Value::as_f64).map(cc_doc::json::fmt_number).unwrap_or_else(|| "?".into());
	let text = |v: Option<&Value>| match v {
		Some(Value::Str(t)) => t.clone(),
		_ => "none".into(),
	};
	let l = stage.get("lighting");
	let k = stage.get("keyLight");
	let lg = |f: &str| l.and_then(|l| l.get(f));
	let kg = |f: &str| k.and_then(|k| k.get(f));
	let mut out = format!(
		"stage: lighting {}; key light at ({}, {}, {}), intensity {}, colour {} (warmth {}); sky {} over {}, ambient {}, fill {}, fog {}, exposure {}, shadow softness {}, environment light {}, occlusion {}",
		text(lg("preset")),
		num(kg("x")),
		num(kg("y")),
		num(kg("z")),
		num(kg("intensity")),
		text(kg("color")),
		num(kg("warmth")),
		text(lg("skyTop")),
		text(lg("sky")),
		num(lg("ambient")),
		num(lg("fill")),
		num(lg("fog")),
		num(lg("exposure")),
		num(lg("shadowSoftness")),
		num(lg("envLight")),
		num(lg("ao")),
	);
	if let Some(Value::Str(h)) = lg("hdr") {
		out.push_str(&format!("; HDR {h} turned {}, intensity {}, {}", num(lg("hdrRotation")), num(lg("hdrIntensity")), if lg("hdrBackground").and_then(Value::as_bool) == Some(false) { "light only" } else { "as the backdrop" }));
	}
	if stage.get("floor").and_then(Value::as_bool) == Some(false) {
		out.push_str("; no floor");
	}
	out
}
