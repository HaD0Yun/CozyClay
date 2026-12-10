//! Port of `src/motion3/use-shape.js` (63 lines). spec.use in its declared shape, a list of { skill, f0, args? }
//! (#1471).
//!   shape_use(spec, notes)  the shapes with one reading, before correct.js fixes each entry; each is named in notes
//!                           ("corrected: ..."): one entry sent bare instead of in a list is that list; an entry keyed by
//!                           its skill ({ walkTo: { f0, args } }) is { skill: "walkTo", f0, args }; an f0 written as a
//!                           whole-number string ("10") is that number.
//!   repair_line(at, skill)  the last line of a spec.use shape refusal: the exact field path, the accepted shape and one
//!                           valid entry (the named skill's own example, skills/info.js).
//!   repair_of_use(message)  that line read back from a refusal message as { path, shape, example }; None for any other.
//! SKILL_INFO is the skills lane's (`Lanes::skill_info`).
use super::edit_lanes::Lanes;
use super::edit_vals::{entries, get, plain, spread};
use cc_doc::json::Value;

fn squash(s: &str) -> String {
	s.to_lowercase().chars().filter(|c| !c.is_whitespace() && *c != '_' && *c != '-').collect()
}

/// The skill a key names: exact, else the one skill equal to it once case, "_", "-" and spaces are ignored.
fn skill_named<L: Lanes>(l: &L, key: &str) -> Option<String> {
	let skills: Vec<&String> = entries(l.skill_info()).iter().map(|(k, _)| k).collect();
	if skills.iter().any(|s| *s == key) {
		return Some(key.to_string());
	}
	let same: Vec<&&String> = skills.iter().filter(|n| squash(n) == squash(key)).collect();
	(same.len() == 1).then(|| same[0].to_string())
}

const USE_SHAPE: &str = "spec.use is a list of { skill: <skill name>, f0: <integer start frame, 0 or more>, args?: { <that skill's args> } }";

fn example_of<L: Lanes>(l: &L, skill: Option<&str>) -> Value {
	let info = l.skill_info();
	let (name, ex) = match skill.map(|s| (s, get(info, s))).filter(|(_, i)| !i.is_null()) {
		Some((s, i)) => (s.to_string(), get(i, "example").clone()),
		None => ("standIdle".to_string(), get(get(info, "standIdle"), "example").clone()),
	};
	spread(&Value::obj(vec![("skill", Value::str(name))]), &ex)
}

/// An entry keyed by its skill: { walkTo: { f0, args } } -> { skill: "walkTo", f0, args }; the entry itself (None)
/// when it is not one.
fn unkey<L: Lanes>(l: &L, u: &Value, i: usize, notes: &mut Vec<String>) -> Option<Value> {
	if !plain(u) || u.get("skill").is_some() {
		return None;
	}
	let named: Vec<&(String, Value)> = entries(u).iter().filter(|(k, v)| skill_named(l, k).is_some() && plain(v)).collect();
	if named.len() != 1 {
		return None;
	}
	let (key, inner) = (&named[0].0, &named[0].1);
	let beside: Vec<&(String, Value)> = entries(u).iter().filter(|(k, _)| k != key).collect();
	if beside.iter().any(|(k, _)| !["f0", "args"].contains(&k.as_str()) || inner.get(k).is_some()) {
		return None;
	}
	let skill = skill_named(l, key).unwrap();
	notes.push(format!("corrected: use[{i}] {{ {key}: {{...}} }} -> use[{i}] {{ skill: \"{skill}\", ... }}: an entry names its skill in skill"));
	let mut out = vec![("skill".to_string(), Value::str(skill))];
	out.extend(beside.into_iter().cloned());
	Some(spread(&Value::Obj(out), inner))
}

/// f0 written as a whole-number string ("10") -> 10.
fn number_f0(u: Value, i: usize, notes: &mut Vec<String>) -> Value {
	let Some(Value::Str(f0)) = u.get("f0").cloned() else { return u };
	if !plain(&u) || f0.trim().is_empty() || !f0.trim().bytes().all(|b| b.is_ascii_digit()) {
		return u;
	}
	// Number("  10 ") is 10
	let n: f64 = f0.trim().parse().unwrap_or(f64::NAN);
	notes.push(format!("corrected: use[{i}].f0 \"{f0}\" -> {}", crate::math::num_str(n)));
	super::edit_vals::with(&u, "f0", Value::Num(n))
}

/// `shapeUse(spec, notes)`: spec with spec.use in its declared shape where that has one reading; the spec itself (None)
/// when nothing changed.
pub fn shape_use<L: Lanes>(l: &L, spec: &Value, notes: &mut Vec<String>) -> Option<Value> {
	if !plain(spec) {
		return None;
	}
	let orig = spec.get("use");
	let mut use_ = orig.cloned().unwrap_or(Value::Null);
	if plain(&use_) && use_.get("skill").is_some() {
		use_ = Value::Arr(vec![use_]);
		notes.push("corrected: spec.use { skill, ... } -> [{ skill, ... }]: spec.use is a list of entries".into());
	} else if plain(&use_) && entries(&use_).len() == 1 && unkey(l, &use_, 0, &mut Vec::new()).is_some() {
		use_ = Value::Arr(vec![use_]);
		notes.push("corrected: spec.use { <skill>: {...} } -> [ ... ]: spec.use is a list of entries".into());
	}
	let Value::Arr(items) = &use_ else { return None };
	let shaped: Vec<Value> = items.iter().enumerate().map(|(i, u)| number_f0(unkey(l, u, i, notes).unwrap_or_else(|| u.clone()), i, notes)).collect();
	let same = match orig {
		Some(Value::Arr(o)) => o.len() == shaped.len() && o.iter().zip(&shaped).all(|(a, b)| a == b),
		_ => false,
	};
	if same {
		None
	} else {
		Some(super::edit_vals::with(spec, "use", Value::Arr(shaped)))
	}
}

/// `repairLine(at, skill)`: the repair line of a spec.use shape refusal: at is the field ("use[1].f0", "use"), skill
/// the entry's skill if it has one.
pub fn repair_line<L: Lanes>(l: &L, at: &str, skill: Option<&str>) -> String {
	format!("repair $.args.spec.{at}: {USE_SHAPE}; one valid entry: {}; correct that field and send the spec once more", example_of(l, skill).to_json())
}

/// `repairOfUse(message)`: { path, shape, example } from a refusal message that carries a repair line, else None.
pub fn repair_of_use(message: &str) -> Option<(String, String, Value)> {
	const HEAD: &str = "repair $.args.spec.use";
	const MID: &str = "; one valid entry: ";
	const TAIL: &str = "; correct that field and send the spec once more";
	for line in message.split('\n') {
		let Some(rest) = line.strip_prefix(HEAD) else { continue };
		let end = rest.find(|c: char| c == ':' || c.is_whitespace()).unwrap_or(rest.len());
		let path = format!("$.args.spec.use{}", &rest[..end]);
		let Some(body) = rest[end..].strip_prefix(": ").and_then(|b| b.strip_suffix(TAIL)) else { continue };
		// (.+); one valid entry: (\{.*\}): the shape is greedy, so the last split whose example is braced
		let mut found = None;
		let mut from = body.len();
		while let Some(at) = body[..from].rfind(MID) {
			let ex = &body[at + MID.len()..];
			if at > 0 && ex.starts_with('{') && ex.ends_with('}') {
				found = Some((body[..at].to_string(), ex.to_string()));
				break;
			}
			from = at;
		}
		let (shape, ex) = found?;
		return cc_doc::json::parse(&ex).ok().map(|e| (path, shape, e));
	}
	None
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::v3::edit_lanes::tests::Fake;
	use cc_doc::json::parse;

	#[test]
	fn shapes_with_one_reading_are_corrected() {
		let l = Fake::default();
		let mut notes = Vec::new();
		let spec = parse(r#"{"use":{"walk_to":{"f0":"10","args":{"to":[1,0,2]}}}}"#).unwrap();
		let out = shape_use(&l, &spec, &mut notes).unwrap();
		assert_eq!(get(&out, "use"), &parse(r#"[{"skill":"walkTo","f0":10,"args":{"to":[1,0,2]}}]"#).unwrap());
		assert_eq!(notes.len(), 3);
		assert_eq!(notes[1], "corrected: use[0] { walk_to: {...} } -> use[0] { skill: \"walkTo\", ... }: an entry names its skill in skill");
		assert_eq!(notes[2], "corrected: use[0].f0 \"10\" -> 10");
		let fine = parse(r#"{"use":[{"skill":"walkTo","f0":0}]}"#).unwrap();
		assert!(shape_use(&l, &fine, &mut Vec::new()).is_none());
	}

	#[test]
	fn the_repair_line_reads_back() {
		let l = Fake::default();
		let line = repair_line(&l, "use[1].f0", Some("walkTo"));
		assert!(line.starts_with("repair $.args.spec.use[1].f0: spec.use is a list of"));
		let (path, shape, ex) = repair_of_use(&format!("MOTION_SPEC_INVALID: x\n{line}")).unwrap();
		assert_eq!(path, "$.args.spec.use[1].f0");
		assert_eq!(shape, USE_SHAPE);
		assert_eq!(get(&ex, "skill"), &Value::str("walkTo"));
		assert!(repair_of_use("MOTION_SPEC_INVALID: nothing").is_none());
	}
}
