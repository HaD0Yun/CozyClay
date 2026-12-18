//! schema/brief.js. A JSON Schema fragment -> one short type line, for motion.describe { topic: "essentials" }:
//! `{f: int, set: object, step?: string[]}`. `?` marks an optional field, `=v` a default, `lo..hi` a range, `A | B` a
//! choice, `[key]: T` a map, `a_l|r` a field that has a twin with the same type, `a|b?: T` optional fields with the same
//! schema; a $ref to a shared shape keeps its name (vec3, key, ...). With `means` each field also says what it means,
//! from the schema's description.

use std::cell::RefCell;
use std::rc::Rc;

use cc_doc::Value;

use crate::math::num_str;

/// briefType's options: `means` adds each field's meaning, `depth` stops at that many object levels ("object"), `seen`
/// the meanings sibling choices already said.
#[derive(Clone, Default)]
pub struct Opts {
	pub means: bool,
	pub depth: Option<i64>,
	pub seen: Option<Rc<RefCell<Vec<String>>>>,
}

/// BARE: JSON Schema scalar types -> their short names.
fn bare(t: &str) -> Option<&'static str> {
	match t {
		"integer" => Some("int"),
		"number" => Some("number"),
		"string" => Some("string"),
		"boolean" => Some("bool"),
		_ => None,
	}
}

/// UNIT_ONLY: descriptions that say only the unit.
fn unit_only(d: &str) -> bool {
	d == "degrees" || d == "m"
}

/// JS truthiness of a schema field.
fn truthy(v: Option<&Value>) -> bool {
	match v {
		None | Some(Value::Null) => false,
		Some(Value::Bool(b)) => *b,
		Some(Value::Num(n)) => *n != 0.0 && !n.is_nan(),
		Some(Value::Str(s)) => !s.is_empty(),
		Some(_) => true,
	}
}

/// A value in a template literal.
fn text(v: &Value) -> String {
	match v {
		Value::Str(s) => s.clone(),
		Value::Num(n) => num_str(*n),
		Value::Null => "null".into(),
		Value::Bool(b) => b.to_string(),
		Value::Arr(a) => a.iter().map(|x| if x.is_null() { String::new() } else { text(x) }).collect::<Vec<_>>().join(","),
		Value::Obj(_) => "[object Object]".into(),
	}
}

fn desc(s: &Value) -> Option<String> {
	s.get("description").filter(|d| truthy(Some(d))).map(text)
}

fn range(s: &Value) -> String {
	match (s.get("minimum"), s.get("maximum")) {
		(Some(lo), Some(hi)) => format!(" {}..{}", text(lo), text(hi)),
		_ => String::new(),
	}
}

/// lit(v): strings in single quotes, so the JSON answer needs no escapes.
fn lit(v: &Value) -> String {
	match v {
		Value::Str(s) => format!("'{s}'"),
		other => other.to_json(),
	}
}

fn dflt(s: &Value) -> String {
	match s.get("default") {
		Some(d) => format!("={}", lit(d)),
		None => String::new(),
	}
}

/// wrap(t): parentheses round a type with a space or a bar, unless it is one braced or bracketed whole.
fn wrap(t: &str) -> String {
	let has = t.contains(' ') || t.contains('|');
	let whole = t.len() >= 2 && (t.starts_with('{') || t.starts_with('[')) && (t.ends_with('}') || t.ends_with(']'));
	if has && !whole {
		format!("({t})")
	} else {
		t.to_string()
	}
}

/// keyOf(s): the key name of a map from its description: "scene object or group id -> hinge or carry" -> "scene object
/// or group id" (`/^(?:[^:]*: )?(.+?) -> /`).
fn key_of(s: &Value) -> String {
	let Some(d) = s.get("description").and_then(|x| x.as_str()) else { return "name".into() };
	let capture = |from: usize| -> Option<String> {
		let rest = &d[from..];
		let mut at = 1;
		while at <= rest.len() {
			if rest.is_char_boundary(at) && rest[at..].starts_with(" -> ") {
				let cap = &rest[..at];
				return if cap.contains('\n') { None } else { Some(cap.to_string()) };
			}
			at += 1;
		}
		None
	};
	if let Some(colon) = d.find(':') {
		if d[colon..].starts_with(": ") {
			if let Some(c) = capture(colon + 2) {
				return c;
			}
		}
	}
	capture(0).unwrap_or_else(|| "name".into())
}

/// literal(v): a value as a JS literal with single-quoted strings: an example inside a JSON string needs no escapes.
pub fn literal(v: &Value) -> String {
	match v {
		Value::Arr(a) => format!("[{}]", a.iter().map(literal).collect::<Vec<_>>().join(", ")),
		Value::Obj(f) => format!("{{{}}}", f.iter().map(|(k, x)| format!("{k}: {}", literal(x))).collect::<Vec<_>>().join(", ")),
		other => lit(other),
	}
}

/// sharedTail(d, earlier): the tail a description shares with an earlier one in the same line, from a word after ", "
/// or ": ".
fn shared_tail(d: &str, earlier: &str) -> String {
	let (dc, ec): (Vec<char>, Vec<char>) = (d.chars().collect(), earlier.chars().collect());
	let mut i = 0;
	while i < dc.len() && i < ec.len() && dc[dc.len() - 1 - i] == ec[ec.len() - 1 - i] {
		i += 1;
	}
	let tail: Vec<char> = dc[dc.len() - i..].to_vec();
	// tail.search(/[,:] \S/)
	let cut = (0..tail.len()).find(|&j| (tail[j] == ',' || tail[j] == ':') && tail.get(j + 1) == Some(&' ') && tail.get(j + 2).is_some_and(|c| !c.is_whitespace()));
	match cut {
		Some(c) if tail.len() - c >= 40 => tail[c + 2..].iter().collect(),
		_ => String::new(),
	}
}

/// objectLine(s, opts): the fields of an object schema: `{ a: T, b?: T }`, a map `{ [key]: T }`, or both.
fn object_line(s: &Value, opts: &Opts) -> String {
	let req: Vec<String> = s.get("required").and_then(|r| r.as_arr()).unwrap_or(&[]).iter().map(text).collect();
	let props: Vec<(String, Value)> = s.get("properties").and_then(|p| p.as_obj()).unwrap_or(&[]).to_vec();
	if opts.depth == Some(0) {
		return "object".into();
	}
	let inner = Opts { means: opts.means, depth: opts.depth.map(|d| d - 1), seen: None };
	// a long table of optional numbers with defaults (checks.limits): the names only
	if props.len() > 8 && req.is_empty() && props.iter().all(|(_, v)| v.get("type").and_then(|t| t.as_str()) == Some("number") && v.get("default").is_some()) {
		return format!("{{ [{}]: number }}", props.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>().join("|"));
	}
	let ref_of = |v: &Value| v.get("$ref").and_then(|r| r.as_str()).map(String::from);
	let twinned: Vec<String> = props.iter().filter_map(|(_, v)| ref_of(v).and_then(|r| r.strip_prefix("#/properties/").filter(|x| !x.is_empty()).map(String::from))).collect();
	let said: RefCell<Vec<(String, String)>> = RefCell::new(vec![]);
	// "(meaning)" once: a meaning that ends like an earlier field's says "as <that field>" instead of the tail; a field a
	// sibling choice already explained says nothing
	let mean = |name: &str, d: &str| -> String {
		let key = format!("{name}\0{d}");
		if let Some(seen) = &opts.seen {
			if seen.borrow().contains(&key) {
				return String::new();
			}
			seen.borrow_mut().push(key);
		}
		for (n, e) in said.borrow().iter() {
			let tail = shared_tail(d, e);
			if !tail.is_empty() {
				let dc: Vec<char> = d.chars().collect();
				let keep: String = dc[..dc.len().saturating_sub(tail.chars().count() + 2)].iter().collect();
				return format!(" ({keep}, as {n})");
			}
		}
		said.borrow_mut().push((name.to_string(), d.to_string()));
		format!(" ({d})")
	};
	let typed = |name: &str, v: &Value| -> String {
		let t = brief_type(Some(v), &inner);
		match desc(v) {
			Some(d) if opts.means && !unit_only(&d) && !t.contains(&d) => t.clone() + &mean(name, &d),
			_ => t,
		}
	};
	// optional fields that read the same share one entry: `pitch|spine_pitch?: T`
	let mut groups: Vec<(String, (Vec<String>, String, bool))> = vec![];
	for (k, v) in props.iter().filter(|(_, v)| !ref_of(v).is_some_and(|r| r.starts_with("#/properties/"))) {
		let name = if twinned.contains(k) { k.strip_suffix("_l").map(|b| format!("{b}_l|r")).unwrap_or_else(|| k.clone()) } else { k.clone() };
		let t = typed(&name, v);
		let r = req.contains(k);
		let same = if r { format!("{k}\0") } else { t.clone() };
		match groups.iter_mut().find(|(g, _)| *g == same) {
			Some((_, g)) => {
				g.0.push(name);
				g.1 = t;
				g.2 = r;
			}
			None => groups.push((same, (vec![name], t, r))),
		}
	}
	let mut fields: Vec<String> = groups.into_iter().map(|(_, (names, t, r))| format!("{}{}: {t}", names.join("|"), if r { "" } else { "?" })).collect();
	for (p, v) in s.get("patternProperties").and_then(|x| x.as_obj()).unwrap_or(&[]) {
		fields.push(format!("/{p}/: {}", typed(p, v)));
	}
	if let Some(extra) = s.get("additionalProperties").filter(|x| matches!(x, Value::Obj(_) | Value::Arr(_))) {
		let key = match s.path(&["propertyNames", "enum"]).and_then(|e| e.as_arr()) {
			Some(e) => e.iter().map(text).collect::<Vec<_>>().join("|"),
			None => key_of(s),
		};
		fields.push(format!("[{key}]: {}", typed("", extra)));
	}
	if fields.is_empty() {
		format!("object{}", desc(s).map(|d| format!(" ({d})")).unwrap_or_default())
	} else {
		format!("{{{}}}", fields.join(", "))
	}
}

/// briefType(s, opts): schema -> type line.
pub fn brief_type(s: Option<&Value>, opts: &Opts) -> String {
	let Some(s) = s.filter(|s| matches!(s, Value::Obj(_) | Value::Arr(_))) else { return "any".into() };
	let title = s.get("title").filter(|t| truthy(Some(t))).map(|t| format!("{} ", text(t))).unwrap_or_default();
	let brief = |x: Option<&Value>| brief_type(x, opts);
	let ty = s.get("type").and_then(|t| t.as_str());
	if let Some(r) = s.get("$ref").filter(|r| truthy(Some(r))) {
		let r = text(r);
		return r.rsplit('/').next().unwrap_or("").to_string() + &dflt(s);
	}
	if let Some(c) = s.get("const") {
		return lit(c);
	}
	if let Some(e) = s.get("enum").filter(|e| truthy(Some(e))) {
		let items: Vec<String> = match e {
			Value::Arr(a) => a.iter().map(lit).collect(),
			_ => vec![],
		};
		return items.join("|") + &dflt(s);
	}
	if let Some(Value::Arr(one_of)) = s.get("oneOf") {
		let only_required = |o: &Value| o.as_obj().is_some_and(|f| f.len() == 1) && truthy(o.get("required"));
		let shapes: Vec<&Value> = one_of.iter().filter(|o| !only_required(o)).collect();
		let picks: Vec<String> = one_of.iter().filter(|o| only_required(o)).flat_map(|o| o.get("required").and_then(|r| r.as_arr()).unwrap_or(&[]).iter().map(text).collect::<Vec<_>>()).collect();
		let own = if ty == Some("object") || truthy(s.get("properties")) { object_line(s, opts) } else { String::new() };
		// the choices share what they explained: a field that reads the same in an earlier choice says nothing more
		let seen = Rc::new(RefCell::new(vec![]));
		let choice = if !shapes.is_empty() && shapes.iter().all(|o| truthy(o.get("pattern")) && !truthy(o.get("type"))) {
			format!("string: {}", shapes.iter().map(|o| text(o.get("description").filter(|d| !d.is_null()).or(o.get("pattern")).unwrap())).collect::<Vec<_>>().join("; "))
		} else {
			shapes.iter().map(|x| brief_type(Some(x), &Opts { seen: Some(seen.clone()), ..opts.clone() })).collect::<Vec<_>>().join(" | ")
		};
		let picks_s = if picks.is_empty() { String::new() } else { format!("(one of {})", picks.join("|")) };
		let parts: Vec<String> = [title.clone() + &own, choice, picks_s].into_iter().filter(|p| !p.is_empty()).collect();
		return parts.join(" ") + &if own.is_empty() { dflt(s) } else { String::new() };
	}
	if ty == Some("array") {
		let (items, prefix) = (s.get("items").filter(|x| truthy(Some(x))), s.get("prefixItems").filter(|x| truthy(Some(x))));
		if items.is_none() && prefix.is_none() {
			return format!("array{}", desc(s).map(|d| format!(" ({d})")).unwrap_or_default());
		}
		if let Some(Value::Arr(p)) = prefix {
			return format!("[{}]", p.iter().map(|x| brief(Some(x))).collect::<Vec<_>>().join(", "));
		}
		let (min, max) = (s.get("minItems"), s.get("maxItems"));
		let n = if min == max && truthy(max) {
			format!(" ({})", text(max.unwrap()))
		} else if truthy(max) {
			format!(" (<= {})", text(max.unwrap()))
		} else {
			String::new()
		};
		return format!("{}[]{n}", wrap(&brief(items)));
	}
	if ty == Some("object") || truthy(s.get("properties")) {
		return title + &object_line(s, opts);
	}
	ty.and_then(bare).unwrap_or("any").to_string() + &range(s) + &dflt(s)
}
