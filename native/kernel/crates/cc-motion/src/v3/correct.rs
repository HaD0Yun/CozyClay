//! src/motion3/correct.js. C21. Corrections: slips in a sent spec that have one reading, fixed before the spec is
//! stored, each named in output.adjusted ("corrected: ...") so the compile goes on instead of being refused. A name is
//! corrected only when exactly one known name matches it once case, "_", "-" and spaces are ignored (spinePitch ->
//! spine_pitch, walk_to -> walkTo), when it is a plural or a singular of one (goal -> goals), or by the short alias
//! lists below (arm_swing_l -> aswing_l, pos -> p on a world anchor), and the right name is not there already. Anything
//! with two readings stays for the validator to refuse with every problem listed.
//!   spec.use sent as one entry or as entries keyed by their skill, f0 as a number string (use_shape.rs)
//!   spec fields, use[i] skill names and fields, use[i].args names (an arg of the skill written beside args moves into
//!   it, args.f0 moves out), key channels and finger presets, object key and fall fields, goal, fit and check entry
//!   fields, anchor fields
//!   generators[i] with to, arrive, a single heading or type "walkTo" -> a walkTo use entry (the walk that heads for a
//!   point), placed in f0 order among the use entries
//!   objects.<id> written as { free: {...} } (or carry, hinge, follow) -> the record itself
//!   fitWalks: a walkTo with to and steps gets the stride, or the step count and cadence, that ends the steps at to in
//!   a natural gait (skills/walk_fit.rs), stored with the spec; one it cannot fit is refused with what the walk would
//!   do and needs
//!
//! The JS orders an object's integer-like keys ("0", "1") first; a JSON value here keeps every key where it was
//! written.
use super::compiler::validate::custom_channels;
use super::compiler::vocab::{map_channels, num_channels, vec_channels, FINGER_PRESETS};
use super::edit_lanes::Lanes;
use super::edit_vals::{arr, entries, get, has, plain, text, truthy};
use super::jsv::js_space;
use super::schema::fields::{ANCHOR_FIELDS, CHECK_ENTRY_FIELDS, FALL_FIELDS, FIT_FIELDS, GOAL_FIELDS, OBJECT_FIELDS, OBJECT_KEY_FIELDS, SPEC_FIELDS, USE_FIELDS};
use super::skills::host::{Fit, Host};
use super::skills::index::{expand_use, skill_names, Opts};
use crate::js::JsVal;
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_skeleton::Skeleton;
use std::cell::RefCell;

/// What correct.js imports from the other motion3 modules besides the tables: skills/info.js SKILL_INFO and
/// use-shape.js shapeUse. Every `Lanes` has them.
pub trait CorrectLanes {
	fn skill_info(&self) -> &Value;
	/// `shapeUse(spec, notes)`; None when it answers the spec itself.
	fn shape_use(&self, spec: &Value, notes: &mut Vec<String>) -> Option<Value>;
}

impl<L: Lanes> CorrectLanes for L {
	fn skill_info(&self) -> &Value {
		Lanes::skill_info(self)
	}
	fn shape_use(&self, spec: &Value, notes: &mut Vec<String>) -> Option<Value> {
		super::use_shape::shape_use(self, spec, notes)
	}
}

/// `String(s).toLowerCase().replace(/[\s_-]/g, "")`.
fn squash(s: &str) -> String {
	s.to_lowercase().chars().filter(|c| !js_space(*c) && *c != '_' && *c != '-').collect()
}

/// `s.replace(/[_-]?(w1|w2|..)$/, to)`.
fn end_to(s: &str, words: &[&str], to: &str) -> String {
	for w in words {
		if let Some(head) = s.strip_suffix(w) {
			let head = head.strip_suffix(['_', '-']).unwrap_or(head);
			return format!("{head}{to}");
		}
	}
	s.to_string()
}

/// Sided names: left / right / L / R at the end read as _l / _r.
fn sided(s: &str) -> String {
	let s = end_to(s, &["left", "Left", "LEFT"], "_l");
	let s = end_to(&s, &["right", "Right", "RIGHT"], "_r");
	let s = end_to(&s, &["L"], "_l");
	end_to(&s, &["R"], "_r")
}

const CHANNEL_ALIASES: [(&str, &str); 15] = [
	("arm_swing", "aswing"),
	("armswing", "aswing"),
	("elbow_bend", "abend"),
	("arm_bend", "abend"),
	("wrist_twist", "wtwist"),
	("wrist_flex", "wflex"),
	("foot_yaw", "fyaw"),
	("foot_pitch", "fpitch"),
	("arm_weight", "armw"),
	("ik_weight", "armw"),
	("hips", "root"),
	("pelvis", "root"),
	("finger", "fingers"),
	("hand_pole", "elbow"),
	("knee_pole", "knee"),
];
const OBJECT_KEY_ALIASES: [(&str, &str); 5] = [("position", "pos"), ("rotation", "rot"), ("quat", "rot"), ("quaternion", "rot"), ("frame", "f")];
const ANCHOR_ALIASES: [(&str, &str); 5] = [("pos", "p"), ("position", "p"), ("point", "p"), ("id", "object"), ("joint", "bone")];
const USE_ALIASES: [(&str, &str); 2] = [("frame", "f0"), ("f", "f0")];
const SIDE_ALIASES: [(&str, &str); 2] = [("left", "l"), ("right", "r")];

fn alias_of<'a>(aliases: &[(&str, &'a str)], name: &str) -> Option<&'a str> {
	aliases.iter().find(|(k, _)| *k == name).map(|(_, v)| *v)
}

/// `nameFor(name, names, aliases)`: the one name of `names` that `name` stands for, or None: alias, case and
/// separators, plural or singular.
fn name_for<S: AsRef<str>>(name: &str, names: &[S], aliases: &[(&str, &str)]) -> Option<String> {
	let has_name = |n: &str| names.iter().any(|x| x.as_ref() == n);
	if has_name(name) {
		return Some(name.to_string());
	}
	if let Some(alias) = alias_of(aliases, name).or_else(|| alias_of(aliases, &squash(name))) {
		if has_name(alias) {
			return Some(alias.to_string());
		}
	}
	let mut hits: Vec<&str> = Vec::new();
	for n in names {
		let n = n.as_ref();
		if (squash(n) == squash(name) || n == format!("{name}s") || format!("{n}s") == name) && !hits.contains(&n) {
			hits.push(n);
		}
	}
	(hits.len() == 1).then(|| hits[0].to_string())
}

/// `obj` with key `from` renamed `to` in its place.
fn renamed(obj: &Value, from: &str, to: &str) -> Value {
	Value::Obj(entries(obj).iter().map(|(k, v)| if k == from { (to.to_string(), v.clone()) } else { (k.clone(), v.clone()) }).collect())
}

/// `renameFields(obj, fields, at, notes, aliases)`: obj with each unknown field that stands for exactly one free known
/// field renamed; one note per rename. The bool says whether one was.
fn rename_fields<S: AsRef<str>>(obj: &Value, fields: &[S], at: &str, notes: &mut Vec<String>, aliases: &[(&str, &str)]) -> (Value, bool) {
	if !plain(obj) {
		return (obj.clone(), false);
	}
	let mut out = obj.clone();
	let mut changed = false;
	for (f, _) in entries(obj) {
		if fields.iter().any(|x| x.as_ref() == f) {
			continue;
		}
		let Some(to) = name_for(f, fields, aliases) else { continue };
		if has(&out, &to) {
			continue;
		}
		out = renamed(&out, f, &to);
		changed = true;
		notes.push(format!("corrected: {at}.{f} -> {at}.{to}"));
	}
	(out, changed)
}
fn rename<S: AsRef<str>>(obj: &Value, fields: &[S], at: &str, notes: &mut Vec<String>, aliases: &[(&str, &str)]) -> Value {
	rename_fields(obj, fields, at, notes, aliases).0
}

fn table<'a>(t: &'a [(&str, &[&'a str])], name: &str) -> Option<&'a [&'a str]> {
	t.iter().find(|(k, _)| *k == name).map(|(_, f)| *f)
}
fn anchor_fields(kind: &str) -> Option<Vec<&'static str>> {
	table(&ANCHOR_FIELDS, kind).map(|f| std::iter::once("kind").chain(f.iter().copied()).collect())
}

/// isWalkTo(g): a generator that heads for a point, plans to arrive, turns to one heading, or says so.
fn is_walk_to(g: &Value) -> bool {
	plain(g) && (has(g, "to") || has(g, "arrive") || get(g, "heading").as_f64().is_some() || name_for(&js_text(g.get("type")), &["walkTo"], &[]).as_deref() == Some("walkTo"))
}

/// `${v}` of an optional value.
fn js_text(v: Option<&Value>) -> String {
	v.map_or("undefined".to_string(), text)
}

/// `moveGenerators(spec, notes)`.
fn move_generators(spec: Value, notes: &mut Vec<String>) -> Value {
	let gens = arr(get(&spec, "generators")).to_vec();
	if !matches!(get(&spec, "generators"), Value::Arr(_)) || !gens.iter().any(is_walk_to) {
		return spec;
	}
	let mut use_: Vec<Value> = match get(&spec, "use") {
		Value::Arr(a) => a.clone(),
		_ => Vec::new(),
	};
	let mut kept = Vec::new();
	for (i, g) in gens.iter().enumerate() {
		if !is_walk_to(g) {
			kept.push(g.clone());
			continue;
		}
		let f0 = g.get("f0");
		let args: Vec<(String, Value)> = entries(g).iter().filter(|(k, _)| k != "type" && k != "f0").cloned().collect();
		let later = |u: &Value| plain(u) && get(u, "f0").as_f64().is_some_and(|x| x.is_finite() && f0.and_then(Value::as_f64).is_some_and(|f| x > f));
		let j = use_.iter().position(later).unwrap_or(use_.len());
		let mut entry = vec![("skill".to_string(), Value::str("walkTo"))];
		if let Some(f0) = f0 {
			entry.push(("f0".into(), f0.clone()));
		}
		entry.push(("args".into(), Value::Obj(args.clone())));
		use_.insert(j, Value::Obj(entry));
		let why = if has(g, "to") {
			"to".to_string()
		} else if has(g, "arrive") {
			"arrive".to_string()
		} else if get(g, "heading").as_f64().is_some() {
			"a single heading".to_string()
		} else {
			format!("type \"{}\"", js_text(g.get("type")))
		};
		let names: Vec<&str> = args.iter().map(|(k, _)| k.as_str()).collect();
		notes.push(format!("corrected: generators[{i}] (a walk with {why}) -> use[{j}] walkTo {{ {} }}: a generator walks by steps and [h0, h1]; walkTo is the walk that heads for a point", names.join(", ")));
	}
	let mut out = spec.clone();
	out.remove("generators");
	if !kept.is_empty() {
		out.set("generators", Value::Arr(kept));
	}
	out.set("use", Value::Arr(use_));
	out
}

/// `fixUse(u, i, notes)`.
fn fix_use(info: &Value, names: &[String], u: &Value, i: usize, notes: &mut Vec<String>) -> Value {
	if !plain(u) {
		return u.clone();
	}
	let mut out = u.clone();
	let sent = get(u, "skill");
	let skill = match sent.as_str().filter(|s| names.iter().any(|n| n == s)) {
		Some(s) => Some(s.to_string()),
		None => name_for(&js_text(u.get("skill")), names, &[]),
	};
	if let Some(skill) = skill.filter(|s| sent.as_str() != Some(s.as_str())) {
		out.set("skill", Value::str(skill.clone()));
		notes.push(format!("corrected: use[{i}].skill \"{}\" -> \"{skill}\"", js_text(u.get("skill"))));
	}
	let i_info = match out.get("skill").map(text).and_then(|s| info.get(&s).cloned()) {
		Some(x) if truthy(&x) => x,
		_ => return out,
	};
	let known: Vec<String> = entries(get(&i_info, "args")).iter().map(|(k, _)| k.clone()).collect();
	if plain(get(&out, "args")) || out.get("args").is_none() {
		let given = out.get("args").cloned().unwrap_or(Value::Obj(Vec::new()));
		let (mut args, mut changed) = rename_fields(&given, &known, &format!("use[{i}].args"), notes, &[]);
		// an enum arg written another way: "left" -> "l", "Back" -> "back"
		for (a, v) in entries(&args.clone()) {
			let choices: Vec<String> = match get(get(get(&i_info, "args"), a), "enum") {
				Value::Arr(c) => c.iter().map(text).collect(),
				_ => continue,
			};
			let Some(vs) = v.as_str() else { continue };
			if choices.iter().any(|c| c == vs) {
				continue;
			}
			if let Some(to) = name_for(vs, &choices, &SIDE_ALIASES) {
				args.set(a, Value::str(to.clone()));
				changed = true;
				notes.push(format!("corrected: use[{i}].args.{a} \"{vs}\" -> \"{to}\""));
			}
		}
		if args.get("f0").is_some() && !known.iter().any(|k| k == "f0") && out.get("f0").is_none() {
			let f0 = args.remove("f0").unwrap();
			changed = true;
			out.set("f0", f0);
			notes.push(format!("corrected: use[{i}].args.f0 -> use[{i}].f0"));
		}
		// an arg of the skill written beside args goes into args
		for (f, _) in entries(&out.clone()) {
			let a = if USE_FIELDS.contains(&f.as_str()) { None } else { name_for(f, &known, &[]) };
			let Some(a) = a else { continue };
			if has(&args, &a) {
				continue;
			}
			args.set(&a, get(&out, f).clone());
			changed = true;
			out.remove(f);
			notes.push(format!("corrected: use[{i}].{f} -> use[{i}].args.{a}"));
		}
		// an anchor a skill defines (reachGrip define) is an anchor like any other
		let define = get(&args, "define").clone();
		if let Some(fields) = plain(&define).then(|| anchor_fields(&text(get(&define, "kind")))).flatten() {
			let (d, c) = rename_fields(&define, &fields, &format!("use[{i}].args.define"), notes, &ANCHOR_ALIASES);
			if c {
				args.set("define", d);
				changed = true;
			}
		}
		if changed {
			out.set("args", args);
		}
	}
	rename(&out, &USE_FIELDS, &format!("use[{i}]"), notes, &USE_ALIASES)
}

/// A JSON value as the JS value validate.rs reads.
fn js_of(v: &Value) -> JsVal {
	match v {
		Value::Null => JsVal::Null,
		Value::Bool(b) => JsVal::Bool(*b),
		Value::Num(n) => JsVal::Num(*n),
		Value::Str(s) => JsVal::Str(s.clone()),
		Value::Arr(a) => JsVal::array(a.iter().map(js_of).collect()),
		Value::Obj(f) => JsVal::object(f.iter().map(|(k, x)| (k.clone(), js_of(x))).collect()),
	}
}

/// `knownChannels(spec)`: the body's channels and the spec's own (spec.channels, object and check channels).
fn known_channels(spec: &Value) -> Vec<String> {
	let mut out = vec_channels();
	out.extend(num_channels());
	out.extend(map_channels());
	out.extend(custom_channels(&js_of(spec)));
	out
}

/// `channelFor(ch, known)`.
fn channel_for(ch: &str, known: &[String]) -> Option<String> {
	let s = sided(ch);
	let side = if s.ends_with("_l") || s.ends_with("_r") { &s[s.len() - 2..] } else { "" };
	let family = &s[..s.len() - side.len()];
	if let Some(alias) = alias_of(&CHANNEL_ALIASES, family).or_else(|| alias_of(&CHANNEL_ALIASES, &squash(family))) {
		let full = format!("{alias}{side}");
		if known.contains(&full) {
			return Some(full);
		}
	}
	name_for(&s, known, &[])
}

/// `fixKey(key, i, known, notes)`.
fn fix_key(key: &Value, i: usize, known: &[String], notes: &mut Vec<String>) -> Value {
	if !plain(key) || !plain(get(key, "set")) {
		return key.clone();
	}
	let mut set = get(key, "set").clone();
	let mut step = key.get("step").cloned();
	let mut changed = false;
	let f = js_text(key.get("f"));
	for (ch, _) in entries(get(key, "set")) {
		if known.contains(ch) || ch.ends_with("_vis") || ch.starts_with("w_") {
			continue;
		}
		let Some(to) = channel_for(ch, known) else { continue };
		if has(&set, &to) {
			continue;
		}
		set = renamed(&set, ch, &to);
		changed = true;
		if let Some(Value::Arr(s)) = &step {
			step = Some(Value::Arr(s.iter().map(|x| if x.as_str() == Some(ch.as_str()) { Value::str(to.clone()) } else { x.clone() }).collect()));
		}
		notes.push(format!("corrected: keys[{i}] (f{f}) channel \"{ch}\" -> \"{to}\""));
	}
	for side in ["l", "r"] {
		let k = format!("fingers_{side}");
		let map = get(&set, &k).clone();
		if !plain(&map) {
			continue;
		}
		let (fixed, c) = rename_fields(&map, &FINGER_PRESETS, &format!("keys[{i}] (f{f}) fingers_{side}"), notes, &[]);
		if c {
			set.set(&k, fixed);
			changed = true;
		}
	}
	if !changed {
		return key.clone();
	}
	let mut out = key.clone();
	out.set("set", set);
	if let Some(step) = step.filter(truthy) {
		out.set("step", step);
	}
	out
}

/// `unwrapObject(id, o, notes)`: objects.<id>: { free: { keys } } -> { keys }: a kind name used as a wrapper around
/// the record's own fields.
fn unwrap_object(id: &str, o: &Value, notes: &mut Vec<String>) -> Value {
	if !plain(o) {
		return o.clone();
	}
	let wrap: Vec<&(String, Value)> = entries(o).iter().filter(|(k, v)| ["free", "carry", "hinge", "follow", "switch"].contains(&k.as_str()) && plain(v)).collect();
	if wrap.len() != 1 {
		return o.clone();
	}
	let (w, inner) = (&wrap[0].0, &wrap[0].1);
	let mut rest = o.clone();
	rest.remove(w);
	if entries(inner).iter().any(|(k, _)| has(&rest, k)) {
		return o.clone();
	}
	let names = entries(inner).iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>().join(", ");
	notes.push(format!("corrected: objects.{id}.{w} {{ {names} }} -> objects.{id} {{ {names} }}: an entry's kind is read from its fields, not named"));
	for (k, v) in entries(inner) {
		rest.set(k, v.clone());
	}
	rest
}

/// `fixObject(id, o, notes)`.
fn fix_object(id: &str, o: &Value, notes: &mut Vec<String>) -> Value {
	let at = format!("objects.{id}");
	let rec = unwrap_object(id, o, notes);
	if !plain(&rec) {
		return rec;
	}
	let mut all: Vec<&str> = Vec::new();
	for (_, fields) in OBJECT_FIELDS {
		for f in fields.iter() {
			if !all.contains(f) {
				all.push(f);
			}
		}
	}
	let mut out = rename(&rec, &all, &at, notes, &[]);
	if let Value::Arr(keys) = get(&out, "keys").clone() {
		out.set("keys", Value::Arr(keys.iter().enumerate().map(|(j, k)| rename(k, &OBJECT_KEY_FIELDS, &format!("{at}.keys[{j}]"), notes, &OBJECT_KEY_ALIASES)).collect()));
	}
	match get(&out, "fall").clone() {
		f @ Value::Obj(_) => out.set("fall", rename(&f, &FALL_FIELDS, &format!("{at}.fall"), notes, &[])),
		Value::Arr(list) => out.set("fall", Value::Arr(list.iter().enumerate().map(|(j, fl)| rename(fl, &FALL_FIELDS, &format!("{at}.fall[{j}]"), notes, &[])).collect())),
		_ => {}
	}
	out
}

fn fix_anchors(anchors: &Value, notes: &mut Vec<String>) -> Value {
	if !plain(anchors) {
		return anchors.clone();
	}
	Value::Obj(
		entries(anchors)
			.iter()
			.map(|(name, a)| {
				let fields = plain(a).then(|| anchor_fields(&text(get(a, "kind")))).flatten();
				(name.clone(), match fields {
					Some(f) => rename(a, &f, &format!("anchors.{name}"), notes, &ANCHOR_ALIASES),
					None => a.clone(),
				})
			})
			.collect(),
	)
}

fn fix_checks(checks: &Value, notes: &mut Vec<String>) -> Value {
	if !plain(checks) {
		return checks.clone();
	}
	Value::Obj(
		entries(checks)
			.iter()
			.map(|(name, list)| {
				(name.clone(), match (table(&CHECK_ENTRY_FIELDS, name), list) {
					(Some(fields), Value::Arr(items)) => Value::Arr(items.iter().enumerate().map(|(j, k)| rename(k, fields, &format!("checks.{name}[{j}]"), notes, &[])).collect()),
					_ => list.clone(),
				})
			})
			.collect(),
	)
}

/// `correctSpec(spec, notes)`: the spec with every correction above (a new value when one applied, else the spec
/// itself); notes gets one "corrected: ..." line per correction. Run before the spec is stored (pipeline.rs).
pub fn correct_spec<C: CorrectLanes + ?Sized>(c: &C, spec: &Value, notes: &mut Vec<String>) -> Value {
	if !plain(spec) {
		return spec.clone();
	}
	let before = notes.len();
	let mut fields: Vec<&str> = SPEC_FIELDS.to_vec();
	fields.push("probes");
	let s = rename(spec, &fields, "spec", notes, &[]);
	let s = c.shape_use(&s, notes).unwrap_or(s);
	let mut s = move_generators(s, notes);
	let info = c.skill_info();
	let names = skill_names();
	if let Value::Arr(u) = get(&s, "use").clone() {
		s.set("use", Value::Arr(u.iter().enumerate().map(|(i, x)| fix_use(info, &names, x, i, notes)).collect()));
	}
	if truthy(get(&s, "anchors")) {
		let a = fix_anchors(get(&s, "anchors"), notes);
		s.set("anchors", a);
	}
	if let Value::Arr(keys) = get(&s, "keys").clone() {
		let known = known_channels(&s);
		s.set("keys", Value::Arr(keys.iter().enumerate().map(|(i, k)| fix_key(k, i, &known, notes)).collect()));
	}
	if plain(get(&s, "objects")) {
		let o = Value::Obj(entries(get(&s, "objects")).iter().map(|(id, o)| (id.clone(), fix_object(id, o, notes))).collect());
		s.set("objects", o);
	}
	if let Value::Arr(g) = get(&s, "goals").clone() {
		s.set("goals", Value::Arr(g.iter().enumerate().map(|(i, x)| rename(x, &GOAL_FIELDS, &format!("goals[{i}]"), notes, &[])).collect()));
	}
	if let Value::Arr(f) = get(&s, "fits").clone() {
		s.set("fits", Value::Arr(f.iter().enumerate().map(|(i, x)| rename(x, &FIT_FIELDS, &format!("fits[{i}]"), notes, &[])).collect()));
	}
	if truthy(get(&s, "checks")) {
		let c = fix_checks(get(&s, "checks"), notes);
		s.set("checks", c);
	}
	if notes.len() > before {
		s
	} else {
		spec.clone()
	}
}

/// `fitWalks(spec, { sk, scene }, notes, refusals)`: spec with each walkTo's fitted args (skills/walk_fit.rs) written
/// into its use entry, so the stored spec walks where it says and compiles the same again; refusals gets one line per
/// walk it cannot fit (the validator lists them with its own, pipeline.rs). A spec that does not expand is left as it
/// is.
pub fn fit_walks(host: &dyn Host, spec: &Value, sk: &Skeleton, scene: &Value, notes: &mut Vec<String>, refusals: &mut Vec<String>) -> Value {
	let walks_to = |u: &Value| get(u, "skill").as_str() == Some("walkTo") && plain(get(u, "args")) && has(get(u, "args"), "to");
	if !plain(spec) || !matches!(get(spec, "use"), Value::Arr(_)) || !arr(get(spec, "use")).iter().any(walks_to) {
		return spec.clone();
	}
	// a walk may end later freely only in a frames "auto" spec with nothing after it, else into frames nothing uses
	// (walk_fit.rs roomAfter): busy lists the frames of the object keys, grabs and releases, last the take's last frame
	let objects = if plain(get(spec, "objects")) { entries(get(spec, "objects")).to_vec() } else { Vec::new() };
	let busy: Vec<f64> = objects
		.iter()
		.flat_map(|(_, o)| {
			if !plain(o) {
				return Vec::new();
			}
			let mut v = vec![get(o, "grab").clone(), get(o, "release").clone()];
			if let Value::Arr(keys) = get(o, "keys") {
				v.extend(keys.iter().map(|k| get(k, "f").clone()));
			}
			v
		})
		.filter_map(|v| v.as_f64().filter(|x| x.is_finite()))
		.collect();
	let frames = get(spec, "frames");
	let mut wide = spec.clone();
	wide.set("frames", Value::Num(20000.0));
	let expand = |no_stop: &[usize]| -> Option<(Vec<Value>, Fit)> {
		let fit = RefCell::new(Fit {
			refusals: Vec::new(),
			no_stop: Some(no_stop.to_vec()),
			stopped: Some(Vec::new()),
			stretch: frames.as_str() == Some("auto"),
			last: frames.as_f64().filter(|f| f.is_finite()).map(|f| f - 1.0),
			busy: busy.clone(),
		});
		let used = expand_use(host, &wide, &Opts { sk, scene, lenient: false, auto: true, fit: Some(&fit) }).ok()?.1;
		let mut fit = fit.into_inner();
		if let Some(s) = fit.stopped.as_mut() {
			let mut seen = Vec::new();
			s.retain(|i| if seen.contains(i) { false } else { seen.push(*i); true });
		}
		Some((used, fit))
	};
	let stopped = |f: &Fit| f.stopped.clone().unwrap_or_default();
	// a walk stopped before a body (walk_fit.rs) moves where the next one starts: a stop is kept only while the spec has
	// no more refusals than with every walk on its to (bench replay: 3 of 692 specs refused a later walk), the earliest
	// first
	let Some(mut run) = expand(&[]) else { return spec.clone() };
	if !stopped(&run.1).is_empty() {
		let mut off: Vec<usize> = stopped(&run.1);
		if let Some(on_to) = expand(&off) {
			if on_to.1.refusals.len() < run.1.refusals.len() {
				let mut order = stopped(&run.1);
				order.sort();
				for i in order {
					off.retain(|x| *x != i);
					let t = expand(&off);
					if t.as_ref().map_or(true, |t| t.1.refusals.len() > on_to.1.refusals.len()) {
						off.push(i);
					}
				}
				run = expand(&off).unwrap_or(on_to);
			}
		}
	}
	let (used, fit) = run;
	refusals.extend(fit.refusals);
	let adjusted = |u: &Value| truthy(get(u, "adjust"));
	if !used.iter().any(adjusted) {
		return spec.clone();
	}
	for u in used.iter().filter(|u| adjusted(u)) {
		notes.push(format!("corrected: {}", js_text(get(u, "adjust").get("note"))));
	}
	let mut out = spec.clone();
	let use_: Vec<Value> = arr(get(spec, "use"))
		.iter()
		.enumerate()
		.map(|(i, u)| match used.get(i).filter(|x| adjusted(x)) {
			Some(x) => {
				let mut args = match get(u, "args") {
					a @ Value::Obj(_) => a.clone(),
					_ => Value::Obj(Vec::new()),
				};
				for (k, v) in entries(get(get(x, "adjust"), "args")) {
					args.set(k, v.clone());
				}
				let mut u2 = u.clone();
				u2.set("args", args);
				u2
			}
			None => u.clone(),
		})
		.collect();
	out.set("use", Value::Arr(use_));
	out
}

/// `prepareSpec(spec, { sk, scene }, notes, refusals)`: correctSpec, then fitWalks: the spec as it is stored and
/// compiled. `host` is the skills host expandUse runs the walks on.
pub fn prepare_spec<C: CorrectLanes + ?Sized>(c: &C, host: &dyn Host, spec: &Value, sk: &Skeleton, scene: &Value, notes: &mut Vec<String>, refusals: &mut Vec<String>) -> Value {
	let corrected = correct_spec(c, spec, notes);
	fit_walks(host, &corrected, sk, scene, notes, refusals)
}

#[cfg(test)]
mod tests;
