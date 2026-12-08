//! Port of `src/motion3/bricks/forward.js` (86 lines at 7ce50923), lane pose-take: SOMA world joints (CozyClay space,
//! soma.js toCozyPoint) -> motion-spec channels, one object per frame. The body and head go to angle channels
//! (frame-relative YXZ Euler), the limbs to IK targets and poles. (Constants measured on one rig pair: rule 1, ported
//! as they are.)
use super::motion3_bricks_soma::m3::{self, add, apply, cols, cross, dot, mul, norm, ry, scale, sub, t, M, V};
use super::motion3_bricks_soma::sid;
use super::motion3_take_edit::js;
use crate::trace::{self, Call, Res, TVal};
use cc_doc::math;

const DEG: f64 = 180.0 / math::PI;
/// The X Bot's hip-socket midpoint from its Hips joint, standing, body frame [left, up, fwd] (m).
pub const XBOT_HIPMID: V = [0.0, -0.0675, -0.016];

fn eye_alpha() -> f64 {
	math::atan2(4.45, 8.15)
}
/// A planted SOMA foot's ankle->toe pitch and heading off the body yaw (deg), left and right.
const FOOT_FLAT_PITCH: [f64; 2] = [20.8, 20.8];
const FOOT_FLAT_YAW: [f64; 2] = [16.8, -16.8];

fn at(p: &[V], n: &str) -> V {
	p[sid(n)]
}

fn frame_from(left: V, up: V) -> M {
	let f = norm(cross(left, up));
	let l = norm(cross(up, f));
	cols(l, norm(up), f)
}

fn head_frame(p: &[V]) -> M {
	let left = norm(sub(at(p, "LeftEye"), at(p, "RightEye")));
	let mut v = sub(scale(add(at(p, "LeftEye"), at(p, "RightEye")), 0.5), at(p, "Head"));
	v = norm(sub(v, scale(left, dot(v, left))));
	let w = cross(v, left);
	let (c, s) = (math::cos(eye_alpha()), math::sin(eye_alpha()));
	cols(left, add(scale(v, s), scale(w, c)), sub(scale(v, c), scale(w, s)))
}

/// R = Ry(a) Rx(b) Rz(c) -> [a, b, c] degrees.
fn euler_yxz(r: &M) -> [f64; 3] {
	[math::atan2(r[0][2], r[2][2]) * DEG, cc_view::handles::three::asin((-1f64).max(1f64.min(-r[1][2]))) * DEG, math::atan2(r[1][0], r[1][1]) * DEG]
}

/// Where the middle joint sits off the root-end line, in the yaw-only body frame (a small default component along
/// `def` keeps a straight limb on its default pole).
fn pole(p: &[V], a: &str, b: &str, c: &str, yaw: f64, def: V, eps: f64) -> V {
	let pa = at(p, a);
	let ab = norm(sub(at(p, c), pa));
	let v0 = sub(at(p, b), pa);
	let v = sub(v0, scale(ab, dot(v0, ab)));
	norm(add(apply(&t(&ry(yaw)), v), scale(norm(def), eps)))
}

fn r5(v: f64) -> f64 {
	math::round(v * 1e5) / 1e5
}
fn r4(v: f64) -> f64 {
	math::round(v * 1e4) / 1e4
}

/// A channel's value: an angle or a point.
#[derive(Clone, Debug, PartialEq)]
pub enum Ch {
	Num(f64),
	Vec(V),
}
/// One frame's channels, in the order the JS writes them.
pub type Channels = Vec<(String, Ch)>;

/// `frameChannels(P)`: one frame's channels from 30 SOMA joints in CozyClay space.
pub fn frame_channels(p: &[V]) -> Channels {
	let mut ch: Channels = Vec::new();
	let put = |ch: &mut Channels, k: &str, v: Ch| ch.push((k.to_string(), v));
	let fp = frame_from(sub(at(p, "LeftLeg"), at(p, "RightLeg")), sub(at(p, "Spine1"), at(p, "Hips")));
	let hipmid = scale(add(at(p, "LeftLeg"), at(p, "RightLeg")), 0.5);
	put(&mut ch, "root", Ch::Vec(sub(hipmid, apply(&fp, XBOT_HIPMID))));
	let fc = frame_from(sub(at(p, "LeftShoulder"), at(p, "RightShoulder")), sub(at(p, "Neck1"), at(p, "Chest")));
	let body = euler_yxz(&fp);
	for (k, v) in ["yaw", "pitch", "roll"].iter().zip(body) {
		put(&mut ch, k, Ch::Num(v));
	}
	for (k, v) in ["spine_yaw", "spine_pitch", "spine_roll"].iter().zip(euler_yxz(&mul(&t(&fp), &fc))) {
		put(&mut ch, k, Ch::Num(v));
	}
	for (k, v) in ["head_yaw", "head_pitch", "head_roll"].iter().zip(euler_yxz(&mul(&t(&fc), &head_frame(p)))) {
		put(&mut ch, k, Ch::Num(v));
	}
	let yaw = body[0];
	for (i, (k, s)) in [("l", "Left"), ("r", "Right")].iter().enumerate() {
		put(&mut ch, &format!("foot_{k}"), Ch::Vec(at(p, &format!("{s}Foot"))));
		put(&mut ch, &format!("hand_{k}"), Ch::Vec(at(p, &format!("{s}Hand"))));
		put(&mut ch, &format!("knee_{k}"), Ch::Vec(pole(p, &format!("{s}Leg"), &format!("{s}Shin"), &format!("{s}Foot"), yaw, [0.0, 0.0, 1.0], 0.02)));
		put(&mut ch, &format!("elbow_{k}"), Ch::Vec(pole(p, &format!("{s}Arm"), &format!("{s}ForeArm"), &format!("{s}Hand"), yaw, [0.0, -1.0, -0.3], 0.02)));
		let d = sub(at(p, &format!("{s}ToeBase")), at(p, &format!("{s}Foot")));
		put(&mut ch, &format!("fyaw_{k}"), Ch::Num(math::atan2(d[0], d[2]) * DEG - FOOT_FLAT_YAW[i]));
		put(&mut ch, &format!("fpitch_{k}"), Ch::Num(math::atan2(-d[1], m3::hypot(&[d[0], d[2]])) * DEG - FOOT_FLAT_PITCH[i]));
	}
	ch
}

/// `unwrapSeries(frames, from)`: the heading channels unwrapped along a series (a turn past 180 keeps counting),
/// starting near `from`.
pub fn unwrap_series(frames: &mut [Channels], from: Option<&Channels>) {
	for k in ["yaw", "fyaw_l", "fyaw_r"] {
		// JS values: None is undefined; a frame without the channel reads undefined, and `undefined += n` writes NaN
		let num = |c: &Channels| c.iter().find(|(n, _)| n == k).map(|(_, v)| if let Ch::Num(x) = v { *x } else { f64::NAN });
		let mut prev = from.and_then(num);
		for ch in frames.iter_mut() {
			if let Some(p) = prev {
				let cur = num(ch).unwrap_or(f64::NAN);
				let next = cur + 360.0 * math::round((p - cur) / 360.0);
				match ch.iter_mut().find(|(n, _)| n == k) {
					Some(e) => e.1 = Ch::Num(next),
					None => ch.push((k.to_string(), Ch::Num(next))),
				}
			}
			prev = num(ch);
		}
	}
}

/// `roundChannels(ch)`: points to 5 decimals, angles to 4 (as a spec stores them).
pub fn round_channels(ch: &Channels) -> Channels {
	ch.iter().map(|(k, v)| (k.clone(), match v {
		Ch::Vec(p) => Ch::Vec(p.map(r5)),
		Ch::Num(x) => Ch::Num(r4(*x)),
	})).collect()
}

/// Channels as the JS object.
pub fn channels_tval(ch: &Channels) -> TVal {
	TVal::Obj(ch.iter().map(|(k, v)| (k.clone(), match v {
		Ch::Vec(p) => m3::v_t(*p),
		Ch::Num(x) => TVal::Num(*x),
	})).collect())
}
/// A JS channel object as channels (an array is a point, anything else a number).
pub fn channels_of(v: &TVal) -> Channels {
	match v {
		TVal::Obj(f) => f.iter().map(|(k, x)| (k.clone(), if let TVal::Arr(_) = x { Ch::Vec(m3::v_of(x)) } else { Ch::Num(x.num()) })).collect(),
		_ => Vec::new(),
	}
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("frameChannels", |c: &mut Call| -> Res<TVal> {
		let p: Vec<V> = js::arr(c.arg(0)).iter().map(m3::v_of).collect();
		if p.len() < 30 {
			return Err(js::type_error("Cannot read properties of undefined"));
		}
		Ok(channels_tval(&frame_channels(&p)))
	}),
	("roundChannels", |c: &mut Call| -> Res<TVal> { Ok(channels_tval(&round_channels(&channels_of(c.arg(0))))) }),
];
