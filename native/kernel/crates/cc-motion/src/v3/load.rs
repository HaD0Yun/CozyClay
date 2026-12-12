//! src/motion3/load.js. What a hand holds weighs on its arm (#816). The load on a hand is the held object's mass (mass.rs)
//! x G x the horizontal distance from its shoulder to its wrist (N m), read on the solved frames:
//!   sag      a carry whose load can reach LIGHT N m (its mass at the arm's full reach) lowers the wrist target of a plain
//!            IK hand (not a fit, nor a keyed carry) by min(SAG_MAX, SAG_PER_KG x mass) and draws it as far in toward the
//!            shoulder, so the elbow bends more; eased in over the settle from the grab and out the same before the
//!            release (seat.rs SETTLE)
//!   observe  output.observations.load: each hand that carries something, { object, mass, maxNm, at, frames }
//!   LOAD     "<side> holds <id> at <x> N m": past ONE_HAND N m with no second hand on the object; its hint asks for the
//!            other hand, and when the right hand holds, a patch adds a left reachGrip that arrives at the grab on the
//!            object's face nearest the left shoulder, with the other faces as candidates repair compiles and picks from
//! fix.grasp false turns all three off. Ported as it is, its constants from one bench box (rules 1, 2).
use std::rc::Rc;

use super::carried::is_carried;
use super::compiler::anchors::arm_reach;
use super::compiler::math::{add, apply, len, norm, scale, sub, t, V3};
use super::compiler::pose::side_name;
use super::compiler::skeleton::{Skeleton, State};
use super::edit_vals::{arr, entries, get, truthy, v3_of};
use super::free_motion::rest_of;
use super::mass::mass_of;
use super::object_pose::{hand_of, object_pose_at, parts_of, span_of, PoseOut};
use super::qa::seam_b::{Fix, Group, Hint, Issue, JsVal, Ops};
use super::seat::SETTLE;
use crate::math as jm;
use cc_doc::json::Value;

const REACH: f64 = 10.0;
const G: f64 = 9.81;
const LIGHT: f64 = 2.0;
const SAG_MAX: f64 = 0.06;
const SAG_PER_KG: f64 = 0.006;
const ONE_HAND: f64 = 25.0;
const SECOND: f64 = 0.5;
/// The left palm's axis sits a palm radius out of the face, so its skin is on it, not its bone; at most FACES candidates.
const STANDOFF: f64 = 0.022;
const FACES: usize = 4;
pub const LOAD_UNITS: &str = "load: what each hand carries, kg, and its most N m (mass x 9.81 x the shoulder-to-wrist distance across) at f; frames [first, last] held";

/// What load reads of a compile result beyond object-pose's: the baked channels.
pub trait LoadOut: PoseOut {
	/// out.baked?.[ch]?.[f]
	fn baked(&self, ch: &str, f: f64) -> Option<f64>;
}

fn grasp_on(spec: &Value) -> bool {
	let fix = get(spec, "fix");
	fix != &Value::Bool(false) && get(fix, "grasp") != &Value::Bool(false)
}
fn ease(t: f64) -> f64 {
	let u = jm::min(1.0, jm::max(0.0, t));
	u * u * (3.0 - 2.0 * u)
}

/// carries(spec): the carries of spec, (id, entry, hand).
fn carries(spec: &Value) -> Vec<(String, Value, String)> {
	entries(get(spec, "objects"))
		.iter()
		.filter(|(_, o)| is_carried(o) && truthy(get(get(spec, "props"), get(o, "prop").as_str().unwrap_or_default())))
		.map(|(id, o)| (id.clone(), o.clone(), super::jsv::js_string(get(get(spec, "props"), get(o, "prop").as_str().unwrap_or_default()).get("hand"))))
		.collect()
}

/// sagOf(ctx, k, f, s, target, free): the world offset (m) the wrist target of hand k takes at frame f for what it
/// carries, or None. carry_span is ctx.carrySpan, s the frame's pose so far, `free` the share of the arm on a plain
/// target.
#[allow(clippy::too_many_arguments)]
pub fn sag_of(spec: &Value, scene: &Value, sk: &Skeleton, carry_span: &dyn Fn(&Value) -> (f64, f64), k: &str, f: f64, s: &State, target: V3, free: f64) -> Option<V3> {
	if !grasp_on(spec) || !(free > 1e-3) {
		return None;
	}
	for (id, o, hand) in carries(spec) {
		if hand != k || !arr(get(&o, "keys")).is_empty() {
			continue;
		}
		let mass = mass_of(spec, scene, &id);
		let (grab, release) = carry_span(&o);
		if f < grab || f > release || mass * G * arm_reach(sk, k) < LIGHT {
			continue;
		}
		let w = ease((f - grab) / SETTLE) * ease((release - f) / SETTLE) * free;
		let drop = jm::min(SAG_MAX, SAG_PER_KG * mass) * w;
		if !(drop > 0.0) {
			return None;
		}
		let to_shoulder = sub(s.p[sk.i(&format!("{}Arm", side_name(k)))], target);
		let flat = [to_shoulder[0], 0.0, to_shoulder[2]];
		let across = if len(flat) > 1e-6 { norm(flat) } else { [0.0, 0.0, 0.0] };
		return Some(add([0.0, -drop, 0.0], scale(across, drop)));
	}
	None
}

/// nm(sk, s, k, mass): N m on hand k on pose s holding `mass` kg.
fn nm(sk: &Skeleton, s: &State, k: &str, mass: f64) -> f64 {
	let side = side_name(k);
	let d = sub(s.p[sk.i(&format!("{side}Hand"))], s.p[sk.i(&format!("{side}Arm"))]);
	mass * G * jm::hypot2(d[0], d[2])
}

struct HeldRow {
	id: String,
	o: Value,
	k: String,
	mass: f64,
	f: f64,
	nm: f64,
}

/// eachHeld(sk, out, fn): fn for each carry on each frame of out its hand holds it (grasp physics on).
fn each_held<O: PoseOut>(sk: &Skeleton, out: &O, mut each: impl FnMut(HeldRow)) {
	let (spec, scene) = (out.spec(), out.scene());
	if !grasp_on(spec) {
		return;
	}
	let list: Vec<(String, Value, String, f64)> = carries(spec).into_iter().map(|(id, o, k)| { let m = mass_of(spec, scene, &id); (id, o, k, m) }).collect();
	if list.is_empty() {
		return;
	}
	let f0 = out.f0();
	for i in 0..out.frames_len() as i64 {
		let Some(s) = out.frame(i) else { continue };
		let f = (i + f0) as f64;
		for (id, o, k, mass) in &list {
			if hand_of(out, id, f).as_deref() == Some(k.as_str()) {
				each(HeldRow { id: id.clone(), o: o.clone(), k: k.clone(), mass: *mass, f, nm: nm(sk, &s, k, *mass) });
			}
		}
	}
}

/// observeLoad(sk, out) -> { hand_l?, hand_r? } (each { object, mass, maxNm, at, frames: [first, last] }) or None.
pub fn observe_load<O: PoseOut>(sk: &Skeleton, out: &O) -> Option<Value> {
	// (key, object, mass, maxNm, at, first, last) in the order the hands are first seen
	let mut rows: Vec<(String, String, f64, f64, f64, f64, f64)> = Vec::new();
	each_held(sk, out, |h| {
		let key = format!("hand_{}", h.k);
		let i = match rows.iter().position(|r| r.0 == key) {
			Some(i) => i,
			None => {
				rows.push((key, h.id.clone(), jm::round(h.mass * 1000.0) / 1000.0, 0.0, h.f, h.f, h.f));
				rows.len() - 1
			}
		};
		let row = &mut rows[i];
		if h.nm > row.3 {
			row.3 = h.nm;
			row.4 = h.f;
		}
		row.6 = h.f;
	});
	if rows.is_empty() {
		return None;
	}
	Some(Value::Obj(
		rows.into_iter()
			.map(|(key, object, mass, max_nm, at, first, last)| {
				(key, Value::obj(vec![("object", Value::Str(object)), ("mass", Value::Num(mass)), ("maxNm", Value::Num(jm::round(max_nm * 10.0) / 10.0)), ("at", Value::Num(at)), ("frames", Value::Arr(vec![Value::Num(first), Value::Num(last)]))]))
			})
			.collect(),
	))
}

/// secondOn(out, id, o, k, f): the hand other than k is on carry id (an object anchor on it or a prop anchor on its
/// prop) at f.
fn second_on<O: LoadOut>(out: &O, id: &str, o: &Value, k: &str, f: f64) -> bool {
	let j = if k == "r" { "l" } else { "r" };
	let (spec, scene) = (out.spec(), out.scene());
	let mut parts = parts_of(scene, id);
	parts.push(id.to_string());
	entries(get(spec, "anchors")).iter().any(|(name, a)| {
		out.baked(&format!("w_{name}_{j}"), f).unwrap_or(0.0) > SECOND
			&& ((get(a, "kind").as_str() == Some("object") && get(a, "object").as_str().is_some_and(|x| parts.iter().any(|p| p == x)))
				|| (get(a, "kind").as_str() == Some("prop") && get(a, "prop") == get(o, "prop")))
	})
}

/// loadChecks(sk, out): QA LOAD issues: a hand carrying past ONE_HAND N m with no second hand on the object.
pub fn load_checks<O: LoadOut>(sk: &Skeleton, out: &O) -> Vec<Issue> {
	let mut rows = Vec::new();
	each_held(sk, out, |h| rows.push(h));
	rows.into_iter()
		.filter(|h| h.nm > ONE_HAND && !second_on(out, &h.id, &h.o, &h.k, h.f))
		.map(|h| Issue::new("LOAD", format!("{} holds {} at {} N m", side_name(&h.k).to_lowercase(), h.id, jm::to_fixed(h.nm, 0)), h.f as i64, jm::round(h.nm * 10.0) / 10.0, ONE_HAND))
		.collect()
}

/// otherFaces(out, id, f): the anchor points (object local) for the left hand on carry id at frame f, nearest the left
/// shoulder first: the centres of the faces other than the bottom and the one the right palm is on, each STANDOFF out of
/// its face.
fn other_faces<O: PoseOut>(out: &O, id: &str, f: f64) -> Vec<V3> {
	let (sk, scene) = (out.sk(), out.scene());
	let s = out.frame(f as i64 - out.f0());
	let pose = object_pose_at(out, id, f, None).ok().flatten();
	let rest = rest_of(scene, id);
	let first = parts_of(scene, id).into_iter().next().unwrap_or_default();
	let part = match get(get(scene, "objects"), &first) {
		Value::Null => get(get(scene, "objects"), id),
		p => p,
	};
	let (Some(s), Some(pose), Some(half)) = (s, pose, v3_of(get(part, "half"))) else { return Vec::new() };
	let rest = rest.unwrap_or(pose);
	let part_pos = v3_of(get(part, "pos")).unwrap_or([f64::NAN; 3]);
	let part_r = super::edit_vals::m3_of(get(part, "R")).unwrap_or([[f64::NAN; 3]; 3]);
	let to_local = |p: V3| apply(&t(&pose.r), sub(p, pose.pos));
	let c = apply(&t(&rest.r), sub(add(part_pos, apply(&part_r, [0.0, half[1], 0.0])), rest.pos));
	let palm = to_local(scale(add(s.p[sk.i("RightHand")], s.p[sk.i("RightHandMiddle1")]), 0.5));
	let shoulder = to_local(s.p[sk.i("LeftArm")]);
	let faces: Vec<(V3, usize, f64)> = (0..3)
		.flat_map(|i| [-1.0, 1.0].map(|sg| { let mut p = c; p[i] += sg * half[i]; (p, i, sg) }))
		.filter(|x| !(x.1 == 1 && x.2 < 0.0))
		.collect();
	let palm_face = (1..faces.len()).fold(0, |m, x| if (palm[faces[x].1] - faces[x].0[faces[x].1]).abs() < (palm[faces[m].1] - faces[m].0[faces[m].1]).abs() { x } else { m });
	let off = |x: &(V3, usize, f64)| [0, 1, 2].map(|i| jm::round((if i == x.1 { x.0[i] + x.2 * STANDOFF } else { x.0[i] }) * 1000.0) / 1000.0);
	let mut by: Vec<(usize, f64)> = (0..faces.len()).filter(|&x| x != palm_face).map(|x| (x, len(sub(faces[x].0, shoulder)))).collect();
	by.sort_by(|a, b| super::jsv::order(a.1 - b.1));
	by.into_iter().take(FACES).map(|(x, _)| off(&faces[x])).collect()
}

fn js_truthy(v: &JsVal) -> bool {
	match v {
		JsVal::Undef | JsVal::Null => false,
		JsVal::Bool(b) => *b,
		JsVal::Num(n) => *n != 0.0 && !n.is_nan(),
		JsVal::Str(s) => !s.is_empty(),
		_ => true,
	}
}

fn js(v: &Value) -> JsVal {
	match v {
		Value::Null => JsVal::Null,
		Value::Bool(b) => JsVal::Bool(*b),
		Value::Num(n) => JsVal::Num(*n),
		Value::Str(s) => JsVal::Str(s.clone()),
		Value::Arr(a) => JsVal::array(a.iter().map(js).collect()),
		Value::Obj(o) => JsVal::object(o.iter().map(|(k, v)| (k.clone(), js(v))).collect()),
	}
}

/// loadHints.LOAD(X, g) -> { cause, hint, fix? }: the other hand on it; a patch when the right hand holds. `spec` is
/// X.spec, `out` X.out.
pub fn load_hint<O: PoseOut>(spec: &Value, out: Option<&O>, g: &Group) -> Option<Hint> {
	let subject = g.subject.as_str();
	let (side, rest) = if let Some(r) = subject.strip_prefix("left holds ") { ("left", r) } else if let Some(r) = subject.strip_prefix("right holds ") { ("right", r) } else { ("", "") };
	let id: String = rest.split(|c: char| c.is_whitespace()).next().unwrap_or_default().to_string();
	// /^(left|right) holds (\S+) at/: a run of non-space characters, then " at"
	let id_ok = !id.is_empty() && rest[id.len()..].starts_with(" at");
	let o = get(get(spec, "objects"), if id_ok { &id } else { "" });
	let out = out?;
	if side.is_empty() || !id_ok || o.is_null() {
		return None;
	}
	let k = if side == "left" { "l" } else { "r" };
	let other = if k == "r" { "left" } else { "right" };
	let (grab, release) = span_of(out, o);
	let kg = mass_of(spec, out.scene(), &id);
	let plain = Hint {
		cause: format!("objects.{id} ({} kg)", jm::to_fixed(kg, 1)),
		hint: format!(
			"{id} weighs {} kg: {} N m on the {side} arm at f{} (one hand holds {}); put the {other} hand on it too (a reachGrip on an object anchor on {id} from f{}), or carry it closer to the body",
			jm::to_fixed(kg, 1),
			jm::to_fixed(g.worst, 0),
			g.worst_frame,
			jm::num_str(ONE_HAND),
			jm::num_str(grab)
		),
		fix: None,
	};
	if k != "r" {
		return Some(plain);
	}
	let faces = other_faces(out, &id, jm::max(grab, jm::min(g.worst_frame as f64, release)));
	if faces.is_empty() {
		return Some(plain);
	}
	let name = format!("{id}Other");
	// a big face takes the flat palm against it (a power grip's thumb would go into the box)
	let ops = |local: V3| -> Ops {
		let (id, name) = (id.clone(), name.clone());
		let f0 = jm::max(0.0, grab - REACH);
		let reach = { let r = jm::min(REACH, grab); if r == 0.0 || r.is_nan() { 1.0 } else { r } };
		let hold = jm::max(1.0, release - grab);
		Rc::new(move |user: &JsVal| {
			let anchor = js(&Value::obj(vec![("kind", Value::str("object")), ("object", Value::str(id.clone())), ("local", Value::Arr(local.iter().map(|v| Value::Num(*v)).collect())), ("grasp", Value::str("palm"))]));
			let first = if js_truthy(user.get("anchors")) {
				JsVal::object(vec![("op".into(), JsVal::Str("add".into())), ("path".into(), JsVal::Str(format!("/anchors/{name}"))), ("value".into(), anchor)])
			} else {
				JsVal::object(vec![("op".into(), JsVal::Str("add".into())), ("path".into(), JsVal::Str("/anchors".into())), ("value".into(), JsVal::object(vec![(name.clone(), anchor)]))])
			};
			let args = js(&Value::obj(vec![("anchor", Value::str(name.clone())), ("side", Value::str("l")), ("reach", Value::Num(reach)), ("hold", Value::Num(hold)), ("release", Value::Num(1.0)), ("fingers", Value::str("relaxed"))]));
			let second = JsVal::object(vec![
				("op".into(), JsVal::Str("add".into())),
				("path".into(), JsVal::Str("/use/-".into())),
				("value".into(), JsVal::object(vec![("skill".into(), JsVal::Str("reachGrip".into())), ("f0".into(), JsVal::Num(f0)), ("args".into(), args)])),
			]);
			Some(vec![first, second])
		})
	};
	Some(Hint { fix: Some(Fix { ops: Some(ops(faces[0])), candidates: faces.iter().map(|f| ops(*f)).collect(), ..Fix::default() }), ..plain })
}

#[cfg(test)]
mod tests {
	use super::super::compiler::skeleton::{rest_state, x_bot};
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn sag_lowers_a_heavy_carry() {
		let sk = x_bot();
		let s = rest_state(sk);
		let scene = parse(r#"{"objects":{"box":{"half":[0.2,0.2,0.2]}}}"#).unwrap();
		let spec = parse(r#"{"objects":{"box":{"prop":"p"}},"props":{"p":{"hand":"r","origin":["RightHand"]}}}"#).unwrap();
		let span = |_: &Value| (0.0, 40.0);
		let target = add(s.p[sk.i("RightArm")], [-0.5, -0.2, 0.2]);
		// 25.6 kg: drop min(0.06, 0.1536) at the middle of the span, eased in and out
		let sag = sag_of(&spec, &scene, sk, &span, "r", 20.0, &s, target, 1.0).unwrap();
		assert!((sag[1] + 0.06).abs() < 1e-12);
		let across = len([sag[0], 0.0, sag[2]]);
		assert!((across - 0.06).abs() < 1e-12);
		assert_eq!(sag_of(&spec, &scene, sk, &span, "l", 20.0, &s, target, 1.0), None);
		assert_eq!(sag_of(&spec, &scene, sk, &span, "r", 0.0, &s, target, 1.0), None);
		let off = parse(r#"{"fix":{"grasp":false},"objects":{"box":{"prop":"p"}},"props":{"p":{"hand":"r","origin":["RightHand"]}}}"#).unwrap();
		assert_eq!(sag_of(&off, &scene, sk, &span, "r", 20.0, &s, target, 1.0), None);
	}
}
