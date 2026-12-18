//! src/motion3/describe.js. C9. motion.describe { topic, name? }: the spec's schema, a valid example and notes. The
//! field lists come from schema/fields.rs, their types from schema/types.rs, channels from compiler/vocab.rs, FIX_KEYS
//! from fix/index.rs, the skills from skills/index.rs and skills/info.rs; examples and notes from schema/topics.rs.
//! Every answer fits DESCRIBE_BUDGET.
//!   topic "essentials"          { topic, types: { <topic or shared shape>: type line }, skills: [{ name, args (type
//!                               line), needs, frames, adds }], notes } (the lines of MEANT parts carry each field's
//!                               meaning; SHALLOW topics name their parts only)
//!   other topic                 { topic, schema (JSON Schema 2020-12 fragment), example, notes }
//!   topic "skills"              { topic, skills: [{ name, args, needs, frames, adds }] }
//!   topic "skills", name        { topic, name, schema (the skill's args), example (a use entry), notes }
//!   topic "examples"            { topic, examples: [{ name, scene, spec }], notes }
//! motion.describe { topics: [{ topic, name? }] } (describeMany): { topics: [those answers, in order], more?: [the asks
//! that did not fit] }, so a request's topics cost one call.
//!
//! SKILL_INFO (skills/info.rs) is built from a skills host; the caller passes it in (`info`, skill_info(host)).
use super::compiler::vocab::{channel_docs, channel_family, did_you_mean, is_map_channel, is_num_channel, is_vec_channel, map_channels, num_channels, range_of, vec_channels, FINGER_PRESETS, SKILL_CHANNELS};
use super::edit_vals::{entries, get, text};
use super::fix::index::FIX_KEYS;
use super::schema::brief::{brief_type, Opts};
use super::schema::fields::{ANCHOR_FIELDS, CHECK_ENTRY_FIELDS, CHECK_FIELDS, DESCRIBE_TOPICS, FIT_FIELDS, GOAL_FIELDS, KEY_FIELDS, OBJECT_FIELDS, PROBE_FIELDS, PROP_FIELDS, REF_KINDS, SPEC_FIELDS, USE_FIELDS, WALK_FIELDS};
use super::schema::spec_examples::{spec_examples, EXAMPLE_NOTES};
use super::schema::topics::{examples, notes_value};
use super::schema::types as ty;
use super::skills::index::skill_names;
use cc_doc::json::Value;

/// Bytes of JSON a describe answer may take: the 8 KiB receipt minus 768 B for a describe receipt's head (569 B in a
/// live Studio receipt: ids, host, revision, summary; no readback, it changes nothing).
pub const DESCRIBE_BUDGET: usize = 8192 - 768;

type R<T> = Result<T, String>;

fn bad<T>(msg: String) -> R<T> {
	Err(format!("MOTION_SPEC_INVALID: {msg}"))
}
fn s(x: &str) -> Value {
	Value::str(x)
}
fn strs<S: AsRef<str>>(v: &[S]) -> Value {
	Value::Arr(v.iter().map(|x| Value::str(x.as_ref())).collect())
}
fn type_of(types: &Value, f: &str, table: &str) -> R<Value> {
	match types.get(f) {
		Some(t) if !t.is_null() => Ok(t.clone()),
		_ => bad(format!("describe: {table}.{f} has no type in schema/types.js")),
	}
}
fn fields_of<'a>(table: &'a [(&str, &[&'a str])], name: &str) -> Option<&'a [&'a str]> {
	table.iter().find(|(k, _)| *k == name).map(|(_, f)| *f)
}

/// `objectOf(fields, types, table, required)`: { type: object } with exactly `fields`, each typed from `types`.
fn object_of<S: AsRef<str>>(fields: &[S], types: &Value, table: &str, required: &[&str]) -> R<Value> {
	let mut props = Vec::new();
	for f in fields {
		let f = f.as_ref();
		props.push((f.to_string(), type_of(types, f, table)?));
	}
	let mut o = vec![("type", s("object")), ("properties", Value::Obj(props))];
	if !required.is_empty() {
		o.push(("required", strs(required)));
	}
	o.push(("additionalProperties", Value::Bool(false)));
	Ok(Value::obj(o))
}
fn list_of(items: Value, extra: Vec<(&str, Value)>) -> Value {
	let mut o = vec![("type", s("array")), ("items", items)];
	o.extend(extra);
	Value::obj(o)
}
fn one_of_required(names: &[&str]) -> Vec<(String, Value)> {
	vec![("oneOf".into(), Value::Arr(names.iter().map(|n| Value::obj(vec![("required", strs(&[*n]))])).collect()))]
}
/// `{ ...a, ...b }` of two objects.
fn spread(a: &Value, b: &[(String, Value)]) -> Value {
	let mut out = a.clone();
	for (k, v) in b {
		out.set(k, v.clone());
	}
	out
}
/// `{ ...a, ...b }` of two type tables.
fn merged(a: &Value, b: &Value) -> Value {
	spread(a, entries(b))
}

/// LOCAL_DEFS: the shared shapes describe adds to DEFS.
fn local_def(name: &str) -> Option<R<Value>> {
	Some(match name {
		"key" => object_of(&KEY_FIELDS, &ty::key_types(), "key", &["f", "set"]),
		"use" => object_of(&USE_FIELDS, &ty::use_types(), "use", &["skill", "f0"]).map(|mut o| {
			if let Some(p) = o.get_mut("properties") {
				p.set("skill", Value::obj(vec![("enum", strs(&skill_names()))]));
			}
			o
		}),
		"walk" => object_of(&WALK_FIELDS, &ty::walk_types(), "generators[i]", &["type", "f0"]),
		_ => return None,
	})
}

/// `rooted(schema)`: the schema with $schema and the $defs it (transitively) refers to.
fn rooted(schema: Value) -> R<Value> {
	let mut all: Vec<String> = entries(&ty::defs()).iter().map(|(k, _)| k.clone()).collect();
	for n in ["key", "use", "walk"] {
		if !all.iter().any(|k| k == n) {
			all.push(n.to_string());
		}
	}
	let defs_table = ty::defs();
	let mut defs: Vec<(String, Value)> = Vec::new();
	let mut more = true;
	while more {
		more = false;
		let json = Value::Arr(vec![schema.clone(), Value::Obj(defs.clone())]).to_json();
		for name in &all {
			if defs.iter().any(|(k, _)| k == name) || !json.contains(&format!("\"#/$defs/{name}\"")) {
				continue;
			}
			let d = match local_def(name) {
				Some(d) => d?,
				None => defs_table.get(name).cloned().unwrap_or(Value::Null),
			};
			defs.push((name.clone(), d));
			more = true;
		}
	}
	let mut o = Value::obj(vec![("$schema", s("https://json-schema.org/draft/2020-12/schema"))]);
	for (k, v) in entries(&schema) {
		o.set(k, v.clone());
	}
	if !defs.is_empty() {
		o.set("$defs", Value::Obj(defs));
	}
	Ok(o)
}

/// The channel's twin "_l" name of an "_r" channel, when the twin is a channel.
fn channel_schema(ch: &str) -> R<Value> {
	let twin = match ch.strip_suffix("_r") {
		Some(base) => format!("{base}_l"),
		None => ch.to_string(),
	};
	if twin != ch && (is_vec_channel(&twin) || is_num_channel(&twin) || is_map_channel(&twin)) {
		return Ok(Value::obj(vec![("$ref", Value::str(format!("#/properties/{twin}")))]));
	}
	let r = range_of(ch);
	let docs = channel_docs();
	let Some(d) = docs.iter().find(|(k, _)| *k == channel_family(ch)).map(|(_, d)| d.clone()) else {
		return bad(format!("describe: channel {ch} has no entry in CHANNEL_DOCS"));
	};
	if is_vec_channel(ch) {
		return Ok(Value::obj(vec![("$ref", s("#/$defs/vec3")), ("description", Value::str(d))]));
	}
	if is_map_channel(ch) {
		return Ok(Value::obj(vec![
			("type", s("object")),
			("propertyNames", Value::obj(vec![("enum", strs(&FINGER_PRESETS))])),
			("additionalProperties", Value::obj(vec![("type", s("number")), ("minimum", Value::Num(0.0)), ("maximum", Value::Num(1.0))])),
		]));
	}
	Ok(match r {
		Some((lo, hi, says)) => Value::obj(vec![("type", s("number")), ("minimum", Value::Num(lo)), ("maximum", Value::Num(hi)), ("description", s(says))]),
		None => Value::obj(vec![("type", s("number")), ("description", Value::str(d))]),
	})
}

/// SCHEMAS: the names describe has a schema for.
const SCHEMA_NAMES: [&str; 10] = ["spec", "anchors", "props", "objects", "checks", "goals", "probes", "channels", "refs", "fix"];

/// `SCHEMAS[name]()` (fix with FIX_KEYS); None for a name with no schema.
fn schema(name: &str) -> Option<R<Value>> {
	Some(match name {
		"spec" => object_of(&SPEC_FIELDS, &ty::spec_types(), "spec", &["schema", "frames"]),
		"anchors" => (|| {
			let mut one = Vec::new();
			let required = ty::anchor_required();
			for (kind, fields) in ANCHOR_FIELDS {
				let mut fs = vec!["kind"];
				fs.extend(fields.iter());
				let types = spread(&ty::anchor_types(), &[("kind".into(), Value::obj(vec![("const", s(kind))]))]);
				let mut req = vec!["kind".to_string()];
				req.extend(required.get(kind).and_then(Value::as_arr).unwrap_or(&[]).iter().map(text));
				let req: Vec<&str> = req.iter().map(String::as_str).collect();
				one.push(object_of(&fs, &types, &format!("anchors ({kind})"), &req)?);
			}
			Ok(Value::obj(vec![("type", s("object")), ("description", s("name -> anchor")), ("additionalProperties", Value::obj(vec![("oneOf", Value::Arr(one))]))]))
		})(),
		"props" => (|| {
			Ok(Value::obj(vec![
				("type", s("object")),
				(
					"properties",
					Value::obj(vec![
						("props", Value::obj(vec![("type", s("object")), ("description", s("name -> prop")), ("additionalProperties", object_of(&PROP_FIELDS, &ty::prop_types(), "props", &["hand", "origin"])?)])),
						("fits", list_of(object_of(&FIT_FIELDS, &ty::fit_types(), "fits", &["side", "anchor", "effector"])?, vec![])),
					]),
				),
			]))
		})(),
		"objects" => (|| {
			let ot = ty::object_types();
			let entry = |kind: &str, types: &Value, req: &[&str]| -> R<Value> {
				let o = object_of(fields_of(&OBJECT_FIELDS, kind).unwrap_or(&[]), types, &format!("objects ({kind})"), req)?;
				Ok(spread(&Value::obj(vec![("title", s(kind))]), entries(&o)))
			};
			let one = vec![entry("hinge", &ot, &["pivot", "channel"])?, entry("carry", &ot, &["prop"])?, entry("switch", &ot, &[])?, entry("follow", &ot, &["follow"])?, entry("free", &merged(&ot, &ty::free_types()), &[])?];
			Ok(Value::obj(vec![
				("type", s("object")),
				("description", s("object or group id -> hinge, carry, switch, follow or free")),
				("additionalProperties", Value::obj(vec![("oneOf", Value::Arr(one))])),
			]))
		})(),
		"checks" => (|| {
			let mut props = Vec::new();
			let required = ty::check_required();
			for f in CHECK_FIELDS {
				let v = match fields_of(&CHECK_ENTRY_FIELDS, f) {
					Some(fields) => {
						let req: Vec<String> = required.get(f).and_then(Value::as_arr).unwrap_or(&[]).iter().map(text).collect();
						let req: Vec<&str> = req.iter().map(String::as_str).collect();
						list_of(object_of(fields, &ty::check_entry_types(), &format!("checks.{f}"), &req)?, vec![])
					}
					None => type_of(&ty::checks_types(), f, "checks")?,
				};
				props.push((f.to_string(), v));
			}
			Ok(Value::obj(vec![("type", s("object")), ("properties", Value::Obj(props)), ("additionalProperties", Value::Bool(false))]))
		})(),
		"goals" => object_of(&GOAL_FIELDS, &ty::goal_types(), "goals", &["name", "at"]).map(|o| list_of(spread(&o, &one_of_required(&["near", "above", "moved", "still", "speed"])), vec![])),
		"probes" => object_of(&PROBE_FIELDS, &ty::probe_types(), "probes", &["name"]).map(|o| list_of(spread(&o, &one_of_required(&["distance", "position"])), vec![("maxItems", Value::Num(16.0))])),
		"channels" => (|| {
			let mut props = Vec::new();
			for ch in vec_channels().into_iter().chain(num_channels()).chain(map_channels()).filter(|c| !SKILL_CHANNELS.contains(&c.as_str())) {
				let v = channel_schema(&ch)?;
				props.push((ch, v));
			}
			let w = range_of("w_a_l").map(|r| r.2).unwrap_or("");
			Ok(Value::obj(vec![
				("type", s("object")),
				("description", s("key.set: channel -> value")),
				("properties", Value::Obj(props)),
				(
					"patternProperties",
					Value::obj(vec![
						("^w_.+_[lr]$", Value::obj(vec![("type", s("number")), ("minimum", Value::Num(0.0)), ("maximum", Value::Num(1.0)), ("description", s(w))])),
						("_vis$", Value::obj(vec![("type", s("number")), ("description", s("shown > 0.5"))])),
					]),
				),
				("additionalProperties", Value::obj(vec![("type", s("number")), ("description", s("spec.channels, an object's or a check's when"))])),
			]))
		})(),
		"refs" => (|| {
			let docs = ty::ref_docs();
			let mut one = Vec::new();
			for k in REF_KINDS {
				one.push(Value::obj(vec![("pattern", Value::str(format!("^{k}:"))), ("description", type_of(&docs, k, "refs")?)]));
			}
			Ok(Value::obj(vec![("type", s("string")), ("oneOf", Value::Arr(one))]))
		})(),
		"fix" => fix_schema(&FIX_KEYS),
		_ => return None,
	})
}

/// `SCHEMAS.fix(keys)`.
fn fix_schema(keys: &[&str]) -> R<Value> {
	Ok(Value::obj(vec![("oneOf", Value::Arr(vec![Value::obj(vec![("const", Value::Bool(false))]), object_of(keys, &ty::fix_types(), "fix", &[])?]))]))
}

/// SKILL_INFO[name], or the refusal.
fn info_of<'a>(info: &'a Value, name: &str) -> R<&'a Value> {
	match info.get(name) {
		Some(i) if !i.is_null() => Ok(i),
		_ => bad(format!("describe: skill {name} has no entry in skills/info.js")),
	}
}

/// `skillArgs(name)`: "a*, b=1, c" (* required, =default).
fn skill_args(info: &Value, name: &str) -> R<String> {
	let i = info_of(info, name)?;
	let required: Vec<String> = get(i, "required").as_arr().unwrap_or(&[]).iter().map(text).collect();
	Ok(entries(get(i, "args"))
		.iter()
		.map(|(a, sc)| format!("{a}{}{}", if required.contains(a) { "*" } else { "" }, sc.get("default").map(|d| format!("={}", d.to_json())).unwrap_or_default()))
		.collect::<Vec<_>>()
		.join(", "))
}

fn describe_skill(info: &Value, name: &str) -> R<Value> {
	let i = info_of(info, name)?;
	let mut sc = vec![("type", s("object")), ("properties", get(i, "args").clone())];
	if super::edit_vals::truthy(get(i, "required")) {
		sc.push(("required", get(i, "required").clone()));
	}
	sc.push(("additionalProperties", Value::Bool(false)));
	let example = spread(&Value::obj(vec![("skill", s(name))]), entries(get(i, "example")));
	let adds = get(i, "adds").as_arr().unwrap_or(&[]).iter().map(|a| if a.is_null() { String::new() } else { text(a) }).collect::<Vec<_>>().join("; ");
	Ok(Value::obj(vec![
		("topic", s("skills")),
		("name", s(name)),
		("schema", rooted(Value::obj(sc))?),
		("example", example),
		("notes", strs(&[format!("needs: {}", js_text(i.get("needs"))), format!("frames from f0: {}", js_text(i.get("frames"))), format!("adds: {adds}")])),
	]))
}

/// `${v}` of an optional value (undefined when missing).
fn js_text(v: Option<&Value>) -> String {
	v.map_or("undefined".to_string(), text)
}

/// MEANT: the parts round-2 sessions read again right after essentials: in essentials their fields also say what they
/// mean, so a first spec needs no second read.
const MEANT_TOPICS: [&str; 2] = ["objects", "channels"];
const MEANT_SKILLS: [&str; 1] = ["reachGrip"];
/// SHALLOW: topics no round-2 session needed for a first spec: essentials names their parts, the full topic has the
/// fields.
const SHALLOW: [&str; 1] = ["checks"];
/// FIRST_SPEC_SKIP: skills essentials leaves to topic skills.
const FIRST_SPEC_SKIP: [&str; 4] = ["flip", "hitReaction", "throwObject", "catchObject"];
/// FIRST_SPEC_FIX: fixes essentials leaves to topic fix (the flight's).
fn first_spec_fix() -> Vec<&'static str> {
	FIX_KEYS.iter().copied().filter(|k| !["ballistic", "spin"].contains(k)).collect()
}

fn brief(v: &Value, means: bool, depth: Option<i64>) -> String {
	brief_type(Some(v), &Opts { means, depth, seen: None })
}

/// `shapeLine(d)`: a shared shape whose fields are mostly a skill's args (walk, walkTo): its own fields and
/// `...<skill> args`.
fn shape_line(info: &Value, d: &Value) -> String {
	let props = entries(get(d, "properties"));
	for (skill, i) in entries(info) {
		let args = get(i, "args");
		let own: Vec<(String, Value)> = props.iter().filter(|(k, v)| args.get(k).map(Value::to_json) != Some(v.to_json())).cloned().collect();
		let shared = props.len() - own.len();
		if shared <= own.len() {
			continue;
		}
		let not: Vec<&str> = entries(args).iter().map(|(a, _)| a.as_str()).filter(|a| !super::edit_vals::truthy(get(get(d, "properties"), a))).collect();
		let mut short = d.clone();
		short.set("properties", Value::Obj(own));
		let line = brief(&short, false, None);
		let but = if not.is_empty() { String::new() } else { format!(" but {}", not.join(", ")) };
		let tail = format!(", ...{skill} args{but}}}");
		return match line.strip_suffix('}') {
			Some(head) => format!("{head}{tail}"),
			None => line,
		};
	}
	let line = brief(d, false, None);
	match get(d, "description") {
		x if super::edit_vals::truthy(x) => format!("{line} ({})", text(x)),
		_ => line,
	}
}

/// The topic a spec field's description names: /\btopic (\w+)\)?$/.
fn topic_named(d: &str) -> Option<String> {
	let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
	let body = d.strip_suffix(')').filter(|_| !d.ends_with(|c: char| word(c))).unwrap_or(d);
	let start = body.char_indices().rev().take_while(|(_, c)| word(*c)).last().map(|(i, _)| i)?;
	let head = body[..start].strip_suffix("topic ")?;
	if head.chars().last().is_some_and(word) {
		return None;
	}
	Some(body[start..].to_string())
}

/// `pointed(spec)`: the spec schema with each field a topic spells ("topic anchors") named by that topic's type line:
/// `anchors?: anchors`, `fits?: props.fits`.
fn pointed(spec: &Value) -> R<Value> {
	let mut props = Vec::new();
	for (f, sc) in entries(get(spec, "properties")) {
		let t = get(sc, "description").as_str().and_then(topic_named);
		let v = match t.filter(|t| SCHEMA_NAMES.contains(&t.as_str()) && t != "skills") {
			Some(t) => {
				let own = schema(&t).unwrap()?;
				let at = if t == *f && get(get(&own, "properties"), f).is_null() { t.clone() } else { format!("{t}.{f}") };
				Value::obj(vec![("$ref", Value::str(format!("#/types/{at}")))])
			}
			None => sc.clone(),
		};
		props.push((f.clone(), v));
	}
	let mut out = spec.clone();
	out.set("properties", Value::Obj(props));
	Ok(out)
}

/// `(?:[:|] |[[(])<name>\b` in text.
fn named_in(json: &str, name: &str) -> bool {
	let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
	let mut from = 0;
	while let Some(at) = json[from..].find(name) {
		let i = from + at;
		let before = &json[..i];
		let lead = before.ends_with(": ") || before.ends_with("| ") || before.ends_with('[') || before.ends_with('(');
		let after = json[i + name.len()..].chars().next();
		let ends = name.chars().last().is_some_and(word) != after.is_some_and(word);
		if lead && ends {
			return true;
		}
		from = i + name.len().max(1);
	}
	false
}

/// `essentials()`: every topic's schema and every skill's args as one type line each, and the shared shapes they name.
fn essentials(info: &Value) -> R<Value> {
	let mut types: Vec<(String, Value)> = Vec::new();
	let mut shared: Vec<(String, Value)> = Vec::new();
	for topic in DESCRIBE_TOPICS.iter().filter(|t| SCHEMA_NAMES.contains(t)) {
		let sc = match *topic {
			"spec" => pointed(&schema("spec").unwrap()?)?,
			"fix" => fix_schema(&first_spec_fix())?,
			t => schema(t).unwrap()?,
		};
		let mut r = rooted(sc)?;
		let defs = r.remove("$defs").unwrap_or(Value::Obj(Vec::new()));
		let line = brief(&r, MEANT_TOPICS.contains(topic), SHALLOW.contains(topic).then_some(1));
		types.push((topic.to_string(), Value::str(line)));
		for (k, v) in entries(&defs) {
			match shared.iter_mut().find(|(n, _)| n == k) {
				Some(slot) => slot.1 = v.clone(),
				None => shared.push((k.clone(), v.clone())),
			}
		}
	}
	// use.skill without the enum: the skills list below names them
	if let Some(slot) = shared.iter_mut().find(|(k, _)| k == "use") {
		if super::edit_vals::truthy(&slot.1) {
			slot.1 = object_of(&USE_FIELDS, &ty::use_types(), "use", &["skill", "f0"])?;
		}
	}
	// a skill no first spec needs (FIRST_SPEC_SKIP) is in topic skills only
	let mut skills = Vec::new();
	for n in skill_names().iter().filter(|n| !FIRST_SPEC_SKIP.contains(&n.as_str())) {
		let i = info_of(info, n)?;
		let required = i.get("required").cloned().unwrap_or(Value::Arr(Vec::new()));
		let args = brief(&Value::obj(vec![("type", s("object")), ("properties", get(i, "args").clone()), ("required", required)]), MEANT_SKILLS.contains(&n.as_str()), None);
		let mut k = vec![("name", s(n)), ("args", Value::str(args))];
		for f in ["needs", "frames", "adds"] {
			if let Some(v) = i.get(f) {
				k.push((f, v.clone()));
			}
		}
		skills.push(Value::obj(k));
	}
	// the shared shapes a line names as a type (": vec3", "| frameSpan", "[ref, ref]"); a shallow topic names fewer than
	// its schema has
	let lines = |types: &[(String, Value)]| Value::Arr(vec![Value::Obj(types.to_vec()), Value::Arr(skills.iter().map(|k| get(k, "args").clone()).collect())]).to_json();
	let mut more = true;
	while more {
		more = false;
		for (name, d) in &shared {
			let have = types.iter().find(|(k, _)| k == name).is_some_and(|(_, v)| super::edit_vals::truthy(v));
			if !have && named_in(&lines(&types), name) {
				let line = Value::str(shape_line(info, d));
				match types.iter_mut().find(|(k, _)| k == name) {
					Some(slot) => slot.1 = line,
					None => types.push((name.clone(), line)),
				}
				more = true;
			}
		}
	}
	let notes = notes_value().get("essentials").cloned();
	let mut out = vec![("topic", s("essentials")), ("types", Value::Obj(types)), ("skills", Value::Arr(skills))];
	if let Some(n) = notes {
		out.push(("notes", n));
	}
	Ok(Value::obj(out))
}

/// `describe(topic, name?)`: the answer for one topic (see the table above). info: SKILL_INFO.
pub fn describe(info: &Value, topic: Option<&Value>, name: Option<&Value>) -> R<Value> {
	let t = js_text(topic);
	if !topic.and_then(Value::as_str).is_some_and(|x| DESCRIBE_TOPICS.contains(&x)) {
		return bad(format!("topic \"{t}\" is not a describe topic{} (topics: {})", did_you_mean(&t, &DESCRIBE_TOPICS), DESCRIBE_TOPICS.join(", ")));
	}
	let notes = notes_value();
	let with_topic = |mut f: Vec<(&str, Value)>| {
		f.insert(0, ("topic", s(&t)));
		Value::obj(f)
	};
	match t.as_str() {
		"essentials" => return essentials(info),
		"examples" => return Ok(with_topic(vec![("examples", spec_examples()), ("notes", strs(&EXAMPLE_NOTES))])),
		"fill" => return Ok(with_topic(notes.get("fill").map(|n| vec![("notes", n.clone())]).unwrap_or_default())),
		"skills" => {}
		other => {
			let mut f = vec![("schema", rooted(schema(other).unwrap()?)?)];
			if let Some(e) = examples().get(other) {
				f.push(("example", e.clone()));
			}
			if let Some(n) = notes.get(other) {
				f.push(("notes", n.clone()));
			}
			return Ok(with_topic(f));
		}
	}
	let names = skill_names();
	let Some(name) = name else {
		let mut list = Vec::new();
		for n in &names {
			let i = info_of(info, n)?;
			let mut k = vec![("name", s(n)), ("args", Value::str(skill_args(info, n)?))];
			for f in ["needs", "frames", "adds"] {
				if let Some(v) = i.get(f) {
					k.push((f, v.clone()));
				}
			}
			list.push(Value::obj(k));
		}
		return Ok(with_topic(vec![("skills", Value::Arr(list))]));
	};
	match name.as_str().filter(|n| names.iter().any(|x| x == n)) {
		Some(n) => describe_skill(info, n),
		None => {
			let n = text(name);
			bad(format!("skill \"{n}\" is not a skill{} (skills: {})", did_you_mean(&n, &names), names.join(", ")))
		}
	}
}

/// `describeMany([{ topic, name? }])` -> { topics, more? }: the answers in order while they fit DESCRIBE_BUDGET (the
/// first always does), each ask once; the rest are named in `more` for another call.
pub fn describe_many(info: &Value, asks: &[Value]) -> R<Value> {
	let mut seen: Vec<String> = Vec::new();
	let mut wanted: Vec<Value> = Vec::new();
	for a in asks {
		let name = match a.get("name") {
			None | Some(Value::Null) => String::new(),
			Some(n) => text(n),
		};
		let key = format!("{} {name}", js_text(a.get("topic")));
		if !seen.contains(&key) {
			seen.push(key);
			wanted.push(a.clone());
		}
	}
	let mut topics: Vec<Value> = Vec::new();
	for (i, a) in wanted.iter().enumerate() {
		let answer = describe(info, a.get("topic"), a.get("name"))?;
		if !topics.is_empty() {
			let mut all = topics.clone();
			all.push(answer.clone());
			let size = Value::obj(vec![("topics", Value::Arr(all)), ("more", Value::Arr(wanted[i + 1..].to_vec()))]).to_json().len();
			if size > DESCRIBE_BUDGET {
				return Ok(Value::obj(vec![("topics", Value::Arr(topics)), ("more", Value::Arr(wanted[i..].to_vec()))]));
			}
		}
		topics.push(answer);
	}
	Ok(Value::obj(vec![("topics", Value::Arr(topics))]))
}

#[cfg(test)]
mod tests;
