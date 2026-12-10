//! Port of `src/motion3/skills/impact.js`. hitReaction: a body thrown by a hit (a car, a shove, a blow) and coming to
//! rest on the floor, from the pose at f0. Deterministic physics on the root: launched along the push at `speed` (m/s)
//! and up (from the speed), it flies under gravity, lands when the hips reach lying height, then slides to a stop on
//! floor friction. The body turns to fall along the push (on its back when pushed from the front, "land"), the trunk
//! and head whip on a damped spring against the shove, the arms flail and trail, the legs follow the hips (feet held off
//! the floor) and the whole body lies still at the end.
use super::book::{key, skill_error};
use super::host::Ctx;
use crate::v3::val::{arr, num, stringify, text, vec3};
use cc_doc::json::Value;
use cc_doc::math as m;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, rx, ry, V};

// LIE: the root's height lying on the back or face down, the trunk's skin just on the floor (X/Y Bot)
const G: f64 = 9.81;
const FPS: f64 = 24.0;
const MU: f64 = 0.75;
const LIE_BACK: f64 = 0.16;
const LIE_FRONT: f64 = 0.11;
const TURN: f64 = 0.25;
const ONSET: f64 = 0.12;
const LIFT_OFF: f64 = 0.25;
/// The landing: the fall stops over CUSHION s at one deceleration, the trunk sinking SINK m into its own give past
/// lying height, and springs back to it over SETTLE s.
const CUSHION: f64 = 3.0 / FPS;
const SINK: f64 = 0.03;
const SETTLE: f64 = 0.25;

/// Distance covered by a speed that builds up over ONSET s (a hit pushes for about a tenth of a second, not one frame).
fn ramp(t: f64) -> f64 {
	t - ONSET * (1.0 - m::exp(-t / ONSET))
}
/// A foot held off the floor eases onto it (softplus over w m) instead of being cut at it.
fn soft_floor(y: f64, lie: f64, w: f64) -> f64 {
	lie + w * libm::log1p(m::exp((y - lie) / w))
}
fn smooth(x: f64) -> f64 {
	let t = 1f64.min(0f64.max(x));
	t * t * t * (t * (6.0 * t - 15.0) + 10.0)
}
fn wrap(d: f64) -> f64 {
	// JS ((d + 540) % 360) - 180: % keeps the dividend's sign
	libm::fmod(d + 540.0, 360.0) - 180.0
}
fn r3(v: V) -> Value {
	arr(&v.map(|x| m::round(x * 1000.0) / 1000.0))
}
fn r1(x: f64) -> Value {
	Value::Num(m::round(x * 10.0) / 10.0)
}

/// Where the earlier keys have a vec3 channel at frame f, read straight between the keys around it.
fn track(keys: &[Value], ch: &str, f: f64) -> Option<V> {
	let mut a: Option<(f64, V)> = None;
	let mut b: Option<(f64, V)> = None;
	for k in keys {
		let Some(v @ Value::Arr(_)) = k.get("set").and_then(|s| s.get(ch)) else { continue };
		let v = vec3(Some(v)).unwrap();
		let kf = num(k.get("f")).unwrap_or(f64::NAN);
		if kf <= f && a.is_none_or(|a| kf >= a.0) {
			a = Some((kf, v));
		}
		if kf > f && b.is_none_or(|b| kf < b.0) {
			b = Some((kf, v));
		}
	}
	match (a, b) {
		(Some(a), Some(b)) => {
			let w = (f - a.0) / (b.0 - a.0);
			Some([0, 1, 2].map(|i| a.1[i] + (b.1[i] - a.1[i]) * w))
		}
		(a, _) => a.map(|a| a.1),
	}
}

/// The push direction [x, z] (unit) from args.dir, or from args.from (object:<id> | person:<id>) toward the hips.
fn push_of(ctx: &Ctx, root: V) -> Result<[f64; 2], String> {
	let mut d: Option<Vec<f64>> = ctx.arg("dir").filter(|v| crate::v3::val::truthy_ref(v)).map(|v| match v {
		Value::Arr(a) => a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect(),
		_ => vec![],
	});
	let dir_is_array = matches!(ctx.arg("dir"), Some(Value::Arr(_)));
	if d.is_none() {
		if let Some(Value::Str(from)) = ctx.arg("from") {
			let (kind, id) = from.split_once(':').unwrap_or((from.as_str(), ""));
			let at = match kind {
				"object" => ctx.object(id).and_then(|o| vec3(o.get("pos"))),
				"person" => ctx.host.person_joint(ctx.scene, id, "Hips", ctx.f0),
				_ => None,
			};
			let Some(at) = at else {
				return Err(skill_error(&ctx.tag, &format!("args.from \"{from}\" must be object:<id> of a scene body or person:<id> of a character with an installed take")));
			};
			d = Some(vec![root[0] - at[0], root[2] - at[2]]);
		}
	}
	let ok = match &d {
		Some(d) => (dir_is_array || ctx.arg("dir").is_none_or(|v| !crate::v3::val::truthy_ref(v))) && d.len() == 2 && m::hypot(d[0], d[1]) > 1e-6,
		None => false,
	};
	if !ok {
		return Err(skill_error(&ctx.tag, "needs args.dir: [x, z] (the way the body is thrown) or args.from: object:<id> | person:<id> (what hits it)"));
	}
	let d = d.unwrap();
	let n = m::hypot(d[0], d[1]);
	Ok([d[0] / n, d[1] / n])
}

/// `hitReaction({ dir | from, speed = 4, land })`.
pub fn hit_reaction(ctx: &mut Ctx) -> Result<Value, String> {
	let Some(state_root) = vec3(ctx.st("root").filter(|v| crate::v3::val::truthy_ref(v))) else {
		return Err(skill_error(&ctx.tag, "needs a pose keyed before f0 (standIdle, a walk, ...)"));
	};
	// the hit takes the body where the earlier motion has it at f0, a foot in the air going on at its speed
	let root0 = track(&ctx.keys, "root", ctx.f0).unwrap_or(state_root);
	let mut from: [Option<(V, V)>; 2] = [None, None];
	for (i, k) in ["l", "r"].iter().enumerate() {
		let ch = format!("foot_{k}");
		if let Some(at) = track(&ctx.keys, &ch, ctx.f0) {
			let v = track(&ctx.keys, &ch, ctx.f0 - 1.0).map(|was| [0, 1, 2].map(|j| at[j] - was[j])).unwrap_or([0.0; 3]);
			from[i] = Some((at, v));
		}
	}
	let yaw0 = num(ctx.st("yaw").filter(|v| !v.is_null())).unwrap_or(0.0);
	let [dx, dz] = push_of(ctx, root0)?;
	let speed = match ctx.arg("speed").filter(|v| !v.is_null()) {
		None => 4.0,
		Some(v) => v.as_f64().unwrap_or(f64::NAN),
	};
	if !(speed.is_finite() && speed > 0.0) {
		return Err(skill_error(&ctx.tag, &format!("args.speed must be a launch speed above 0 m/s, got {}", stringify(ctx.arg("speed")))));
	}
	let up = 2.5f64.min(0.8f64.max(0.3 * speed));
	// pushed against the way it faces (a hit from the front) it lands on its back; "land" overrides
	let facing = apply(&ry(yaw0), [0.0, 0.0, 1.0]);
	let land = match ctx.arg("land").filter(|v| !v.is_null()) {
		Some(v) => text(Some(v)),
		None => if dx * facing[0] + dz * facing[2] <= 0.0 { "back" } else { "front" }.to_string(),
	};
	let back = land == "back";
	let head = m::atan2(dx, dz) * 180.0 / m::PI;
	let yaw_t = if back { head + 180.0 } else { head };
	let turn = wrap(yaw_t - yaw0);
	let pitch_t = if back { -90.0 } else { 90.0 };
	let lie = if back { LIE_BACK } else { LIE_FRONT };
	let y0 = root0[1];
	let fall = |t: f64| y0 + up * ramp(t) - 0.5 * G * t * t;
	let vel = |t: f64| up * (1.0 - m::exp(-t / ONSET)) - G * t;
	// the cushion starts at t1 where the fall, slowed evenly to rest over CUSHION, ends just at lying height
	let mut lo = 0.0;
	let mut hi = (up + m::sqrt(up * up + 2.0 * G * 0f64.max(y0 - lie))) / G + 1.0;
	for _ in 0..60 {
		let mid = (lo + hi) / 2.0;
		if fall(mid) + vel(mid) * CUSHION / 2.0 > lie - SINK || vel(mid) > 0.0 {
			lo = mid;
		} else {
			hi = mid;
		}
	}
	let t1 = lo;
	let v1 = 0f64.min(vel(t1));
	let y1 = fall(t1);
	let tt = t1 + CUSHION;
	let t_slide = speed / (MU * G);
	let t_rest = tt + t_slide;
	let height = |t: f64| {
		if t < t1 {
			fall(t)
		} else if t < tt {
			y1 + v1 * (t - t1) - v1 / (2.0 * CUSHION) * (t - t1) * (t - t1)
		} else {
			lie - SINK * (1.0 - smooth((t - tt) / SETTLE))
		}
	};
	let (ankle, hips_y) = (ctx.rest("LeftFoot")[1], ctx.rest("Hips")[1]);
	let sign = if back { 1.0 } else { -1.0 };
	let (lf, hp) = (ctx.rest("LeftFoot"), ctx.rest("Hips"));
	let leg = 0.9 * m::hypot3(lf[0] - hp[0], lf[1] - hp[1], lf[2] - hp[2]);
	let end = ctx.f0 + m::ceil((t_rest + 0.6) * FPS);
	let mut keys = Vec::new();
	let mut f = ctx.f0;
	while f <= end {
		let t = (f - ctx.f0) / FPS;
		let flying = t < tt;
		let ts = 0f64.max(t - tt).min(t_slide);
		let run = if flying { speed * ramp(t) } else { speed * ramp(tt) + speed * ts - 0.5 * MU * G * ts * ts };
		let y = height(t);
		let root = [root0[0] + dx * run, y, root0[2] + dz * run];
		let tilt = 0.35f64.max(0.9 * tt);
		let yaw = yaw0 + turn * smooth(t / TURN.max(tilt));
		let pitch = pitch_t * smooth(t / tilt);
		let rr = |v: V| apply(&ry(yaw), apply(&rx(pitch), v));
		// the trunk and head whip against the shove (a damped spring), the arms flail and trail, all settling by the rest
		let ease = smooth(t / ONSET);
		let whip = ease * m::exp(-t / 0.18) * m::sin(2.0 * m::PI * t / 0.55);
		let flail = smooth(t / 0.3) * m::exp(-t / 0.45) * m::sin(2.0 * m::PI * t / 0.6);
		let lying = smooth((t - tt) / 0.3);
		// legs bend in the air and lie out: on the back a little bent, knees up, toes up; face down straight, toes down
		let leg_y = -(hips_y - ankle) + 0.06 * (1.0 - lying) + (if back { 0.03 } else { 0.01 }) * lying;
		let off = smooth(t / LIFT_OFF);
		// face down the feet ride a little off the floor while the body slides, so they are not taken for planted feet
		let floor = ankle + 0.01 + if !back && !flying && ts < t_slide { 0.04 } else { 0.0 };
		// a foot left behind is drawn in within the leg's reach of the hips (a soft cap, in as the foot lifts)
		let reach = |p: V| {
			let d = [p[0] - root[0], p[1] - root[1], p[2] - root[2]];
			let nn = m::hypot3(d[0], d[1], d[2]);
			let mm = leg - 0.02 * libm::log1p(m::exp((leg - nn) / 0.02));
			if nn > 1e-9 {
				[0, 1, 2].map(|i| root[i] + d[i] * (1.0 + (mm / nn - 1.0) * off))
			} else {
				p
			}
		};
		// on the back the heels stay below the hips (a soft cap), so the legs slope down to the feet and the knees bend up
		let foot = |i: usize, x: f64, z: f64| {
			let mut p = add(root, rr([x, leg_y, z]));
			let cap = root[1] - 0.05;
			if back {
				p[1] = cap - 0.05 * libm::log1p(m::exp((cap - p[1]) / 0.05));
			}
			p[1] = soft_floor(p[1], floor, 0.03);
			let Some((at, v)) = from[i] else { return p };
			let mut q = [0, 1, 2].map(|j| at[j] + v[j] * (f - ctx.f0) * (1.0 - off));
			q[1] = at[1].max(q[1]);
			reach([0, 1, 2].map(|j| q[j] + (p[j] - q[j]) * off))
		};
		// the knee points along the body's forward pitched with it, square to the leg (no flip lying down); a pole is
		// read in the yaw frame, tilted past 60 degrees of pitch (pose.js tiltFrame), so that tilt (lean) is taken back
		// out of the knee poles (and half of it, face down, out of the foot pitch)
		let back0 = ctx.host.tilt_frame(0.0, pitch, 0.0).map(|r| apply(&r, [0.0, 1.0, 0.0])).unwrap_or([0.0, 1.0, 0.0]);
		let lean = m::atan2(back0[2], back0[1]) * 180.0 / m::PI;
		let knee = apply(&rx(-lean), [0.0, -m::sin(pitch * m::PI / 180.0), 0.05f64.max(m::cos(pitch * m::PI / 180.0))]);
		let fpitch = if back { -50.0 * lying } else { -0.5 * lean };
		let s4 = (speed / 4.0).min(1.0);
		let mut set = Value::obj(vec![
			("root", r3(root)),
			("yaw", r1(yaw)),
			("pitch", r1(pitch)),
			("roll", Value::Num(0.0)),
			("foot_l", r3(foot(0, 0.11, 0.04 + 0.1 * flail * off - (if back { 0.1 } else { 0.0 }) * lying))),
			("foot_r", r3(foot(1, -0.11, 0.04 - 0.1 * flail * off - (if back { 0.1 } else { 0.0 }) * lying))),
			("fyaw_l", r1(yaw)),
			("fyaw_r", r1(yaw)),
			("fpitch_l", r1(fpitch)),
			("fpitch_r", r1(fpitch)),
			("knee_l", r3([0.05, knee[1], knee[2]])),
			("knee_r", r3([-0.05, knee[1], knee[2]])),
			("spine_pitch", r1(sign * 22.0 * whip * s4)),
			("spine_yaw", Value::Num(0.0)),
			("spine_roll", r1(10.0 * flail * (1.0 - lying))),
			("head_pitch", r1(sign * 30.0 * whip * s4 + (if back { -8.0 } else { 8.0 }) * lying)),
			("head_roll", r1(12.0 * lying)),
			("arm_rest", r1(72.0 - 22.0 * lying)),
			("aswing_l", r1(sign * 45.0 * flail + 8.0 * lying)),
			("aswing_r", r1(-sign * 35.0 * flail - 8.0 * lying)),
			("abend_l", r1(25.0 + 30.0 * flail * flail)),
			("abend_r", r1(30.0 + 25.0 * flail * flail)),
		]);
		if f == ctx.f0 {
			set.set("armw_l", Value::Num(0.0));
			set.set("armw_r", Value::Num(0.0));
			set.set("fingers_l", Value::obj(vec![("relaxed", Value::Num(1.0))]));
			set.set("fingers_r", Value::obj(vec![("relaxed", Value::Num(1.0))]));
		}
		keys.push(key(f, set));
		f += 1.0;
	}
	Ok(Value::obj(vec![("keys", Value::Arr(keys)), ("end", Value::Num(end))]))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn helpers_as_the_js() {
		assert_eq!(wrap(190.0), -170.0);
		assert_eq!(wrap(-190.0), 170.0);
		assert_eq!(smooth(0.5), 0.5);
		let keys = vec![cc_doc::json::parse(r#"{"f":0,"set":{"root":[0,1,0]}}"#).unwrap(), cc_doc::json::parse(r#"{"f":10,"set":{"root":[1,1,0]}}"#).unwrap()];
		assert_eq!(track(&keys, "root", 5.0), Some([0.5, 1.0, 0.0]));
		assert_eq!(track(&keys, "root", 12.0), Some([1.0, 1.0, 0.0]));
		assert_eq!(track(&keys, "foot_l", 5.0), None);
	}
}
