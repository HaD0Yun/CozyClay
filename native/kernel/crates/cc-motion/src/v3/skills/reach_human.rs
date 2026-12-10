//! Port of `src/motion3/skills/reach-human.js`. How a person's reach to grasp unfolds in time (reachGrip's keys), from
//! the prehension literature:
//!   transport  the wrist's speed is a single bell whose peak comes early, at about a third of the movement, and the
//!              longer deceleration (about two thirds) is the slow approach onto the object (time to peak velocity 33 %
//!              of movement time: Paulignan et al., Exp Brain Res 1991). A minimum-jerk bell (Flash & Hogan 1985) on
//!              time warped by t^WARP puts the peak at 0.5^(1/WARP) of the reach.
//!   grasp      the hand stays open wider than the object through the transport and closes onto it in the slow
//!              approach (Jeannerod 1984; Hu et al. 2005), scaled with the object's size (Marteniuk et al. 1990), a
//!              couple of centimetres wider than the object (MARGIN). These rigs' relaxed hands are already open (thumb
//!              tip to index tip: Y Bot 11.5 cm, X Bot 9.7 cm) and there is no wider preset: a thing that fits that
//!              opening with the margin (a can, a cup) is reached with the hand held open to CLOSE of the reach, then
//!              closed on it; a wider one closes along the reach as before. So does a thing that sits more than OVER m in
//!              from the near edge of what it stands on. CLOSE is 0.4, earlier than a person's: the hand comes straight
//!              in, and the open fingertips went into a cup wrapped from the side when they stayed open later.
//!   gaze       the eyes go to the grasp point before the hand gets there and stay on it until the hand has it
//!              (Johansson et al. 2001). The rigs have no eyes: the head turns HEAD_SHARE of the way, done by GAZE of
//!              the reach, held through the hold, back by the end of the release.
use super::host::Ctx;
use crate::v3::val::{fields, finite, m3, num, vec3};
use cc_doc::json::Value;
use cc_doc::math as m;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, len, sub, V};
use cc_pose::m::motion3_compiler_skeleton::{rest_state, Skeleton};
use std::sync::Mutex;

const WARP: f64 = 0.65;
const ARM_WARP: f64 = 0.75;
const HEAD_SHARE: f64 = 0.75;
const MARGIN: f64 = 0.025;
const KNEE: f64 = 0.1;
const OVER: f64 = 0.08;
const BELOW: f64 = 0.12;
pub const CLOSE: f64 = 0.4;
pub const GAZE: f64 = 0.3;
const TRANSPORT: [f64; 7] = [0.15, 0.3, 0.45, 0.6, 0.7, 0.8, 0.9];
// two phases: the fast transport covers NEAR of the way by SLOW of the time, the low-velocity approach the rest while
// the fingers close (about half the movement time is that slow approach after peak deceleration, Paulignan et al. 1991)
const NEAR: f64 = 0.9;
const SLOW: f64 = 0.7;

fn min_jerk(t: f64) -> f64 {
	t * t * t * (10.0 - 15.0 * t + 6.0 * t * t)
}
/// The share of the way the hand has come at fraction t of the reach.
fn transport(t: f64, warp: f64) -> f64 {
	let u = 1f64.min(0f64.max(t));
	if u < SLOW {
		NEAR * min_jerk(m::pow(u / SLOW, warp))
	} else {
		NEAR + (1.0 - NEAR) * min_jerk((u - SLOW) / (1.0 - SLOW))
	}
}

/// `transportKeys(n)`: the inner keys of the transport for a reach of n frames: [frame from f0, the target's share, the
/// arm's IK share]. The arm's IK weight follows a milder bell (ARM_WARP).
pub fn transport_keys(n: f64) -> Vec<(f64, f64, f64)> {
	let mut out: Vec<(f64, f64, f64)> = Vec::new();
	for t in TRANSPORT {
		let f = m::round(t * n);
		if !(f > 0.0 && f < n) {
			continue;
		}
		let entry = (f, transport(f / n, WARP), transport(f / n, ARM_WARP));
		// a Map keyed by frame: a later one replaces the value and keeps the place
		match out.iter_mut().find(|e| e.0 == f) {
			Some(e) => *e = entry,
			None => out.push(entry),
		}
	}
	out
}

const DEG: f64 = 180.0 / m::PI;
fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
	lo.max(hi.min(v))
}

/// `earlyTransport(ctx, a)`: true when the reach to anchor a takes the early-peaked transport: a thing at rest above
/// the knees (KNEE m over the rest knee). A low reach keeps the plain ease.
pub fn early_transport(ctx: &Ctx, a: Option<&Value>) -> bool {
	match rest_point(ctx, a) {
		Some(p) => p[1] >= ctx.rest("LeftLeg")[1] + KNEE,
		None => false,
	}
}

fn kind<'v>(a: Option<&'v Value>) -> Option<&'v str> {
	a.and_then(|a| a.get("kind")).and_then(Value::as_str)
}

/// The world point an anchor rests at before the grab (world, or a scene object's point), or None for one that moves
/// with a body.
fn rest_point(ctx: &Ctx, a: Option<&Value>) -> Option<V> {
	if kind(a) == Some("world") {
		if let Some(Value::Arr(_)) = a.and_then(|a| a.get("p")) {
			return vec3(a.and_then(|a| a.get("p")));
		}
	}
	let id = if kind(a) == Some("object") { a.and_then(|a| a.get("object")).and_then(Value::as_str) } else { None }?;
	let o = ctx.object(id)?;
	let ancestors: Vec<String> = o.get("ancestors").and_then(Value::as_arr).map(|l| l.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
	if std::iter::once(id.to_string()).chain(ancestors).any(|x| moves_by(ctx, &x)) {
		return None;
	}
	let local = match a.and_then(|a| a.get("local")).filter(|v| !v.is_null()) {
		Some(l) => vec3(Some(l)).unwrap_or([f64::NAN; 3]),
		None => [0.0, o.get("half").and_then(|h| h.as_arr()).and_then(|h| h.get(1)).and_then(Value::as_f64).unwrap_or(0.0), 0.0],
	};
	Some(add(vec3(o.get("pos")).unwrap_or([f64::NAN; 3]), apply(&m3(o.get("R")).unwrap_or([[f64::NAN; 3]; 3]), local)))
}

/// True when spec.objects moves record `id` before the reach is done (ctx.until): a follow or a hinge, or keys or a fall
/// from before that frame.
fn moves_by(ctx: &Ctx, id: &str) -> bool {
	let Some(o @ Value::Obj(_)) = ctx.objects.get(id) else { return false };
	if o.get("follow").is_some() || o.get("hinge").is_some() {
		return true;
	}
	let mut from = o.get("fall").and_then(|f| f.get("at")).filter(|v| !v.is_null()).map(|v| v.as_f64().unwrap_or(f64::NAN)).unwrap_or(f64::INFINITY);
	for k in o.get("keys").and_then(Value::as_arr).unwrap_or(&[]) {
		if finite(k.get("f")) {
			from = from.min(num(k.get("f")).unwrap());
		}
	}
	from < ctx.until.unwrap_or(f64::INFINITY)
}

/// The rig's relaxed hand opening, thumb tip to index tip (m), once per skeleton.
fn open_hand(ctx: &Ctx) -> f64 {
	static OPENED: Mutex<Vec<(Skeleton, f64)>> = Mutex::new(Vec::new());
	let sk = ctx.sk;
	if let Some((_, d)) = OPENED.lock().unwrap().iter().find(|(s, _)| s == sk) {
		return *d;
	}
	let mut s = rest_state(sk);
	ctx.host.fingers_relaxed(sk, &mut s, "Right");
	let p = |n: &str| sk.idx(n).and_then(|i| s.p[i]).unwrap_or([f64::NAN; 3]);
	let d = len(sub(p("RightHandThumb4"), p("RightHandIndex4")));
	OPENED.lock().unwrap().push((sk.clone(), d));
	d
}

/// The scene body anchor a reaches for (its object, or the body its world point lies in), or None.
fn body_of<'c>(ctx: &'c Ctx, a: Option<&Value>) -> Option<(&'c str, &'c Value)> {
	let objects = fields(ctx.scene.get("objects"));
	if kind(a) == Some("object") {
		let id = a.and_then(|a| a.get("object")).and_then(Value::as_str)?;
		return objects.iter().find(|(k, o)| k == id && o.get("half").is_some_and(|h| !h.is_null())).map(|(k, o)| (k.as_str(), o));
	}
	if kind(a) != Some("world") {
		return None;
	}
	let Some(Value::Arr(_)) = a.and_then(|a| a.get("p")) else { return None };
	let p = vec3(a.and_then(|a| a.get("p")))?;
	let mut best: Option<(&str, &Value, f64)> = None;
	for (k, o) in objects {
		if !o.get("half").is_some_and(crate::v3::val::truthy_ref) {
			continue;
		}
		let d = ctx.host.sd_box(p, o);
		if d <= 0.01 && best.as_ref().is_none_or(|b| d < b.2) {
			best = Some((k, o, d));
		}
	}
	best.map(|(k, o, _)| (k, o))
}

/// True when, OVER m short of point p toward the character (root r), the hand is still above a surface within BELOW m
/// under p.
fn over_support(ctx: &Ctx, p: V, r: V, skip: &[&str]) -> bool {
	let (dx, dz) = (r[0] - p[0], r[2] - p[2]);
	let d = m::hypot(dx, dz);
	if d < 1e-6 {
		return false;
	}
	let q = [p[0] + (dx / d) * OVER, p[1], p[2] + (dz / d) * OVER];
	fields(ctx.scene.get("objects")).iter().any(|(id, o)| {
		if !o.get("half").is_some_and(crate::v3::val::truthy_ref) || skip.contains(&id.as_str()) || o.get("parent").and_then(Value::as_str).is_some_and(|pp| skip.contains(&pp)) {
			return false;
		}
		let top = sub(q, [0.0, BELOW, 0.0]);
		ctx.host.sd_box(q, o) > 0.0 && ctx.host.sd_box(top, o) <= 0.0
	})
}

/// `holdsOpen(ctx, a, state)`: true when the hand stays open on the way to the thing anchor a reaches for, from the
/// pose at f0: it fits the rig's open hand with MARGIN, and the hand's last OVER m to it are not over the surface it
/// rests on.
pub fn holds_open(ctx: &Ctx, a: Option<&Value>, state: &Value) -> bool {
	let Some((_, o)) = body_of(ctx, a) else { return false };
	let half = vec3(o.get("half")).unwrap_or([f64::NAN; 3]);
	let p = rest_point(ctx, a).unwrap_or_else(|| add(vec3(o.get("pos")).unwrap_or([f64::NAN; 3]), apply(&m3(o.get("R")).unwrap_or([[f64::NAN; 3]; 3]), [0.0, half[1], 0.0])));
	if 2.0 * half[0].min(half[1]).min(half[2]) + MARGIN > open_hand(ctx) {
		return false;
	}
	// every scene id whose entry is this very body (ids that share it)
	let skip: Vec<&str> = fields(ctx.scene.get("objects")).iter().filter(|(_, x)| std::ptr::eq(x, o)).map(|(id, _)| id.as_str()).collect();
	match state.get("root") {
		Some(Value::Arr(_)) => !over_support(ctx, p, vec3(state.get("root")).unwrap(), &skip),
		_ => true,
	}
}

/// `gazeAt(ctx, a, state)`: the head's yaw and pitch (deg, the head's own channels) that turn the gaze HEAD_SHARE of
/// the way onto anchor a from the pose at f0, or None when the anchor moves with a body or the pose has no root.
pub fn gaze_at(ctx: &Ctx, a: Option<&Value>, state: &Value) -> Option<(f64, f64)> {
	let p = rest_point(ctx, a)?;
	let Some(Value::Arr(_)) = state.get("root") else { return None };
	let r = vec3(state.get("root"))?;
	let eye = [r[0], r[1] + ctx.rest("Head")[1] - ctx.rest("Hips")[1], r[2]];
	let d = [p[0] - eye[0], p[1] - eye[1], p[2] - eye[2]];
	let flat = m::hypot(d[0], d[2]);
	if flat < 0.05 {
		return None;
	}
	let or0 = |k: &str| num(state.get(k)).unwrap_or(0.0);
	let mut yaw = m::atan2(d[0], d[2]) * DEG - or0("yaw") - or0("spine_yaw");
	while yaw > 180.0 {
		yaw -= 360.0;
	}
	while yaw < -180.0 {
		yaw += 360.0;
	}
	let down = m::atan2(-d[1], flat) * DEG - or0("pitch") - or0("spine_pitch");
	Some((clamp(HEAD_SHARE * yaw, -60.0, 60.0), clamp(HEAD_SHARE * down, -30.0, 50.0)))
}

/// `headKeyed(keys, a, b)`: true when keys before this skill already move the head within [a, b]: a keyed look wins.
pub fn head_keyed(keys: &[Value], a: f64, b: f64) -> bool {
	keys.iter().any(|k| {
		let f = num(k.get("f")).unwrap_or(f64::NAN);
		let set = k.get("set");
		f >= a && f <= b && (set.and_then(|s| s.get("head_yaw")).is_some() || set.and_then(|s| s.get("head_pitch")).is_some())
	})
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn transport_keys_peak_early() {
		let k = transport_keys(20.0);
		assert_eq!(k.iter().map(|x| x.0).collect::<Vec<_>>(), [3.0, 6.0, 9.0, 12.0, 14.0, 16.0, 18.0]);
		// the hand is 90% there at 0.7 of the reach
		assert!((k[4].1 - NEAR).abs() < 1e-12);
		assert!(k[0].1 > k[0].2);
		// a short reach: frames collapse onto one key each
		assert_eq!(transport_keys(3.0).iter().map(|x| x.0).collect::<Vec<_>>(), [1.0, 2.0]);
	}

	#[test]
	fn a_keyed_head_wins() {
		let keys = vec![cc_doc::json::parse(r#"{"f":12,"set":{"head_yaw":3}}"#).unwrap()];
		assert!(head_keyed(&keys, 10.0, 20.0));
		assert!(!head_keyed(&keys, 13.0, 20.0));
	}
}
