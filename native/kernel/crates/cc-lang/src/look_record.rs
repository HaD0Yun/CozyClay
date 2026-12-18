//! The look fields any record keeps and the record of a practical light, as the page's object tools store them: a one
//! to one port of `normalizeObjectLight`, `normalizeObjectGlow` and `LIGHT_MENU_ENTRIES` (src/object-look.js),
//! `objectOpacity` and the `hidden` / `opacity` rows of `normalizeSceneObject` (src/scene-objects.js), and the row of
//! `createSceneObject("<type>-light")` once `object.set` has normalized it. Language lane `lang-span`: what the
//! words `light(...)` and `| set(...)` write (crate::run::look_words).

use cc_doc::Value;

use crate::effect_record::normalize_object_color;

/// The renderer every light record has.
pub const LIGHT_KIND: &str = "light";
/// `LIGHT_TYPES`.
pub const LIGHT_TYPES: [&str; 3] = ["point", "spot", "directional"];
/// `OBJECT_OPACITY_MIN`.
pub const OPACITY_MIN: f64 = 0.05;
/// `DIRECTIONAL_MAX`: a directional light's intensity is the stage key's unit.
pub const DIRECTIONAL_MAX: f64 = 4.0;
/// The ranges of the page's wire schema for `object.light` (studio-agent-protocol.js objectLight) and `object.glow`
/// (objectGlow): (field, min, max). A value outside is refused at its line, as `patch_elements` refuses it.
pub const LIGHT_LIMITS: [(&str, f64, f64); 5] = [("intensity", 0.0, 1000.0), ("range", 0.0, 100.0), ("angle", 1.0, 89.0), ("softness", 0.0, 1.0), ("flicker", 0.0, 1.0)];
pub const GLOW_LIMITS: [(&str, f64, f64); 2] = [("intensity", 0.0, 20.0), ("halo", 0.0, 4.0)];

/// `LIGHT_DEFAULTS[type]`: color, intensity, range, angle, softness, shadow.
fn defaults(kind: &str) -> (&'static str, f64, f64, f64, f64, bool) {
	match kind {
		"spot" => ("#ffe0b2", 40.0, 0.0, 30.0, 0.3, true),
		"directional" => ("#fff4e0", 1.0, 0.0, 30.0, 0.3, true),
		_ => ("#ffc787", 5.0, 0.0, 30.0, 0.3, false),
	}
}
/// `LIGHT_MENU_ENTRIES`: the record colour and the height a fresh one hangs at (`placeY`).
pub fn menu_entry(kind: &str) -> (&'static str, f64) {
	match kind {
		"spot" => ("#ffe0b2", 3.0),
		"directional" => ("#fff4e0", 6.0),
		_ => ("#ffc787", 1.5),
	}
}
const GLOW_DEFAULT: (&str, f64, f64) = ("#ff9a3c", 4.0, 1.5);

fn n(v: f64) -> Value {
	Value::Num(v)
}
/// object-look.js `finite(value, fallback, min, max)`: a number or a numeric text, clamped; else the fallback.
fn finite(v: Option<&Value>, fallback: f64, min: f64, max: f64) -> f64 {
	let x = match v {
		Some(Value::Num(x)) => *x,
		Some(Value::Str(t)) => {
			let t = t.trim();
			if t.is_empty() {
				0.0
			} else {
				t.parse::<f64>().unwrap_or(f64::NAN)
			}
		}
		_ => f64::NAN,
	};
	if x.is_finite() {
		min.max(max.min(x))
	} else {
		fallback
	}
}
fn hex(v: Option<&Value>, fallback: &str) -> Value {
	Value::str(normalize_object_color(v).unwrap_or_else(|| fallback.to_string()))
}
/// object-look.js `point(value)`.
fn point(v: Option<&Value>) -> Option<Value> {
	let v = v.filter(|v| v.as_obj().is_some())?;
	let k = |key: &str| match v.get(key) {
		Some(Value::Num(x)) if x.is_finite() => Some(*x),
		Some(Value::Str(t)) => t.trim().parse::<f64>().ok().filter(|x| x.is_finite()),
		_ => None,
	};
	Some(Value::obj(vec![("x", n(k("x")?)), ("y", n(k("y")?)), ("z", n(k("z")?))]))
}
/// object-look.js `aimOf(value)`: `{ id }` of a record the light turns to, or a world point; both: the member
/// written last.
fn aim_of(v: Option<&Value>) -> Value {
	let id = match v.and_then(|v| v.get("id")) {
		Some(Value::Str(t)) if !t.is_empty() && t.chars().count() <= 80 => Some(Value::obj(vec![("id", Value::str(t.as_str()))])),
		_ => None,
	};
	let at = point(v);
	match (id, at) {
		(Some(id), Some(at)) => {
			if v.and_then(Value::as_obj).and_then(|o| o.last()).map(|(k, _)| k.as_str()) == Some("id") {
				id
			} else {
				at
			}
		}
		(Some(id), None) => id,
		(None, Some(at)) => at,
		(None, None) => Value::Null,
	}
}

/// `normalizeObjectLight(value, typeHint)`.
pub fn normalize_light(value: Option<&Value>, type_hint: &str) -> Value {
	let source = value.filter(|v| v.as_obj().is_some());
	let get = |k: &str| source.and_then(|o| o.get(k));
	let kind = match get("type").and_then(Value::as_str) {
		Some(t) if LIGHT_TYPES.contains(&t) => t,
		_ if LIGHT_TYPES.contains(&type_hint) => type_hint,
		_ => "point",
	};
	let (color, intensity, range, angle, softness, shadow) = defaults(kind);
	Value::obj(vec![
		("type", Value::str(kind)),
		("color", hex(get("color"), color)),
		("intensity", n(finite(get("intensity"), intensity, 0.0, if kind == "directional" { DIRECTIONAL_MAX } else { 1000.0 }))),
		("range", n(finite(get("range"), range, 0.0, 100.0))),
		("angle", n(finite(get("angle"), angle, 1.0, 89.0))),
		("softness", n(finite(get("softness"), softness, 0.0, 1.0))),
		("shadow", Value::Bool(match get("shadow") {
			Some(Value::Bool(b)) => *b,
			_ => shadow,
		})),
		("flicker", n(finite(get("flicker"), 0.0, 0.0, 1.0))),
		("aim", aim_of(get("aim"))),
	])
}

/// `normalizeObjectGlow(value)`: `{ color, intensity, halo }`, or none.
pub fn normalize_glow(value: Option<&Value>) -> Option<Value> {
	let v = value.filter(|v| v.as_obj().is_some())?;
	Some(Value::obj(vec![
		("color", hex(v.get("color"), GLOW_DEFAULT.0)),
		("intensity", n(finite(v.get("intensity"), GLOW_DEFAULT.1, 0.0, 20.0))),
		("halo", n(finite(v.get("halo"), GLOW_DEFAULT.2, 0.0, 4.0))),
	]))
}

/// `objectOpacity(value)`.
pub fn object_opacity(v: Option<&Value>) -> f64 {
	finite(v, 1.0, OPACITY_MIN, 1.0)
}

/// The row of a light as `createSceneObject("<type>-light")` then `object.set` (normalizeSceneObject) leave it:
/// `light` is the record's light before the set's own fields are merged over it (`normalizeObjectLight` of the
/// merged value).
pub fn light_row(id: &str, name: &str, kind: &str, at: [f64; 3], rot: [f64; 3], given: &Value) -> Value {
	let (color, _) = menu_entry(kind);
	let base = normalize_light(None, kind);
	let merged = crate::stage_record::merge(Some(&base), given);
	Value::obj(vec![
		("id", Value::str(id)),
		("name", Value::str(name)),
		("renderer", Value::str(LIGHT_KIND)),
		("x", n(at[0])),
		("y", n(at[1])),
		("z", n(at[2])),
		("rot", n(rot[1])),
		("rotX", n(rot[0])),
		("rotZ", n(rot[2])),
		("scaleX", n(1.0)),
		("scaleY", n(1.0)),
		("scaleZ", n(1.0)),
		("path", Value::Null),
		("color", Value::str(color)),
		("parent", Value::Null),
		("attach", Value::Null),
		("hidden", Value::Bool(false)),
		("footprint", Value::obj(vec![("width", n(0.0)), ("depth", n(0.0))])),
		("height", n(0.0)),
		("supportY", n(0.0)),
		("light", normalize_light(Some(&merged), kind)),
	])
}

/// The light a set merges over a record's own, normalized (object.set `light`), with the record's type.
pub fn set_light(row: &mut Value, given: &Value) {
	let before = row.get("light").cloned().unwrap_or(Value::Null);
	let hint = before.get("type").and_then(Value::as_str).unwrap_or("point").to_string();
	let merged = crate::stage_record::merge(Some(&before), given);
	row.set("light", normalize_light(Some(&merged), &hint));
}

fn insert_at(row: &mut Value, key: &str, value: Value, before_keys: &[&str], after_key: Option<&str>) {
	let Value::Obj(fields) = row else { return };
	if let Some(slot) = fields.iter_mut().find(|(k, _)| k == key) {
		slot.1 = value;
		return;
	}
	let at = match after_key.and_then(|a| fields.iter().position(|(k, _)| k == a)) {
		Some(i) => i + 1,
		None => fields.iter().position(|(k, _)| before_keys.contains(&k.as_str())).unwrap_or(fields.len()),
	};
	fields.insert(at, (key.to_string(), value));
}

/// The look a script's `set(...)` gives a record, written as `object.set { hidden, opacity, glow }` then
/// `normalizeSceneObject` leave the row: `hidden` true only when set, `opacity` only below 1 (right after `hidden`),
/// `glow` only when it has one (after the record's own fields, before `effect`, `text` and `made`). `look` is the
/// set's patch in the page's form, the sets of one declaration merged in order; with none, the row is as written.
pub fn apply_look(row: &mut Value, look: &Value) {
	let get = |k: &str| look.get(k);
	row.set("hidden", Value::Bool(matches!(get("hidden"), Some(Value::Bool(true)))));
	let opacity = object_opacity(get("opacity"));
	if opacity < 1.0 {
		insert_at(row, "opacity", n(opacity), &[], Some("hidden"));
	} else {
		row.remove("opacity");
	}
	match normalize_glow(get("glow")) {
		Some(glow) => insert_at(row, "glow", glow, &["showOnlyInTake", "material", "finish", "effect", "text", "made"], None),
		None => {
			row.remove("glow");
		}
	}
}

/// The look a record written again gets: each of `hidden`, `opacity` and `glow` the script says now (`look`) or said
/// at the earlier eval (`before`) is the script's (a field it no longer says goes back to the default); any other is
/// kept as the record holds it (`old`), so a look the page gave a record stays when the script moves or reshapes it,
/// as `object.set` changes only the fields it is given; a glow said over a glow the page gave merges over it.
pub fn kept_look(look: &Value, before: &Value, old: &Value) -> Value {
	let mut fields = Vec::new();
	for key in ["hidden", "opacity", "glow"] {
		let said = look.get(key).is_some() || before.get(key).is_some();
		let v = if said { look.get(key).cloned() } else { old.get(key).cloned() };
		// a glow the script says over one the page gave merges member by member, as object.set merges a glow over
		// the record's own
		let v = match (key, v, old.get(key)) {
			("glow", Some(now), Some(had)) if before.get(key).is_none() && now.as_obj().is_some() && had.as_obj().is_some() => Some(crate::stage_record::merge(Some(had), &now)),
			(_, v, _) => v,
		};
		if let Some(v) = v {
			fields.push((key, v));
		}
	}
	Value::obj(fields)
}

/// `apply_look` on a record written again in place: nothing changes when the script says no look now and said none
/// before (the record keeps what it holds, as before the set word).
pub fn apply_look_again(row: &mut Value, look: &Value, before: &Value) {
	if look.is_null() && before.is_null() {
		return;
	}
	let kept = kept_look(look, before, row);
	apply_look(row, &kept);
}

/// What the eval tells of a record's look that the kernel's pictures do not draw (rule 7): a see-through record is
/// stored as the page stores it, but the kernel's picture chain draws it solid (it does not read `opacity`;
/// src/pose-fade.js `applyPoseFade` of the record's own opacity is not ported there). None when nothing is to say.
pub fn look_told(name: &str, row: &Value) -> Option<String> {
	let o = row.get("opacity").and_then(Value::as_f64).filter(|o| *o < 1.0)?;
	Some(format!("{name}: opacity {} is stored as the Studio stores it; the kernel's shot pictures, sheets and videos draw it solid (they do not read a record's opacity)", cc_doc::json::fmt_number(o)))
}
