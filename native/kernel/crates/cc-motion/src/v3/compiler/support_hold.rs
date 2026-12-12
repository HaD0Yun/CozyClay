//! src/motion3/compiler/support-hold.js: support holds (grasp "support", ../sockets.js), a box carried from below at
//! its sides. supportAt places each hand's socket frame by frame from the box's size, what it rests on and the arm, and
//! takes the hand off it at the let-go.
use super::compile::{spread, truthy, v3_js, v3_of, m3_of, Out};
use super::limbs::{finger_reach, palm_point};
use super::math::{add, apply, axis_rot, cross, len, norm, scale, sub, t, V3};
use super::overlap::prop_key;
use super::pose::{side_name, Ch, Chans, Diag, Res};
use super::seam;
use super::skeleton::{Skeleton, State};
use super::vocab::grasp_fingers;
use crate::js::JsVal;
use crate::math as jm;

/// The support face a support anchor took, once per compile: supportFace's answer and the hand's sizes.
#[derive(Clone, Debug)]
pub struct Support {
	pub face: JsVal,
	pub axis: usize,
	pub sign: f64,
	pub at: V3,
	pub low: f64,
	pub press: f64,
	pub reach: f64,
	pub hook: f64,
}

/// Shoulder to wrist with the arm straight (rest bone lengths), m.
fn arm_length(sk: &Skeleton, k: &str) -> f64 {
	let s = side_name(k);
	let p = &sk.rest_world_pos;
	len(sub(p[sk.i(&format!("{s}ForeArm"))], p[sk.i(&format!("{s}Arm"))])) + len(sub(p[sk.i(&format!("{s}Hand"))], p[sk.i(&format!("{s}ForeArm"))]))
}

const SUPPORT_TILT: f64 = 30.0;
const SUPPORT_EDGE: f64 = 0.012;
fn support_low(sk: &Skeleton, s: &str) -> f64 {
	let p = &sk.rest_world_pos;
	let bone = |f: &str| len(sub(p[sk.i(&format!("{s}Hand{f}2"))], p[sk.i(&format!("{s}Hand{f}1"))]));
	((bone("Index") + bone("Middle")) / 2.0 - palm_point(sk, s, "support")[0]) * jm::cos((SUPPORT_TILT * jm::PI) / 180.0) - SUPPORT_EDGE
}

/// [id, ...partsOf(scene, id)] as a Set: each once, in order.
fn id_set(scene: &JsVal, id: &str) -> Vec<String> {
	let mut ids = vec![id.to_string()];
	for p in seam::env().parts_of(scene, id) {
		if !ids.contains(&p) {
			ids.push(p);
		}
	}
	ids
}
fn half_of(scene: &JsVal, id: &str) -> V3 {
	v3_of(scene.get("objects").get(id).get("half")).unwrap_or([f64::NAN; 3])
}

/// How far the bottom of body `id` (on pose `pose`) stands above what is under it at frame f.
fn clearance(out: &Out, id: &str, pose: &JsVal, f: Option<f64>) -> Res<f64> {
	let env = seam::env();
	let scene = &out.ctx.scene;
	let bodies = match f {
		None => JsVal::object(vec![]),
		Some(f) => out.objects_at(f)?.map(|b| (*b).clone()).unwrap_or(JsVal::Undef),
	};
	Ok(env.gap_under(scene, &id_set(scene, id), &env.bottom_points(pose, half_of(scene, id)), &bodies).0)
}

/// The same at frame f where the baked tracks have the body, once per bake; None off the tracks.
fn track_clearance(out: &Out, id: &str, f: f64) -> Res<Option<f64>> {
	let Some(bodies) = out.objects_at(f)? else { return Ok(None) };
	let p = bodies.get(id);
	if !truthy(p.get("R")) {
		return Ok(None);
	}
	let tracks = out.ctx.tracks.borrow().clone().expect("tracks");
	let key = ((f + 0.0).to_bits(), id.to_string());
	if let Some(g) = tracks.gaps.borrow().get(&key) {
		return Ok(Some(*g));
	}
	let env = seam::env();
	let scene = &out.ctx.scene;
	let g = env.gap_under(scene, &id_set(scene, id), &env.bottom_points(p, half_of(scene, id)), &bodies).0;
	tracks.gaps.borrow_mut().insert(key, g);
	Ok(Some(g))
}

fn smoothstep01(x: f64) -> f64 {
	let t = jm::min(1.0, jm::max(0.0, x));
	t * t * (3.0 - 2.0 * t)
}
fn pose_pr(p: &JsVal) -> (V3, super::math::M3) {
	(v3_of(p.get("pos")).unwrap_or([f64::NAN; 3]), m3_of(p.get("R")).unwrap_or([[f64::NAN; 3]; 3]))
}

/// The socket of a support hold for the hand that takes the anchor: { p, from, down }. poseAt(id, frame): body `id`'s
/// pose at that frame as the hand reads it.
#[allow(clippy::too_many_arguments)]
pub fn support_at(out: &Out, name: &str, a: &JsVal, s: &State, diag: &Diag, side: Option<&str>, pose_at: &dyn Fn(&str, Option<f64>) -> Res<JsVal>, c: Option<&Chans>) -> Res<JsVal> {
	let ctx = &out.ctx;
	let sk = &ctx.sk;
	let env = seam::env();
	let (clear, slide, lead) = env.support_consts();
	let object = prop_key(a.get("object"));
	let k: String = match side {
		Some(k) => k.to_string(),
		None => ctx.spec.get("fits").arr().unwrap_or(&[]).iter().find(|fit| fit.get("anchor").str() == Some(name)).map(|fit| fit.get("side")).filter(|v| !v.is_nullish()).map(prop_key).unwrap_or_else(|| "r".into()),
	};
	let sname = side_name(&k);
	// letting go (reachGrip's letgo_<anchor>_<k>): the hand leaves the box where it let go of it, and moves off from there
	let ch = format!("letgo_{name}_{k}");
	let g = c.map(|c| c.or(&ch, 0.0)).unwrap_or(0.0);
	if let Some(f0) = diag.frame {
		if g > 0.0 {
			let mut h0 = f0 - 1.0;
			while h0 > 0.0 && out.weight_at(&ch, h0).unwrap_or(0.0) > 0.0 {
				h0 -= 1.0;
			}
			let mut now = diag.clone();
			now.frame = Some(h0);
			let pose0 = pose_at(&object, Some(h0))?;
			let mut c2 = c.cloned().unwrap_or_default();
			c2.set(&ch, Ch::Num(0.0));
			let held = support_at(out, name, a, s, &now, side, pose_at, Some(&c2))?;
			let sup = ctx.supports.borrow().get(name).cloned().expect("support face");
			let mut n = [0.0, 0.0, 0.0];
			n[sup.axis] = sup.sign;
			let hp = v3_of(held.get("p")).unwrap_or([f64::NAN; 3]);
			let off = let_go_off(out, a, &sup, &pose0, n, hp, s, &k, h0, g, c)?;
			return Ok(spread(&held, &JsVal::object(vec![("p".into(), v3_js(add(hp, off)))])));
		}
	}
	let half = half_of(&ctx.scene, &object);
	let pose = pose_at(&object, diag.frame)?;
	let (ppos, pr) = pose_pr(&pose);
	let back = |v: V3| apply(&t(&pr), v);
	if !ctx.supports.borrow().contains_key(name) {
		let other = side_name(if k == "l" { "r" } else { "l" });
		let sh = s.p[sk.i(&format!("{sname}Arm"))];
		let ot = s.p[sk.i(&format!("{other}Arm"))];
		let face = env.support_face(half, back(sub(sh, ot)), back(sub(sh, ppos)));
		let sup = Support {
			axis: face.get("axis").num().unwrap_or(0.0) as usize,
			sign: face.get("sign").num().unwrap_or(f64::NAN),
			at: v3_of(face.get("at")).unwrap_or([f64::NAN; 3]),
			face,
			low: support_low(sk, sname),
			press: half[1],
			reach: finger_reach(sk, sname, "support", "flat") + SUPPORT_TIP,
			hook: finger_reach(sk, sname, "support", grasp_fingers("support").unwrap()) + SUPPORT_TIP,
		};
		ctx.supports.borrow_mut().insert(name.to_string(), sup);
	}
	let sup = ctx.supports.borrow().get(name).cloned().unwrap();
	let mut at = sup.at;
	let mut n = [0.0, 0.0, 0.0];
	let f = diag.frame;
	let gap = clearance(out, &object, &pose, f)?;
	let upper = len(sub(sk.rest_world_pos[sk.i(&format!("{sname}ForeArm"))], sk.rest_world_pos[sk.i(&format!("{sname}Arm"))]));
	let elbow = s.p[sk.i(&format!("{sname}Arm"))][1] - upper;
	n[sup.axis] = sup.sign;
	let mut unroll = 1.0;
	let lifted = lifted_at(out, &object, slide)?;
	match f {
		Some(fr) if fr > lifted => {
			// setting it down: the palm rises by the fingers' depth still blocked, looking SUPPORT_LEAD frames ahead
			let mut ahead = gap;
			let mut j = 1.0;
			while j <= lead {
				if let Some(g) = track_clearance(out, &object, fr + j)? {
					ahead = jm::min(ahead, g);
				}
				j += 1.0;
			}
			at[1] = sup.low + jm::max(0.0, clear - ahead);
			let u = jm::min(1.0, jm::max(0.0, (ahead - 0.01) / 0.04));
			unroll = u * u * (3.0 - 2.0 * u);
		}
		_ => at[1] = env.support_height(sup.low, sup.press, gap),
	}
	// a hand hanging below the elbow points its fingers down the face; the palm stands high enough over what the box
	// rests on or lands on, eased in over the SUPPORT_LEAD frames before it lands; raised past the elbow it rolls round
	// the bottom edge
	let mut edge = at;
	let ax = norm(cross([0.0, 1.0, 0.0], n));
	edge[sup.axis] = sup.sign * half[sup.axis];
	edge[1] = 0.0;
	let tt = jm::min(1.0, jm::max(0.0, (add(ppos, apply(&pr, edge))[1] - elbow + SUPPORT_ROLL_FROM) / SUPPORT_ROLL_SPAN));
	let rolled = tt * tt * (3.0 - 2.0 * tt) * unroll;
	let below = elbow - add(ppos, apply(&pr, at))[1];
	let drop = jm::max(sup.hook * (1.0 - rolled), sup.reach * jm::min(1.0, jm::max(0.0, SUPPORT_HANG0 + SUPPORT_HANG * below)));
	if let Some(fr) = f {
		let mut j = 0.0;
		while j <= lead {
			let g = if j != 0.0 { track_clearance(out, &object, fr + j)? } else { Some(gap) };
			let e = 1.0 - j / (lead + 1.0);
			if let Some(g) = g {
				at[1] = jm::max(at[1], e * e * (3.0 - 2.0 * e) * (drop - g));
			}
			j += 1.0;
		}
	}
	let roll = axis_rot(ax, SUPPORT_ROLL * rolled);
	let turn = |v: V3| apply(&roll, v);
	let local = match v3_of(a.get("local")) {
		Some(l) if !a.get("local").is_nullish() => l,
		_ => add(edge, turn(sub(at, edge))),
	};
	Ok(JsVal::object(vec![
		("p".into(), v3_js(add(ppos, apply(&pr, local)))),
		("from".into(), v3_js(norm(apply(&pr, turn(n))))),
		("down".into(), v3_js(norm(apply(&pr, turn([0.0, -1.0, 0.0]))))),
	]))
}

const LETGO_OUT: f64 = 0.03;
const LETGO_LIFT: f64 = 0.03;
const LETGO_CLEAR: f64 = 0.01;
const LETGO_FIRST: f64 = 0.5;
fn level(v: V3) -> V3 {
	norm([v[0], 0.0, v[2]])
}

/// Where a support hold's anchor point moves at let-go share g at frame f, from its hold point p (world offset, m).
#[allow(clippy::too_many_arguments)]
fn let_go_off(out: &Out, a: &JsVal, sup: &Support, pose: &JsVal, n: V3, p: V3, s: &State, k: &str, f: f64, g: f64, c: Option<&Chans>) -> Res<V3> {
	let sk = &out.ctx.sk;
	let env = seam::env();
	let sh = s.p[sk.i(&format!("{}Arm", side_name(k)))];
	let other = s.p[sk.i(&format!("{}Arm", side_name(if k == "l" { "r" } else { "l" })))];
	let (_, pr) = pose_pr(pose);
	let outward = level(apply(&pr, n));
	// where the hand hangs once the arm is down (pose.js: arm_rest below level, out from the shoulder line)
	let rest = c.and_then(|c| c.get("arm_rest")).and_then(Ch::as_num).filter(|x| x.is_finite()).unwrap_or(72.0);
	let hang = ((90.0 - rest) * jm::PI) / 180.0;
	let reach = arm_length(sk, k);
	let fk = add(add(sh, scale(level(sub(sh, other)), reach * jm::sin(hang))), [0.0, -reach * jm::cos(hang), 0.0]);
	let mut back = [fk[0] - p[0], 0.0, fk[2] - p[2]];
	let run = len(back);
	back = if run > 1e-6 { scale(back, 1.0 / run) } else { level(sub(sh, p)) };
	let object = prop_key(a.get("object"));
	let scene = &out.ctx.scene;
	let bodies = out.objects_at(f)?.map(|b| (*b).clone()).unwrap_or_else(|| JsVal::object(vec![]));
	let on = env.gap_under(scene, &id_set(scene, &object), &env.bottom_points(pose, half_of(scene, &object)), &bodies).1;
	let mut dist = 0.0;
	let mut dir = back;
	let r = sup.reach + LETGO_CLEAR;
	let found = on.as_ref().and_then(|on| {
		let b = bodies.get(on);
		let h = v3_of(scene.get("objects").get(on).get("half"));
		match (m3_of(b.get("R")), h) {
			(Some(br), Some(h)) => Some((v3_of(b.get("pos")).unwrap_or([f64::NAN; 3]), br, h)),
			_ => None,
		}
	});
	let top = match &found {
		Some((bp, br, h)) => bp[1] + br[1][1] * h[1] + (0..3).fold(0.0, |m, i| m + br[1][i].abs() * h[i]),
		None => f64::NEG_INFINITY,
	};
	// a surface the hanging hand comes down to: the hand leaves its top, its footprint grown by the fingers' reach
	if top > fk[1] - r {
		let (bp, br, h) = found.unwrap();
		let q = apply(&t(&br), sub(p, bp));
		let d = apply(&t(&br), back);
		let exit = [0usize, 2].iter().fold(f64::INFINITY, |m, &i| if d[i].abs() < 1e-9 { m } else { jm::min(m, (jm::sign(d[i]) * (h[i] + r) - q[i]) / d[i]) });
		let inside = q[0].abs() < h[0] + r && q[2].abs() < h[2] + r;
		dist = if inside { jm::max(0.0, exit) } else { 0.0 };
		let lam = if run > 1e-6 { dist / run } else { f64::INFINITY };
		let up = if dist > 0.0 && lam < 1.0 { jm::max(0.0, (top + r - lam * fk[1]) / (1.0 - lam) - p[1] - LETGO_LIFT) } else { f64::INFINITY };
		if up < dist {
			dist = up;
			dir = [0.0, 1.0, 0.0];
		}
	}
	let first = smoothstep01(g / LETGO_FIRST);
	Ok(add(add(scale(outward, LETGO_OUT * first), [0.0, LETGO_LIFT * first, 0.0]), scale(dir, dist * g)))
}
const SUPPORT_ROLL: f64 = 60.0;
const SUPPORT_ROLL_FROM: f64 = 0.05;
const SUPPORT_ROLL_SPAN: f64 = 0.2;
const SUPPORT_HANG0: f64 = 0.5;
const SUPPORT_HANG: f64 = 2.0;
const SUPPORT_TIP: f64 = 0.014;

/// The first frame body `id` stands SUPPORT_SLIDE clear of what it rested on (its lift), Infinity if never; per bake.
fn lifted_at(out: &Out, id: &str, slide: f64) -> Res<f64> {
	let Some(tracks) = out.ctx.tracks.borrow().clone() else { return Ok(f64::INFINITY) };
	if let Some(v) = tracks.lifts.borrow().get(id) {
		return Ok(*v);
	}
	let mut at = f64::INFINITY;
	let mut g = 0usize;
	while g < out.ctx.frame_count && at == f64::INFINITY {
		if track_clearance(out, id, g as f64)?.unwrap_or(-1.0) >= slide {
			at = g as f64;
		}
		g += 1;
	}
	tracks.lifts.borrow_mut().insert(id.to_string(), at);
	Ok(at)
}
