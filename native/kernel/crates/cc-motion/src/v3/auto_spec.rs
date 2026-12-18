//! src/motion3/auto-spec.js: what the agent may leave to the compiler before a spec is corrected and validated: it
//! writes judgment, the compiler writes the numbers that follow from it. Pure and idempotent.
//!   tempo   a key may give `after: "fast" | "normal" | "slow" | <frames>` instead of f: its frame is the previous key's
//!           plus a gap sized from how far its channels move (DESIGN speeds), fast 0.6x, slow 1.6x the time
//!   names   a key may carry `name`; any frame field written "@name" or "@name+3" / "@name-2" reads that key's frame
//!   frames  left out = "auto"
//!   root    [x, z]: the hips' height is the compiler's (the standing height)
//!   look    a key's `set.look` moves to spec.look, which the compiler turns into head angles per frame
//! authored_of: what the agent wrote, before skills expand: keys, keyed values, values per channel family.
use crate::v3::jsv::{self, finite, integer, js_space, present, spread, str_number, to_number};
use cc_doc::math::{hypot_of, round};
use cc_doc::Value;

/// m/s for root, foot and hand, deg/s, and s for a key with no measured move.
fn design(fam: &str) -> Option<f64> {
	match fam {
		"root" => Some(0.9),
		"foot" => Some(1.1),
		"hand" => Some(1.2),
		"deg" => Some(110.0),
		"other" => Some(0.5),
		_ => None,
	}
}
fn tempo(after: Option<&Value>) -> Option<f64> {
	match after.and_then(Value::as_str) {
		Some("fast") => Some(0.6),
		Some("normal") => Some(1.0),
		Some("slow") => Some(1.6),
		_ => None,
	}
}
const MIN_GAP: f64 = 4.0;
const MAX_GAP: f64 = 96.0;

/// `ch.replace(/_[lr]$/, "")`.
fn family(ch: &str) -> &str {
	if ch.len() >= 2 && (ch.ends_with("_l") || ch.ends_with("_r")) { &ch[..ch.len() - 2] } else { ch }
}

/// `Math.hypot(...a.map((x, i) => x - (b[i] ?? 0)))`.
fn dist(a: &[Value], b: &[Value]) -> f64 {
	let d: Vec<f64> = a.iter().enumerate().map(|(i, x)| to_number(Some(x)) - present(b.get(i)).map_or(0.0, |y| to_number(Some(y)))).collect();
	hypot_of(&d)
}

/// Seconds a key's move takes at normal tempo: the slowest of its channels against the state the keys before left.
fn move_seconds(set: Option<&Value>, state: &[(String, Value)]) -> f64 {
	let mut t = 0.0;
	let mut any = false;
	for (ch, v) in set.and_then(Value::as_obj).unwrap_or(&[]) {
		let Some(was) = state.iter().find(|(k, _)| k == ch).map(|(_, v)| v) else { continue };
		let fam = family(ch);
		if let (Value::Arr(v), Value::Arr(was)) = (v, was) {
			// a missing item is undefined: NaN where it is subtracted from, 0 where `?? 0` reads it
			let pick = |x: &Vec<Value>, missing: Value| -> Vec<Value> {
				let at = |i: usize| x.get(i).cloned().unwrap_or(missing.clone());
				if x.len() == 2 { vec![at(0), at(1)] } else { vec![at(0), at(2)] }
			};
			let d = if fam == "root" { dist(&pick(v, Value::Obj(Vec::new())), &pick(was, Value::Null)) } else { dist(v, was) };
			let speed = design(fam).unwrap_or(1.2);
			if !["root", "foot", "hand"].contains(&fam) {
				continue;
			}
			t = jsv::max(t, d / speed);
			any = true;
		} else if let (Some(x), Some(y)) = (v.as_finite(), was.as_finite()) {
			if !(ch.starts_with("w_") || ch.starts_with("armw_") || ch.starts_with("arm_")) {
				t = jsv::max(t, (x - y).abs() / 110.0);
				any = true;
			}
		}
	}
	if any { t } else { 0.5 }
}

type Names = Vec<(String, f64)>;

fn set_name(names: &mut Names, name: &str, f: f64) {
	match names.iter_mut().find(|(k, _)| k == name) {
		Some(slot) => slot.1 = f,
		None => names.push((name.to_string(), f)),
	}
}

fn is_key(k: &Value) -> bool {
	matches!(k, Value::Obj(_))
}

fn resolve_tempo(keys: &[Value], fps: f64) -> (Vec<Value>, Names) {
	let timed = keys.iter().any(|k| is_key(k) && (k.get("after").is_some() || (k.get("f").is_none() && jsv::truthy(k.get("set")))));
	if !timed {
		return (keys.to_vec(), names_of(keys));
	}
	let mut state: Vec<(String, Value)> = Vec::new();
	let mut names: Names = Vec::new();
	let mut out = Vec::new();
	let mut prev: Option<f64> = None;
	for key in keys {
		if !is_key(key) {
			out.push(key.clone());
			continue;
		}
		let after = key.get("after");
		let mut rest = key.clone();
		rest.remove("after");
		let name = rest.remove("name");
		let f = match integer(rest.get("f")) {
			Some(f) => f,
			None => {
				let gap = match finite(after) {
					Some(a) => round(a),
					None => round(move_seconds(rest.get("set"), &state) * tempo(after).unwrap_or(1.0) * fps),
				};
				match prev {
					None => finite(after).map_or(0.0, round),
					Some(p) => p + jsv::min(MAX_GAP, jsv::max(MIN_GAP, gap)),
				}
			}
		};
		if let Some(Value::Str(n)) = &name {
			set_name(&mut names, n, f);
		}
		for (ch, v) in rest.get("set").and_then(Value::as_obj).unwrap_or(&[]) {
			match state.iter_mut().find(|(k, _)| k == ch) {
				Some(slot) => slot.1 = v.clone(),
				None => state.push((ch.clone(), v.clone())),
			}
		}
		prev = Some(jsv::max(prev.unwrap_or(0.0), f));
		rest.set("f", Value::Num(f));
		out.push(rest);
	}
	(out, names)
}

fn names_of(keys: &[Value]) -> Names {
	let mut names = Vec::new();
	for k in keys {
		if let (Some(Value::Str(n)), Some(f)) = (k.get("name"), integer(k.get("f"))) {
			set_name(&mut names, n, f);
		}
	}
	names
}

/// NAME_REF = /^@([A-Za-z][\w-]*)\s*(?:([+-])\s*(\d+))?$/ -> (name, offset), with the regular expression's
/// backtracking: the longest name after which the rest reads as an optional offset.
fn name_ref(text: &str) -> Option<(String, f64)> {
	let body = text.strip_prefix('@')?;
	if !body.chars().next()?.is_ascii_alphabetic() {
		return None;
	}
	let run = body.find(|c: char| !(jsv::word(c) || c == '-')).unwrap_or(body.len());
	for end in (1..=run).rev() {
		let tail = body[end..].trim_start_matches(js_space);
		if tail.is_empty() {
			return Some((body[..end].to_string(), 0.0));
		}
		let sign = match tail.as_bytes()[0] {
			b'+' => 1.0,
			b'-' => -1.0,
			_ => continue,
		};
		let digits = tail[1..].trim_start_matches(js_space);
		if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
			return Some((body[..end].to_string(), sign * str_number(digits)));
		}
	}
	None
}

/// Every "@name[+-n]" string in the spec (outside key values) as the frame it names.
fn replace_names(value: &Value, names: &Names, in_set: bool) -> Value {
	match value {
		Value::Str(s) if !in_set => {
			if let Some((name, off)) = name_ref(s) {
				if let Some((_, f)) = names.iter().find(|(k, _)| *k == name) {
					return Value::Num(f + off);
				}
			}
			value.clone()
		}
		Value::Arr(items) => Value::Arr(items.iter().map(|v| replace_names(v, names, in_set)).collect()),
		Value::Obj(fields) => Value::Obj(fields.iter().map(|(k, v)| (k.clone(), replace_names(v, names, in_set || k == "set"))).collect()),
		_ => value.clone(),
	}
}

fn look_of(v: &Value) -> bool {
	match v {
		Value::Null | Value::Str(_) => true,
		Value::Arr(items) => items.len() == 3 && items.iter().all(|x| x.as_finite().is_some()),
		_ => false,
	}
}

/// The skeleton's standing hips height, `sk?.restWorldPos?.[sk.index?.Hips]?.[1] ?? 1.0`.
pub fn stand_y(sk: Option<&Value>) -> f64 {
	let hips = sk.and_then(|s| s.get("index")).and_then(|i| i.get("Hips")).and_then(Value::as_f64);
	let y = hips.and_then(|h| sk?.get("restWorldPos")?.as_arr()?.get(h as usize)?.as_arr()?.get(1));
	present(y).map_or(1.0, |v| to_number(Some(v)))
}

/// spec -> spec with tempo, names, frames, root [x, z] and look resolved (the same value when it used none of them).
/// sk: the rig's skeleton (rigs/index.js skeletonFor), read for its standing hips height only.
pub fn auto_spec(spec: &Value, sk: Option<&Value>) -> Value {
	if !matches!(spec, Value::Obj(_)) {
		return spec.clone();
	}
	let keys = spec.get("keys").and_then(Value::as_arr);
	let uses_keys = keys.map_or(false, |keys| {
		keys.iter().any(|k| {
			is_key(k) && {
				let set = k.get("set");
				k.get("after").is_some()
					|| k.get("name").is_some()
					|| (k.get("f").is_none() && jsv::truthy(set))
					|| set.and_then(|s| s.get("root")).and_then(Value::as_arr).map_or(false, |r| r.len() == 2)
					|| (jsv::truthy(set) && set.and_then(|s| s.get("look")).is_some())
			}
		})
	});
	if !uses_keys && spec.get("frames").is_some() {
		return spec.clone();
	}
	let mut s = spec.clone();
	if s.get("frames").is_none() {
		s.set("frames", Value::str("auto"));
	}
	if !uses_keys {
		return s;
	}
	let fps = present(s.get("fps")).map_or(24.0, |v| to_number(Some(v)));
	let (timed, names) = resolve_tempo(keys.unwrap(), fps);
	let stand = stand_y(sk);
	let mut look: Vec<Value> = s.get("look").and_then(Value::as_arr).map(|l| l.to_vec()).unwrap_or_default();
	let new_keys: Vec<Value> = timed
		.into_iter()
		.map(|k| {
			if !is_key(&k) || !jsv::truthy(k.get("set")) {
				return k;
			}
			let mut rest = k.clone();
			rest.remove("name");
			let mut set = spread(&[rest.get("set").unwrap()]);
			if let Some(r) = set.get("root").and_then(Value::as_arr) {
				if r.len() == 2 && r.iter().all(|x| x.as_finite().is_some()) {
					let root = Value::Arr(vec![r[0].clone(), Value::Num(stand), r[1].clone()]);
					set.set("root", root);
				}
			}
			if let Some(l) = set.get("look").cloned() {
				if look_of(&l) {
					let mut entry = Vec::new();
					if let Some(f) = rest.get("f") {
						entry.push(("f", f.clone()));
					}
					entry.push(("at", l));
					look.push(Value::obj(entry));
				}
				set.remove("look");
			}
			rest.set("set", set);
			rest
		})
		.filter(|k| !(is_key(k) && jsv::truthy(k.get("set")) && jsv::keys(k.get("set")).is_empty() && !jsv::truthy(k.get("step"))))
		.collect();
	s.set("keys", Value::Arr(new_keys));
	if !look.is_empty() {
		look.sort_by(|a, b| jsv::order(to_number(a.get("f")) - to_number(b.get("f"))));
		s.set("look", Value::Arr(look));
	}
	if !names.is_empty() {
		let keys = s.get("keys").cloned().unwrap();
		let mut replaced = replace_names(&s, &names, false);
		replaced.set("keys", keys);
		s = replaced;
	}
	s
}

/// What the agent wrote: { keys, values, byChannel } over spec.keys before skills expand, families without the side.
pub fn authored_of(spec: &Value) -> Value {
	let mut by_channel: Vec<(String, Value)> = Vec::new();
	let mut values = 0.0;
	let keys = spec.get("keys").and_then(Value::as_arr).unwrap_or(&[]);
	for k in keys {
		for ch in jsv::keys(present(k.get("set"))) {
			let fam = family(&ch);
			let fam = if fam.len() > 2 && fam.starts_with("w_") { "w_<anchor>".to_string() } else { fam.to_string() };
			match by_channel.iter_mut().find(|(k, _)| *k == fam) {
				Some(slot) => slot.1 = Value::Num(slot.1.as_f64().unwrap() + 1.0),
				None => by_channel.push((fam, Value::Num(1.0))),
			}
			values += 1.0;
		}
	}
	Value::obj(vec![("keys", Value::Num(keys.len() as f64)), ("values", Value::Num(values)), ("byChannel", Value::Obj(by_channel))])
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn tempo_names_root_and_look() {
		let spec = parse(r#"{"fps":24,"keys":[{"f":0,"name":"start","set":{"root":[0,0],"hand_l":[0,1,0]}},{"after":"slow","set":{"hand_l":[0,1,1.2],"look":"object:cup"}},{"after":10,"set":{}}],"goals":[{"at":"@start+3"}]}"#).unwrap();
		let out = auto_spec(&spec, None);
		// hand_l moves 1.2 m at 1.2 m/s: 1 s x 1.6 x 24 fps = 38 frames (Math.round(38.4))
		assert_eq!(out.to_json(), r#"{"fps":24,"keys":[{"f":0,"set":{"root":[0,1,0],"hand_l":[0,1,0]}},{"set":{"hand_l":[0,1,1.2]},"f":38}],"goals":[{"at":3}],"frames":"auto","look":[{"f":38,"at":"object:cup"}]}"#);
		let plain = parse(r#"{"frames":48,"keys":[{"f":0,"set":{"yaw":0}}]}"#).unwrap();
		assert_eq!(auto_spec(&plain, None), plain);
		assert_eq!(authored_of(&spec).to_json(), r#"{"keys":3,"values":4,"byChannel":{"root":1,"hand":2,"look":1}}"#);
		assert_eq!(name_ref("@a-3"), Some(("a-3".into(), 0.0)));
		assert_eq!(name_ref("@a - 3"), Some(("a".into(), -3.0)));
		assert_eq!(name_ref("@a- 3"), Some(("a".into(), -3.0)));
	}
}
