//! Port of `src/motion3/skills/flip.js`. flip: a standing back or front tuck, or a cartwheel, from the standing pose
//! keyed before f0. The root and the feet (and the cartwheel's hands) are keyed every frame from closed-form curves
//! whose speeds join without a kink (no POP); the arms, spine and head are keyed at the phase edges and the channels'
//! own interpolation carries them between.
//! - back/front: crouch, push-off (the heels roll up over the balls), a ballistic flight (the hips on a parabola under
//!   gravity) with the knees tucked to the chest while the whole body turns 360 deg a turn (pitch, - backward), a
//!   landing that absorbs the fall, and the stand.
//! - cartwheel: the lead foot steps out, then the body rolls 360 deg toward args.side like a wheel whose spokes are the
//!   straddled legs and the arms overhead: each frame the hips sit as high as the lowest spoke touching the floor
//!   allows, and a hand or foot whose spoke is down stays planted where it touched.
//! Both end with the turn's full angle and then 0 on the last two frames (the same pose), so a later key at 0 does not
//! unwind it. Poles are given so the knees and elbows bend toward the turning body's front (pose.js tiltFrame).
use super::book::{key, skill_error};
use super::host::Ctx;
use crate::v3::val::{arr, num, stringify, vec3};
use cc_doc::json::Value;
use cc_doc::math as m;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, dist, mul, rx, ry, rz, scale, sub, t as tr, M3, V};

/// m per frame^2 at the timeline's 24 fps
const G: f64 = 9.81 / (24.0 * 24.0);
const CROUCH: f64 = 10.0;
const PUSH: f64 = 5.0;
const LAND: f64 = 6.0;
const RISE: f64 = 14.0;
const TOE_OFF: f64 = 50.0;

fn clamp01(u: f64) -> f64 {
	1f64.min(0f64.max(u))
}
fn ease(u: f64) -> f64 {
	let t = clamp01(u);
	t * t * (3.0 - 2.0 * t)
}
fn mix(a: f64, b: f64, t: f64) -> f64 {
	a + (b - a) * t
}
fn mix3(a: V, b: V, t: f64) -> V {
	[0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}
fn window(u: f64, a: f64, b: f64, c: f64, d: f64) -> f64 {
	ease((u - a) / (b - a)) - ease((u - c) / (d - c))
}
fn side(k: &str) -> f64 {
	if k == "l" {
		1.0
	} else {
		-1.0
	}
}
fn body_frame(h: f64, pitch: f64, roll: f64) -> M3 {
	mul(&ry(h), &mul(&rx(pitch), &rz(roll)))
}
fn n(x: f64) -> Value {
	Value::Num(x)
}
fn ki(k: &str) -> usize {
	if k == "l" {
		0
	} else {
		1
	}
}

/// The standing body flip reads: heading, frames, the legs and arms, the feet and the root at f0.
struct Base {
	h: f64,
	r: M3,
	f: V,
	ank: f64,
	y0: f64,
	leg: f64,
	arm: f64,
	feet: [V; 2],
	root: V,
	hip_off: [V; 2],
	shoulder: [V; 2],
	toe: [V; 2],
}

/// A pole the turning body (B) holds as `local`, written as the channel pose.js turns by its own frame.
fn pole_for(ctx: &Ctx, h: f64, pitch: f64, roll: f64, b: &M3, local: V) -> V {
	apply(&tr(&ctx.host.tilt_frame(h, pitch, roll).unwrap_or_else(|| ry(h))), apply(b, local))
}

/// fyaw/fpitch that make pose.js aim the foot (orientFoot, in its tilt frame) where the turning body B holds it at
/// fpitch `fp` in its own frame (clamped to fpitch's range). Nearer upright pose.js reads them on the level.
fn foot_aim(ctx: &Ctx, b: &Base, k: &str, pitch: f64, roll: f64, bm: &M3, fp: f64) -> (f64, f64) {
	let Some(tilt) = ctx.host.tilt_frame(b.h, pitch, roll) else { return (b.h, fp) };
	let rest = b.toe[ki(k)];
	let want = apply(bm, apply(&rx(fp), rest));
	let d = apply(&tr(&tilt), want);
	let phi = m::atan2(-rest[1], rest[2]);
	let deg = 180.0 / m::PI;
	let p = m::asin((-1f64).max(1f64.min(-d[1] / m::hypot3(d[0], d[1], d[2])))) - phi;
	(b.h + m::atan2(d[0], d[2]) * deg, (-60f64).max(90f64.min(p * deg)))
}

fn base(ctx: &Ctx) -> Result<Base, String> {
	let (fl, fr, root) = (ctx.st("foot_l"), ctx.st("foot_r"), ctx.st("root"));
	if ![fl, fr, root].iter().all(|v| crate::v3::val::truthy(*v)) {
		return Err(skill_error(&ctx.tag, "needs a standing pose keyed before f0 (use standIdle or another skill first)"));
	}
	let p = |nm: &str| ctx.rest(nm);
	let h = num(ctx.arg("heading").filter(|v| !v.is_null()).or_else(|| ctx.st("yaw").filter(|v| !v.is_null()))).unwrap_or(0.0);
	let r = ry(h);
	let hips = p("Hips");
	Ok(Base {
		h,
		r,
		f: apply(&r, [0.0, 0.0, 1.0]),
		ank: p("LeftFoot")[1],
		y0: hips[1] - 0.01,
		leg: dist(p("LeftUpLeg"), p("LeftLeg")) + dist(p("LeftLeg"), p("LeftFoot")),
		arm: dist(p("LeftArm"), p("LeftForeArm")) + dist(p("LeftForeArm"), p("LeftHand")),
		feet: [vec3(fl).unwrap_or([f64::NAN; 3]), vec3(fr).unwrap_or([f64::NAN; 3])],
		root: vec3(root).unwrap_or([f64::NAN; 3]),
		hip_off: [sub(p("LeftUpLeg"), hips), sub(p("RightUpLeg"), hips)],
		shoulder: [sub(p("LeftArm"), hips), sub(p("RightArm"), hips)],
		toe: [sub(p("LeftToeBase"), p("LeftFoot")), sub(p("RightToeBase"), p("RightFoot"))],
	})
}

fn tuck(ctx: &Ctx, b: &Base, kind: &str) -> Value {
	// one turn from a standing jump whose hips rise H at the top: the curves below are measured clean for that flip
	let s = if kind == "back" { -1.0 } else { 1.0 };
	let turn = s * 360.0;
	let hh = 0.5;
	let travel = num(ctx.arg("travel").filter(|v| !v.is_null())).unwrap_or(if kind == "back" { -0.25 } else { 0.4 });
	let yt = b.y0 + 0.05;
	let yl = b.y0 - 0.02;
	let tf = 10f64.max(m::round(m::sqrt(2.0 * (hh - 0.05) / G) + m::sqrt(2.0 * (yt + hh - 0.05 - yl) / G)));
	let v0 = (yl - yt + (G * tf * tf) / 2.0) / tf;
	let vl = v0 - G * tf;
	let yc = yt - (v0 * PUSH) / 2.0;
	let bottom = yl + (vl * LAND) / 2.0;
	let vx = travel / (PUSH / 2.0 + tf + LAND / 2.0);
	let t0 = ctx.f0;
	let tp = t0 + CROUCH;
	let ta = tp + PUSH;
	let td = ta + tf;
	let tl = td + LAND;
	let te = tl + RISE;
	let land = |k: usize| add(b.feet[k], scale(b.f, travel));
	let ball = |k: usize| add(b.feet[k], apply(&b.r, b.toe[k]));
	let hips_at = |f: f64| {
		let (y, x);
		if f <= tp {
			y = mix(b.root[1], yc, ease((f - t0) / CROUCH));
			x = 0.0;
		} else if f <= ta {
			let t = f - tp;
			y = yc + (v0 / PUSH) * t * t / 2.0;
			x = (vx / PUSH) * t * t / 2.0;
		} else if f <= td {
			let t = f - ta;
			y = yt + v0 * t - (G * t * t) / 2.0;
			x = (vx * PUSH) / 2.0 + vx * t;
		} else if f <= tl {
			let t = f - td;
			y = yl + vl * t - (vl / LAND) * t * t / 2.0;
			x = (vx * PUSH) / 2.0 + vx * tf + vx * t - (vx / LAND) * t * t / 2.0;
		} else {
			y = mix(bottom, b.y0, ease((f - tl) / RISE));
			x = travel;
		}
		add([b.root[0], y, b.root[2]], scale(b.f, x))
	};
	// the turn starts 2 frames before take-off and ends 3 after touch-down
	let pitch_at = |f: f64| turn * ease((f - ta + 2.0) / (tf + 5.0));
	let frame_at = |f: f64| body_frame(b.h, pitch_at(f), 0.0);
	// in the air the feet ride the body: from where they left the floor, through the tuck, to where they land
	let local = |f: f64, p: V| apply(&tr(&frame_at(f)), sub(p, hips_at(f)));
	let off_l = [0, 1].map(|k| local(ta, ctx.host.pivot(ball(k), b.h, TOE_OFF, b.feet[k])));
	let on_l = [0, 1].map(|k| local(td, land(k)));
	let mut keys = Vec::new();
	let mut f = t0;
	while f <= te + 1.0 {
		let pitch = if f > te { 0.0 } else { pitch_at(f) };
		let bm = body_frame(b.h, pitch, 0.0);
		let hips = hips_at(f);
		let u = (f - ta) / tf;
		let tk = if f > ta && f < td { window(u, 0.12, 0.34, 0.6, 0.82) } else { 0.0 };
		let mut set = Value::obj(vec![("root", arr(&hips)), ("yaw", n(b.h)), ("pitch", n(pitch)), ("roll", n(0.0)), ("armw_l", n(0.0)), ("armw_r", n(0.0)), ("fyaw_l", n(b.h)), ("fyaw_r", n(b.h))]);
		for k in ["l", "r"] {
			let i = ki(k);
			let (foot, fp);
			if f <= tp {
				foot = b.feet[i];
				fp = 0.0;
			} else if f <= ta {
				fp = TOE_OFF * ease((f - tp) / PUSH);
				foot = ctx.host.pivot(ball(i), b.h, fp, b.feet[i]);
			} else if f < td {
				let a = 1.0 - ease(u / 0.2);
				let c = ease((u - 0.72) / 0.28);
				let mid = add(b.hip_off[i], mix3([0.0, -b.leg * 0.97, 0.0], [side(k) * 0.02, -0.24, 0.16], tk));
				foot = add(hips, apply(&bm, add(add(scale(off_l[i], a), scale(on_l[i], c)), scale(mid, 1.0 - a - c))));
				fp = mix(mix(TOE_OFF, 30.0, ease(u / 0.2)), 0.0, ease((u - 0.7) / 0.3));
			} else {
				foot = land(i);
				fp = 0.0;
			}
			let (fyaw, fpitch) = if f > ta && f < td { foot_aim(ctx, b, k, pitch, 0.0, &bm, fp) } else { (b.h, fp) };
			set.set(&format!("foot_{k}"), arr(&foot));
			set.set(&format!("fpitch_{k}"), n(fpitch));
			set.set(&format!("fyaw_{k}"), n(fyaw));
			set.set(&format!("knee_{k}"), arr(&pole_for(ctx, b.h, pitch, 0.0, &bm, [side(k) * 0.05, 0.5 * tk, 1.0])));
		}
		keys.push(key(f, set));
		f += 1.0;
	}
	// the arms, spine and head at the phase edges: back in the crouch, overhead at take-off, to the shins in the tuck,
	// forward for the landing, then down
	let head = if kind == "back" { [-12.0, 18.0] } else { [10.0, 25.0] };
	for (f, sw, bd, sp, hd) in [
		(t0, 0.0, 0.0, 0.0, 0.0),
		(tp, -45.0, 15.0, 20.0, 0.0),
		(ta, 160.0, 5.0, -8.0, head[0]),
		(m::round(ta + 0.3 * tf), 55.0, 85.0, 32.0, head[1]),
		(m::round(ta + 0.62 * tf), 55.0, 85.0, 32.0, head[1]),
		(td, 75.0, 25.0, 22.0, 0.0),
		(tl, 70.0, 25.0, 28.0, 0.0),
		(te, 0.0, 0.0, 0.0, 0.0),
	] {
		keys.push(key(f, Value::obj(vec![("aswing_l", n(sw)), ("aswing_r", n(sw)), ("abend_l", n(bd)), ("abend_r", n(bd)), ("spine_pitch", n(sp)), ("head_pitch", n(hd))])));
	}
	Value::obj(vec![("keys", Value::Arr(keys)), ("end", n(te + 1.0))])
}

/// A planted end: from frame a to frame b at point p.
#[derive(Clone, Copy)]
struct Plant {
	a: f64,
	b: f64,
	p: V,
}

fn cartwheel(ctx: &Ctx, b: &Base) -> Value {
	let dir = if ctx.arg("side").and_then(Value::as_str) == Some("r") { -1.0 } else { 1.0 };
	let rs = -dir; // toward the character's left the head goes to +x: roll -
	let (w, rot, rec) = (12.0, 34.0, 14.0);
	let t0 = ctx.f0;
	let tr_ = t0 + w;
	let tc = tr_ + rot;
	let te = tc + rec;
	let lead = if dir > 0.0 { "l" } else { "r" };
	let trail = if lead == "l" { "r" } else { "l" };
	// spokes from the hips in the body's frame (x the body's left): the legs straddled, the arms overhead and apart
	let spoke = |part: &str, k: &str| {
		let i = ki(k);
		if part == "foot" {
			add(b.hip_off[i], [side(k) * 0.3, -b.leg * 0.93, 0.0])
		} else {
			add(b.shoulder[i], [side(k) * 0.32, b.arm * 0.88, 0.0])
		}
	};
	let floor = |part: &str| if part == "foot" { b.ank } else { 0.1 };
	// the order the ends touch down rolling toward the lead side; the body pivots on each in turn like a wheel
	let order = [("foot", lead), ("hand", lead), ("hand", trail), ("foot", trail), ("foot", lead)];
	let roll_at = |f: f64| if f <= tr_ { 0.0 } else if f <= tc { rs * 360.0 * ease((f - tr_) / rot) } else { rs * 360.0 };
	let end = |f: f64, hips: V, part: &str, k: &str| add(hips, apply(&body_frame(b.h, 0.0, roll_at(f)), spoke(part, k)));
	// start: the trail foot stays, the lead foot steps out so both stand on their spokes; the hips over them
	let b0 = body_frame(b.h, 0.0, 0.0);
	let hips0 = sub(b.feet[ki(trail)], apply(&b0, spoke("foot", trail)));
	let mut step_to = end(tr_, hips0, "foot", lead);
	step_to[1] = b.ank;
	let mut raw: Vec<V> = Vec::new();
	// plants[part][k]
	let mut plants: [[Vec<Plant>; 2]; 2] = Default::default();
	let pi = |part: &str| if part == "foot" { 0 } else { 1 };
	let mut at = 0usize;
	let mut pivot = b.feet[ki(lead)];
	let mut from = tr_;
	plants[0][ki(trail)].push(Plant { a: t0, b: tr_, p: b.feet[ki(trail)] });
	let mut f = t0;
	while f <= te + 1.0 {
		if f <= tr_ {
			raw.push(mix3(b.root, hips0, ease((f - t0) / w)));
			f += 1.0;
			continue;
		}
		if f == tr_ + 1.0 {
			pivot = step_to;
		}
		let mut hips = sub(pivot, apply(&body_frame(b.h, 0.0, roll_at(f)), spoke(order[at].0, order[at].1)));
		if at + 1 < order.len() && f <= tc {
			let next = order[at + 1];
			let e = end(f, hips, next.0, next.1);
			if e[1] <= floor(next.0) {
				// the end touched between the frames: pivot where it crossed the floor, so the hips do not jump
				let ep = end(f - 1.0, *raw.last().unwrap(), next.0, next.1);
				let (h1, h2) = (ep[1] - floor(next.0), e[1] - floor(next.0));
				let cross = mix3(ep, e, if h1 > 0.0 { h1 / (h1 - h2) } else { 1.0 });
				plants[pi(order[at].0)][ki(order[at].1)].push(Plant { a: from, b: f, p: pivot });
				at += 1;
				from = f;
				pivot = [cross[0], floor(next.0), cross[2]];
				hips = sub(pivot, apply(&body_frame(b.h, 0.0, roll_at(f)), spoke(next.0, next.1)));
			}
		}
		raw.push(hips);
		f += 1.0;
	}
	plants[pi(order[at].0)][ki(order[at].1)].push(Plant { a: from, b: te + 1.0, p: pivot });
	// the trail foot that landed stays down to the end too
	let last = order[order.len() - 2];
	if at >= order.len() - 1 {
		if let Some(pl) = plants[pi(last.0)][ki(last.1)].last_mut() {
			pl.b = te + 1.0;
		}
	}
	// the pivot path turns at each touch-down: blurred over a few frames (the planted ends absorb it), then the stand
	let len = raw.len() as i64;
	let blur: Vec<V> = (0..len)
		.map(|i| {
			let mut s = [0.0; 3];
			let mut wt = 0.0;
			for d in -3i64..=3 {
				let j = (len - 1).min(0i64.max(i + d)) as usize;
				let g = m::exp(-((d * d) as f64) / 4.0);
				s = add(s, scale(raw[j], g));
				wt += g;
			}
			scale(s, 1.0 / wt)
		})
		.collect();
	let bi = |f: f64| blur[(f - t0) as usize];
	let hips_at = |f: f64| if f <= tc { bi(f) } else { add(bi(tc), [0.0, (b.y0 - bi(tc)[1]) * ease((f - tc) / rec), 0.0]) };
	// a planted end the turning body has rolled away from is drawn toward its hip or shoulder until the limb reaches it
	let reach = |p: V, from: V, nn: f64| {
		let v = sub(p, from);
		let d = m::hypot3(v[0], v[1], v[2]);
		if d > nn {
			add(from, scale(v, nn / d))
		} else {
			p
		}
	};
	// a hand or foot near its plant: easing onto it over the 6 frames before, held, then let go by following the body
	// from where it left the floor toward its spoke, so it lifts without a jolt
	let touch = |part: &str, k: &str, f: f64, free: V| {
		for r in &plants[pi(part)][ki(k)] {
			if f >= r.a - 6.0 && f <= r.b {
				return mix3(free, r.p, ease((f - r.a + 6.0) / 6.0));
			}
			if f > r.b && f <= r.b + 10.0 {
				let atf = body_frame(b.h, 0.0, roll_at(r.b));
				let left = apply(&tr(&atf), sub(r.p, hips_at(r.b)));
				let follow = add(hips_at(f), apply(&body_frame(b.h, 0.0, roll_at(f)), mix3(left, spoke(part, k), ease((f - r.b - 1.0) / 9.0))));
				return mix3(r.p, follow, ease((f - r.b) / 8.0));
			}
		}
		free
	};
	let planted = |part: &str, k: &str, f: f64| plants[pi(part)][ki(k)].iter().any(|r| f >= r.a && f <= r.b);
	// where the feet stand after the roll: a planted one where it is, else under its spoke at the roll's end
	let landed = ["l", "r"].map(|k| {
		let mut p = if planted("foot", k, tc) { plants[0][ki(k)].last().unwrap().p } else { end(tc, hips_at(tc), "foot", k) };
		p[1] = b.ank;
		p
	});
	let mut keys = Vec::new();
	let mut f = t0;
	while f <= te + 1.0 {
		let roll = if f == te + 1.0 { 0.0 } else { roll_at(f) };
		let bm = body_frame(b.h, 0.0, roll_at(f));
		let hips = hips_at(f);
		let mut set = Value::obj(vec![("root", arr(&hips)), ("yaw", n(b.h)), ("pitch", n(0.0)), ("roll", n(roll))]);
		for k in ["l", "r"] {
			let i = ki(k);
			let foot = if f <= tr_ && k == lead {
				let wv = ease((f - t0 - 1.0) / (w - 4.0));
				add(mix3(b.feet[i], step_to, wv), [0.0, 0.07 * m::sin(m::PI * wv), 0.0])
			} else if f > tc {
				landed[i]
			} else {
				let down = ease((f - tc + 4.0) / 4.0);
				reach(mix3(touch("foot", k, f, end(f, hips, "foot", k)), landed[i], down), add(hips, apply(&bm, b.hip_off[i])), b.leg * 0.995)
			};
			let (fyaw, fpitch) = if f > tr_ && f <= tc { foot_aim(ctx, b, k, 0.0, roll_at(f), &bm, 0.0) } else { (b.h, 0.0) };
			set.set(&format!("foot_{k}"), arr(&foot));
			set.set(&format!("fyaw_{k}"), n(fyaw));
			set.set(&format!("fpitch_{k}"), n(fpitch));
			set.set(&format!("knee_{k}"), arr(&pole_for(ctx, b.h, 0.0, roll, &bm, [side(k) * 0.05, 0.0, 1.0])));
			let hand_free = end(f, hips, "hand", k);
			let hand = reach(if f > tr_ && f <= tc { touch("hand", k, f, hand_free) } else { hand_free }, add(hips, apply(&bm, b.shoulder[i])), b.arm * 0.995);
			set.set(&format!("hand_{k}"), arr(&hand));
			set.set(&format!("elbow_{k}"), arr(&pole_for(ctx, b.h, 0.0, roll, &bm, [side(k) * 0.4, 0.0, -1.0])));
			set.set(&format!("armw_{k}"), n(if f <= tr_ { 0.0 } else if f <= tc { ease((f - tr_) / 6.0) } else { 1.0 - ease((f - tc) / 8.0) }));
		}
		// the FK arms overhead along the hand spokes, so the hand eases onto its IK target without a jump
		set.set("arm_rest", n(if f <= tr_ { mix(72.0, -56.0, ease((f - t0) / w)) } else if f <= tc { -56.0 } else { mix(-56.0, 72.0, ease((f - tc) / rec)) }));
		keys.push(key(f, set));
		f += 1.0;
	}
	Value::obj(vec![("keys", Value::Arr(keys)), ("end", n(te + 1.0))])
}

/// `flip({ kind: "back" | "front" | "cartwheel", travel, side, heading })`.
pub fn flip(ctx: &mut Ctx) -> Result<Value, String> {
	let kind = match ctx.arg("kind").filter(|v| !v.is_null()) {
		None => "back".to_string(),
		Some(Value::Str(k)) if ["back", "front", "cartwheel"].contains(&k.as_str()) => k.clone(),
		Some(v) => return Err(skill_error(&ctx.tag, &format!("kind must be \"back\", \"front\" or \"cartwheel\", got {}", stringify(Some(v))))),
	};
	let b = base(ctx)?;
	Ok(if kind == "cartwheel" { cartwheel(ctx, &b) } else { tuck(ctx, &b, &kind) })
}
