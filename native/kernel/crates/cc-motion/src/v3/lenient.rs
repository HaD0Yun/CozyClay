//! src/motion3/lenient.js. Mechanical input mistakes are fixed, not refused, when the fix cannot change what was meant;
//! each fix is one short note the answer carries in output.adjusted. Refused as before: anything that changes timing or
//! meaning (keys more than 3 frames past the clip, tol on above, a window wholly past it).
//!   relax_spec       on the expanded spec before validation (pipeline.rs): a goal window partly past the clip is cut
//!                    to it; an object key with only pos takes the turn of the key before it (else after it, else its
//!                    scene pose: rot for a free entry, aim for a carry so the arm picks the roll); a rot of length
//!                    strictly between 0.5 and 2 is normalized; a knee pole that points backward in the body frame but
//!                    forward read as a world direction at the root yaw of its frame is that world direction; a bare
//!                    name in goals near / above that is exactly one ref (refs.rs bare_refs) is that ref
//!   clamp_probe      a probe window partly past the take is cut to it (probes.rs)
//!   fit_every        a position probe's every grows to fit its rows (probes.rs)
//!   clamp_frames     contact-sheet frames past the range are pulled into it
//!   normalize_compile_args  install spellings ("always", "if_clean", ...) and repair: { rounds: 0 } / true
//! The module sits on the edit lanes' types (Lanes, the JSON spec), as `Lanes` names it.
use super::carried::is_carried;
use super::edit_lanes::Lanes;
use super::edit_vals::{entries, get, integer};
use super::free_motion::is_free;
use super::refs::bare_refs;
use super::scene::groups_of;
use crate::math as jm;
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{apply, ry};
use cc_pose::m::motion3_compiler_skeleton::Skeleton;

fn num(x: f64) -> String {
	jm::num_str(x)
}
fn fmt_range(r: [f64; 2]) -> String {
	format!("[{},{}]", num(r[0]), num(r[1]))
}
/// note(notes, text): adds a note once (search trials expand the same spec again).
fn note(notes: &mut Vec<String>, text: String) {
	if !notes.contains(&text) {
		notes.push(text);
	}
}

/// clampRange(range, last): [f0, f1] cut to 0..last when it overlaps it; None when nothing is left or it is not a frame
/// range.
fn clamp_range(range: &Value, last: f64) -> Option<[f64; 2]> {
	let r = range.as_arr()?;
	if r.len() != 2 {
		return None;
	}
	let (a, b) = (integer(&r[0])?, integer(&r[1])?);
	if a > b {
		return None;
	}
	let (lo, hi) = (jm::max(0.0, a), jm::min(last, b));
	(lo <= hi).then_some([lo, hi])
}

fn nums(v: [f64; 2]) -> Value {
	Value::Arr(vec![Value::Num(v[0]), Value::Num(v[1])])
}

/// relaxGoals: goals[].at partly outside 0..frames-1 is cut to the clip; a window wholly outside is left for validation.
fn relax_goals(spec: &mut Value, notes: &mut Vec<String>) {
	let Some(frames) = integer(get(spec, "frames")) else { return };
	let last = frames - 1.0;
	let Some(Value::Arr(goals)) = spec.get_mut("goals") else { return };
	for (i, g) in goals.iter_mut().enumerate() {
		if !matches!(g, Value::Obj(_)) || !matches!(get(g, "at"), Value::Arr(_)) {
			continue;
		}
		let Some(cut) = clamp_range(get(g, "at"), last) else { continue };
		let at = get(g, "at").as_arr().unwrap();
		if at.len() == 2 && at[0].as_f64() == Some(cut[0]) && at[1].as_f64() == Some(cut[1]) {
			continue;
		}
		let was = [at[0].as_f64().unwrap_or(f64::NAN), at[1].as_f64().unwrap_or(f64::NAN)];
		let name = match get(g, "name") {
			n if super::edit_vals::truthy(n) => format!(" \"{}\"", super::jsv::js_string(Some(n))),
			_ => String::new(),
		};
		note(notes, format!("goals[{i}]{name} at {} -> {}: the clip is 0..{}", fmt_range(was), fmt_range(cut), num(last)));
		if let Some(at) = g.get_mut("at") {
			*at = nums(cut);
		}
	}
}

fn has_turn(k: &Value) -> bool {
	k.get("rot").is_some() || k.get("aim").is_some()
}
/// bare(k): a key object with no rot, aim, roll or lean.
fn bare(k: &Value) -> bool {
	matches!(k, Value::Obj(_)) && !has_turn(k) && k.get("roll").is_none() && k.get("lean").is_none()
}
/// turnOf(k): the turn fields of key k.
fn turn_of(k: &Value) -> Vec<(String, Value)> {
	if let Some(rot) = k.get("rot") {
		return vec![("rot".into(), rot.clone())];
	}
	let mut out = Vec::new();
	if let Some(aim) = k.get("aim") {
		out.push(("aim".into(), aim.clone()));
	}
	for f in ["roll", "lean"] {
		if let Some(v) = k.get(f) {
			out.push((f.into(), v.clone()));
		}
	}
	out
}
/// Object.assign(k, fields)
fn assign(k: &mut Value, fields: &[(String, Value)]) {
	if let Value::Obj(o) = k {
		for (name, v) in fields {
			match o.iter_mut().find(|(n, _)| n == name) {
				Some(slot) => slot.1 = v.clone(),
				None => o.push((name.clone(), v.clone())),
			}
		}
	}
}

/// fillTurns(id, o, scene, notes): a key that gives pos only holds the turn it has: the key before it, else after it,
/// else the scene pose.
fn fill_turns(id: &str, o: &mut Value, scene: &Value, notes: &mut Vec<String>) {
	let carried = is_carried(o);
	let Some(Value::Arr(keys)) = o.get_mut("keys") else { return };
	let mut order: Vec<(usize, f64)> = keys.iter().enumerate().filter_map(|(i, k)| integer(get(k, "f")).filter(|_| !k.is_null()).map(|f| (i, f))).collect();
	order.sort_by(|a, b| super::jsv::order(a.1 - b.1));
	let missing: Vec<(usize, f64)> = order.iter().copied().filter(|(i, _)| bare(&keys[*i])).collect();
	if missing.is_empty() {
		return;
	}
	let groups = groups_of(scene);
	let rest = match get(get(scene, "objects"), id) {
		Value::Null => get(&groups, id),
		e => e,
	};
	let from_rest: Option<(String, Value)> = super::edit_vals::m3_of(get(rest, "R")).filter(|_| !rest.is_null()).map(|r| {
		if carried {
			("aim".to_string(), Value::Arr([r[0][1], r[1][1], r[2][1]].iter().map(|v| Value::Num(jm::round(v * 1e4) / 1e4)).collect()))
		} else {
			("rot".to_string(), Value::Arr(super::compiler::math::quat_from_mat(&r).iter().map(|v| Value::Num(*v)).collect()))
		}
	});
	// sources are the keys that gave a turn, so a filled key never passes its fill on
	let given: Vec<(usize, f64, Vec<(String, Value)>)> = order.iter().filter(|(i, _)| has_turn(&keys[*i])).map(|(i, f)| (*i, *f, turn_of(&keys[*i]))).collect();
	let (mut held, mut rest_idx) = (Vec::new(), Vec::new());
	for (i, f) in missing {
		let from = given.iter().filter(|g| g.1 < f).last().or_else(|| given.iter().find(|g| g.1 > f));
		if let Some(from) = from {
			assign(&mut keys[i], &from.2);
			held.push(i.to_string());
		} else if let Some(fr) = &from_rest {
			assign(&mut keys[i], std::slice::from_ref(fr));
			rest_idx.push(i.to_string());
		}
	}
	if !held.is_empty() {
		note(notes, format!("objects.{id}.keys[{}] had no rot or aim: each holds the turn of the nearest key before it (else after)", held.join(",")));
	}
	if !rest_idx.is_empty() {
		let how = match &from_rest {
			Some((k, v)) if k == "aim" => format!("+Y as in the scene, aim [{}]", v.as_arr().unwrap().iter().map(|x| num(x.as_f64().unwrap_or(f64::NAN))).collect::<Vec<_>>().join(",")),
			_ => "turned as in the scene".to_string(),
		};
		note(notes, format!("objects.{id}.keys[{}] had no rot or aim: {how}", rest_idx.join(",")));
	}
}

/// normalizeRots(id, o, notes): a rot that is a quaternion off unit length (strictly between 0.5 and 2) is normalized.
fn normalize_rots(id: &str, o: &mut Value, notes: &mut Vec<String>) {
	let Some(Value::Arr(keys)) = o.get_mut("keys") else { return };
	for (i, k) in keys.iter_mut().enumerate() {
		let Some(rot) = get(k, "rot").as_arr() else { continue };
		if rot.len() != 4 {
			continue;
		}
		let Some(q) = rot.iter().map(super::edit_vals::finite).collect::<Option<Vec<f64>>>() else { continue };
		let n = jm::hypot(&q);
		if (n - 1.0).abs() <= 0.01 || n <= 0.5 || n >= 2.0 {
			continue;
		}
		if let Some(slot) = k.get_mut("rot") {
			*slot = Value::Arr(q.iter().map(|v| Value::Num(v / n)).collect());
		}
		note(notes, format!("objects.{id}.keys[{i}].rot had length {}: normalized", jm::to_fixed(n, 3)));
	}
}

fn r3(v: [f64; 3]) -> [f64; 3] {
	v.map(|x| jm::round(x * 1000.0) / 1000.0)
}
fn join3(v: [f64; 3]) -> String {
	v.iter().map(|x| num(*x)).collect::<Vec<_>>().join(",")
}

/// worldPoles(spec, notes): a knee pole sent as a world direction: its body-frame reading at the root yaw.
fn world_poles<L: Lanes>(l: &L, spec: &mut Value, notes: &mut Vec<String>) {
	let Some(all) = spec.get("keys").filter(|k| matches!(k, Value::Arr(_))).cloned() else { return };
	let Some(Value::Arr(keys)) = spec.get_mut("keys") else { return };
	for (i, key) in keys.iter_mut().enumerate() {
		for ch in ["knee_l", "knee_r"] {
			let Some(v) = super::edit_vals::v3_of(get(get(key, "set"), ch)).filter(|v| v.iter().all(|x| x.is_finite())) else { continue };
			if get(get(key, "set"), ch).as_arr().map_or(true, |a| a.len() != 3) {
				continue;
			}
			let len = jm::hypot3(v[0], v[1], v[2]);
			if !(len > 1e-6 && v[2] < -0.7 * len) {
				continue;
			}
			let f = get(key, "f").as_f64().unwrap_or(f64::NAN);
			let yaw = l.state_at(&all, f).ok().and_then(|s| get(&s, "yaw").as_f64()).unwrap_or(f64::NAN);
			if !(yaw.is_finite() && (jm::rem(jm::rem(yaw, 360.0) + 540.0, 360.0) - 180.0).abs() >= 90.0) {
				continue;
			}
			let body = r3(apply(&ry(-yaw), v));
			if body[2] < 0.7 * len {
				continue;
			}
			if let Some(Value::Obj(set)) = key.get_mut("set") {
				if let Some(slot) = set.iter_mut().find(|(n, _)| n == ch) {
					slot.1 = Value::Arr(body.iter().map(|x| Value::Num(*x)).collect());
				}
			}
			let src = get(key, "src").as_str().filter(|s| s.starts_with("keys[")).map(String::from).unwrap_or_else(|| format!("keys[{i}]"));
			note(notes, format!("corrected: {src} (f{}) {ch} [{}] is a world direction at root yaw {}: body frame [{}] (a pole is +z forward)", num(f), join3(r3(v)), num(jm::round(yaw)), join3(body)));
		}
	}
}

/// /^[a-z]+:/
fn prefixed(r: &str) -> bool {
	match r.find(':') {
		Some(i) if i > 0 => r[..i].bytes().all(|b| b.is_ascii_lowercase()),
		_ => false,
	}
}

/// bareGoalRefs(spec, ctx, notes): goals[i].near / above: a bare name with one reading in the expanded spec, rig and
/// scene takes it ("LeftHand" -> joint:LeftHand).
fn bare_goal_refs<L: Lanes>(l: &L, spec: &mut Value, sk: Option<&Skeleton>, scene: &Value, notes: &mut Vec<String>) {
	let frozen = spec.clone();
	let kinds = l.ref_kinds();
	let Some(Value::Arr(goals)) = spec.get_mut("goals") else { return };
	for (i, g) in goals.iter_mut().enumerate() {
		for kind in ["near", "above"] {
			let Some(Value::Arr(refs)) = g.get_mut(kind) else { continue };
			for (j, r) in refs.iter_mut().enumerate() {
				let Some(name) = r.as_str().map(String::from) else { continue };
				if prefixed(&name) {
					continue;
				}
				let known = bare_refs(l, &frozen, sk, scene, &name, &kinds);
				if known.len() != 1 {
					continue;
				}
				*r = Value::Str(known[0].clone());
				note(notes, format!("corrected: goals[{i}].{kind}[{j}] \"{name}\" -> \"{}\"", known[0]));
			}
		}
	}
}

/// relaxSpec(spec, scene, notes, sk): the fixes above on the expanded spec (a plain JSON copy the compile measures; the
/// stored spec stays as sent). notes collects one line per fix.
pub fn relax_spec<L: Lanes>(l: &L, mut spec: Value, scene: &Value, notes: &mut Vec<String>, sk: Option<&Skeleton>) -> Value {
	if !matches!(spec, Value::Obj(_) | Value::Arr(_)) {
		return spec;
	}
	relax_goals(&mut spec, notes);
	bare_goal_refs(l, &mut spec, sk, scene, notes);
	world_poles(l, &mut spec, notes);
	let ids: Vec<String> = entries(get(&spec, "objects")).iter().map(|(id, _)| id.clone()).collect();
	for id in ids {
		let Some(o) = spec.get_mut("objects").and_then(|os| os.get_mut(&id)) else { continue };
		if !matches!(o, Value::Obj(_)) || !matches!(get(o, "keys"), Value::Arr(_)) || !(is_carried(o) || is_free(o)) {
			continue;
		}
		fill_turns(&id, o, scene, notes);
		normalize_rots(&id, o, notes);
	}
	spec
}

/// clampProbe(frames, last, at, notes): a probe window cut to the take (frames: one frame or [f0, f1]); None (refused)
/// when nothing is left.
pub fn clamp_probe(frames: &Value, last: f64, at: &str, notes: &mut Vec<String>) -> Option<[f64; 2]> {
	let range = match integer(frames) {
		Some(f) => nums([f, f]),
		None => frames.clone(),
	};
	let cut = clamp_range(&range, last);
	if let Some(c) = cut {
		let r = range.as_arr().unwrap();
		let was = [r[0].as_f64().unwrap_or(f64::NAN), r[1].as_f64().unwrap_or(f64::NAN)];
		if c != was {
			note(notes, format!("{at}.frames {} -> {}: the take is 0..{}", fmt_range(was), fmt_range(c), num(last)));
		}
	}
	cut
}

/// fitEvery(every, span, max, at, notes): the every a position probe needs to answer at most max rows over span frames.
pub fn fit_every(every: f64, span: f64, max: f64, at: &str, notes: &mut Vec<String>) -> f64 {
	if jm::ceil(span / every) <= max {
		return every;
	}
	let fit = jm::ceil(span / max);
	note(notes, format!("{at}.every {} -> {}: a position probe answers at most {} rows", num(every), num(fit), num(max)));
	fit
}

/// clampFrames(frames, [lo, hi]): contact-sheet frames pulled into lo..hi, in order, each once: (frames, adjusted).
pub fn clamp_frames(frames: &[f64], lo: f64, hi: f64) -> (Vec<f64>, Option<String>) {
	let outside: Vec<f64> = frames.iter().copied().filter(|f| *f < lo || *f > hi).collect();
	let mut kept: Vec<f64> = Vec::new();
	for f in frames.iter().map(|f| jm::min(hi, jm::max(lo, *f))) {
		if !kept.iter().any(|k| *k == f || (k.is_nan() && f.is_nan())) {
			kept.push(f);
		}
	}
	kept.sort_by(|a, b| super::jsv::order(a - b));
	if outside.is_empty() {
		return (kept, None);
	}
	let list = |v: &[f64]| v.iter().map(|x| num(*x)).collect::<Vec<_>>().join(", ");
	let ends: Vec<f64> = kept.iter().copied().filter(|f| *f == lo || *f == hi).collect();
	let adjusted = format!("frames {} lie outside {}..{}: drawn at {}", list(&outside), num(lo), num(hi), list(&ends));
	(kept, Some(adjusted))
}

/// INSTALL_WORDS: the other spellings of motion.compile's install.
fn install_word(w: &str) -> Option<Value> {
	Some(match w {
		"always" | "yes" | "true" | "on" => Value::Bool(true),
		"never" | "no" | "false" | "off" | "none" => Value::str("never"),
		"ifclean" | "whenclean" | "onlyifclean" | "clean" => Value::str("ifClean"),
		_ => return None,
	})
}

/// normalizeCompileArgs(args): motion.compile args with the obvious other spellings turned into the declared ones.
pub fn normalize_compile_args(args: &Value) -> Value {
	let Value::Obj(_) = args else { return args.clone() };
	let mut out = args.clone();
	let set = |out: &mut Value, k: &str, v: Value| {
		if let Value::Obj(o) = out {
			match o.iter_mut().find(|(n, _)| n == k) {
				Some(slot) => slot.1 = v,
				None => o.push((k.into(), v)),
			}
		}
	};
	if let Some(install) = get(args, "install").as_str() {
		if install != "ifClean" && install != "never" {
			let w: String = install.to_lowercase().chars().filter(|c| c.is_ascii_lowercase()).collect();
			if let Some(word) = install_word(&w) {
				set(&mut out, "install", word);
			}
		}
	}
	let repair = get(args, "repair");
	if repair == &Value::Bool(true) {
		set(&mut out, "repair", Value::Obj(Vec::new()));
	} else if repair == &Value::Bool(false) || (matches!(repair, Value::Obj(o) if o.len() == 1) && get(repair, "rounds").as_f64() == Some(0.0)) {
		// repair: false (or { rounds: 0 }) is the explicit opt-out: repair runs by default, so it is kept as false
		set(&mut out, "repair", Value::Bool(false));
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn ranges_and_probes() {
		let mut notes = Vec::new();
		assert_eq!(clamp_probe(&parse("[-3,10]").unwrap(), 5.0, "probes[0]", &mut notes), Some([0.0, 5.0]));
		assert_eq!(notes, vec!["probes[0].frames [-3,10] -> [0,5]: the take is 0..5".to_string()]);
		assert_eq!(clamp_probe(&parse("7").unwrap(), 5.0, "p", &mut notes), None);
		assert_eq!(clamp_probe(&parse("3").unwrap(), 5.0, "p", &mut notes), Some([3.0, 3.0]));
		assert_eq!(notes.len(), 1);
		assert_eq!(fit_every(1.0, 100.0, 16.0, "probes[1]", &mut notes), 7.0);
		assert_eq!(notes[1], "probes[1].every 1 -> 7: a position probe answers at most 16 rows");
		assert_eq!(fit_every(10.0, 100.0, 16.0, "p", &mut notes), 10.0);
	}

	#[test]
	fn contact_frames() {
		assert_eq!(clamp_frames(&[3.0, 1.0], 0.0, 5.0), (vec![1.0, 3.0], None));
		let (f, a) = clamp_frames(&[-2.0, 3.0, 9.0, 12.0], 0.0, 10.0);
		assert_eq!(f, vec![0.0, 3.0, 9.0, 10.0]);
		assert_eq!(a.unwrap(), "frames -2, 12 lie outside 0..10: drawn at 0, 10");
	}

	#[test]
	fn compile_args() {
		let a = normalize_compile_args(&parse(r#"{"install":"If_Clean","repair":true}"#).unwrap());
		assert_eq!(a.to_json(), r#"{"install":"ifClean","repair":{}}"#);
		let b = normalize_compile_args(&parse(r#"{"install":"no","repair":{"rounds":0}}"#).unwrap());
		assert_eq!(b.to_json(), r#"{"install":"never","repair":false}"#);
		let c = normalize_compile_args(&parse(r#"{"install":"Always"}"#).unwrap());
		assert_eq!(c.to_json(), r#"{"install":true}"#);
		assert_eq!(normalize_compile_args(&parse("[1]").unwrap()).to_json(), "[1]");
	}

	#[test]
	fn goals_keys_and_rots() {
		let mut spec = parse(r#"{"frames":30,"goals":[{"name":"g","at":[20,40]},{"at":[0,10]}],"objects":{"cup":{"prop":"p","keys":[{"f":0,"pos":[0,0,0],"rot":[0,0,0,1.5]},{"f":10,"pos":[1,0,0]},{"f":5,"pos":[1,0,0],"aim":[0,1,0]}]}}}"#).unwrap();
		let scene = parse(r#"{"objects":{"cup":{"pos":[0,0,0],"R":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.04,0.06,0.04]}}}"#).unwrap();
		let mut notes = Vec::new();
		relax_goals(&mut spec, &mut notes);
		assert_eq!(notes[0], r#"goals[0] "g" at [20,40] -> [20,29]: the clip is 0..29"#);
		let o = spec.get_mut("objects").unwrap().get_mut("cup").unwrap();
		fill_turns("cup", o, &scene, &mut notes);
		normalize_rots("cup", o, &mut notes);
		assert_eq!(notes[1], "objects.cup.keys[1] had no rot or aim: each holds the turn of the nearest key before it (else after)");
		assert_eq!(notes[2], "objects.cup.keys[0].rot had length 1.500: normalized");
		assert_eq!(get(&get(o, "keys").as_arr().unwrap()[1], "aim").to_json(), "[0,1,0]");
		assert_eq!(get(&get(o, "keys").as_arr().unwrap()[0], "rot").to_json(), "[0,0,0,1]");
	}
}
