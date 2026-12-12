//! Port of `src/motion3/skills/index.js`. Skill library: parameterised spec builders the agent calls with spec.use
//! instead of writing every key. use: [{ skill, args, f0 }] expands, in order, into keys, anchors, props, fits,
//! objects, checks and channels (the extra channels a skill keys) before compile; each skill reads the pose the earlier
//! keys leave at its f0. The agent's own keys come after the skill keys (a key of the agent wins on the same frame),
//! and the agent's own anchors/props/fits replace a skill's of the same name. Every refusal here is model-read: the
//! JS's words.
use super::host::{Ctx, Fit, Host};
use super::info::skill_info;
use crate::v3::val::{fields, integer, num, num_text, spread, stringify, text};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_skeleton::Skeleton;
use std::cell::RefCell;

type Skill = fn(&mut Ctx) -> Result<Value, String>;

/// `SKILLS`, in the JS's order.
const SKILLS: [(&str, Skill); 10] = [
	("standIdle", super::basic::stand_idle),
	("sitInSeat", super::car::sit_in_seat),
	("exitCar", super::car::exit_car),
	("walkTo", super::basic::walk_to),
	("reachGrip", super::basic::reach_grip),
	("smokeCigarette", super::smoke::smoke_cigarette),
	("flip", super::flip::flip),
	("hitReaction", super::impact::hit_reaction),
	("throwObject", super::throw::throw_object),
	("catchObject", super::catch::catch_object),
];

/// `SKILL_NAMES`.
pub fn skill_names() -> Vec<String> {
	SKILLS.iter().map(|(n, _)| n.to_string()).collect()
}

fn skill(name: Option<&Value>) -> Option<Skill> {
	let name = name?.as_str()?;
	SKILLS.iter().find(|(n, _)| *n == name).map(|(_, f)| *f)
}

fn bad(msg: &str) -> String {
	format!("MOTION_SPEC_INVALID: {msg}")
}
fn same(a: &Value, b: &Value) -> bool {
	a.to_json() == b.to_json()
}

fn merge_named(into: &mut Value, part: Option<&Value>, what: &str, tag: &str) -> Result<(), String> {
	for (name, v) in fields(part) {
		if let Some(was) = into.get(name) {
			if crate::v3::val::truthy_ref(was) && !same(was, v) {
				return Err(bad(&format!("{tag} defines {what}.{name} differently from an earlier skill; rename one or define it yourself in spec.{what}")));
			}
		}
		into.set(name, v.clone());
	}
	Ok(())
}

/// Lists merge without duplicates; anything else (an unknown check, a non-list) passes on for the validator to name.
fn merge_checks(into: &mut Value, part: Option<&Value>) {
	for (name, v) in fields(part) {
		if name == "limits" && matches!(v, Value::Obj(_)) {
			let merged = spread(into.get("limits"), Some(v));
			into.set("limits", merged);
			continue;
		}
		let into_is_list = matches!(into.get(name), Some(Value::Arr(_)));
		if !matches!(v, Value::Arr(_)) || (into.get(name).is_some() && !into_is_list) {
			into.set(name, v.clone());
			continue;
		}
		if into.get(name).is_none() {
			into.set(name, Value::Arr(Vec::new()));
		}
		let list = into.get_mut(name).and_then(Value::as_arr_mut).unwrap();
		for item in v.as_arr().unwrap() {
			if !list.iter().any(|x| same(x, item)) {
				list.push(item.clone());
			}
		}
	}
}

fn is_open(v: &Value) -> bool {
	matches!(v, Value::Obj(_)) && match v.get("range") {
		Some(r) if !r.is_null() => true,
		_ => v.get("search").is_some(),
	}
}
fn said(t: &Value) -> String {
	match t.get("description") {
		Some(d) if crate::v3::val::truthy_ref(d) => format!(" ({})", text(Some(d))),
		_ => String::new(),
	}
}

/// What is wrong with one skill arg against its schema fragment (info.rs): a value of the wrong kind, an enum miss;
/// None when fine or not checked.
fn arg_problem(host: &dyn Host, at: &str, v: Option<&Value>, t: Option<&Value>) -> Option<String> {
	let (Some(t), Some(v)) = (t, v) else { return None };
	if is_open(v) {
		return None;
	}
	let ty = t.get("type").and_then(Value::as_str);
	if let Some(Value::Arr(en)) = t.get("enum") {
		if !en.iter().any(|e| e == v) {
			return Some(format!(
				"{at} must be one of {}{}, got {}{}",
				en.iter().map(Value::to_json).collect::<Vec<_>>().join(", "),
				said(t),
				host.fmt(Some(v)),
				host.did_you_mean(&text(Some(v)), &en.iter().map(|e| text(Some(e))).collect::<Vec<_>>())
			));
		}
	}
	if (ty == Some("number") || ty == Some("integer")) && !v.as_f64().is_some_and(f64::is_finite) {
		return Some(format!("{at} must be a number{}, got {}", said(t), host.fmt(Some(v))));
	}
	if ty == Some("string") && !matches!(v, Value::Str(_)) {
		return Some(format!("{at} must be a string{}, got {}", said(t), host.fmt(Some(v))));
	}
	if ty == Some("boolean") && !matches!(v, Value::Bool(_)) {
		return Some(format!("{at} must be true or false{}, got {}", said(t), host.fmt(Some(v))));
	}
	if ty == Some("array") && t.get("items").and_then(|i| i.get("type")).and_then(Value::as_str) == Some("number") {
		let min = num(t.get("minItems")).unwrap_or(0.0);
		let ok = matches!(v, Value::Arr(a) if a.len() as f64 >= min && a.iter().all(|x| x.as_f64().is_some_and(f64::is_finite) || is_open(x)));
		if !ok {
			let shape = if min == 2.0 { "[x, z]" } else if min == 3.0 { "[x, y, z]" } else { "an array of numbers" };
			return Some(format!("{at} must be {shape}{}, got {}", said(t), host.fmt(Some(v))));
		}
	}
	None
}

/// Every problem of spec.use that needs no expansion, all at once: the entry's shape, the skill name, unknown fields
/// and args, args of the wrong kind, required args, f0. lenient (a saved take) checks only what expansion cannot do
/// without.
fn usage_problems(host: &dyn Host, spec: &Value, lenient: bool) -> Vec<String> {
	let Some(Value::Arr(uses)) = spec.get("use") else {
		return vec![format!("spec.use must be a list of {{ skill, f0, args? }} entries, got {}", host.fmt(spec.get("use"))), host.repair_line("use", None)];
	};
	let mut out = Vec::new();
	// at: the field the problem is about; the first one's goes into the repair line with its entry's skill
	let mut first: Option<(String, Option<String>)> = None;
	let mut add = |msg: String, at: String, skill: Option<String>, out: &mut Vec<String>| {
		if first.is_none() {
			first = Some((at, skill));
		}
		out.push(msg);
	};
	let names = skill_names();
	// the schema tables, read only when the entries are checked in full (not lenient)
	let use_fields = if lenient { Vec::new() } else { host.use_fields() };
	for (i, u) in uses.iter().enumerate() {
		if !matches!(u, Value::Obj(_)) {
			add(format!("use[{i}] must be {{ skill, f0, args? }}, got {}", host.fmt(Some(u))), format!("use[{i}]"), None, &mut out);
			continue;
		}
		if skill(u.get("skill")).is_none() {
			let s = text(u.get("skill"));
			add(format!("use[{i}].skill \"{s}\" is not a skill{} (skills: {})", host.did_you_mean(&s, &names), names.join(", ")), format!("use[{i}].skill"), None, &mut out);
			continue;
		}
		let sk_name = u.get("skill").and_then(Value::as_str).unwrap().to_string();
		if !lenient {
			for (f, _) in fields(Some(u)) {
				if !use_fields.contains(f) {
					add(format!("use[{i}] has unknown field \"{f}\"{}; an entry is {{ skill, f0, args? }}", host.suggest_field(f, &use_fields)), format!("use[{i}].{f}"), Some(sk_name.clone()), &mut out);
				}
			}
		}
		let args = u.get("args");
		if args.is_some() && !matches!(args, Some(Value::Obj(_))) {
			add(format!("use[{i}].args must be an object, got {}", stringify(args)), format!("use[{i}].args"), Some(sk_name.clone()), &mut out);
		} else if !lenient {
			let si = skill_info(host).get(&sk_name);
			let schema = si.and_then(|s| s.get("args"));
			let known: Vec<String> = fields(schema).iter().map(|(k, _)| k.clone()).collect();
			for (a, v) in fields(args) {
				if !known.contains(a) {
					add(format!("use[{i}].args.{a} is not an arg of {sk_name}{} (args: {})", host.suggest_field(a, &known), known.join(", ")), format!("use[{i}].args.{a}"), Some(sk_name.clone()), &mut out);
				} else if let Some(p) = arg_problem(host, &format!("use[{i}].args.{a}"), Some(v), schema.and_then(|s| s.get(a))) {
					add(p, format!("use[{i}].args.{a}"), Some(sk_name.clone()), &mut out);
				}
			}
			for a in si.and_then(|s| s.get("required")).and_then(Value::as_arr).unwrap_or(&[]) {
				let a = text(Some(a));
				if args.and_then(|x| x.get(&a)).is_none() {
					let s = schema.and_then(|s| s.get(&a)).map(said).unwrap_or_default();
					add(format!("use[{i}] {sk_name} needs args.{a}{s}"), format!("use[{i}].args.{a}"), Some(sk_name.clone()), &mut out);
				}
			}
		}
		// past the last frame is said in order below, beside what an earlier skill needs
		if !integer(u.get("f0")) || num(u.get("f0")).unwrap() < 0.0 {
			add(format!("use[{i}].f0 must be an integer frame, 0 or more (the frame the skill starts at), got {}", stringify(u.get("f0"))), format!("use[{i}].f0"), Some(sk_name.clone()), &mut out);
		}
	}
	match first {
		Some((at, s)) => {
			out.push(host.repair_line(&at, s.as_deref()));
			out
		}
		None => out,
	}
}

/// expandUse's options: the skeleton, the motion scene, lenient (a saved take), auto (frames "auto"), and walkTo's fit.
pub struct Opts<'a> {
	pub sk: &'a Skeleton,
	pub scene: &'a Value,
	pub lenient: bool,
	pub auto: bool,
	pub fit: Option<&'a RefCell<Fit>>,
}

/// `expandUse(spec, { sk, scene, lenient, auto, fit })` -> (plain spec (no use), used: [{ skill, f0, end, paced?, cut?,
/// placed?, adjust? }]); every problem of the use entries themselves is refused at once (usage_problems); lenient
/// ignores unknown use[i] fields and args. fit lets a skill fit its own args to what they ask for (walkTo: the stride to
/// reach to), as adjust: { args, note }, or refuse into fit.refusals. auto lets a skill that holds to the last frame end
/// where its own motion ends. A skill whose release or settle the last frame cuts ends there holding (cut says so); one
/// that needs frames past the last for its own motion is refused.
pub fn expand_use(host: &dyn Host, spec: &Value, opts: &Opts) -> Result<(Value, Vec<Value>), String> {
	// no use, or (a saved take, lenient) one in another shape: nothing to expand; any other shape is refused
	let uses = spec.get("use");
	let empty = matches!(uses, Some(Value::Arr(a)) if a.is_empty());
	if crate::v3::val::nullish(uses) || empty || (opts.lenient && !matches!(uses, Some(Value::Arr(_)))) {
		return Ok((spec.clone(), Vec::new()));
	}
	let problems = usage_problems(host, spec, opts.lenient);
	if !problems.is_empty() {
		return Err(bad(&problems.join("\n")));
	}
	let uses = uses.and_then(Value::as_arr).unwrap().to_vec();
	let own: Vec<Value> = spec
		.get("keys")
		.and_then(Value::as_arr)
		.unwrap_or(&[])
		.iter()
		.enumerate()
		.map(|(i, k)| {
			let mut k = if matches!(k, Value::Obj(_)) { k.clone() } else { Value::Obj(Vec::new()) };
			k.set("src", Value::str(format!("keys[{i}]")));
			k
		})
		.collect();
	let (mut anchors, mut props, mut objects, mut checks, mut fills) = (Value::Obj(Vec::new()), Value::Obj(Vec::new()), Value::Obj(Vec::new()), Value::Obj(Vec::new()), Value::Obj(Vec::new()));
	let (mut fits, mut channels, mut goals): (Vec<Value>, Vec<Value>, Vec<Value>) = (Vec::new(), Vec::new(), Vec::new());
	let mut skill_keys: Vec<Value> = Vec::new();
	let mut used = Vec::new();
	let frames = num(spec.get("frames")).unwrap_or(f64::NAN);
	let fix = spec.get("fix");
	let self_fix = fix != Some(&Value::Bool(false)) && fix.and_then(|f| f.get("self")) != Some(&Value::Bool(false));
	let place = host.fix_stance(fix);
	for (i, u) in uses.iter().enumerate() {
		let name = u.get("skill").and_then(Value::as_str).unwrap().to_string();
		let tag = format!("use[{i}] {name}");
		let f0 = num(u.get("f0")).unwrap();
		if f0 > frames - 1.0 {
			return Err(bad(&format!("use[{i}].f0 must be an integer frame within 0..{}, got {}", num_text(frames - 1.0), stringify(u.get("f0")))));
		}
		let keys: Vec<Value> = skill_keys.iter().chain(own.iter()).cloned().collect();
		let state = host.state_at(&keys, f0);
		let mut ctx = Ctx {
			host,
			sk: opts.sk,
			scene: opts.scene,
			frames,
			fps: num(spec.get("fps").filter(|v| !v.is_null())).unwrap_or(24.0),
			auto: opts.auto,
			fit: opts.fit,
			props: spread(Some(&props), spec.get("props")),
			self_fix,
			f0,
			args: u.get("args").filter(|v| !v.is_null()).cloned().unwrap_or(Value::Obj(Vec::new())),
			tag: tag.clone(),
			keys,
			uses: uses.clone(),
			index: i,
			place: place.clone(),
			state,
			anchors: spread(Some(&anchors), spec.get("anchors")),
			objects: spread(Some(&objects), spec.get("objects")),
			until: None,
		};
		let part = skill(u.get("skill")).unwrap()(&mut ctx)?;
		let part_keys = part.get("keys").and_then(Value::as_arr).unwrap_or(&[]);
		let end = part.get("end").filter(|v| !v.is_null()).and_then(Value::as_f64).unwrap_or(f0);
		let last = crate::v3::val::max_of(std::iter::once(end).chain(part_keys.iter().map(|k| num(k.get("f")).unwrap_or(f64::NAN))));
		if last > frames - 1.0 {
			return Err(bad(&format!(
				"{tag} needs {} frames from f{} (to f{}), past the last frame f{}; set frames >= {} or frames: \"auto\"",
				num_text(last - f0),
				num_text(f0),
				num_text(last),
				num_text(frames - 1.0),
				num_text(last + 1.0)
			)));
		}
		for k in part_keys {
			let mut k = k.clone();
			if k.get("src").is_none_or(Value::is_null) {
				k.set("src", Value::str(&tag));
			}
			skill_keys.push(k);
		}
		merge_named(&mut anchors, part.get("anchors"), "anchors", &tag)?;
		merge_named(&mut props, part.get("props"), "props", &tag)?;
		merge_named(&mut objects, part.get("objects"), "objects", &tag)?;
		for fit in part.get("fits").and_then(Value::as_arr).unwrap_or(&[]) {
			if !fits.iter().any(|x| same(x, fit)) {
				fits.push(fit.clone());
			}
		}
		for ch in part.get("channels").and_then(Value::as_arr).unwrap_or(&[]) {
			if !channels.contains(ch) {
				channels.push(ch.clone());
			}
		}
		merge_checks(&mut checks, part.get("checks"));
		// fields a skill fills into an entry when it leaves them out (throwObject: a carry's release and fall)
		for (id, f) in fields(part.get("fills")) {
			let merged = spread(fills.get(id), Some(f));
			fills.set(id, merged);
		}
		goals.extend(part.get("goals").and_then(Value::as_arr).unwrap_or(&[]).iter().cloned());
		let mut entry = Value::obj(vec![("skill", Value::str(&name)), ("f0", Value::Num(f0))]);
		if let Some(e) = part.get("end") {
			entry.set("end", e.clone());
		}
		for k in ["paced", "cut", "placed", "adjust"] {
			if let Some(v) = part.get(k).filter(|v| crate::v3::val::truthy_ref(v)) {
				entry.set(k, v.clone());
			}
		}
		used.push(entry);
	}
	let mut out = spec.clone();
	out.set("keys", Value::Arr(skill_keys.into_iter().chain(own).collect()));
	out.set("anchors", spread(Some(&anchors), spec.get("anchors")));
	out.set("props", spread(Some(&props), spec.get("props")));
	out.set("objects", spread(Some(&objects), spec.get("objects")));
	if let Some(Value::Arr(mine)) = spec.get("channels") {
		for ch in mine {
			if !channels.contains(ch) {
				channels.push(ch.clone());
			}
		}
	}
	if !channels.is_empty() {
		out.set("channels", Value::Arr(channels));
	}
	let mine: Vec<Value> = match spec.get("fits") {
		Some(Value::Arr(a)) => a.clone(),
		_ => Vec::new(),
	};
	let mut all: Vec<Value> = fits.into_iter().filter(|f| !mine.iter().any(|m| m.get("side") == f.get("side") && m.get("anchor") == f.get("anchor"))).collect();
	all.extend(mine);
	out.set("fits", Value::Arr(all));
	merge_checks(&mut checks, spec.get("checks"));
	out.set("checks", checks);
	for (id, f) in fields(Some(&fills)) {
		if let Some(o) = out.get("objects").and_then(|o| o.get(id)).filter(|o| crate::v3::val::truthy_ref(o)).cloned() {
			let filled = spread(Some(f), Some(&o));
			if let Some(objs) = out.get_mut("objects") {
				objs.set(id, filled);
			}
		}
	}
	if !goals.is_empty() {
		goals.extend(spec.get("goals").and_then(Value::as_arr).unwrap_or(&[]).iter().cloned());
		out.set("goals", Value::Arr(goals));
	}
	out.remove("use");
	Ok((out, used))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn checks_merge_as_the_js_does() {
		let mut into = cc_doc::json::parse(r#"{"contacts":[{"a":1}],"limits":{"x":1},"odd":3}"#).unwrap();
		merge_checks(&mut into, Some(&cc_doc::json::parse(r#"{"contacts":[{"a":1},{"b":2}],"limits":{"y":2},"odd":[1],"new":[5]}"#).unwrap()));
		assert_eq!(into.to_json(), r#"{"contacts":[{"a":1},{"b":2}],"limits":{"x":1,"y":2},"odd":[1],"new":[5]}"#);
		assert!(is_open(&cc_doc::json::parse(r#"{"range":[0,1]}"#).unwrap()));
		assert!(!is_open(&cc_doc::json::parse(r#"{"x":1}"#).unwrap()));
		assert_eq!(skill_names().len(), 10);
	}

	#[test]
	fn a_named_part_twice_differently_is_refused() {
		let mut into = Value::Obj(Vec::new());
		merge_named(&mut into, Some(&cc_doc::json::parse(r#"{"grip":{"hand":"r"}}"#).unwrap()), "props", "use[0] a").unwrap();
		merge_named(&mut into, Some(&cc_doc::json::parse(r#"{"grip":{"hand":"r"}}"#).unwrap()), "props", "use[1] b").unwrap();
		let e = merge_named(&mut into, Some(&cc_doc::json::parse(r#"{"grip":{"hand":"l"}}"#).unwrap()), "props", "use[2] c").unwrap_err();
		assert_eq!(e, "MOTION_SPEC_INVALID: use[2] c defines props.grip differently from an earlier skill; rename one or define it yourself in spec.props");
	}
}
