//! Port of `src/motion3/skills/throw.js`. throwObject: the hand throws what it carries at a point. From the pose at f0
//! the arm winds up behind the shoulder, swings forward and lets go, then follows through. The launch is closed form:
//! the arc's launch angle (low LOW deg, high HIGH deg) and the speed that carries the object from where the hand lets
//! it go to args.to under G (free-motion.js). The last frame before the release and the release frame put the wrist one
//! frame's travel apart along that velocity, so the wrist moves at the launch velocity there; the fall the skill writes
//! leaves at that velocity, { at: release, v } (flight.js). It writes the carry's release and fall (fills: fields the
//! agent's own entry leaves out) and a goal: the object near args.to at its landing.
use super::book::skill_error;
use super::host::Ctx;
use crate::v3::val::{arr, fields, min_of, num, text, to_fixed, vec3};
use cc_doc::json::Value;
use cc_doc::math as m;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, axis_rot, cross, len, norm, ry, scale, sub, V};

const LOW: f64 = 20.0;
const HIGH: f64 = 50.0;
const WIND: f64 = 10.0;
const SWING: f64 = 8.0;
const FOLLOW: f64 = 10.0;
const SETTLE_FRAMES: f64 = 8.0;
const TOL: f64 = 0.25;
// the wrist at the release: ahead of the shoulder along the throw and up; the thing held rides PALM m ahead of the wrist
const AHEAD: f64 = 0.42;
const UP: f64 = 0.22;
const PALM: f64 = 0.09;
const BACK: f64 = 0.12;
const SIDE: f64 = 0.25;
const LOWER: f64 = 0.4;
// the last frames before the release, back from it: their steps as shares of the launch step, and the turn per frame
const RAMP_STEPS: [f64; 4] = [1.0, 0.75, 0.5, 0.3];
const TURN: f64 = 25.0;
const WIDE: f64 = 0.12;
const REACH_SHARE: f64 = 0.95;
/// pose.js, an arm with no elbow key
const DEFAULT_ELBOW: V = [0.0, -1.0, -0.3];

fn r3(v: V) -> Value {
	arr(&v.map(|x| m::round(x * 1000.0) / 1000.0))
}
fn n(x: f64) -> Value {
	Value::Num(x)
}

/// How far the root of scene body or group `id` sits above its lowest point at rest (m).
fn lift_of(scene: &Value, id: &str) -> f64 {
	let parts: Vec<&Value> = fields(scene.get("objects"))
		.iter()
		.filter(|(k, e)| k == id || e.get("ancestors").and_then(Value::as_arr).is_some_and(|a| a.iter().any(|x| x.as_str() == Some(id))))
		.map(|(_, e)| e)
		.collect();
	let root = scene.get("objects").and_then(|o| o.get(id)).and_then(|o| vec3(o.get("pos"))).or_else(|| parts.first().and_then(|p| p.get("ancestorPoses")).and_then(Value::as_arr).and_then(|a| a.first()).and_then(|a| vec3(a.get("pos"))));
	match root {
		Some(root) if !parts.is_empty() => root[1] - min_of(parts.iter().map(|e| vec3(e.get("pos")).unwrap_or([f64::NAN; 3])[1])),
		_ => 0.0,
	}
}

/// Channel `ch` at frame f from the keys a skill sees: linear between the keys either side, held past them.
fn keyed_at(keys: &[Value], ch: &str, f: f64, fallback: Value) -> Value {
	let mut lo: Option<&Value> = None;
	let mut hi: Option<&Value> = None;
	let kf = |k: &Value| num(k.get("f")).unwrap_or(f64::NAN);
	for k in keys {
		if k.get("set").and_then(|s| s.get(ch)).is_none() {
			continue;
		}
		if kf(k) <= f && lo.is_none_or(|l| kf(k) >= kf(l)) {
			lo = Some(k);
		}
		if kf(k) > f && hi.is_none_or(|h| kf(k) < kf(h)) {
			hi = Some(k);
		}
	}
	let get = |k: &Value| k.get("set").and_then(|s| s.get(ch)).cloned().unwrap_or(Value::Null);
	match (lo, hi) {
		(None, None) => fallback,
		(Some(k), None) | (None, Some(k)) => get(k),
		(Some(l), Some(h)) => {
			let t = (f - kf(l)) / (kf(h) - kf(l));
			match (get(l), get(h)) {
				(Value::Arr(a), b) => {
					let b = crate::v3::val::nums(Some(&b));
					Value::Arr(a.iter().enumerate().map(|(i, v)| { let v = v.as_f64().unwrap_or(f64::NAN); n(v + (b.get(i).copied().unwrap_or(f64::NAN) - v) * t) }).collect())
				}
				(a, b) => {
					let (a, b) = (a.as_f64().unwrap_or(f64::NAN), b.as_f64().unwrap_or(f64::NAN));
					n(a + (b - a) * t)
				}
			}
		}
	}
}

/// `throwObject({ object, side, to, arc })`.
pub fn throw_object(ctx: &mut Ctx) -> Result<Value, String> {
	let tag = ctx.tag.clone();
	let id = text(ctx.arg("object"));
	let k = match ctx.arg("side").filter(|v| !v.is_null()) {
		None => "r".to_string(),
		Some(Value::Str(s)) if s == "l" || s == "r" => s.clone(),
		Some(v) => return Err(skill_error(&tag, &format!("args.side must be \"l\" or \"r\", got {}", v.to_json()))),
	};
	let o = ctx.objects.get(&id).cloned();
	let prop = o.as_ref().and_then(|o| o.get("prop")).filter(|p| crate::v3::val::truthy_ref(p)).map(|p| text(Some(p)));
	if prop.as_ref().and_then(|p| ctx.props.get(p)).and_then(|p| p.get("hand")).and_then(Value::as_str) != Some(k.as_str()) {
		return Err(skill_error(&tag, &format!("args.object \"{id}\" must be carried by the {} hand (objects.{id}.prop on a prop with hand \"{k}\")", if k == "r" { "right" } else { "left" })));
	}
	let to = match ctx.arg("to") {
		Some(Value::Arr(a)) if a.len() == 3 => vec3(ctx.arg("to")).unwrap(),
		_ => return Err(skill_error(&tag, "args.to must be [x, y, z] world m (where it lands)")),
	};
	let arc = ctx.arg("arc").cloned();
	let high = arc.as_ref().and_then(Value::as_str) == Some("high");
	let theta = ((if high { HIGH } else { LOW }) * m::PI) / 180.0;
	let fps = ctx.fps;
	let s = if k == "l" { "Left" } else { "Right" };
	// the shoulder where the body stands at frame f (the bind pose's offset from the hips, turned by the keyed yaw, on
	// the keyed root): every hand point is placed off it at its own frame
	let off = sub(ctx.rest(&format!("{s}Arm")), ctx.rest("Hips"));
	let seen = ctx.keys.clone();
	let root_fallback = ctx.st("root").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| arr(&ctx.rest("Hips")));
	let yaw_fallback = ctx.st("yaw").filter(|v| !v.is_null()).cloned().unwrap_or(n(0.0));
	let shoulder_at = |f: f64| add(vec3(Some(&keyed_at(&seen, "root", f, root_fallback.clone()))).unwrap_or([f64::NAN; 3]), apply(&ry(keyed_at(&seen, "yaw", f, yaw_fallback.clone()).as_f64().unwrap_or(f64::NAN)), off));
	let release = ctx.f0 + WIND + SWING;
	let shoulder = shoulder_at(release);
	let flat = [to[0] - shoulder[0], 0.0, to[2] - shoulder[2]];
	let dist = len(flat);
	if dist < 0.5 {
		return Err(skill_error(&tag, &format!("args.to is {} m from the shoulder; throw it at least 0.5 m", to_fixed(dist, 2))));
	}
	let dir = scale(flat, 1.0 / dist);
	let out = scale([dir[2], 0.0, -dir[0]], if k == "r" { -1.0 } else { 1.0 });
	// out on the hand's side of the shoulder: over it, the swing up to the release passed the hand through the head
	let wrist = add(shoulder, add(add(scale(dir, AHEAD), scale(out, WIDE)), [0.0, UP, 0.0]));
	let from = add(wrist, scale(dir, PALM));
	let land = to[1] + lift_of(ctx.scene, &id);
	let d = len([to[0] - from[0], 0.0, to[2] - from[2]]);
	let dy = land - from[1];
	let den = 2.0 * m::cos(theta) * m::cos(theta) * (d * m::tan(theta) - dy);
	if !(den > 0.0) {
		return Err(skill_error(&tag, &format!("args.to is too high for a {} arc from the hand; use arc \"high\" or a lower point", match arc.as_ref().filter(|v| !v.is_null()) {
			Some(a) => text(Some(a)),
			None => "low".to_string(),
		})));
	}
	let g = ctx.host.gravity();
	let speed = m::sqrt((g * d * d) / den);
	let v = add(scale(dir, speed * m::cos(theta)), [0.0, speed * m::sin(theta), 0.0]);
	let flight = (v[1] + m::sqrt(v[1] * v[1] + 2.0 * g * 0f64.max(from[1] - land))) / g;
	let landed = (ctx.frames - 1.0).min(release + m::ceil(flight * fps) + SETTLE_FRAMES);
	// the wind-up goes back out on the hand's side (not behind the back), the follow-through on down across the body
	let (hand, armw, elbow) = (format!("hand_{k}"), format!("armw_{k}"), format!("elbow_{k}"));
	// the elbow out on the hand's side (body frame, +x the left) from the wind-up to the release
	let sx = if k == "r" { -1.0 } else { 1.0 };
	let out_pole = arr(&[sx, -0.2, -0.3]);
	let down_pole = arr(&[sx * 0.5, -1.0, -0.3]);
	let at = |f: f64, local: V| add(shoulder_at(f), local);
	let wind = at(ctx.f0 + WIND, add(add(scale(dir, -BACK), scale(out, SIDE)), [0.0, -0.05, 0.0]));
	// the swing builds up to the launch speed over the RAMP frames before the release instead of one, built off the
	// shoulder; a ramp point past REACH_SHARE of the arm is drawn in to it
	let axis = norm(cross([0.0, 1.0, 0.0], dir));
	let arm_len = len(sub(ctx.rest(&format!("{s}ForeArm")), ctx.rest(&format!("{s}Arm")))) + len(sub(ctx.rest(&format!("{s}Hand")), ctx.rest(&format!("{s}ForeArm"))));
	let reach = REACH_SHARE * arm_len;
	let vrel = sub(v, scale(sub(shoulder, shoulder_at(release - 1.0)), fps));
	let vrel_hat = norm(vrel);
	let rel_speed = len(vrel);
	let mut pt = sub(wrist, shoulder);
	let mut swing = Vec::new();
	for (i, share) in RAMP_STEPS.iter().enumerate() {
		pt = sub(pt, scale(apply(&axis_rot(axis, TURN * i as f64), vrel_hat), (share * rel_speed) / fps));
		swing.push((release - 1.0 - i as f64, if len(pt) > reach { scale(pt, reach / len(pt)) } else { pt }));
	}
	// after the release it slows over three frames, going on and down, then crosses low in front
	let on = add(wrist, scale(v, 0.45 / fps));
	let through = at(release + 3.0, add(scale(dir, 0.46), [0.0, -0.1, 0.0]));
	let follow = at(release + FOLLOW, add(add(scale(dir, 0.3), scale(out, -0.15)), [0.0, -LOWER, 0.0]));
	// the hand keeps its grip on the thing through the swing and opens as it lets go
	let fg = format!("fingers_{k}");
	let preset = o.as_ref().and_then(|o| o.get("grasp")).and_then(Value::as_str).and_then(|g| ctx.host.grasp_fingers(g)).unwrap_or_else(|| "grip".to_string());
	let fingers = |x: f64| {
		let mut f = ctx.st(&fg).cloned().filter(|v| matches!(v, Value::Obj(_))).unwrap_or(Value::Obj(Vec::new()));
		f.set(&preset, n(x));
		f
	};
	let (grip, open) = (fingers(1.0), fingers(0.0));
	let key = |f: f64, set: Vec<(&str, Value)>| Value::obj(vec![("f", n(f)), ("set", Value::obj(set))]);
	// the elbow pole as it stands at f0 (the compiler's default when unkeyed)
	let mut first = vec![
		(armw.as_str(), ctx.st(&armw).filter(|v| !v.is_null()).cloned().unwrap_or(n(0.0))),
		(fg.as_str(), grip.clone()),
		(elbow.as_str(), ctx.st(&elbow).filter(|v| !v.is_null()).cloned().unwrap_or_else(|| arr(&DEFAULT_ELBOW))),
	];
	if let Some(hv) = ctx.st(&hand).filter(|v| crate::v3::val::truthy_ref(v)) {
		first.push((hand.as_str(), hv.clone()));
	}
	let mut keys = vec![key(ctx.f0, first), key(release, vec![(fg.as_str(), grip)]), key(release + 3.0, vec![(fg.as_str(), open)]), key(ctx.f0 + WIND, vec![(armw.as_str(), n(1.0)), (hand.as_str(), r3(wind)), (elbow.as_str(), out_pole.clone())])];
	for (f, p) in &swing {
		keys.push(key(*f, vec![(armw.as_str(), n(1.0)), (hand.as_str(), r3(at(*f, *p)))]));
	}
	keys.push(key(release, vec![(armw.as_str(), n(1.0)), (hand.as_str(), r3(wrist)), (elbow.as_str(), out_pole)]));
	keys.push(key(release + 1.0, vec![(armw.as_str(), n(1.0)), (hand.as_str(), r3(on))]));
	keys.push(key(release + 3.0, vec![(armw.as_str(), n(1.0)), (hand.as_str(), r3(through))]));
	keys.push(key(release + FOLLOW, vec![(armw.as_str(), n(1.0)), (hand.as_str(), r3(follow)), (elbow.as_str(), down_pole)]));
	let target = format!("{id}Target");
	let r2 = |x: f64| n(m::round(x * 100.0) / 100.0);
	Ok(Value::obj(vec![
		("keys", Value::Arr(keys)),
		("end", n(release + FOLLOW)),
		("anchors", Value::Obj(vec![(target.clone(), Value::obj(vec![("kind", Value::str("world")), ("p", r3([to[0], land, to[2]]))]))])),
		("fills", Value::Obj(vec![(id.clone(), Value::obj(vec![("release", n(release)), ("fall", Value::obj(vec![("at", n(release)), ("v", r3(v))]))]))])),
		(
			"goals",
			Value::Arr(vec![Value::obj(vec![
				("name", Value::str(format!("{id} lands at the target"))),
				("near", crate::v3::val::strs(&[format!("object:{id}"), format!("anchor:{target}")])),
				("at", n(landed)),
				("tol", n(TOL)),
			])]),
		),
		("throw", Value::obj(vec![("release", n(release)), ("speed", r2(speed)), ("v", r3(v)), ("flight", r2(flight))])),
	]))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn keyed_reads_between_keys() {
		let keys = vec![cc_doc::json::parse(r#"{"f":0,"set":{"yaw":0}}"#).unwrap(), cc_doc::json::parse(r#"{"f":10,"set":{"yaw":90}}"#).unwrap()];
		assert_eq!(keyed_at(&keys, "yaw", 5.0, n(7.0)), n(45.0));
		assert_eq!(keyed_at(&keys, "yaw", 20.0, n(7.0)), n(90.0));
		assert_eq!(keyed_at(&keys, "root", 5.0, n(7.0)), n(7.0));
	}
}
