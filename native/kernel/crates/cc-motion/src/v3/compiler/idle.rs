//! src/motion3/compiler/idle.js: the idle layer. Wherever the take holds a pose with its hands free, the body breathes,
//! lets its head drift and, standing, shifts its weight; only channels that carry no contact move, it fades in RAMP s
//! into a hold and out before the next move, and stays off across a `still` goal. Deterministic; spec.idle: false off.
//! The offsets ride on the solved pose only (compile.rs solveFrame).
use super::channels::Baked;
use super::overlap::{fnv, mulberry};
use super::pose::{Ch, Chans};
use super::skeleton::Skeleton;
use crate::js::JsVal;
use crate::math as jm;

const BREATH_PERIOD: f64 = 3.8;
const BREATH_DEG: f64 = 0.8;
const HEAD_YAW: f64 = 0.9;
const HEAD_PITCH: f64 = 0.6;
const SWAY_PERIOD: f64 = 5.6;
const SWAY_M: f64 = 0.012;
const SWAY_LIST: f64 = 1.4;
const RAMP: f64 = 0.5;
const MOVE: f64 = 1e-4;
fn tau() -> f64 {
	2.0 * jm::PI
}
fn smoothstep(x: f64) -> f64 {
	x * x * (3.0 - 2.0 * x)
}
fn differs(a: Option<&Ch>, b: Option<&Ch>) -> bool {
	match a {
		Some(Ch::Vec(av)) => av.iter().enumerate().any(|(i, v)| {
			let bv = match b {
				Some(Ch::Vec(bv)) => bv.get(i).copied().unwrap_or(f64::NAN),
				_ => f64::NAN,
			};
			(v - bv).abs() > MOVE
		}),
		Some(Ch::Map(am)) => {
			let empty = Vec::new();
			let bm = match b {
				Some(Ch::Map(bm)) => bm,
				_ => &empty,
			};
			let mut keys: Vec<&String> = am.iter().map(|(k, _)| k).collect();
			for (k, _) in bm {
				if !keys.contains(&k) {
					keys.push(k);
				}
			}
			let get = |m: &Vec<(String, f64)>, k: &str| m.iter().find(|(n, _)| n == k).map(|(_, v)| *v).unwrap_or(0.0);
			keys.iter().any(|k| (get(am, k) - get(bm, k)).abs() > 1e-3)
		}
		_ => {
			let x = a.and_then(Ch::as_num).unwrap_or(0.0);
			let y = match b {
				None => 0.0,
				Some(Ch::Num(y)) => *y,
				Some(_) => f64::NAN,
			};
			(x - y).abs() > 0.01
		}
	}
}

/// Phases in [0, TAU) from a text (FNV-1a hash, then mulberry32).
fn phases(text: &str, n: usize) -> Vec<f64> {
	let mut a = fnv(text);
	(0..n)
		.map(|_| {
			a = a.wrapping_add(0x6d2b79f5);
			mulberry(a) * tau()
		})
		.collect()
}

fn finite(v: &JsVal) -> Option<f64> {
	v.num().filter(|x| x.is_finite())
}

/// Frames a hold ramps over: max(1, round(RAMP * fps)).
fn ramp_of(fps: f64) -> f64 {
	jm::max(1.0, jm::round(RAMP * fps))
}
/// d[f]: frames to the nearest busy frame, both ways.
fn distances(busy: &[bool]) -> Vec<f64> {
	let n = busy.len();
	let mut d = vec![f64::INFINITY; n];
	let mut last = f64::NEG_INFINITY;
	for f in 0..n {
		if busy[f] {
			last = f as f64;
		}
		d[f] = f as f64 - last;
	}
	let mut next = f64::INFINITY;
	for f in (0..n).rev() {
		if busy[f] {
			next = f as f64;
		}
		d[f] = jm::min(d[f], next - f as f64);
	}
	d
}
fn mark_carry(busy: &mut [bool], o: &JsVal) {
	let n = busy.len() as f64;
	let Some(grab) = finite(o.get("grab")) else { return };
	let end = jm::min(n, finite(o.get("release")).unwrap_or(n));
	let mut f = jm::max(0.0, grab);
	while f < end {
		busy[f as usize] = true;
		f += 1.0;
	}
}
fn is_hand_channel(ch: &str) -> bool {
	ch == "armw_l" || ch == "armw_r" || super::channels::is_weight_channel(ch)
}

/// The weight of the layer per frame: 0 while anything keyed moves, a hand works or a still goal holds the body.
fn hold_weights(baked: &Baked, spec: &JsVal, frame_count: usize, fps: f64) -> Vec<f64> {
	let mut moving = vec![false; frame_count];
	moving[0] = true;
	for f in 1..frame_count {
		if baked.iter().any(|(_, v)| differs(v.get(f), v.get(f - 1))) {
			moving[f] = true;
			moving[f - 1] = true;
		}
	}
	let hands: Vec<&Vec<Ch>> = baked.iter().filter(|(ch, _)| is_hand_channel(ch)).map(|(_, v)| v).collect();
	for (f, m) in moving.iter_mut().enumerate() {
		if hands.iter().any(|v| v.get(f).and_then(Ch::as_num).is_some_and(|x| x > 1e-3)) {
			*m = true;
		}
	}
	if let JsVal::Obj(objs) = spec.get("objects") {
		for (_, o) in objs.iter() {
			mark_carry(&mut moving, o);
		}
	}
	if let Some(goals) = spec.get("goals").arr() {
		for g in goals {
			let Some(at) = g.get("at").arr() else { continue };
			if matches!(g.get("still"), JsVal::Undef) || at.is_empty() {
				continue;
			}
			let a = jm::max(0.0, jm::round(at[0].num().unwrap_or(f64::NAN)));
			let b = jm::min(frame_count as f64 - 1.0, jm::round(at[at.len() - 1].num().unwrap_or(f64::NAN)));
			let mut f = a;
			while f <= b {
				moving[f as usize] = true;
				f += 1.0;
			}
		}
	}
	let ramp = ramp_of(fps);
	distances(&moving).into_iter().map(|x| smoothstep(jm::min(1.0, x / ramp))).collect()
}

/// Per hand, how much it works at each frame (1 on IK, a hand target or fit weight on, a carry from its grab on; easing
/// to 0 over RAMP s away from that); None for an idle hand. [l, r].
pub fn busy_hands(baked: &Baked, spec: &JsVal, frame_count: usize, fps: f64) -> [Option<Vec<f64>>; 2] {
	let ramp = ramp_of(fps);
	let mut out: [Option<Vec<f64>>; 2] = [None, None];
	for (si, k) in ["l", "r"].iter().enumerate() {
		let own: Vec<&Vec<Ch>> = baked.iter().filter(|(ch, _)| **ch == format!("armw_{k}") || (super::channels::is_weight_channel(ch) && ch.ends_with(&format!("_{k}")))).map(|(_, v)| v).collect();
		let mut busy: Vec<bool> = (0..frame_count).map(|f| own.iter().any(|v| v.get(f).and_then(Ch::as_num).is_some_and(|x| x > 1e-3))).collect();
		if let JsVal::Obj(objs) = spec.get("objects") {
			for (_, o) in objs.iter() {
				if finite(o.get("grab")).is_none() || spec.get("props").get(&super::overlap::prop_key(o.get("prop"))).get("hand").str() != Some(k) {
					continue;
				}
				mark_carry(&mut busy, o);
			}
		}
		if !busy.iter().any(|b| *b) {
			continue;
		}
		out[si] = Some(distances(&busy).into_iter().map(|x| 1.0 - smoothstep(jm::min(1.0, x / ramp))).collect());
	}
	out
}

/// The idle offsets of one frame ({ channel: delta }, root a world [dx, 0, dz]).
pub type IdleFrame = Chans;

/// The idle offsets per frame for the baked channels, or None (compile.rs rebake).
pub fn idle_layer(baked: &Baked, spec: &JsVal, sk: &Skeleton, frame_count: usize) -> Option<Vec<Option<IdleFrame>>> {
	if matches!(spec.get("idle"), JsVal::Bool(false)) || !baked.has("root") || !baked.has("foot_l") || !baked.has("foot_r") {
		return None;
	}
	let fps = spec.get("fps").num().unwrap_or(30.0);
	let w = hold_weights(baked, spec, frame_count, fps);
	if !w.iter().any(|x| *x > 0.0) {
		return None;
	}
	let p = &sk.rest_world_pos;
	let stand_y = p[sk.i("Hips")][1];
	let ank_y = p[sk.i("LeftFoot")][1];
	let root0 = baked.v3_at("root", 0).unwrap_or([f64::NAN; 3]);
	let yaw0 = baked.num_at("yaw", 0).unwrap_or(0.0);
	let seed = format!("[[{}],\"{}\"]", root0.iter().map(|v| format!("\"{}\"", jm::to_fixed(*v, 3))).collect::<Vec<_>>().join(","), jm::to_fixed(yaw0, 1));
	let ph = phases(&seed, 5);
	let (pb, py, pp, ps, py2) = (ph[0], ph[1], ph[2], ph[3], ph[4]);
	let mut out: Vec<Option<IdleFrame>> = vec![None; frame_count];
	for f in 0..frame_count {
		if !(w[f] > 0.0) {
			continue;
		}
		let t = f as f64 / fps;
		let k = w[f];
		let tau = tau();
		// breathing in lifts the chest (spine_pitch + bends forward)
		let mut d = Chans(vec![
			("spine_pitch".into(), Ch::Num(-k * BREATH_DEG * jm::sin((tau * t) / BREATH_PERIOD + pb))),
			("head_yaw".into(), Ch::Num(k * HEAD_YAW * (0.6 * jm::sin((tau * t) / 7.3 + py) + 0.4 * jm::sin((tau * t) / 11.9 + py2)))),
			("head_pitch".into(), Ch::Num(k * HEAD_PITCH * jm::sin((tau * t) / 9.1 + pp))),
		]);
		// the weight shift: standing only (both feet flat on the floor, the hips at standing height)
		let feet = ["l", "r"].iter().all(|s| {
			let fy = baked.v3_at(&format!("foot_{s}"), f).map(|v| v[1]).unwrap_or(f64::NAN);
			let fp = baked.num_at(&format!("fpitch_{s}"), f).unwrap_or(0.0);
			fy < ank_y + 0.03 && fp.abs() < 2.0
		});
		let root_y = baked.v3_at("root", f).map(|v| v[1]).unwrap_or(f64::NAN);
		if !feet || root_y < stand_y - 0.15 {
			out[f] = Some(d);
			continue;
		}
		let s = k * jm::sin((tau * t) / SWAY_PERIOD + ps);
		let yaw = (baked.num_at("yaw", f).unwrap_or(0.0) * jm::PI) / 180.0;
		d.set("root", Ch::Vec(vec![jm::cos(yaw) * SWAY_M * s, 0.0, -jm::sin(yaw) * SWAY_M * s]));
		// the hips over the left foot drop the right side (roll +), the spine stays upright
		d.set("roll", Ch::Num(SWAY_LIST * s));
		d.set("spine_roll", Ch::Num(-SWAY_LIST * s));
		out[f] = Some(d);
	}
	Some(out)
}

/// Frame f's channels with the idle offsets added (a new dict; c itself is left alone).
pub fn with_idle(c: &Chans, layer: Option<&Vec<Option<IdleFrame>>>, f: usize) -> Chans {
	let Some(d) = layer.and_then(|l| l.get(f)).and_then(|x| x.as_ref()) else { return c.clone() };
	let mut out = c.clone();
	for (ch, v) in &d.0 {
		let next = match v {
			Ch::Vec(dv) => match c.get(ch) {
				Some(Ch::Vec(cv)) => Some(Ch::Vec(cv.iter().enumerate().map(|(i, x)| x + dv.get(i).copied().unwrap_or(f64::NAN)).collect())),
				Some(other) => Some(other.clone()),
				// c[ch] undefined: the key is set to undefined
				None => None,
			},
			Ch::Num(dn) => {
				// (Number(c[ch]) || 0) + v
				let base = match c.get(ch) {
					Some(Ch::Num(x)) if *x != 0.0 && !x.is_nan() => *x,
					_ => 0.0,
				};
				Some(Ch::Num(base + dn))
			}
			Ch::Map(_) => None,
		};
		match next {
			Some(x) => out.set(ch, x),
			None => {
				// `out[ch] = c[ch]` with c[ch] undefined: present but undefined; a reader sees it as absent
			}
		}
	}
	// the top spine bone's own share (chest_*) breathes and sways with the rest of the spine
	for ch in ["chest_pitch", "chest_roll"] {
		let spine = ch.replacen("chest", "spine", 1);
		if let (Some(cv), Some(Ch::Num(dv))) = (c.get(ch), d.get(&spine)) {
			let base = cv.as_num().unwrap_or(f64::NAN);
			out.set(ch, Ch::Num(base + dv));
		}
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn idle_adds_to_numbers() {
		let c = Chans(vec![("spine_pitch".into(), Ch::Num(2.0)), ("chest_pitch".into(), Ch::Num(1.0))]);
		let layer = vec![Some(Chans(vec![("spine_pitch".into(), Ch::Num(0.5)), ("head_yaw".into(), Ch::Num(0.25))]))];
		let out = with_idle(&c, Some(&layer), 0);
		assert_eq!(out.get("spine_pitch"), Some(&Ch::Num(2.5)));
		assert_eq!(out.get("head_yaw"), Some(&Ch::Num(0.25)));
		assert_eq!(out.get("chest_pitch"), Some(&Ch::Num(1.5)));
		assert_eq!(distances(&[false, true, false, false]), vec![1.0, 0.0, 1.0, 2.0]);
	}
}
