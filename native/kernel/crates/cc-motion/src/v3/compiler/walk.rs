//! src/motion3/compiler/walk.js: generators expand into ordinary keys before baking. "walk" plans footsteps along a
//! curving path from the pose the earlier keys leave at f0: weight shift, pelvis bob and twist, toe-off, arm swing, feet
//! together at the end, in a natural rhythm (gait_rhythm.rs). The feet roll heel first (the three rockers of gait); the
//! upper body leads the legs and its sizes follow the pace; all of it fades in over the first steps and out on the
//! closing one. Every key carries src (tag + step number) so QA can name the step it came from.
use std::collections::HashSet;

use super::channels::Key;
use super::gait_rhythm::{walk_rhythm, WalkFields};
use super::math::{add, apply, clamp, len, ry, scale, sub, V3};
use super::pose::{Ch, Chans, Res};
use super::skeleton::{rig_scale, sole_heel, Skeleton};
use super::vocab::stringify;
use super::walk_pelvis::{brisk, fit_pelvis, fit_swing, fit_trail, pivot, Ground};
use crate::js::JsVal;
use crate::math as jm;

const STRIKE_DF: [f64; 2] = [6.0, 4.0];
const TOE_OFF: f64 = 50.0;
const STRIDE_REF: f64 = 1.1;
const ELBOW: [f64; 2] = [18.0, 3.0];
const ELBOW_SWING: [f64; 2] = [6.0, 3.0];
const WRIST: f64 = 8.0;
const LIST: f64 = 4.5;
const SWAY: f64 = 0.26;
const PELVIS_TURN: f64 = 4.5;
const CHEST_TURN: f64 = 5.5;
const MID_SLOW: f64 = 0.015;
const STRIKE_AHEAD: [f64; 2] = [0.52, 0.64];
const HEEL_OFF: f64 = 0.3;
const HEEL_MIN: f64 = 4.0;
const ARM_SWING: f64 = 6.4;
const ARM_FALL: f64 = 0.8;
fn chest_at(p: f64) -> f64 {
	clamp(0.66 - 0.18 * p, 0.2, 0.48)
}
fn pelvis_at(p: f64) -> f64 {
	clamp(0.32 - 0.11 * p, 0.0, 0.45)
}
fn side_sway(p: f64) -> f64 {
	clamp(2.8 - 0.45 * p, 1.2, 3.0)
}
const SIDE_AT: f64 = 0.92;
fn lean_of(p: f64) -> f64 {
	clamp(4.7 - 1.1 * p, 1.8, 4.0)
}
const LEAN_AT: [f64; 2] = [0.2, 0.6];
const WALK_LEAN: f64 = 0.9;
const EARLY_AT: f64 = 0.18;
const EARLY_FWD: f64 = 0.35;
const EARLY_LIFT: f64 = 0.18;
const KICK_STROLL: f64 = 0.55;
const KICK_AIR: f64 = 10.0;
const LAND_AT: f64 = 0.22;
const LAND_BACK: f64 = 0.12;
const LAND_ABOVE: f64 = 0.03;
const PITCH_MAX: f64 = 50.0;
fn fwd(h: f64) -> V3 {
	apply(&ry(h), [0.0, 0.0, 1.0])
}
fn left_of(h: f64) -> V3 {
	apply(&ry(h), [1.0, 0.0, 0.0])
}
fn smoothstep(x: f64) -> f64 {
	let t = jm::min(1.0, jm::max(0.0, x));
	t * t * (3.0 - 2.0 * t)
}

/// Last keyed value of every channel at or before frame f.
pub fn state_at(keys: &[Key], f: f64) -> Chans {
	let mut sorted: Vec<&Key> = keys.iter().collect();
	sorted.sort_by(|a, b| (a.f - b.f).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
	let mut st = Chans::default();
	for k in sorted {
		if k.f <= f {
			for (ch, v) in &k.set.0 {
				st.set(ch, v.clone());
			}
		}
	}
	st
}

/// A field of the walk generator: the given number, else the default (W = { defaults, ...gen }).
fn field(gen: &JsVal, name: &str, d: f64) -> f64 {
	match gen.get(name) {
		JsVal::Undef => d,
		JsVal::Null => 0.0,
		v => v.num().unwrap_or(f64::NAN),
	}
}

/// gen -> keys; every key carries src (tag + step number).
pub fn walk(gen: &JsVal, keys: &[Key], sk: &Skeleton, tag: &str) -> Res<Vec<Key>> {
	let f0 = gen.get("f0").num().unwrap_or(f64::NAN);
	let mut src = format!("{tag} start");
	let mut out: Vec<Key> = Vec::new();
	let at = |out: &mut Vec<Key>, src: &str, f: f64, set: Vec<(String, Ch)>| out.push(Key::new(f, Chans(set), Some(src.to_string())));
	let st = state_at(keys, f0);
	if !st.truthy("foot_l") || !st.truthy("foot_r") || !st.truthy("root") {
		return Err("MOTION_SPEC_INVALID: walk needs foot_l, foot_r and root keyed before f0".into());
	}
	let vary = gen.get("vary");
	if !matches!(vary, JsVal::Undef) && !vary.num().is_some_and(|v| v.is_finite() && (0.0..=2.0).contains(&v)) {
		return Err(format!("MOTION_SPEC_INVALID: {tag} vary must be a number from 0 (every step the same) to 2, got {}", stringify(vary).unwrap_or_else(|| "undefined".into())));
	}
	let p = &sk.rest_world_pos;
	let ank = p[sk.i("LeftFoot")][1];
	let stand_y = p[sk.i("Hips")][1];
	let foot_rest = [sub(p[sk.i("LeftToeBase")], p[sk.i("LeftFoot")]), sub(p[sk.i("RightToeBase")], p[sk.i("RightFoot")])];
	// QA's heel point from the ankle of a flat foot at yaw 0
	let [heel_back, heel_up] = sole_heel(sk);
	let heel_off = [0.0, heel_up - ank, -heel_back];
	let mut flat_at = [f64::NEG_INFINITY, f64::NEG_INFINITY];
	// Pelvis heights from the leg length: straight-ish over the stance foot, low enough at double support
	let leg = len(sub(p[sk.i("LeftLeg")], p[sk.i("LeftUpLeg")])) + len(sub(p[sk.i("LeftFoot")], p[sk.i("LeftLeg")]));
	let hip_drop = p[sk.i("Hips")][1] - p[sk.i("LeftUpLeg")][1];
	let step0 = match gen.get("step") {
		JsVal::Undef | JsVal::Null => 0.5,
		v => v.num().unwrap_or(f64::NAN),
	};
	let hw = match gen.get("halfWidth") {
		JsVal::Undef | JsVal::Null => 0.08 * rig_scale(sk, "hips"),
		v => v.num().unwrap_or(f64::NAN),
	};
	let hips_at = |horiz: f64| jm::sqrt(jm::max(0.0, jm::pow(0.98 * leg, 2.0) - jm::pow(horiz, 2.0))) + ank + hip_drop - stand_y;
	let w_steps = field(gen, "steps", 8.0);
	let w_step = field(gen, "step", step0);
	let w_period = field(gen, "period", 20.0);
	let w_swing = field(gen, "swing", 14.0);
	let w_half = field(gen, "halfWidth", hw);
	let w_lift = field(gen, "lift", 0.08);
	let w_turn = field(gen, "turnDistance", 0.4);
	let w_first = field(gen, "firstStep", 0.4);
	let w_high = field(gen, "pelvisHigh", jm::min(-0.005, hips_at(jm::hypot2(0.03, hw - 0.035))));
	let w_low = field(gen, "pelvisLow", hips_at(jm::hypot2(step0 / 2.0, hw)));
	let w_vary = field(gen, "vary", 1.0);
	let pace = (w_step / w_period) / (0.5 / 20.0);
	let arm_swing = match gen.get("armSwing") {
		JsVal::Undef | JsVal::Null => clamp(ARM_SWING * pace, 4.0, 22.0),
		v => v.num().unwrap_or(f64::NAN),
	};
	let (c_at, p_at, sway_by, dip_by, walk_lean) = (chest_at(pace), pelvis_at(pace), side_sway(pace), lean_of(pace), clamp(WALK_LEAN * pace, 0.0, 3.0));
	let elbow = ELBOW[0] + ELBOW[1] * jm::min(pace, 2.5);
	let elbow_swing = ELBOW_SWING[0] + ELBOW_SWING[1] * jm::min(pace, 2.5);
	let st_yaw = st.or("yaw", 0.0);
	let (h0, h1) = match gen.get("heading").arr() {
		Some(h) if !gen.get("heading").is_nullish() => (h.first().and_then(JsVal::num).unwrap_or(f64::NAN), h.get(1).and_then(JsVal::num).unwrap_or(f64::NAN)),
		_ => (st_yaw, st_yaw),
	};
	let hs = |s: f64| h0 + (h1 - h0) * smoothstep(s / w_turn);
	let fl = st.v3("foot_l").unwrap_or([f64::NAN; 3]);
	let fr = st.v3("foot_r").unwrap_or([f64::NAN; 3]);
	let mut c0 = scale(add(fl, fr), 0.5);
	c0[1] = 0.0;
	let mut path = vec![c0];
	for i in 0..4000 {
		let next = add(path[i], scale(fwd(hs(i as f64 * 0.01)), 0.01));
		path.push(next);
	}
	let cpt = |s: f64| path[jm::max(0.0, jm::min(path.len() as f64 - 1.0, jm::round(s / 0.01))) as usize];
	let side_sign = |k: usize| if k == 0 { 1.0 } else { -1.0 };
	let foot_at = |s: f64, k: usize| {
		let mut q = add(cpt(s), scale(left_of(hs(s)), side_sign(k) * w_half));
		q[1] = ank;
		q
	};
	let mut stance = [-0.07, 0.07];
	let mut state_foot = [fl, fr];
	let mut state_fyaw = [st.or("fyaw_l", h0), st.or("fyaw_r", h0)];
	// a channel's value in the start key: the keys' own, else the walk's state, else 0 (yaw: h0)
	const HOLD_ALL: [&str; 17] = ["root", "yaw", "roll", "foot_l", "foot_r", "fyaw_l", "fyaw_r", "spine_yaw", "spine_roll", "spine_pitch", "aswing_l", "aswing_r", "abend_l", "abend_r", "wflex_l", "wflex_r", "head_yaw"];
	let r0 = st.or("roll", 0.0);
	let sr0 = st.or("spine_roll", 0.0);
	let sp0 = st.or("spine_pitch", 0.0);
	// each foot's spans on the ground (fitPelvis)
	let mut ground: [Vec<Ground>; 2] = [vec![Ground::new(f0, false)], vec![Ground::new(f0, false)]];
	let start_set: Vec<(String, Ch)> = HOLD_ALL
		.iter()
		.map(|ch| {
			let v = match st.get(ch) {
				Some(v) => v.clone(),
				None => match *ch {
					"foot_l" => Ch::Vec(fl.to_vec()),
					"foot_r" => Ch::Vec(fr.to_vec()),
					"fyaw_l" => Ch::Num(state_fyaw[0]),
					"fyaw_r" => Ch::Num(state_fyaw[1]),
					"yaw" => Ch::Num(h0),
					_ => Ch::Num(0.0),
				},
			};
			(ch.to_string(), v)
		})
		.collect();
	at(&mut out, &src, f0, start_set);
	let mut s_last = stance[1];
	let mut prev: Option<(f64, f64)> = None;
	let steps = w_steps as usize;
	let wf = WalkFields { steps, vary: w_vary, first_step: w_first, step: w_step, period: w_period, swing: w_swing, lift: w_lift };
	let seed = [
		jm::num_str(f0),
		jm::num_str(w_steps),
		jm::num_str(w_step),
		jm::num_str(w_period),
		jm::num_str(w_swing),
		jm::num_str(w_first),
		jm::num_str(h0),
		jm::num_str(h1),
		jm::to_fixed(c0[0], 3),
		jm::to_fixed(c0[2], 3),
	]
	.join("|");
	let rh = walk_rhythm(&wf, s_last, &|a, b| hs(b) - hs(a), &seed);
	let root0 = st.v3("root").unwrap_or([f64::NAN; 3]);
	for i in 0..steps {
		src = format!("{tag} step {}", i + 1);
		let k = i % 2;
		let other = 1 - k;
		let kn = ["l", "r"][k];
		let last = i == steps - 1;
		let s_new = if last { s_last } else { s_last + rh.inc[i] };
		let ts = f0 + 16.0 + rh.lift[i];
		let tl = ts + rh.air[i];
		let tm = ts + jm::floor(rh.air[i] / 2.0);
		// gait initiation: move the weight over the stance foot before the first heel comes up
		if i == 0 {
			let mut pre = add(cpt(stance[other]), scale(left_of(h0), side_sign(other) * w_half * 0.75));
			pre[1] = root0[1];
			at(&mut out, &src, ts - 4.0, vec![("root".into(), Ch::Vec(pre.to_vec())), ("yaw".into(), Ch::Num(h0))]);
			at(&mut out, &src, ts, vec![("arm_hang".into(), Ch::Num(1.0))]);
		}
		// a longer stride pushes off more; the closing step pushes and strikes less
		let size = clamp((s_new - stance[k]).abs() / STRIDE_REF, 0.3, 1.15);
		let toe_off = TOE_OFF * (0.55 + 0.45 * size) * if last { 0.8 } else { 1.0 };
		// forefoot rocker: the heel comes up HEEL_OFF of a step before lift-off and the foot rolls over the ball
		let ankle = state_foot[k];
		let yw = state_fyaw[k];
		let ball = add(ankle, apply(&ry(yw), foot_rest[k]));
		let t_heel = jm::max_of(&[ts - jm::max(HEEL_MIN, jm::round((if i == 0 { 0.35 } else { HEEL_OFF }) * w_period)), flat_at[k] + 1.0, f0 + 1.0]);
		{
			let g = ground[k].last_mut().unwrap();
			g.b = ts;
			g.heel = Some(t_heel);
			g.ball = Some(ball);
			g.yw = Some(yw);
			g.flat = Some(ankle);
		}
		let mut f = t_heel;
		while f <= ts {
			let d = toe_off * jm::pow((f - t_heel) / jm::max(1.0, ts - t_heel), 1.8);
			at(&mut out, &src, f, vec![(format!("foot_{kn}"), Ch::Vec(pivot(ball, yw, d, ankle).to_vec())), (format!("fpitch_{kn}"), Ch::Num(d)), (format!("fyaw_{kn}"), Ch::Num(yw))]);
			f += 1.0;
		}
		// swing: the foot rises behind first, level at mid-swing, and comes down onto the heel from above
		let lead = jm::max(1.0, jm::round(LAND_AT * rh.air[i]));
		let mut mid = foot_at((stance[k] + s_new) / 2.0, k);
		mid[1] += rh.height[i];
		let off = pivot(ball, yw, jm::min(toe_off, PITCH_MAX), ankle);
		let mut rise = add(off, scale(sub(mid, off), EARLY_FWD));
		rise[1] = off[1] + EARLY_LIFT * size * jm::min(1.0, jm::pow(rh.air[i] / KICK_AIR, 2.0)) * (KICK_STROLL + (1.0 - KICK_STROLL) * brisk(Some(pace))) * (rh.height[i] / w_lift);
		// in a turn the line from the toe-off to mid-swing cuts in toward the other foot: the kick stays out
		let outward = scale(left_of(hs(stance[other])), if k == 0 { 1.0 } else { -1.0 });
		let foot = state_foot[other];
		let side = |q: V3| (q[0] - foot[0]) * outward[0] + (q[2] - foot[2]) * outward[2];
		let inside = side(mid) - side(rise);
		if inside > 0.0 {
			rise[0] += outward[0] * inside;
			rise[2] += outward[2] * inside;
		}
		let early = ts + jm::max(2.0, jm::round(EARLY_AT * rh.air[i]));
		if !last && early < tm - 1.0 {
			at(&mut out, &src, early, vec![(format!("foot_{kn}"), Ch::Vec(rise.to_vec())), (format!("fpitch_{kn}"), Ch::Num(0.7 * jm::min(toe_off, PITCH_MAX)))]);
		}
		at(&mut out, &src, tm, vec![(format!("foot_{kn}"), Ch::Vec(mid.to_vec())), (format!("fyaw_{kn}"), Ch::Num(hs((stance[k] + s_new) / 2.0))), (format!("fpitch_{kn}"), Ch::Num(0.0))]);
		// at the strike the hips are past the middle of the stride; between strikes they cross the floor at an even pace
		let s_land = stance[other] + (STRIKE_AHEAD[0] + (STRIKE_AHEAD[1] - STRIKE_AHEAD[0]) * brisk(Some(pace))) * (s_new - stance[other]);
		let s_mid = match prev {
			None => stance[other] + 0.03,
			Some((pf, ps)) => ps + (s_land - ps) * ((tm - pf) / (tl - pf)) - MID_SLOW * (s_new - stance[k]).abs() / 2.0,
		};
		let shift = if i == 0 { 0.015 } else { 0.032 };
		let mut pm = add(cpt(s_mid), scale(left_of(hs(s_mid)), side_sign(other) * shift));
		pm[1] = stand_y + w_high;
		// a stride longer than the nominal one drops the hips a little more at double support
		let low = match gen.get("pelvisLow") {
			JsVal::Undef | JsVal::Null => {
				if rh.inc[i] > step0 {
					jm::min(w_low, hips_at(jm::hypot2(rh.inc[i] / 2.0, hw)))
				} else {
					w_low
				}
			}
			v => v.num().unwrap_or(f64::NAN),
		};
		let mut pl = cpt(s_land);
		pl[1] = stand_y + if last { w_high } else { low };
		prev = Some((tl, s_land));
		// heel rocker: the toes come up before the strike, then the foot rolls down about the heel to flat
		let land = foot_at(s_new, k);
		let lyaw = hs(s_new);
		let heel = add(land, apply(&ry(lyaw), heel_off));
		let strike = -(STRIKE_DF[0] + (STRIKE_DF[1] - STRIKE_DF[0]) * brisk(Some(pace))) * if last { 0.5 } else { 1.0 };
		let n_flat = jm::max(2.0, jm::round(0.2 * w_period));
		let touch = pivot(heel, lyaw, strike, land);
		let mut above = add(touch, scale(fwd(lyaw), -LAND_BACK * (s_new - stance[k]).abs()));
		above[1] += LAND_ABOVE;
		if !last && lead > 1.0 && tl - lead > tm + 1.0 {
			at(&mut out, &src, tl - lead, vec![(format!("foot_{kn}"), Ch::Vec(above.to_vec())), (format!("fpitch_{kn}"), Ch::Num(0.6 * strike))]);
		}
		let mut j = 0.0;
		while j <= n_flat {
			let d = strike * (1.0 - smoothstep(j / n_flat));
			at(&mut out, &src, tl + j, vec![(format!("foot_{kn}"), Ch::Vec(pivot(heel, lyaw, d, land).to_vec())), (format!("fpitch_{kn}"), Ch::Num(d)), (format!("fyaw_{kn}"), Ch::Num(lyaw))]);
			j += 1.0;
		}
		flat_at[k] = tl + n_flat;
		ground[k].push(Ground::new(tl, true));
		state_foot[k] = land;
		state_fyaw[k] = lyaw;
		stance[k] = s_new;
		let swing = (if last { 0.0 } else if i < 3 { [0.0, 0.3, 0.7][i] } else { 1.0 }) * rh.arm[i];
		let sg = if k == 0 { 1.0 } else { -1.0 };
		let sp = clamp(size, 0.4, 1.1);
		let ramp = if last { 0.0 } else if i == 0 { 0.5 } else { 1.0 };
		let list = LIST * sp * ramp * side_sign(other);
		// the upper body leads the legs: waves keyed at mid-swing and at the strike, scaled so the larger key is 1
		let dm = (tl - tm) / w_period;
		let wave = |peak: f64| {
			let v = [jm::cos(jm::PI * (peak - dm)), jm::cos(jm::PI * peak)];
			let m = jm::max(v[0].abs(), v[1].abs());
			[v[0] / m, v[1] / m]
		};
		let pw = wave(-p_at);
		let pelvis = [-PELVIS_TURN * sp * sg * swing * pw[0], -PELVIS_TURN * sp * sg * swing * pw[1]];
		let cw = wave(c_at);
		let chest = [CHEST_TURN * sp * sg * swing * cw[0], CHEST_TURN * sp * sg * swing * cw[1]];
		let sw = wave(SIDE_AT);
		let sway = [-jm::sign(list) * sway_by * sp * ramp * sw[0], -jm::sign(list) * sway_by * sp * ramp * sw[1]];
		let aw = wave(dm);
		let arm = [aw[0], ARM_FALL * aw[1]];
		let arm_at = |v: f64| -> Vec<(String, Ch)> {
			vec![
				("aswing_l".into(), Ch::Num(-0.85 * arm_swing * sg * swing * v)),
				("aswing_r".into(), Ch::Num(arm_swing * sg * swing * v)),
				("abend_l".into(), Ch::Num(swing * (elbow - sg * elbow_swing * v))),
				("abend_r".into(), Ch::Num(swing * (elbow + sg * elbow_swing * v))),
			]
		};
		let mut set_m: Vec<(String, Ch)> = vec![
			("root".into(), Ch::Vec(pm.to_vec())),
			("yaw".into(), Ch::Num(hs(s_mid) + pelvis[0])),
			("roll".into(), Ch::Num(r0 + list)),
			("spine_roll".into(), Ch::Num(sr0 - list * (1.0 + SWAY) + sway[0])),
			("spine_yaw".into(), Ch::Num(chest[0] - pelvis[0])),
		];
		set_m.extend(arm_at(arm[0]));
		set_m.push(("wflex_l".into(), Ch::Num(WRIST * swing)));
		set_m.push(("wflex_r".into(), Ch::Num(WRIST * swing)));
		at(&mut out, &src, tm, set_m);
		let mut set_l: Vec<(String, Ch)> = vec![
			("root".into(), Ch::Vec(pl.to_vec())),
			("yaw".into(), Ch::Num(hs(s_land) + pelvis[1])),
			("roll".into(), Ch::Num(r0)),
			("spine_roll".into(), Ch::Num(sr0 + sway[1])),
			("spine_yaw".into(), Ch::Num(chest[1] - pelvis[1])),
		];
		set_l.extend(arm_at(arm[1]));
		set_l.push(("head_yaw".into(), Ch::Num(0.0)));
		at(&mut out, &src, tl, set_l);
		let lean = sp0 + walk_lean * ramp;
		let dip = dip_by * sp * ramp;
		at(&mut out, &src, jm::max(f0 + 1.0, tl - jm::round(LEAN_AT[1] * w_period)), vec![("spine_pitch".into(), Ch::Num(lean - 0.6 * dip))]);
		at(&mut out, &src, jm::max(f0 + 1.0, tl - jm::round(LEAN_AT[0] * w_period)), vec![("spine_pitch".into(), Ch::Num(lean + dip))]);
		s_last = s_new;
	}
	let tend = f0 + 16.0 + w_steps * w_period + 18.0;
	// the hips' height from the legs on the ground, unless the walk gives its own pelvis heights
	let settle = jm::max_of(&out.iter().map(|k| k.f).collect::<Vec<_>>());
	if matches!(gen.get("pelvisHigh"), JsVal::Undef) && matches!(gen.get("pelvisLow"), JsVal::Undef) {
		let mut swung: HashSet<usize> = HashSet::new();
		fit_swing(&mut out, settle, &ground, None, &mut swung);
		fit_pelvis(sk, &mut out, f0, settle, w_period, pace, &mut ground, &format!("{tag} start"));
		fit_trail(sk, &mut out, settle, w_period, pace, &ground);
		fit_swing(&mut out, settle, &ground, Some(sk), &mut swung);
	}
	src = format!("{tag} end");
	let end_set = state_at(&out, tend);
	at(&mut out, &src, tend, end_set.0);
	Ok(out)
}

/// The keys of the spec with every generator expanded (a key MotionBricks filled is the spec's own: keys[i]).
pub fn expand_generators(spec: &JsVal, sk: &Skeleton) -> Res<Vec<Key>> {
	let fill_src = |s: &str| s == "fill" || s.starts_with("fill#");
	let mut keys: Vec<Key> = spec
		.get("keys")
		.arr()
		.unwrap_or(&[])
		.iter()
		.enumerate()
		.map(|(i, k)| {
			let mut key = Key::from_js(k);
			let src = k.get("src");
			let text = super::overlap::prop_key(src);
			let truthy_src = super::compile::truthy(src);
			if truthy_src && !(fill_src(&text) || text == "pass") {
				return key;
			}
			key.src = Some(format!("keys[{i}]"));
			if !matches!(src, JsVal::Undef | JsVal::Null) && fill_src(&text) {
				key.fill = true;
			}
			key
		})
		.collect();
	for (i, gen) in spec.get("generators").arr().unwrap_or(&[]).iter().enumerate() {
		if gen.get("type").str() != Some("walk") {
			return Err(format!("MOTION_SPEC_INVALID: generators[{i}] has unknown type \"{}\" (only \"walk\")", super::overlap::prop_key(gen.get("type"))));
		}
		let more = walk(gen, &keys, sk, &format!("generators[{i}] walk"))?;
		keys.extend(more);
	}
	Ok(keys)
}

#[cfg(test)]
mod tests {
	use super::super::skeleton::x_bot;
	use super::*;
	#[test]
	fn state_and_tags() {
		let k = |f: f64, ch: &str, v: f64| Key::new(f, Chans(vec![(ch.into(), Ch::Num(v))]), None);
		let st = state_at(&[k(10.0, "yaw", 2.0), k(0.0, "yaw", 1.0), k(20.0, "yaw", 3.0)], 15.0);
		assert_eq!(st.get("yaw"), Some(&Ch::Num(2.0)));
		let spec = crate::js::parse(r#"{"keys":[{"f":0,"set":{"yaw":0},"src":"fill#2"},{"f":1,"set":{"yaw":1},"src":"use[0] x"}]}"#).unwrap();
		let keys = expand_generators(&spec, x_bot()).unwrap();
		assert_eq!(keys[0].src.as_deref(), Some("keys[0]"));
		assert!(keys[0].fill);
		assert_eq!(keys[1].src.as_deref(), Some("use[0] x"));
	}
}
