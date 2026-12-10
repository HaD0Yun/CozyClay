//! `src/light-blockers.js`, translated: a practical light inside a record that casts shadows lights almost nothing,
//! and the receipt of the edit that placed, switched or moved either of them says so. The rule itself
//! (`blockedLights`: the record's own frame, the primitive shapes, the casters) is cc-gpu's lights.rs port of this
//! module, which the GPU draw already reads; this module adds the receipt text, and `withShadowCapWarnings` of
//! object-look.js that it wraps.

use cc_doc::json::Value;
use cc_gpu::lights::{blocked_lights, practical_shadows};

const PRACTICAL_LIGHT_CAP: usize = 16;
const PRACTICAL_SHADOW_CAP: usize = 4;
const MAX_WARNINGS: usize = 4;

fn units(s: &str) -> usize {
	s.encode_utf16().count()
}
fn id_text(v: &Value) -> String {
	match v {
		Value::Str(s) => s.clone(),
		other => super::scene_objects::js_trim(&other.to_json()).to_string(),
	}
}

/// blockedLights(objects): `[{ light, by }]` for every light that renders a shadow from inside a shadow-casting record.
pub fn blocked(objects: &[Value]) -> Value {
	Value::Arr(blocked_lights(objects).into_iter().map(|(light, by)| Value::obj(vec![("light", light), ("by", by)])).collect())
}

/// object-look.js wholeIds(ids, room): as many whole ids as fit `room` characters, then how many more.
fn whole_ids(ids: &[String], room: usize) -> String {
	let (mut shown, mut length) = (0, 0);
	while shown < ids.len() && length + units(&ids[shown]) + 2 <= room {
		length += units(&ids[shown]) + 2;
		shown += 1;
	}
	let mut parts: Vec<String> = ids[..shown].to_vec();
	if shown < ids.len() {
		parts.push(format!("{} more", ids.len() - shown));
	}
	parts.join(", ")
}

fn warning(code: &str, id: Value, message: String) -> Value {
	Value::obj(vec![("code", Value::str(code)), ("id", id), ("message", Value::Str(message))])
}

/// object-look.js shadowCapWarnings(objects, ids): one per light past either cap that the edit touched.
fn shadow_cap_warnings(objects: &[Value], ids: &[Value]) -> Vec<Value> {
	let (casting, capped, unlit) = practical_shadows(objects);
	let casting: Vec<String> = casting.iter().map(id_text).collect();
	let mut out: Vec<Value> = unlit.into_iter().filter(|id| ids.contains(id)).map(|id| warning("LIGHT_CAP", id, format!("Lights nothing: only the first {PRACTICAL_LIGHT_CAP} shown lights are drawn."))).collect();
	out.extend(capped.into_iter().filter(|id| ids.contains(id)).map(|id| warning("SHADOW_CAP", id, format!("Renders without a shadow: only {PRACTICAL_SHADOW_CAP} lights cast shadows ({}).", whole_ids(&casting, 56)))));
	out.truncate(4);
	out
}

fn with_warnings(result: &Value, extra: Vec<Value>) -> Value {
	let mut out = result.clone();
	let mut warnings: Vec<Value> = result.get("warnings").filter(|w| !w.is_null()).and_then(Value::as_arr).map(<[Value]>::to_vec).unwrap_or_default();
	warnings.extend(extra);
	out.set("warnings", Value::Arr(warnings));
	out
}

/// object-look.js withShadowCapWarnings(result, objects); None is the same result.
fn with_shadow_cap_warnings(result: &Value, objects: &[Value]) -> Option<Value> {
	let ids = result.get("affectedIds").and_then(Value::as_arr).unwrap_or(&[]);
	let warnings = shadow_cap_warnings(objects, ids);
	(!warnings.is_empty()).then(|| with_warnings(result, warnings))
}

/// `label(object)`: the name and id, or the id.
fn label(object: &Value) -> String {
	let id = object.get("id").map(id_text).unwrap_or_else(|| "undefined".into());
	match object.get("name").and_then(Value::as_str) {
		Some(name) if !name.is_empty() && Some(name) != object.get("id").and_then(Value::as_str) => {
			let mut used = 0;
			let short: String = name.chars().take_while(|c| {
				used += c.len_utf16();
				used <= 24
			}).collect();
			format!("{short} ({id})")
		}
		_ => id,
	}
}

fn blocked_warning(light: &Value, by: &Value) -> Value {
	let message: Vec<char> = format!("Blocked: inside {}, which casts shadows, so it lights almost nothing. Move it out or set shadow false.", label(by)).chars().collect();
	let text = if message.len() > 120 { format!("{}…", message[..119].iter().collect::<String>()) } else { message.iter().collect() };
	warning("LIGHT_BLOCKED", light.get("id").cloned().unwrap_or(Value::Null), text)
}

/// withLightWarnings(result, objects): the shadow-cap warnings and a LIGHT_BLOCKED warning per blocked light whose
/// light or blocker the edit touched. None is the same result.
pub fn with_light_warnings(result: &Value, objects: &[Value]) -> Option<Value> {
	let capped = with_shadow_cap_warnings(result, objects);
	let ids = result.get("affectedIds").and_then(Value::as_arr).unwrap_or(&[]);
	let touched = |v: Option<&Value>| v.is_some_and(|id| ids.contains(id));
	let blocked: Vec<Value> = blocked_lights(objects).into_iter().filter(|(light, by)| touched(light.get("id")) || touched(by.get("id"))).take(MAX_WARNINGS).map(|(light, by)| blocked_warning(&light, &by)).collect();
	if blocked.is_empty() {
		return capped;
	}
	Some(with_warnings(capped.as_ref().unwrap_or(result), blocked))
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn a_spot_inside_a_cube_is_told() {
		let objects = parse(r#"[{"id":"lamp","name":"Lamp","renderer":"light","x":0,"y":0.5,"z":0,"light":{"type":"spot","shadow":true}},{"id":"box","name":"Box","renderer":"cube","x":0,"y":0,"z":0,"rot":0,"rotX":0,"rotZ":0,"scaleX":1,"scaleY":1,"scaleZ":1,"footprint":{"width":1,"depth":1},"height":1}]"#).unwrap();
		let objects = objects.as_arr().unwrap();
		assert_eq!(blocked(objects).as_arr().unwrap().len(), 1);
		let result = parse(r#"{"ok":true,"affectedIds":["box"]}"#).unwrap();
		let told = with_light_warnings(&result, objects).unwrap();
		assert_eq!(told.get("warnings").unwrap().to_json(), r#"[{"code":"LIGHT_BLOCKED","id":"lamp","message":"Blocked: inside Box (box), which casts shadows, so it lights almost nothing. Move it out or set shadow false."}]"#);
		assert!(with_light_warnings(&parse(r#"{"affectedIds":["other"]}"#).unwrap(), objects).is_none());
	}

	#[test]
	fn whole_ids_never_cut_an_id() {
		let ids: Vec<String> = ["aaaa", "bbbb", "cccc"].iter().map(|s| s.to_string()).collect();
		assert_eq!(whole_ids(&ids, 13), "aaaa, bbbb, 1 more");
	}
}
