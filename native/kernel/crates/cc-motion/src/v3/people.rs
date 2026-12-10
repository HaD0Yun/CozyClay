//! src/motion3/people.js: the other people in a compile: every other character with an installed take v3, sampled once
//! per take frame into world joint positions (the take's local rotations by FK, at the character's stage placement and
//! scale, as playback draws it). scene.people[id] = { name, rig, frames, names, P (frames * names.length * 3 numbers),
//! scale? (not 1: the body's thickness and reach are that many times the rig's, qa/people-checks.js) }. QA measures the
//! compiled body against theirs (qa/people_checks.rs, PERSON), an anchor can sit on one of their bones ({ kind:
//! "person" }, compiler/anchors.js) and a ref can name one (person:<id>.<Bone>, refs.rs). Frames are timeline frames;
//! past a take's end its last frame holds.
//!
//! The JS caches a take's sampling per take object and placement (a WeakMap); this port samples on every call (the
//! same numbers).
use super::bones::resolve_bone;
use super::edit_lanes::CompiledOut;
use super::edit_vals::{arr, entries, get, text};
use super::qa::geometry::capsules;
use super::qa::people_checks::apart_of;
use super::rigs::index::skeleton_for;
use crate::js::JsVal;
use crate::math as jm;
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, ry, V};
use cc_pose::m::motion3_compiler_skeleton::{fk_typed, Skeleton};

/// The take's schema people.js reads (take.js TAKE_SCHEMA).
const TAKE_V3: &str = "cozyclay.take.v3";

/// joints are kept to 1e-5 m: what a saved take keeps of them (keptPeople) is then exactly what its compile read
fn keep(v: f64) -> f64 {
	jm::round(v * 1e5) / 1e5
}

/// A skeleton as bones.js resolveBone reads it: { index, names }.
pub fn sk_value(sk: &Skeleton) -> Value {
	Value::obj(vec![
		("index", Value::Obj(sk.index.iter().map(|(n, i)| (n.clone(), Value::Num(*i as f64))).collect())),
		("names", Value::Arr(sk.names.iter().map(|n| Value::str(n.clone())).collect())),
	])
}

/// `resolveBone(skeletonFor(rig), bone).bone`: None for an unknown rig or bone.
fn bone_of(rig: &Value, bone: Option<&Value>) -> Option<String> {
	let sk = skeleton_for(rig.as_str()?)?;
	resolve_bone(&sk_value(&sk), bone).0
}

fn nums(v: &Value) -> Vec<f64> {
	arr(v).iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()
}

/// `a ?? 0` of a number field.
fn or_zero(v: Option<&Value>) -> f64 {
	match v {
		None | Some(Value::Null) => 0.0,
		Some(x) => x.as_f64().unwrap_or(f64::NAN),
	}
}

/// A placement: { position, yaw, scale? } (scale None: 1).
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
	pub position: V,
	pub yaw: f64,
	pub scale: Option<f64>,
}

/// `sampleTake(take, placement)`: world joints of an installed take at a placement (the body drawn `scale` times the
/// take's skeleton about its place), every frame: { rig, frames, names, P, scale? }. None when the take's rig has no
/// skeleton.
pub fn sample_take(take: &Value, placement: &Placement) -> Option<Value> {
	let sk = skeleton_for(get(take, "rig").as_str()?)?;
	let bones: Vec<String> = arr(get(take, "bones")).iter().map(text).collect();
	let (b_n, n) = (bones.len(), get(take, "frameCount").as_f64().unwrap_or(0.0).max(0.0) as usize);
	let (rot, hips) = (nums(get(take, "rot")), nums(get(take, "hips")));
	let names = &sk.names;
	let j_n = names.len();
	let size = placement.scale.unwrap_or(1.0);
	let order: Vec<Option<usize>> = names.iter().map(|name| bones.iter().position(|b| b == name)).collect();
	let r = ry(placement.yaw);
	let at = |v: &[f64], i: usize| v.get(i).copied().unwrap_or(f64::NAN);
	let mut p = Vec::with_capacity(n * j_n * 3);
	for f in 0..n {
		let quats: Vec<Option<[f64; 4]>> = order
			.iter()
			.map(|b| Some(match b {
				None => [0.0, 0.0, 0.0, 1.0],
				Some(b) => {
					let i = (f * b_n + b) * 4;
					[at(&rot, i), at(&rot, i + 1), at(&rot, i + 2), at(&rot, i + 3)]
				}
			}))
			.collect();
		let s = fk_typed(&sk, &quats, [at(&hips, f * 3), at(&hips, f * 3 + 1), at(&hips, f * 3 + 2)]);
		for j in 0..j_n {
			let q = s.p.get(j).copied().flatten().unwrap_or([f64::NAN; 3]);
			let q = if size == 1.0 { q } else { q.map(|v| v * size) };
			p.extend(add(placement.position, apply(&r, q)).map(keep));
		}
	}
	let mut out = vec![
		("rig", get(take, "rig").clone()),
		("frames", Value::Num(n as f64)),
		("names", Value::Arr(names.iter().map(|x| Value::str(x.clone())).collect())),
		("P", Value::Arr(p.into_iter().map(Value::Num).collect())),
	];
	if size != 1.0 {
		out.push(("scale", Value::Num(size)));
	}
	Some(Value::obj(out))
}

/// `peopleOf(characters, selfId, takeOf)`: scene.people for a compile of character `self_id`; characters = the cast
/// ({ id, subject, model, x, y, z, rot, scale, hidden }), take_of(id) = its installed take v3 (JSON) or None. Hidden
/// characters and ones without a take are left out. `body_scale` is figure.js bodyScale (cc_view figure body_scale).
pub fn people_of(characters: &[Value], self_id: Option<&Value>, take_of: &dyn Fn(&str) -> Option<Value>, body_scale: &dyn Fn(&Value) -> f64) -> Value {
	let mut out: Vec<(String, Value)> = Vec::new();
	for c in characters {
		if !matches!(c, Value::Obj(_)) || c.get("id") == self_id || super::edit_vals::truthy(get(c, "hidden")) {
			continue;
		}
		let id = text(get(c, "id"));
		let Some(take) = take_of(&id) else { continue };
		let frames = get(&take, "frameCount");
		if get(&take, "schema").as_str() != Some(TAKE_V3) || !super::edit_vals::truthy(frames) || get(&take, "rig").as_str().and_then(skeleton_for).is_none() {
			continue;
		}
		// a character is drawn as large as it stands (its scale times its look's body): so are its joints here
		let scale = body_scale(c);
		let placement = Placement { position: [or_zero(c.get("x")), or_zero(c.get("y")), or_zero(c.get("z"))], yaw: or_zero(c.get("rot")), scale: (scale != 1.0).then_some(scale) };
		let Some(sampled) = sample_take(&take, &placement) else { continue };
		let name = [get(c, "subject"), get(c, "name"), get(c, "id")].into_iter().find(|v| super::edit_vals::truthy(v)).cloned().unwrap_or_else(|| get(c, "id").clone());
		let mut fields = vec![("name".to_string(), name)];
		fields.extend(entries(&sampled).iter().cloned());
		out.push((id, Value::Obj(fields)));
	}
	Value::Obj(out)
}

/// `personJoint(scene, id, bone, f)`: the person's joint `bone` at timeline frame f as [x, y, z], or None (unknown
/// person or bone).
pub fn person_joint(scene: &Value, id: &str, bone: &str, f: f64) -> Option<V> {
	let p = get(get(scene, "people"), id);
	if !matches!(p, Value::Obj(_)) {
		return None;
	}
	let names: Vec<String> = arr(get(p, "names")).iter().map(text).collect();
	let b = bone_of(get(p, "rig"), Some(&Value::str(bone))).unwrap_or_default();
	let j = names.iter().position(|n| *n == b)?;
	let frames = get(p, "frames").as_f64().unwrap_or(f64::NAN);
	let fi = jm::max(0.0, jm::min(frames - 1.0, jm::round(f)));
	let at = (fi * names.len() as f64 + j as f64) * 3.0;
	let pp = arr(get(p, "P"));
	let v = |k: f64| if k >= 0.0 && k.is_finite() { pp.get(k as usize).and_then(Value::as_f64).unwrap_or(f64::NAN) } else { f64::NAN };
	Some([v(at), v(at + 1.0), v(at + 2.0)])
}

/// `peopleList(scene)`: the ids and names a person ref or anchor may name, for an error.
pub fn people_list(scene: &Value) -> String {
	let list: Vec<String> = entries(get(scene, "people")).iter().map(|(id, p)| format!("{id} ({})", text(get(p, "name")))).collect();
	if list.is_empty() {
		"none: no other character has an installed take".to_string()
	} else {
		list.join(", ")
	}
}

/// /^person:([^.]+)(?:\.(.+))?$/: (id, bone?).
fn person_ref(s: &str) -> Option<(String, Option<String>)> {
	let rest = s.strip_prefix("person:")?;
	let cut = rest.find('.').unwrap_or(rest.len());
	let (id, tail) = rest.split_at(cut);
	if id.is_empty() {
		return None;
	}
	if tail.is_empty() {
		return Some((id.to_string(), None));
	}
	let bone = &tail[1..];
	// `.` matches no line terminator
	if bone.is_empty() || bone.chars().any(|c| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')) {
		return None;
	}
	Some((id.to_string(), Some(bone.to_string())))
}

/// `keptPeople(scene, spec, out)`: what a take keeps of the people so that its saved source compiles the same again
/// without the others' takes (take-source.js): only the joints its person anchors and refs name (anywhere in the spec:
/// anchors, a skill's define, goals, probes; a bare person:<id> in a skill's from is that person's Hips), as plain
/// arrays, or None. When fix.person moved an arm (out.fixed.person.frames), every capsule joint (qa/geometry.js
/// CAPSULES) of each person whose hips came within reach of mine (apartOf) is kept too, so the saved source pushes the
/// same arm out again (fix/person.js).
pub fn kept_people<O: CompiledOut>(scene: &Value, spec: &Value, out: Option<&O>) -> Option<Value> {
	let people = get(scene, "people");
	let mut want: Vec<(String, Vec<String>)> = Vec::new();
	let mut keep = |id: &str, b: Option<&Value>| {
		let p = get(people, id);
		if !super::edit_vals::truthy(p) {
			return;
		}
		if let Some(bone) = bone_of(get(p, "rig"), b) {
			match want.iter_mut().find(|(k, _)| k == id) {
				Some((_, set)) => {
					if !set.contains(&bone) {
						set.push(bone);
					}
				}
				None => want.push((id.to_string(), vec![bone])),
			}
		}
	};
	fn walk(v: &Value, key: Option<&str>, keep: &mut dyn FnMut(&str, Option<&Value>)) {
		match v {
			Value::Str(s) => {
				if let Some((id, bone)) = person_ref(s) {
					if bone.is_some() || key == Some("from") {
						keep(&id, Some(&Value::str(bone.unwrap_or_else(|| "Hips".to_string()))));
					}
				}
			}
			Value::Arr(items) => items.iter().for_each(|x| walk(x, None, keep)),
			Value::Obj(fields) => {
				if v.get("kind").and_then(Value::as_str) == Some("person") {
					keep(&text(get(v, "person")), v.get("bone"));
				}
				for (k, x) in fields {
					walk(x, Some(k), keep);
				}
			}
			_ => {}
		}
	}
	walk(spec, None, &mut keep);
	if let Some(out) = out {
		let moved = get(get(&out.fixed(), "person"), "frames").as_f64().is_some_and(|n| n > 0.0);
		if moved {
			let h = out.sk().idx("Hips");
			let f0 = out.f0() as f64;
			let caps = capsules();
			let joints: Vec<String> = caps.iter().flat_map(|(_, a, b, _)| [a.clone(), b.clone()]).collect();
			let hip_joint = caps.iter().find(|c| c.0 == "hips").map(|c| c.1.clone()).unwrap_or_default();
			for (id, p) in entries(people) {
				let names: Vec<String> = arr(get(p, "names")).iter().map(text).collect();
				let j_n = names.len() as f64;
				let frames = get(p, "frames").as_f64().unwrap_or(f64::NAN);
				let pp = arr(get(p, "P"));
				let at_p = |k: f64| if k >= 0.0 && k.is_finite() { pp.get(k as usize).and_then(Value::as_f64).unwrap_or(f64::NAN) } else { f64::NAN };
				let scale = get(p, "scale").as_f64().map_or(JsVal::Undef, JsVal::Num);
				let apart = apart_of(&JsVal::object(vec![("scale".to_string(), scale)]));
				let near = names.iter().position(|n| *n == hip_joint).is_some_and(|j| {
					(0..out.frames_len()).any(|i| {
						let at = (jm::max(0.0, jm::min(frames - 1.0, i as f64 + f0)) * j_n + j as f64) * 3.0;
						let hp = h.and_then(|h| out.state(i).and_then(|s| s.p.get(h).copied().flatten())).unwrap_or([f64::NAN; 3]);
						jm::hypot3(hp[0] - at_p(at), hp[1] - at_p(at + 1.0), hp[2] - at_p(at + 2.0)) <= apart
					})
				});
				if near {
					for b in &joints {
						if names.contains(b) {
							keep(id, Some(&Value::str(b.clone())));
						}
					}
				}
			}
		}
	}
	if want.is_empty() {
		return None;
	}
	let kept = want
		.into_iter()
		.map(|(id, bones)| {
			let p = get(people, &id);
			let names: Vec<String> = arr(get(p, "names")).iter().map(text).collect();
			let j_n = names.len();
			let frames = get(p, "frames").as_f64().unwrap_or(0.0).max(0.0) as usize;
			let pp = arr(get(p, "P"));
			let mut out_p = Vec::with_capacity(frames * bones.len() * 3);
			for f in 0..frames {
				for b in &bones {
					let j = names.iter().position(|n| n == b).map_or(-1.0, |j| j as f64);
					let i = ((f * j_n) as f64 + j) * 3.0;
					for k in 0..3 {
						let at = i + k as f64;
						out_p.push(if at >= 0.0 { pp.get(at as usize).cloned().unwrap_or(Value::Null) } else { Value::Null });
					}
				}
			}
			let mut fields = vec![
				("name", get(p, "name").clone()),
				("rig", get(p, "rig").clone()),
				("frames", get(p, "frames").clone()),
				("names", Value::Arr(bones.iter().map(|b| Value::str(b.clone())).collect())),
				("P", Value::Arr(out_p)),
			];
			let scale = get(p, "scale");
			if !(scale.is_null() || scale.as_f64() == Some(1.0)) {
				fields.push(("scale", scale.clone()));
			}
			(id, Value::obj(fields))
		})
		.collect();
	Some(Value::Obj(kept))
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::v3::edit_lanes::tests::FakeOut;
	use cc_doc::json::parse;

	/// A take of `frames` frames on the X Bot: every bone at rest, the hips at (0, 1, 0) then (0, 1, 0.5).
	fn take(frames: usize) -> Value {
		let sk = skeleton_for("x-bot-tpose").unwrap();
		let b = sk.names.len();
		let mut rot = Vec::new();
		for _ in 0..frames * b {
			rot.extend([0.0, 0.0, 0.0, 1.0]);
		}
		let mut hips = Vec::new();
		for f in 0..frames {
			hips.extend([0.0, 1.0, 0.5 * f as f64]);
		}
		let n = |v: Vec<f64>| Value::Arr(v.into_iter().map(Value::Num).collect());
		Value::obj(vec![
			("schema", Value::str(TAKE_V3)),
			("frameCount", Value::Num(frames as f64)),
			("rig", Value::str("x-bot-tpose")),
			("bones", Value::Arr(sk.names.iter().map(|x| Value::str(x.clone())).collect())),
			("rot", n(rot)),
			("hips", n(hips)),
		])
	}

	#[test]
	fn people_are_sampled_at_their_place_and_left_out_when_hidden() {
		let cast = parse(r#"[{"id":"me"},{"id":"a","subject":"Ann","x":2,"rot":90},{"id":"b","hidden":true},{"id":"c"}]"#).unwrap();
		let t = take(2);
		let people = people_of(arr(&cast), Some(&Value::str("me")), &|id| (id != "c").then(|| t.clone()), &|_| 1.0);
		assert_eq!(entries(&people).iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["a"]);
		let a = get(&people, "a");
		assert_eq!(get(a, "name"), &Value::str("Ann"));
		assert!(a.get("scale").is_none());
		// the hips: at the place, the take's (0, 1, 0.5) turned 90 degrees about +Y: +Z becomes +X
		let scene = Value::obj(vec![("people", people.clone())]);
		assert_eq!(person_joint(&scene, "a", "pelvis", 0.0), Some([2.0, 1.0, 0.0]));
		assert_eq!(person_joint(&scene, "a", "Hips", 7.0), Some([2.5, 1.0, 0.0]));
		assert_eq!(person_joint(&scene, "a", "nope", 0.0), None);
		assert_eq!(person_joint(&scene, "x", "Hips", 0.0), None);
		assert_eq!(people_list(&scene), "a (Ann)");
		assert_eq!(people_list(&Value::Null), "none: no other character has an installed take");
	}

	#[test]
	fn a_scaled_body_keeps_its_scale() {
		let cast = parse(r#"[{"id":"a"}]"#).unwrap();
		let t = take(1);
		let people = people_of(arr(&cast), None, &|_| Some(t.clone()), &|_| 2.0);
		let a = get(&people, "a");
		assert_eq!(get(a, "scale"), &Value::Num(2.0));
		let scene = Value::obj(vec![("people", people.clone())]);
		assert_eq!(person_joint(&scene, "a", "Hips", 0.0), Some([0.0, 2.0, 0.0]));
	}

	#[test]
	fn kept_people_keeps_the_named_joints() {
		let cast = parse(r#"[{"id":"a","name":"A"}]"#).unwrap();
		let t = take(2);
		let scene = Value::obj(vec![("people", people_of(arr(&cast), None, &|_| Some(t.clone()), &|_| 1.0))]);
		let spec = parse(r#"{"anchors":{"x":{"kind":"person","person":"a","bone":"hand_l"}},"use":[{"args":{"from":"person:a"}}],"goals":[{"near":["person:a.Head","person:zz.Head"]}]}"#).unwrap();
		let kept = kept_people::<FakeOut>(&scene, &spec, None).unwrap();
		let a = get(&kept, "a");
		assert_eq!(get(a, "names").to_json(), r#"["LeftHand","Hips","Head"]"#);
		assert_eq!(arr(get(a, "P")).len(), 2 * 3 * 3);
		assert_eq!(arr(get(a, "P"))[3..6].to_vec(), vec![Value::Num(0.0), Value::Num(1.0), Value::Num(0.0)]);
		assert!(kept_people::<FakeOut>(&scene, &parse(r#"{"x":"person:a"}"#).unwrap(), None).is_none());
	}

	#[test]
	fn person_refs_read_as_the_regex() {
		assert_eq!(person_ref("person:a.b.c"), Some(("a".into(), Some("b.c".into()))));
		assert_eq!(person_ref("person:a"), Some(("a".into(), None)));
		assert_eq!(person_ref("person:a."), None);
		assert_eq!(person_ref("person:.a"), None);
		assert_eq!(person_ref("joint:a"), None);
	}
}
