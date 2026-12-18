//! src/motion3/json-patch.js: JSON Patch (RFC 6902) on a motion spec: add, remove, replace, move and test, with "-" to
//! append to an array in add. Used by motion.compile { base, patch } (C7) and by repair (C6). Errors are
//! MOTION_SPEC_INVALID and name the op and what is there:
//!   patch[1] (replace /keys/12/f): /keys/12 does not exist (keys has 9 entries; by frame: /keys/@f=<f>, f 0, 24, 40, ...)
//! With a notes list (motion.compile, lenient), replace on a member an existing object lacks adds it and says so, and
//! add on a keys frame that is keyed already merges into that key, its set channel by channel; repair (no notes) stays
//! strict, and so does a move onto a keyed frame.
//!
//! Stable addressing: an array step may be a selector "@field=value" ("&" joins more), the element whose field reads
//! value, instead of an index (/keys/@f=120/set/hand_l, /objects/cup/keys/@f=40/pos, /use/@skill=reach&f0=40/args/at).
//! add (and a lenient replace) through a selector that matches nothing creates the element; remove /keys/@f=120
//! removes every key at 120; a key moves with { op: "move", from: "/keys/@f=120", path: "/keys/@f=132" }.
use crate::v3::jsv::{self, js_string, join, own, spread, str_number, stringify, stringify_head, unique};
use cc_doc::Value;

const OPS: [&str; 5] = ["add", "remove", "replace", "move", "test"];
/// The fields that tell entries apart, in the order an error offers them.
const NAMES: [&str; 7] = ["name", "skill", "anchor", "f", "f0", "side", "type"];

type R<T> = Result<T, String>;

fn bad<T>(msg: String) -> R<T> {
	Err(format!("MOTION_SPEC_INVALID: {msg}"))
}

/// "/keys/0/set" -> ["keys", "0", "set"] (~1 is "/", ~0 is "~").
fn tokens(path: &str) -> Vec<String> {
	path.split('/').skip(1).map(|t| t.replace("~1", "/").replace("~0", "~")).collect()
}
fn pointer(parts: &[String]) -> String {
	parts.iter().map(|t| format!("/{}", t.replace('~', "~0").replace('/', "~1"))).collect()
}

/// SELECTOR = /^@[A-Za-z_]\w*=[^&]*(&[A-Za-z_]\w*=[^&]*)*$/: "@skill=reach&f0=40" -> [("skill", "reach"), ("f0", "40")].
fn conditions(t: &str) -> Option<Vec<(String, String)>> {
	let body = t.strip_prefix('@')?;
	let mut out = Vec::new();
	for c in body.split('&') {
		let eq = c.find('=')?;
		let name = &c[..eq];
		let mut chars = name.chars();
		let first = chars.next()?;
		if !(first.is_ascii_alphabetic() || first == '_') || !chars.all(jsv::word) {
			return None;
		}
		out.push((name.to_string(), c[eq + 1..].to_string()));
	}
	Some(out)
}

fn matches(el: &Value, conds: &[(String, String)]) -> bool {
	matches!(el, Value::Obj(_) | Value::Arr(_)) && conds.iter().all(|(k, v)| own(el, k).map_or(false, |x| js_string(Some(x)) == *v))
}

fn is_map(v: Option<&Value>) -> bool {
	matches!(v, Some(Value::Obj(_)))
}

/// /^-?\d+(\.\d+)?$/ texts as numbers, the rest as they are.
fn numeric(v: &str) -> Value {
	let body = v.strip_prefix('-').unwrap_or(v);
	let (int, frac) = match body.split_once('.') {
		Some((i, f)) => (i, Some(f)),
		None => (body, None),
	};
	let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
	if digits(int) && frac.map_or(true, digits) {
		Value::Num(str_number(v))
	} else {
		Value::str(v)
	}
}

/// An array index the JS reads with `node[Number(t)]` / `Object.hasOwn(node, Number(t))`.
fn number_index(t: &str, len: usize) -> Option<usize> {
	let n = str_number(t);
	(n >= 0.0 && n.fract() == 0.0 && n < len as f64).then(|| n as usize)
}

/// What a container holds, for an error: its length, and how to address it by a field its entries carry.
fn what(container: &Value, name: &str, want: Option<&(String, String)>) -> String {
	let items = match container {
		Value::Arr(items) => items,
		_ => {
			let keys = jsv::keys(Some(container));
			return if keys.is_empty() {
				format!("{name} is empty")
			} else {
				format!("{name} has {}{}", keys[..keys.len().min(8)].join(", "), if keys.len() > 8 { ", ..." } else { "" })
			};
		}
	};
	let field = match want {
		Some((k, _)) => Some(k.clone()),
		None => NAMES.iter().find(|k| items.iter().any(|el| matches!(el, Value::Obj(_) | Value::Arr(_)) && own(el, k).is_some())).map(|k| k.to_string()),
	};
	let Some(field) = field else { return format!("{name} has {} entries", items.len()) };
	let all = unique(items.iter().filter(|el| jsv::truthy(Some(el)) && own(el, &field).is_some()).map(|el| own(el, &field)));
	// frames: the nearest to the one asked for, shown in order
	let target = want.map_or(f64::NAN, |(_, v)| str_number(v));
	let values: Vec<Option<&Value>> = if all.iter().all(|v| matches!(v, Some(Value::Num(_)))) {
		let n = |v: &Option<&Value>| v.and_then(Value::as_f64).unwrap_or(f64::NAN);
		let mut sorted = all.clone();
		if target.is_finite() {
			sorted.sort_by(|a, b| jsv::order((n(a) - target).abs() - (n(b) - target).abs()));
		}
		let mut head: Vec<Option<&Value>> = sorted.into_iter().take(8).collect();
		head.sort_by(|a, b| jsv::order(n(a) - n(b)));
		head
	} else {
		all.iter().take(8).cloned().collect()
	};
	format!(
		"{name} has {} entries; by {field}: /{name}/@{field}=<{field}>, {field} {}{}",
		items.len(),
		join(values.iter().cloned(), ", "),
		if all.len() > values.len() { ", ..." } else { "" }
	)
}

/// Two keys at one frame as one, b winning (as in the bake): set (any map) merged field by field, step joined.
fn merge_key(a: &Value, b: &Value) -> Value {
	let mut names = jsv::keys(Some(a));
	for k in jsv::keys(Some(b)) {
		if !names.contains(&k) {
			names.push(k);
		}
	}
	Value::Obj(names.into_iter().map(|f| {
		let (x, y) = (a.get(&f), b.get(&f));
		let v = match (x, y) {
			(Some(x @ Value::Obj(_)), Some(y @ Value::Obj(_))) => spread(&[x, y]),
			(Some(Value::Arr(x)), Some(Value::Arr(y))) if f == "step" => Value::Arr(unique(x.iter().chain(y.iter()).map(Some)).into_iter().flatten().cloned().collect()),
			(_, Some(y)) => y.clone(),
			(Some(x), None) => x.clone(),
			(None, None) => Value::Null,
		};
		(f, v)
	}).collect())
}

/// `el?.[k]` as a Set member for the distinct-field test.
fn field_of<'a>(el: &'a Value, k: &str) -> Option<&'a Value> {
	match el {
		Value::Obj(_) | Value::Arr(_) => own(el, k),
		_ => None,
	}
}

/// Index (as a string) of the element of arr that step t selects; creates it when `create`, else None when none.
fn select(arr: &mut Vec<Value>, t: &str, rest: &[String], tag: &str, name: &str, create: bool) -> R<Option<String>> {
	let conds = conditions(t).unwrap_or_default();
	let hits: Vec<usize> = (0..arr.len()).filter(|&i| matches(&arr[i], &conds)).collect();
	let frame_only = conds.len() == 1 && conds[0].0 == "f";
	if hits.len() > 1 && !frame_only {
		let field = NAMES.iter().find(|k| !conds.iter().any(|c| c.0 == **k) && unique(hits.iter().map(|&i| field_of(&arr[i], k))).len() == hits.len());
		let tail = match field {
			Some(field) => format!(" ({field} {}; add &{field}=<{field}>)", join(hits.iter().map(|&i| field_of(&arr[i], field)), ", ")),
			None => format!(" (indices {})", hits.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(", ")),
		};
		return bad(format!("{tag}: {} {name} entries have {}{tail}", hits.len(), &t[1..]));
	}
	if !hits.is_empty() {
		// keys at one frame merge, the last winning: prefer the last that holds the rest of the path, then its parent
		let has = |i: usize, path: &[String]| {
			let mut n = &arr[i];
			for p in path {
				match n {
					Value::Obj(_) | Value::Arr(_) => match own(n, p) {
						Some(x) => n = x,
						None => return false,
					},
					_ => return false,
				}
			}
			true
		};
		let parent = &rest[..rest.len().saturating_sub(1)];
		let pick = hits.iter().rev().find(|&&i| has(i, rest)).or_else(|| hits.iter().rev().find(|&&i| has(i, parent))).unwrap_or(hits.last().unwrap());
		return Ok(Some(pick.to_string()));
	}
	if !create {
		return Ok(None);
	}
	let mut el = Value::Obj(conds.iter().map(|(k, v)| (k.clone(), numeric(v))).collect());
	if rest.len() > 1 {
		el.set(&rest[0], Value::Obj(Vec::new()));
	}
	arr.push(el);
	Ok(Some((arr.len() - 1).to_string()))
}

/// The node `node[t]` of each token in turn (None where the JS reads undefined).
fn step<'a>(node: &'a Value, t: &str) -> Option<&'a Value> {
	match node {
		Value::Arr(items) => number_index(t, items.len()).map(|i| &items[i]),
		Value::Obj(_) => node.get(t),
		_ => None,
	}
}
fn step_mut<'a>(node: &'a mut Value, t: &str) -> Option<&'a mut Value> {
	match node {
		Value::Arr(items) => {
			let len = items.len();
			number_index(t, len).map(move |i| &mut items[i])
		}
		Value::Obj(_) => node.get_mut(t),
		_ => None,
	}
}
fn walk_mut<'a>(doc: &'a mut Value, parts: &[String]) -> Option<&'a mut Value> {
	let mut node = doc;
	for t in parts {
		node = step_mut(node, t)?;
	}
	Some(node)
}
fn walk<'a>(doc: &'a Value, parts: &[String]) -> Option<&'a Value> {
	let mut node = doc;
	for t in parts {
		node = step(node, t)?;
	}
	Some(node)
}

/// parts with every selector step but the last turned into an index; creates elements when `create`.
/// -> (parts, created).
fn resolve(doc: &mut Value, parts: &[String], tag: &str, create: bool, mut notes: Option<&mut Vec<String>>) -> R<(Vec<String>, bool)> {
	let mut out: Vec<String> = Vec::new();
	let mut created = false;
	let mut alive = true; // false once the walk reads undefined
	for i in 0..parts.len() {
		let mut t = parts[i].clone();
		let last = i == parts.len() - 1;
		if alive && !last {
			if let (Some(conds), Some(Value::Arr(arr))) = (conditions(&t), walk_mut(doc, &out)) {
				let name = if i > 0 { out[i - 1].clone() } else { "the spec".to_string() };
				let rest = &parts[i + 1..];
				match select(arr, &t, rest, tag, &name, false)? {
					Some(k) => t = k,
					None => {
						if !create {
							let mut at = out.clone();
							at.push(t.clone());
							return bad(format!("{tag}: {} matches nothing ({})", pointer(&at), what(&Value::Arr(arr.clone()), &name, conds.first())));
						}
						t = select(arr, &t, rest, tag, &name, true)?.expect("created");
						created = true;
						if let Some(n) = notes.as_deref_mut() {
							n.push(format!("{tag}: created {}/{t} ({})", pointer(&out), &parts[i][1..]));
						}
					}
				}
			}
		}
		out.push(t);
		if !last && alive {
			alive = walk(doc, &out).is_some();
		}
	}
	Ok((out, created))
}

/// Checks the container holding the last token exists, walking every token before it (parentOf).
fn parent_of(doc: &Value, parts: &[String], tag: &str) -> R<()> {
	let mut node = doc;
	for i in 0..parts.len().saturating_sub(1) {
		let t = &parts[i];
		let name = if i > 0 { parts[i - 1].as_str() } else { "the spec" };
		let next = match node {
			Value::Arr(items) => (t.bytes().all(|b| b.is_ascii_digit()) && !t.is_empty()).then(|| number_index(t, items.len()).map(|k| &items[k])).flatten(),
			Value::Obj(_) => node.get(t),
			_ => None,
		};
		match next {
			Some(n) => node = n,
			None => {
				let tail = if matches!(node, Value::Obj(_) | Value::Arr(_)) { format!(" ({})", what(node, name, None)) } else { String::new() };
				return bad(format!("{tag}: {} does not exist{tail}", pointer(&parts[..i + 1])));
			}
		}
	}
	if !matches!(node, Value::Obj(_) | Value::Arr(_)) {
		return bad(format!("{tag}: {} is not an object or array", pointer(&parts[..parts.len().saturating_sub(1)])));
	}
	Ok(())
}

/// The last step on an array, a selector: add appends (its fields set), remove drops every match, the rest take the
/// one match (its index).
fn by_selector(node: &mut Vec<Value>, last: &str, op: &str, value: Option<&Value>, tag: &str, name: &str, merge: Option<&mut Vec<String>>) -> R<Option<String>> {
	let conds = conditions(last).unwrap_or_default();
	let hits: Vec<usize> = (0..node.len()).filter(|&i| matches(&node[i], &conds)).collect();
	if op == "add" {
		if let (Some(&at), Some(merge)) = (hits.last(), merge) {
			if name == "keys" && conds.len() == 1 && conds[0].0 == "f" && is_map(value) && is_map(Some(&node[at])) {
				let value = value.unwrap();
				let was = node[at].clone();
				let set: Vec<String> = if is_map(value.get("set")) && is_map(was.get("set")) { jsv::keys(value.get("set")) } else { Vec::new() };
				let was_set = was.get("set").cloned().unwrap_or(Value::Null);
				let replaced: Vec<String> = set.iter().filter(|ch| was_set.get(ch).is_some()).cloned().collect();
				let added: Vec<String> = set.iter().filter(|ch| was_set.get(ch).is_none()).cloned().collect();
				let mut b = value.clone();
				b.set("f", was.get("f").cloned().unwrap_or(Value::Null));
				node[at] = merge_key(&was, &b);
				merge.push(format!(
					"corrected: {tag}: {name} already had a key at {}; merged into it{}{}",
					&last[1..],
					if added.is_empty() { String::new() } else { format!(", set adds {}", added.join(", ")) },
					if replaced.is_empty() { String::new() } else { format!(", set replaces {}", replaced.join(", ")) }
				));
				return Ok(None);
			}
		}
		if !hits.is_empty() {
			return bad(format!("{tag}: {name} already has an entry with {}; replace its fields or remove it first", &last[1..]));
		}
		let Some(v @ Value::Obj(_)) = value else { return bad(format!("{tag}: add through a selector takes an object value")) };
		let mut el = v.clone();
		for (k, x) in &conds {
			el.set(k, numeric(x));
		}
		node.push(el);
		return Ok(None);
	}
	if hits.is_empty() {
		return bad(format!("{tag}: {name} has no entry with {} ({})", &last[1..], what(&Value::Arr(node.clone()), name, conds.first())));
	}
	if op == "remove" {
		for &i in hits.iter().rev() {
			node.remove(i);
		}
		return Ok(None);
	}
	select(node, last, &[], tag, name, false)
}

/// One op on doc (changed in place); the doc that results (a whole replace returns a new one).
fn apply_one(mut doc: Value, op: &Value, i: usize, mut notes: Option<&mut Vec<String>>, merge: bool) -> R<Value> {
	let kind = op.get("op").and_then(Value::as_str).filter(|k| OPS.contains(k) && matches!(op, Value::Obj(_)));
	let Some(kind) = kind else {
		let got = match op { Value::Obj(_) => stringify(op.get("op")), _ => None }.unwrap_or_else(|| "undefined".into());
		return bad(format!("patch[{i}]: op must be {}, got {got}", OPS.join(", ")));
	};
	let path_text = js_string(op.get("path"));
	let tag = format!("patch[{i}] ({kind} {path_text})");
	let path = match op.get("path") {
		Some(Value::Str(p)) if p.is_empty() || p.starts_with('/') => p.clone(),
		_ => return bad(format!("{tag}: path must be a JSON Pointer such as \"/keys/0/f\" or \"/keys/@f=24/set/hand_l\"")),
	};
	if kind == "move" {
		let from = match op.get("from") {
			Some(Value::Str(f)) if f.starts_with('/') => f.clone(),
			_ => return bad(format!("{tag}: move needs from, a JSON Pointer such as \"/keys/@f=120\"")),
		};
		let (parts, _) = resolve(&mut doc, &tokens(&from), &tag, false, None)?;
		parent_of(&doc, &parts, &tag)?;
		let last = parts.last().cloned().unwrap_or_default();
		let name = if parts.len() >= 2 { parts[parts.len() - 2].clone() } else { "the spec".into() };
		let node = walk_mut(&mut doc, &parts[..parts.len() - 1]).expect("checked by parent_of");
		let value = match (node, conditions(&last)) {
			(Value::Arr(items), Some(conds)) => {
				// every key at that frame moves, merged into one (later entries win, as in the bake)
				let hits: Vec<usize> = (0..items.len()).filter(|&j| matches(&items[j], &conds)).collect();
				if hits.is_empty() {
					return bad(format!("{tag}: {name} has no entry with {} ({})", &last[1..], what(&Value::Arr(items.clone()), &name, conds.first())));
				}
				let value = hits[1..].iter().fold(items[hits[0]].clone(), |acc, &j| merge_key(&acc, &items[j]));
				for &j in hits.iter().rev() {
					items.remove(j);
				}
				value
			}
			(node, _) => {
				let found = match node {
					Value::Arr(items) => number_index(&last, items.len()),
					_ => node.get(&last).map(|_| 0),
				};
				let Some(k) = found else { return bad(format!("{tag}: {from} does not exist ({})", what(node, &name, None))) };
				match node {
					Value::Arr(items) => items.remove(k),
					_ => node.remove(&last).unwrap(),
				}
			}
		};
		let add = Value::obj(vec![("op", Value::str("add")), ("path", Value::str(path)), ("value", value)]);
		return apply_one(doc, &add, i, notes, false);
	}
	let value = op.get("value");
	if kind != "remove" && value.is_none() {
		return bad(format!("{tag}: needs a value"));
	}
	if path.is_empty() {
		return match kind {
			"replace" => Ok(value.unwrap().clone()),
			"test" => {
				if !jsv::same(Some(&doc), value) {
					return bad(format!("{tag}: the spec differs from the test value"));
				}
				Ok(doc)
			}
			_ => bad(format!("{tag}: {kind} needs a path below the spec")),
		};
	}
	let lenient = notes.is_some();
	let create = kind == "add" || (kind == "replace" && lenient);
	let (parts, created) = resolve(&mut doc, &tokens(&path), &tag, create, notes.as_deref_mut())?;
	parent_of(&doc, &parts, &tag)?;
	let mut last = parts.last().cloned().unwrap_or_default();
	let name = if parts.len() > 1 { parts[parts.len() - 2].clone() } else { "the spec".into() };
	let parent = &parts[..parts.len() - 1];
	if let (Some(Value::Arr(node)), Some(conds)) = (walk_mut(&mut doc, parent), conditions(&last)) {
		if kind == "replace" && lenient && !node.iter().any(|el| matches(el, &conds)) {
			notes.as_deref_mut().unwrap().push(format!("{tag}: nothing had {}; added", &last[1..]));
			let mut add = op.clone();
			add.set("op", Value::str("add"));
			return apply_one(doc, &add, i, None, true);
		}
		match by_selector(node, &last, kind, value, &tag, &name, if merge { notes.as_deref_mut() } else { None })? {
			None => return Ok(doc),
			Some(k) => last = k,
		}
	}
	let node = walk_mut(&mut doc, parent).expect("checked by parent_of");
	if let Value::Arr(items) = node {
		if last == "-" {
			if kind != "add" {
				return bad(format!("{tag}: \"-\" (append) works with add only"));
			}
			items.push(value.unwrap().clone());
			return Ok(doc);
		}
		let k = (!last.is_empty() && last.bytes().all(|b| b.is_ascii_digit())).then(|| str_number(&last)).unwrap_or(f64::NAN);
		let max = if kind == "add" { items.len() as f64 } else { items.len() as f64 - 1.0 };
		if !(k >= 0.0 && k <= max) {
			return bad(format!("{tag}: {path} does not exist ({})", what(&Value::Arr(items.clone()), &name, None)));
		}
		let k = k as usize;
		match kind {
			"add" => items.insert(k, value.unwrap().clone()),
			"remove" => {
				items.remove(k);
			}
			"replace" => items[k] = value.unwrap().clone(),
			_ => {
				if !jsv::same(Some(&items[k]), value) {
					return bad(format!("{tag}: value is {}, not {}", stringify_head(Some(&items[k]), 60), stringify_head(value, 60)));
				}
			}
		}
		return Ok(doc);
	}
	let has = node.get(&last).is_some();
	if kind == "replace" && lenient && !has {
		if !created {
			let line = format!("{tag}: {path} did not exist ({}); added", what(node, &name, None));
			notes.as_deref_mut().unwrap().push(line);
		}
	} else if kind != "add" && !has {
		return bad(format!("{tag}: {path} does not exist ({})", what(node, &name, None)));
	}
	match kind {
		"remove" => {
			node.remove(&last);
		}
		"test" => {
			if !jsv::same(node.get(&last), value) {
				return bad(format!("{tag}: value is {}, not {}", stringify_head(node.get(&last), 60), stringify_head(value, 60)));
			}
		}
		_ => node.set(&last, value.unwrap().clone()),
	}
	Ok(doc)
}

/// Applies ops in order to a copy of doc and returns the copy; the first failing op is an Err with the
/// MOTION_SPEC_INVALID message and nothing is applied. notes (optional) turns a replace on a missing object member (or
/// a selector that matches nothing) into an add and collects a line for it.
pub fn apply_patch(doc: &Value, ops: &Value, mut notes: Option<&mut Vec<String>>) -> R<Value> {
	let Value::Arr(ops) = ops else { return bad("patch must be an array of { op, path, value }".into()) };
	let mut d = doc.clone();
	for (i, op) in ops.iter().enumerate() {
		d = apply_one(d, op, i, notes.as_deref_mut(), true)?;
	}
	Ok(d)
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	fn run(doc: &str, ops: &str, lenient: bool) -> (Result<String, String>, Vec<String>) {
		let mut notes = Vec::new();
		let out = apply_patch(&parse(doc).unwrap(), &parse(ops).unwrap(), if lenient { Some(&mut notes) } else { None }).map(|v| v.to_json());
		(out, notes)
	}

	const SPEC: &str = r#"{"fps":24,"keys":[{"f":0,"set":{"root":[0,1,0]}},{"f":24,"set":{"hand_l":[0,1,0.3]}},{"f":40,"set":{}}]}"#;

	#[test]
	fn selectors_and_indices() {
		let (out, _) = run(SPEC, r#"[{"op":"add","path":"/keys/@f=120/set/hand_l","value":[1,2,3]}]"#, false);
		assert_eq!(out.unwrap(), r#"{"fps":24,"keys":[{"f":0,"set":{"root":[0,1,0]}},{"f":24,"set":{"hand_l":[0,1,0.3]}},{"f":40,"set":{}},{"f":120,"set":{"hand_l":[1,2,3]}}]}"#);
		let (out, _) = run(SPEC, r#"[{"op":"replace","path":"/keys/12/f","value":3}]"#, false);
		assert_eq!(out.unwrap_err(), "MOTION_SPEC_INVALID: patch[0] (replace /keys/12/f): /keys/12 does not exist (keys has 3 entries; by f: /keys/@f=<f>, f 0, 24, 40)");
		let (out, _) = run(SPEC, r#"[{"op":"move","from":"/keys/@f=24","path":"/keys/@f=30"}]"#, false);
		assert_eq!(out.unwrap(), r#"{"fps":24,"keys":[{"f":0,"set":{"root":[0,1,0]}},{"f":40,"set":{}},{"f":30,"set":{"hand_l":[0,1,0.3]}}]}"#);
		let (out, _) = run(SPEC, r#"[{"op":"remove","path":"/keys/@f=99"}]"#, false);
		assert_eq!(out.unwrap_err(), "MOTION_SPEC_INVALID: patch[0] (remove /keys/@f=99): keys has no entry with f=99 (keys has 3 entries; by f: /keys/@f=<f>, f 0, 24, 40)");
		let (out, _) = run(SPEC, r#"[{"op":"jump","path":"/x"}]"#, false);
		assert_eq!(out.unwrap_err(), "MOTION_SPEC_INVALID: patch[0]: op must be add, remove, replace, move, test, got \"jump\"");
	}

	#[test]
	fn lenient_notes() {
		let (out, notes) = run(SPEC, r#"[{"op":"add","path":"/keys/@f=24","value":{"set":{"hand_l":[0,0,0],"hand_r":[1,1,1]}}}]"#, true);
		assert_eq!(out.unwrap(), r#"{"fps":24,"keys":[{"f":0,"set":{"root":[0,1,0]}},{"f":24,"set":{"hand_l":[0,0,0],"hand_r":[1,1,1]}},{"f":40,"set":{}}]}"#);
		assert_eq!(notes, vec!["corrected: patch[0] (add /keys/@f=24): keys already had a key at f=24; merged into it, set adds hand_r, set replaces hand_l".to_string()]);
		let (out, notes) = run(SPEC, r#"[{"op":"replace","path":"/look","value":"object:cup"}]"#, true);
		assert!(out.unwrap().ends_with(r#""look":"object:cup"}"#));
		assert_eq!(notes, vec!["patch[0] (replace /look): /look did not exist (the spec has fps, keys); added".to_string()]);
	}
}
