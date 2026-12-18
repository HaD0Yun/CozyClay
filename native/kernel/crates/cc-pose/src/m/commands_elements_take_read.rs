//! Port of `src/commands/elements/take-read.js` (55 lines at a72278a3), lane tr-cast, with what it runs of
//! `src/domains/motion/spec-id.js` (`specIdOf`) and `src/domains/motion/take-source.js` (`savedTakeSource`, ported in
//! `domains_motion_take_source.rs`): how a document read answers a take.
//!
//! A take's source (its spec, placement and the scene boxes it was compiled against) runs to ~110k characters a
//! character, and a document read carried it in full wherever a take sits: motion (as take and fullTake), the cast and
//! stage (motionTake) and every saved scene. A read answers the take's specId instead; a character named in ids also
//! gets its spec and placement, never the scene boxes. The texts below are read by a model: they are the JS's, byte for
//! byte. The page asks these through the viewport module (`cast.readTake` ... `cast.withLiveTakes`, cc-viewport cast.rs).
use super::domains_motion_take_source::saved_take_source;
use super::motion3_compiler_skeleton::tval_of_json;
use super::motion3_take_edit::js;
use cc_doc::json::{fmt_number, Value};

const LEFT_OUT: &str = "left out of this read: name this character in ids for its spec and placement";

/// JS truthiness of a JSON value.
fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}

/// `${value}` of a JSON value (undefined where it is missing).
fn text(v: Option<&Value>) -> String {
	match v {
		None => "undefined".into(),
		Some(Value::Null) => "null".into(),
		Some(Value::Bool(b)) => b.to_string(),
		Some(Value::Num(n)) => if n.is_finite() { fmt_number(*n) } else if n.is_nan() { "NaN".into() } else if *n > 0.0 { "Infinity".into() } else { "-Infinity".into() },
		Some(Value::Str(s)) => s.clone(),
		Some(Value::Arr(a)) => a.iter().map(|x| if x.is_null() { String::new() } else { text(Some(x)) }).collect::<Vec<_>>().join(","),
		Some(Value::Obj(_)) => "[object Object]".into(),
	}
}

/// spec-id.js `canonical(v)`: JSON with object keys sorted (UTF-16 order) at every level; arrays keep their order.
fn canonical(v: Option<&Value>, out: &mut String) {
	match v {
		None => out.push_str("null"),
		Some(Value::Arr(a)) => {
			out.push('[');
			for (i, x) in a.iter().enumerate() {
				if i > 0 {
					out.push(',');
				}
				canonical(Some(x), out);
			}
			out.push(']');
		}
		Some(Value::Obj(fields)) => {
			let mut keys: Vec<&(String, Value)> = fields.iter().collect();
			keys.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
			out.push('{');
			for (i, (k, x)) in keys.into_iter().enumerate() {
				if i > 0 {
					out.push(',');
				}
				out.push_str(&Value::Str(k.clone()).to_json());
				out.push(':');
				canonical(Some(x), out);
			}
			out.push('}');
		}
		Some(x) => out.push_str(&x.to_json()),
	}
}

/// spec-id.js `specIdOf(spec)`: "spec-" + the first 12 hex digits of the FNV-1a 64-bit hash of the canonical JSON.
pub fn spec_id_of(spec: Option<&Value>) -> String {
	let mut c = String::new();
	canonical(spec, &mut c);
	let mut h: u64 = 0xcbf29ce484222325;
	for byte in c.bytes() {
		h = (h ^ byte as u64).wrapping_mul(0x100000001b3);
	}
	format!("spec-{}", &format!("{h:016x}")[..12])
}

/// `leftOutScene(scene)`.
fn left_out_scene(scene: Option<&Value>) -> Value {
	let n = match scene.and_then(|s| s.get("objects")) {
		Some(Value::Obj(f)) => f.len(),
		Some(Value::Arr(a)) => a.len(),
		Some(Value::Str(s)) => s.encode_utf16().count(),
		_ => 0,
	};
	Value::Str(format!("left out (the {n} scene objects it was compiled against)"))
}

/// `leanSpec(spec)`: a raw take's spec with its encoded track (and the motion writer's scene and spec) named, not
/// carried. None stays None (undefined).
fn lean_spec(spec: Option<&Value>) -> Option<Value> {
	let spec = spec?;
	let raw = spec.get("raw");
	if !truthy(raw) {
		return Some(spec.clone());
	}
	let mut out = spec.clone();
	let size = raw.unwrap().to_json().encode_utf16().count();
	out.set("raw", Value::Str(format!("left out (the encoded track of {} frames, {size} characters)", text(raw.unwrap().get("frames")))));
	if truthy(spec.get("lowvis")) {
		out.set("lowvis", Value::Str(format!("left out (the scene and spec of motion {}, kept with this take for the motion tool)", text(spec.get("lowvis").unwrap().get("name")))));
	}
	Some(out)
}

/// `{ ...a, key: value }` where `value` may be undefined (None: the key is not written, an existing one dropped).
fn put(out: &mut Value, key: &str, value: Option<Value>) {
	match value {
		Some(v) => out.set(key, v),
		None => {
			out.remove(key);
		}
	}
}

/// The fields of `v` but `drop` (an object rest); a value that is not an object answers none.
fn rest(v: &Value, drop: &[&str]) -> Vec<(String, Value)> {
	v.as_obj().map(|f| f.iter().filter(|(k, _)| !drop.contains(&k.as_str())).cloned().collect()).unwrap_or_default()
}

/// `readSource(source, named)`: a take source ({ schema, rig, spec, placement, scene, ... }) as a read answers it.
fn read_source(source: &Value, named: bool) -> Value {
	let spec_id = Value::Str(spec_id_of(source.get("spec")));
	if !named {
		let mut out = Value::obj(vec![("specId", spec_id)]);
		if let Some(frames) = source.get("spec").and_then(|s| s.get("frames")) {
			out.set("frames", frames.clone());
		}
		if truthy(source.get("takeId")) {
			out.set("takeId", source.get("takeId").unwrap().clone());
		}
		if truthy(source.get("edit")) {
			out.set("edit", source.get("edit").unwrap().clone());
		}
		out.set("spec", Value::str(LEFT_OUT));
		return out;
	}
	let mut out = Value::obj(vec![("specId", spec_id)]);
	for (k, v) in rest(source, &["scene", "spec"]) {
		out.set(&k, v);
	}
	put(&mut out, "spec", lean_spec(source.get("spec")));
	out.set("scene", left_out_scene(source.get("scene")));
	out
}

/// `readTake(take, named)`: a motion layer's take descriptor, its source read as above.
pub fn read_take(take: &Value, named: bool) -> Value {
	let Some(source) = take.get("source").filter(|s| truthy(Some(s))) else { return take.clone() };
	let spec_id = Value::Str(spec_id_of(source.get("spec")));
	let mut out = Value::obj(rest(take, &["source"]));
	out.set("specId", spec_id);
	if !named {
		out.set("source", Value::str(LEFT_OUT));
		return out;
	}
	let mut kept = Value::obj(rest(source, &["scene", "spec"]));
	put(&mut kept, "spec", lean_spec(source.get("spec")));
	kept.set("scene", left_out_scene(source.get("scene")));
	out.set("source", kept);
	out
}

/// `readCastTakes(characters, named)`: cast rows with their saved takes (motionTake) read as above.
pub fn read_cast_takes(characters: &Value, named: &dyn Fn(Option<&Value>) -> bool) -> Value {
	let Some(rows) = characters.as_arr() else { return characters.clone() };
	Value::Arr(
		rows.iter()
			.map(|row| {
				let take = row.get("motionTake");
				if !truthy(take.and_then(|t| t.get("spec"))) {
					return row.clone();
				}
				let mut out = row.clone();
				out.set("motionTake", read_source(take.unwrap(), named(row.get("id"))));
				out
			})
			.collect(),
	)
}

/// `readStage(stage, named)`: its cast's takes read as above, without the file's mark of the body its characters'
/// scales are stored for (figureBody).
pub fn read_stage(stage: &Value, named: &dyn Fn(Option<&Value>) -> bool) -> Value {
	let fields: Vec<(String, Value)> = match stage {
		Value::Obj(_) => rest(stage, &["figureBody"]),
		// an array is an object to `typeof`: its rest is its entries by index
		Value::Arr(a) => a.iter().enumerate().map(|(i, v)| (i.to_string(), v.clone())).collect(),
		_ => return stage.clone(),
	};
	let mut out = Value::Obj(fields);
	if truthy(out.get("characters")) {
		let cast = read_cast_takes(out.get("characters").unwrap(), named);
		out.set("characters", cast);
	}
	out
}

/// `withLiveTakes(document)`'s new cast rows: each carries the take the motion owner holds now (savedTakeSource of
/// the motion row of its id, else null). None where the document's characters or motion is not an array (the JS
/// answers the document as it is).
pub fn with_live_takes(characters: Option<&Value>, motion: Option<&Value>) -> Option<Value> {
	let (Some(rows), Some(motion)) = (characters.and_then(Value::as_arr), motion.and_then(Value::as_arr)) else { return None };
	// new Map(motion.map(row => [row.id, savedTakeSource(row.take)])): a later row of the same id wins
	let mut takes: Vec<(Value, Value)> = Vec::new();
	for row in motion {
		let id = row.get("id").cloned().unwrap_or(Value::Null);
		let saved = js::to_value(&saved_take_source(&tval_of_json(row.get("take").unwrap_or(&Value::Null))));
		match takes.iter_mut().find(|(k, _)| *k == id) {
			Some(slot) => slot.1 = saved,
			None => takes.push((id, saved)),
		}
	}
	Some(Value::Arr(
		rows.iter()
			.map(|row| {
				let id = row.get("id").cloned().unwrap_or(Value::Null);
				let take = takes.iter().find(|(k, _)| *k == id).map(|(_, v)| v.clone()).unwrap_or(Value::Null);
				let mut out = row.clone();
				out.set("motionTake", take);
				out
			})
			.collect(),
	))
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	// expected values: the JS (take-read.js, spec-id.js, take-source.js) run once in Node on the same inputs
	#[test]
	fn spec_ids_as_the_js() {
		assert_eq!(spec_id_of(None), "spec-5b9bc4ba5281");
		assert_eq!(spec_id_of(Some(&parse(r#"{"b":1,"a":[1,"x",null],"c":{"z":true,"y":0.5}}"#).unwrap())), "spec-261a302df3c9");
	}

	#[test]
	fn reads_as_the_js() {
		let take = parse(r#"{"studioTakeId":"t1","source":{"schema":"s","spec":{"frames":48,"raw":{"frames":48,"data":"AAAA"},"lowvis":{"name":"walk"}},"placement":{"x":1},"scene":{"objects":{"a":1,"b":2}},"takeId":"k"},"frames":48}"#).unwrap();
		assert_eq!(read_take(&take, false).to_json(), r#"{"studioTakeId":"t1","frames":48,"specId":"spec-943d7801d4a8","source":"left out of this read: name this character in ids for its spec and placement"}"#);
		assert_eq!(read_take(&take, true).to_json(), r#"{"studioTakeId":"t1","frames":48,"specId":"spec-943d7801d4a8","source":{"schema":"s","placement":{"x":1},"takeId":"k","spec":{"frames":48,"raw":"left out (the encoded track of 48 frames, 27 characters)","lowvis":"left out (the scene and spec of motion walk, kept with this take for the motion tool)"},"scene":"left out (the 2 scene objects it was compiled against)"}}"#);
		let stage = parse(r#"{"figureBody":0.9,"characters":[{"id":"a","motionTake":{"spec":{"frames":10},"takeId":"q","edit":[1],"scene":{}}},{"id":"b","motionTake":{"spec":{"frames":3},"rig":"x"}},{"id":"c"}]}"#).unwrap();
		let named = |id: Option<&Value>| id == Some(&Value::str("b"));
		assert_eq!(read_stage(&stage, &named).to_json(), r#"{"characters":[{"id":"a","motionTake":{"specId":"spec-68483a587821","frames":10,"takeId":"q","edit":[1],"spec":"left out of this read: name this character in ids for its spec and placement"}},{"id":"b","motionTake":{"specId":"spec-860c20742390","rig":"x","spec":{"frames":3},"scene":"left out (the 0 scene objects it was compiled against)"}},{"id":"c"}]}"#);
	}

	#[test]
	fn live_takes_as_the_js() {
		let cast = parse(r#"[{"id":"a","motionTake":{"old":1}},{"id":"b"}]"#).unwrap();
		let motion = parse(r#"[{"id":"a","take":{"source":{"spec":{"frames":2}},"studioTakeId":"t","edit":[3]}},{"id":"b","take":null}]"#).unwrap();
		assert_eq!(with_live_takes(Some(&cast), Some(&motion)).unwrap().to_json(), r#"[{"id":"a","motionTake":{"spec":{"frames":2},"takeId":"t","edit":[3]}},{"id":"b","motionTake":null}]"#);
		assert!(with_live_takes(Some(&cast), None).is_none());
	}
}
