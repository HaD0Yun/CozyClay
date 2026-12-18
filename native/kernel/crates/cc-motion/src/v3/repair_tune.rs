//! Port of `src/motion3/repair-tune.js` (121 lines). C6. Repair's second move: a QA group just past its limit that
//! carries no patch. A compile is cheap, so repair tries a few small changes and keeps the best (repair.rs):
//!   cause "... use[i] <skill> ..."  each arg in SKILL_INFO[skill].tune, 1 then 2 steps either way
//!   SPEED/ACC/POP "between keys[a] fA and keys[b] fB"  key a 1 or 2 frames earlier, key b later
//!   GOAL up to 10 cm short: where the body stands at the worst frame (root keys there, else the last
//!     standIdle/walkTo before it, SKILL_INFO[skill].place), then the lean (5 deg)
//!   WRIST at the worst frame: a lean there (10, 20 or 30 deg forward of the lean before it, or 10 back, eased back
//!     12 frames either side), then the lean keys around it; none when fix.self's elbow turn bent it
//! Every candidate is a JSON Patch on the agent's spec; the order is fixed, so the search is deterministic.
use super::edit_lanes::Lanes;
use super::edit_vals::{arr, entries, finite, get, integer, obj, s, text};
use cc_doc::json::Value;

const NEAR: f64 = 0.5;
const STEPS: [f64; 4] = [-1.0, 1.0, -2.0, 2.0];
const PLACE_MAX: f64 = 0.1;
const LEAN: f64 = 5.0;
const LEANS: [f64; 4] = [10.0, 20.0, 30.0, -10.0];
const EASE: f64 = 12.0;

/// A JSON Patch operation list.
pub type Patch = Vec<Value>;

fn op(op_: &str, path: String, value: Value) -> Value {
	obj(vec![("op", s(op_)), ("path", s(path)), ("value", value)])
}
fn round4(v: f64) -> f64 {
	crate::math::round(v * 1e4) / 1e4
}

/// `use[(\d+)] (\w+)` in a cause.
fn use_ref(cause: &str) -> Option<(usize, String)> {
	let mut from = 0;
	while let Some(at) = cause[from..].find("use[") {
		let start = from + at;
		// \b before "use": not after a word character
		let word_before = cause[..start].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_');
		let rest = &cause[start + 4..];
		let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
		if !word_before && !digits.is_empty() {
			let after = &rest[digits.len()..];
			if let Some(name) = after.strip_prefix("] ") {
				let skill: String = name.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
				if !skill.is_empty() {
					return Some((digits.parse().unwrap_or(usize::MAX), skill));
				}
			}
		}
		from = start + 4;
	}
	None
}

/// use[i] <skill>: one patch per tune arg and step, smallest steps first.
fn skill_candidates<L: Lanes>(l: &L, cause: &str, spec: &Value) -> Vec<Patch> {
	let Some((i, name)) = use_ref(cause) else { return Vec::new() };
	let u = super::edit_vals::at(get(spec, "use"), i);
	if text(get(u, "skill")) != name || u.is_null() {
		return Vec::new();
	}
	let info = get(l.skill_info(), &name);
	let tune = get(info, "tune");
	if !super::edit_vals::truthy(tune) {
		return Vec::new();
	}
	let args = u.get("args");
	let mut out = Vec::new();
	for n in [1.0, 2.0] {
		for (arg, step) in entries(tune) {
			let step = step.as_f64().unwrap_or(f64::NAN);
			let schema = get(get(info, "args"), arg);
			let now = match args.and_then(|a| a.get(arg)) {
				Some(v) if !v.is_null() => v.clone(),
				_ => get(schema, "default").clone(),
			};
			let Some(now) = finite(&now) else { continue };
			for sg in STEPS.iter().filter(|s| s.abs() == n) {
				let raw = now + sg * step;
				let value = if text(get(schema, "type")) == "integer" { crate::math::round(raw) } else { round4(raw) };
				if !(value > 0.0) || value == now {
					continue;
				}
				out.push(match args {
					Some(a) if !a.is_null() => vec![op(if a.get(arg).is_none() { "add" } else { "replace" }, format!("/use/{i}/args/{arg}"), Value::Num(value))],
					_ => vec![op("add", format!("/use/{i}/args"), Value::obj(vec![(arg.as_str(), Value::Num(value))]))],
				});
			}
		}
	}
	out
}

/// `between keys[a] fA and keys[b] fB` in a cause.
fn key_pair(cause: &str) -> Option<[usize; 4]> {
	let at = cause.find("between keys[")?;
	let rest = &cause[at + "between keys[".len()..];
	let num = |s: &str| -> Option<(usize, usize)> {
		let d: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
		(!d.is_empty()).then(|| (d.parse().unwrap_or(usize::MAX), d.len()))
	};
	let (a, la) = num(rest)?;
	let rest = rest[la..].strip_prefix("] f")?;
	let (fa, lfa) = num(rest)?;
	let rest = rest[lfa..].strip_prefix(" and keys[")?;
	let (b, lb) = num(rest)?;
	let rest = rest[lb..].strip_prefix("] f")?;
	let (fb, _) = num(rest)?;
	Some([a, fa, b, fb])
}

/// SPEED/ACC/POP between two of the agent's keys: more frames between them, 1 then 2.
fn key_candidates(g: &Value, cause: &str, spec: &Value) -> Vec<Patch> {
	if !["SPEED", "ACC", "POP"].contains(&text(get(g, "kind")).as_str()) {
		return Vec::new();
	}
	let Some([a, fa, b, fb]) = key_pair(cause) else { return Vec::new() };
	let keys = get(spec, "keys");
	let kf = |i: usize| super::edit_vals::at(keys, i).get("f").and_then(Value::as_f64);
	if kf(a) != Some(fa as f64) || kf(b) != Some(fb as f64) {
		return Vec::new();
	}
	let last = integer(get(spec, "frames")).map(|f| f - 1.0).unwrap_or(f64::INFINITY);
	let mut out = Vec::new();
	for n in [1.0, 2.0] {
		if fa as f64 - n >= 0.0 {
			out.push(vec![op("replace", format!("/keys/{a}/f"), Value::Num(fa as f64 - n))]);
		}
		if fb as f64 + n <= last {
			out.push(vec![op("replace", format!("/keys/{b}/f"), Value::Num(fb as f64 + n))]);
		}
	}
	out
}

/// One step (n = 1 or 2, either way) of what places the body at frame f, then of the lean.
fn place_steps<L: Lanes>(l: &L, spec: &Value, f: f64, n: f64) -> Vec<Patch> {
	let keys = arr(get(spec, "keys"));
	let mut out = Vec::new();
	let mut skills: Vec<(usize, &Value)> = arr(get(spec, "use")).iter().enumerate().filter(|(_, u)| {
		let sk = text(get(u, "skill"));
		(sk == "standIdle" || sk == "walkTo") && get(u, "f0").as_f64().is_some_and(|f0| f0 <= f)
	}).collect();
	skills.sort_by(|a, b| get(a.1, "f0").as_f64().unwrap_or(0.0).partial_cmp(&get(b.1, "f0").as_f64().unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal));
	let skill = skills.last().copied();
	let after = skill.map(|(_, u)| get(u, "f0").as_f64().unwrap_or(f64::NAN)).unwrap_or(-1.0);
	let roots: Vec<(usize, &Value)> = keys.iter().enumerate().filter(|(_, k)| {
		let r = get(get(k, "set"), "root");
		matches!(r, Value::Arr(a) if a.len() == 3) && finite(get(k, "f")).is_some_and(|kf| kf > after)
	}).collect();
	if roots.iter().any(|(_, k)| get(k, "f").as_f64().is_some_and(|kf| kf <= f)) {
		for axis in [0usize, 2] {
			for sg in [-n, n] {
				out.push(roots.iter().map(|(j, k)| {
					let r = arr(get(get(k, "set"), "root"));
					let v: Vec<Value> = r.iter().enumerate().map(|(a, x)| if a == axis { Value::Num(round4(x.as_f64().unwrap_or(f64::NAN) + sg * 0.03)) } else { x.clone() }).collect();
					op("replace", format!("/keys/{j}/set/root"), Value::Arr(v))
				}).collect());
			}
		}
	} else if let Some((i, u)) = skill {
		let skname = text(get(u, "skill"));
		let info = get(l.skill_info(), &skname);
		let place = get(info, "place");
		let steps = get(get(u, "args"), "steps").as_f64().unwrap_or(8.0);
		let args = u.get("args").filter(|a| !a.is_null());
		for (arg, step) in entries(place) {
			let step = step.as_f64().unwrap_or(f64::NAN);
			if arg == "step" && steps <= 2.0 {
				continue;
			}
			let now = match args.and_then(|a| a.get(arg)) {
				Some(v) if !v.is_null() => v.clone(),
				_ => get(get(get(info, "args"), arg), "default").clone(),
			};
			let set = |value: Value| -> Patch {
				match args {
					Some(a) => vec![op(if a.get(arg).is_none() { "add" } else { "replace" }, format!("/use/{i}/args/{arg}"), value)],
					None => vec![op("add", format!("/use/{i}/args"), Value::obj(vec![(arg.as_str(), value)]))],
				}
			};
			if let Value::Arr(now) = &now {
				for axis in [0, now.len().saturating_sub(1)] {
					for sg in [-n, n] {
						out.push(set(Value::Arr(now.iter().enumerate().map(|(a, v)| if a == axis { Value::Num(round4(v.as_f64().unwrap_or(f64::NAN) + sg * step)) } else { v.clone() }).collect())));
					}
				}
			} else if let Some(now) = finite(&now) {
				for sg in [-n, n] {
					if now + sg * step > 0.05 {
						out.push(set(Value::Num(round4(now + sg * step))));
					}
				}
			}
		}
	}
	let mut pitched: Vec<(f64, usize)> = keys.iter().enumerate().filter(|(_, k)| finite(get(get(k, "set"), "spine_pitch")).is_some() && finite(get(k, "f")).is_some()).map(|(j, k)| (get(k, "f").as_f64().unwrap(), j)).collect();
	pitched.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
	let lean: Vec<usize> = [pitched.iter().filter(|p| p.0 <= f).last(), pitched.iter().find(|p| p.0 > f)].into_iter().flatten().map(|p| p.1).collect();
	if !lean.is_empty() {
		for sg in [n, -n] {
			out.push(lean.iter().map(|j| op("replace", format!("/keys/{j}/set/spine_pitch"), Value::Num(get(get(&keys[*j], "set"), "spine_pitch").as_f64().unwrap() + sg * LEAN))).collect());
		}
	}
	out
}

/// WRIST: a spine_pitch key at f that leans the upper body by d from the lean before it, eased back over EASE frames
/// where no lean key is nearer.
fn lean_steps(spec: &Value, f: f64) -> Vec<Patch> {
	let keys = arr(get(spec, "keys"));
	let at = crate::math::round(f);
	let last = integer(get(spec, "frames")).map(|f| f - 1.0).unwrap_or(f64::INFINITY);
	let mut pitched: Vec<&Value> = keys.iter().filter(|k| finite(get(k, "f")).is_some() && finite(get(get(k, "set"), "spine_pitch")).is_some()).collect();
	pitched.sort_by(|a, b| get(a, "f").as_f64().unwrap().partial_cmp(&get(b, "f").as_f64().unwrap()).unwrap());
	let kf = |k: &Value| get(k, "f").as_f64().unwrap();
	let pitch = |k: &Value| get(get(k, "set"), "spine_pitch").as_f64().unwrap();
	let prev = pitched.iter().filter(|k| kf(k) < at).last().copied();
	let next = pitched.iter().find(|k| kf(k) > at).copied();
	let base = prev.map(pitch).unwrap_or(0.0);
	let same = keys.iter().position(|k| get(k, "f").as_f64() == Some(at) && matches!(get(k, "set"), Value::Obj(_)));
	LEANS
		.iter()
		.map(|d| {
			let value = base + d;
			let mut ops = vec![match same {
				Some(j) => op(if keys[j].get("set").and_then(|s| s.get("spine_pitch")).is_none() { "add" } else { "replace" }, format!("/keys/{j}/set/spine_pitch"), Value::Num(value)),
				None => op("add", "/keys/-".into(), obj(vec![("f", Value::Num(at)), ("set", obj(vec![("spine_pitch", Value::Num(value))]))])),
			}];
			if prev.is_none_or(|p| at - kf(p) > EASE) && at - EASE >= 0.0 {
				ops.push(op("add", "/keys/-".into(), obj(vec![("f", Value::Num(at - EASE)), ("set", obj(vec![("spine_pitch", Value::Num(base))]))])));
			}
			if next.is_none_or(|n| kf(n) - at > EASE) && at + EASE <= last {
				ops.push(op("add", "/keys/-".into(), obj(vec![("f", Value::Num(at + EASE)), ("set", obj(vec![("spine_pitch", Value::Num(next.map(pitch).unwrap_or(base)))]))])));
			}
			ops
		})
		.collect()
}

/// `tuneCandidates(g, spec)` -> patches (each a JSON Patch on spec; none when the group is not near its limit, already
/// carries a patch, or its cause names nothing tunable; a GOAL group up to 10 cm short also gets the placement steps).
pub fn tune_candidates<L: Lanes>(l: &L, g: &Value, spec: &Value) -> Vec<Patch> {
	let Value::Str(cause) = get(g, "cause") else { return Vec::new() };
	let kind = text(get(g, "kind"));
	if kind == "WRIST" && cause.starts_with("fix.self") {
		return Vec::new();
	}
	let worst = finite(get(g, "worstFrame"));
	if kind == "WRIST" {
		if let Some(w) = worst {
			let mut out = lean_steps(spec, w);
			for n in [1.0, 2.0] {
				out.extend(place_steps(l, spec, w, n).into_iter().filter(|p| p.iter().all(|o| text(get(o, "path")).ends_with("/spine_pitch"))));
			}
			return out;
		}
	}
	let near_limit = l.excess_of(g) <= NEAR * crate::math::max(get(g, "limit").as_f64().unwrap_or(f64::NAN).abs(), 0.01);
	let mut near = Vec::new();
	if !super::edit_vals::truthy(get(g, "patch")) && near_limit {
		near.extend(skill_candidates(l, cause, spec));
		near.extend(key_candidates(g, cause, spec));
	}
	let Some(w) = worst.filter(|_| kind == "GOAL") else { return near };
	if l.excess_of(g) > PLACE_MAX {
		return near;
	}
	near.extend(place_steps(l, spec, w, 1.0));
	near.extend(place_steps(l, spec, w, 2.0));
	near
}

/// A patch as a JSON value (for callers that hand it on).
pub fn patch_value(p: &Patch) -> Value {
	Value::Arr(p.clone())
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::v3::edit_lanes::tests::Fake;
	use cc_doc::json::parse;

	#[test]
	fn causes_are_read() {
		assert_eq!(use_ref("hand_l hits table: use[2] walkTo stride"), Some((2, "walkTo".into())));
		assert_eq!(use_ref("reuse[2] walkTo"), None);
		assert_eq!(key_pair("speed between keys[1] f10 and keys[2] f14 too fast"), Some([1, 10, 2, 14]));
	}

	#[test]
	fn key_pairs_spread() {
		let spec = parse(r#"{"frames":16,"keys":[{"f":0},{"f":10},{"f":14}]}"#).unwrap();
		let g = parse(r#"{"kind":"POP","cause":"between keys[1] f10 and keys[2] f14"}"#).unwrap();
		let c = key_candidates(&g, "between keys[1] f10 and keys[2] f14", &spec);
		let paths: Vec<String> = c.iter().map(|p| format!("{} {}", text(get(&p[0], "path")), text(get(&p[0], "value")))).collect();
		assert_eq!(paths, vec!["/keys/1/f 9", "/keys/2/f 15", "/keys/1/f 8"]);
	}

	#[test]
	fn wrist_leans() {
		let l = Fake::default();
		let spec = parse(r#"{"frames":100,"keys":[{"f":0,"set":{"spine_pitch":5}},{"f":40,"set":{"root":[0,1,0]}}]}"#).unwrap();
		let g = parse(r#"{"kind":"WRIST","cause":"wrist bent","worstFrame":40.2}"#).unwrap();
		let c = tune_candidates(&l, &g, &spec);
		// four leans (each with the ease keys), then the lean of the key before, both ways, at n = 1 and 2
		assert_eq!(c.len(), 8);
		assert_eq!(c[0][0], parse(r#"{"op":"add","path":"/keys/1/set/spine_pitch","value":15}"#).unwrap());
		assert_eq!(c[0].len(), 3);
		assert_eq!(c[4], vec![parse(r#"{"op":"replace","path":"/keys/0/set/spine_pitch","value":10}"#).unwrap()]);
	}
}
