//! qa/checks.js: general motion checks (every take): scene collisions (the fingers too: finger-collide.js), ground (the
//! soles here, the rest of the body's skin in floor.js), IK reach, planted-foot slide, bone length, one-frame pops
//! (style.js), knee and elbow flips, knees bending backward, knees and elbows folded past their stop, self contact,
//! hands and held props entering the head (and the torso, contact-checks.js; arms into any other body part on the
//! fitted skin, body-checks.js). Speed, acceleration, knee bend and balance are style: style.js measures them and
//! checks them only when the spec names their limit (checks.limits).
use super::body_checks::body_checks;
use super::contact_checks::{contact_checks, prop_probes};
use super::finger_collide::finger_collide;
use super::floor::floor_parts;
use super::foot_checks::foot_checks;
use super::geometry::{capsules_for, head_depth, leg_gap, seg_dist, seg_points, sole_points};
use super::ground::ground_sole;
use super::host::*;
use crate::math as jm;
use cc_doc::Value;

/// QA_LIMITS, in the JS's order.
pub const QA_LIMITS: [(&str, f64); 19] = [
	("allow", 0.005),
	("groundAllow", 0.01),
	("reach", 0.01),
	("slide", 0.0015),
	("plantH", 0.012),
	("speedCore", 0.04),
	("speedLimb", 0.16),
	("accCore", 0.015),
	("accLimb", 0.05),
	("flip", 60.0),
	("knee", 150.0),
	("headAllow", 0.003),
	("self", 0.0),
	("body", 0.005),
	("skin", 0.015),
	("hands", 0.01),
	("object", 0.005),
	("grab", 0.03),
	("balance", 0.08),
];

/// QA_LIMITS[name].
pub fn qa_limit(name: &str) -> f64 {
	QA_LIMITS.iter().find(|(k, _)| *k == name).map(|(_, v)| *v).unwrap_or(f64::NAN)
}

/// `{ ...QA_LIMITS, ...limits }` as a value.
pub fn limits_with(limits: &Value) -> Value {
	let mut l = Value::obj(QA_LIMITS.iter().map(|(k, v)| (*k, Value::Num(*v))).collect());
	for (k, v) in entries(limits) {
		l.set(k, v.clone());
	}
	l
}

/// L[name] of a limits value (NaN when it is no number).
pub fn lim(l: &Value, name: &str) -> f64 {
	num(get(l, name)).unwrap_or(f64::NAN)
}

/// FLIP reads a bend plane only where the limb is bent this far (deg) from straight and from folded flat.
const FLIP_BEND: f64 = 20.0;
/// A throw's FLIP allowance starts this many frames before its release (throwSweeps).
const SWEEP_BEFORE: i64 = 4;
/// KNEE (folds) and ELBOW: degrees past KNEE_STOP or ELBOW_STOP that count.
const STOP_TOL: f64 = 0.01;
/// KNEE (bends backward): a hinge more than this share of its length to the pelvis's right (kneeBack).
const KNEE_BACK: f64 = -0.5;
/// kneeFront reads no front for a thigh nearer than this (cos) to the opposite of its rest direction on the pelvis.
const SWING_MIN: f64 = -0.9;

/// A scene body with its bounding sphere: (id, box, centre, radius).
pub type Sphere = (String, ObjBox, V3, f64);

/// The front of leg S's knee on pose s (unit, across `toward`): the pelvis's forward swung with the leg from its rest
/// direction down the pelvis to `toward`. None for a leg within SWING_MIN of straight up the pelvis.
pub fn knee_front(sk: &Skeleton, s: &Pose, side: &str, toward: V3) -> Option<V3> {
	let rest = norm(sub(sk.rest_world_pos[sk.ix(&format!("{side}Leg"))], sk.rest_world_pos[sk.ix(&format!("{side}UpLeg"))]));
	let hips = sk.ix("Hips");
	let u = norm(carried(sk, s, hips, rest));
	let v = norm(toward);
	let c = dot(u, v);
	if c < SWING_MIN {
		return None;
	}
	// the shortest turn from u to v (Rodrigues with w = u x v) applied to the pelvis's forward
	let fw = carried(sk, s, hips, [0.0, 0.0, 1.0]);
	let w = cross(u, v);
	let front = add(add(scale(fw, c), cross(w, fw)), scale(w, dot(w, fw) / (1.0 + c)));
	Some(norm(sub(front, scale(v, dot(front, v)))))
}

/// KNEE (bends backward), judged on leg S itself at pose s: the hinge (thigh x shin) more than KNEE_BACK of its length
/// to the pelvis's right, and a bend more than 120 deg from the knee's front when the leg has one.
fn knee_back(sk: &Skeleton, s: &Pose, side: &str, bend: f64) -> bool {
	let th = s.p[sk.ix(&format!("{side}UpLeg"))];
	let kn = s.p[sk.ix(&format!("{side}Leg"))];
	let an = s.p[sk.ix(&format!("{side}Foot"))];
	let thigh = sub(kn, th);
	if bend <= 3.0 || dot(norm(cross(thigh, sub(an, kn))), carried(sk, s, sk.ix("Hips"), [1.0, 0.0, 0.0])) >= KNEE_BACK {
		return false;
	}
	let front = knee_front(sk, s, side, thigh);
	let mid = sub(kn, scale(add(th, an), 0.5));
	let v = norm(thigh);
	match front {
		None => true,
		Some(front) => dot(norm(sub(mid, scale(v, dot(mid, v)))), front) < KNEE_BACK,
	}
}

/// allowance(allow, part, obj): the depth of the first allow entry whose part prefixes `part` and whose object is `obj`
/// (or a "prefix*" of it).
pub fn allowance(allow: &Value, part: &str, obj: &str) -> Option<f64> {
	for a in arr(allow) {
		let ap = s(get(a, "part")).unwrap_or("undefined");
		let ao = s(get(a, "object")).unwrap_or("undefined");
		if part.starts_with(ap) && (ao == obj || (ao.ends_with('*') && obj.starts_with(&ao[..ao.len() - 1]))) {
			return Some(num(get(a, "depth")).unwrap_or(f64::NAN));
		}
	}
	None
}

/// What the world says of the body at frame f: COLLIDE (capsules, feet and fingers in the scene bodies `objs`), GROUND
/// (soles and skin under the floor) and REACH. fix/flight-gate.js reads the same before and after a flight fix.
pub fn world_checks(sk: &Skeleton, fr: &Frame, f: i64, objs: &[(String, ObjBox)], l: &Value, allow: &Value, push: &mut Push) {
	let s = &fr.s;
	let (l_allow, ground_allow, reach_lim) = (lim(l, "allow"), lim(l, "groundAllow"), lim(l, "reach"));
	// bounding spheres of the boxes: a capsule farther away than its own reach cannot touch one
	let spheres: Vec<Sphere> = objs.iter().filter(|(_, b)| b.half.is_some() && !b.ignore).map(|(id, b)| (id.clone(), b.clone(), add(b.pos, apply(&b.r, [0.0, b.h()[1], 0.0])), len(b.h()))).collect();
	for (part, a, b, r) in capsules_for(sk) {
		let pa = s.p[sk.ix(&a)];
		let pb = s.p[sk.ix(&b)];
		let mid = scale(add(pa, pb), 0.5);
		let reach = r + dist(pa, pb) / 2.0;
		let mut pts: Option<Vec<V3>> = None;
		for (id, bx, c, rb) in &spheres {
			let lim_ = allowance(allow, &part, id).unwrap_or(l_allow);
			if reach - (dist(mid, *c) - rb) <= lim_ {
				continue;
			}
			let pts = pts.get_or_insert_with(|| seg_points(pa, pb, 9));
			let pen = r - jm::min_of(&pts.iter().map(|p| super::geometry::sd_box(*p, bx)).collect::<Vec<_>>());
			if pen > lim_ {
				push("COLLIDE", format!("{part} x {id}"), f, pen, lim_);
			}
		}
	}
	let allowed = |part: &str, id: &str| allowance(allow, part, id);
	foot_checks(sk, s, f, &spheres, l_allow, ground_allow, &allowed, push);
	finger_collide(sk, s, f, &spheres, l_allow, ground_allow, &allowed, push);
	for side in ["Left", "Right"] {
		let sp = sole_points(sk, s, side);
		let low = jm::min_of(&[sp.heel[1], sp.ball[1], sp.tip[1]]);
		if low < -ground_allow {
			push("GROUND", format!("{side} sole below floor"), f, -low, ground_allow);
		}
	}
	// the rest of the body under the floor: palms, fingers, arms, knees, hips, torso, head (floor.js)
	for (part, depth) in floor_parts(sk, s, ground_allow) {
		push("GROUND", format!("{part} below floor"), f, depth, ground_allow);
	}
	for (k, v) in entries(&fr.diag) {
		if let Some(v) = num(v) {
			if (k.ends_with("miss_l") || k.ends_with("miss_r")) && v > reach_lim {
				push("REACH", k.clone(), f, v, reach_lim);
			}
		}
	}
}

/// generalChecks options: limits (checks.limits), allow (checks.allow), mouthPoints.
#[derive(Clone, Debug)]
pub struct Opts {
	pub limits: Value,
	pub allow: Value,
	pub mouth_points: Vec<String>,
}

impl Default for Opts {
	fn default() -> Opts {
		Opts { limits: Value::Null, allow: Value::Null, mouth_points: Vec::new() }
	}
}

pub fn general_checks(sk: &Skeleton, out: &dyn Out, opts: &Opts) -> Vec<Issue> {
	let l = limits_with(&opts.limits);
	let mut issues: Vec<Issue> = Vec::new();
	let frames = out.frames();
	let n = frames.len();
	let shins = leg_gap(sk, "shins touch");
	let thighs = leg_gap(sk, "thighs overlap");
	{
		let mut push = |kind: &str, msg: String, f: i64, value: f64, limit: f64| issues.push(Issue::new(kind, msg, f, value, limit));
		let (head_allow, self_lim) = (lim(&l, "headAllow"), lim(&l, "self"));
		for (f, fr) in frames.iter().enumerate() {
			let s = &fr.s;
			let fi = f as i64;
			world_checks(sk, fr, fi, &out.objects_at(f), &l, &opts.allow, &mut push);
			// hands, forearms and held props must stay out of the head
			let mut probes: Vec<(String, V3, f64)> = Vec::new();
			for side in ["Left", "Right"] {
				let nm = format!("hand_{}", side[..1].to_lowercase());
				for p in seg_points(s.p[sk.ix(&format!("{side}Hand"))], s.p[sk.ix(&format!("{side}HandMiddle3"))], 5) {
					probes.push((nm.clone(), p, 0.022));
				}
			}
			probes.extend(prop_probes(&fr.diag, 0.004, &|pn, k| opts.mouth_points.iter().any(|m| *m == format!("{pn}.{k}"))));
			for (nm, p, r) in &probes {
				let d = head_depth(sk, s, *p) + r;
				if d > head_allow {
					push("FACE", format!("{nm} into head"), fi, d, head_allow);
				}
			}
			// the legs' limits scale with the rig's hip width (geometry.js legGap)
			let pp = |name: &str| s.p[sk.ix(name)];
			if seg_dist(pp("LeftLeg"), pp("LeftFoot"), pp("RightLeg"), pp("RightFoot")) < shins + self_lim {
				push("SELF", "shins touch".into(), fi, shins, shins);
			}
			if seg_dist(pp("LeftUpLeg"), pp("LeftLeg"), pp("RightUpLeg"), pp("RightLeg")) < thighs + self_lim {
				push("SELF", "thighs overlap".into(), fi, thighs, thighs);
			}
			for side in ["Left", "Right"] {
				let th = pp(&format!("{side}UpLeg"));
				let kn = pp(&format!("{side}Leg"));
				let an = pp(&format!("{side}Foot"));
				let bend = angle(sub(kn, th), sub(an, kn));
				// the leg itself in any body orientation (a flip, lying), not the toe's heading (kneeBack)
				if knee_back(sk, s, side, bend) {
					push("KNEE", format!("{side} knee bends backward"), fi, bend, 0.0);
				}
				// a knee folded past its stop puts the shin in the thigh (the solver stops at KNEE_STOP)
				if bend > KNEE_STOP + STOP_TOL {
					push("KNEE", format!("{side} knee folds {}deg", jm::to_fixed(bend, 0)), fi, bend, KNEE_STOP);
				}
				// an elbow folded past its stop puts the forearm in the upper arm (the solver stops at ELBOW_STOP)
				let fold = angle(sub(pp(&format!("{side}ForeArm")), pp(&format!("{side}Arm"))), sub(pp(&format!("{side}Hand")), pp(&format!("{side}ForeArm"))));
				if fold > ELBOW_STOP + STOP_TOL {
					push("ELBOW", format!("{side} elbow folds {}deg", jm::to_fixed(fold, 0)), fi, fold, ELBOW_STOP);
				}
			}
		}
		let allowed = |part: &str, into: &str| allowance(&opts.allow, part, into);
		contact_checks(sk, out, lim(&l, "body"), lim(&l, "hands"), lim(&l, "object"), &mut push, &allowed);
		body_checks(sk, out, lim(&l, "skin"), &mut push, &allowed);
		// temporal checks; a planted heel or ball is low over the ground under it, the floor or an object's top (ground.js)
		let (plant_h, slide) = (lim(&l, "plantH"), lim(&l, "slide"));
		for side in ["Left", "Right"] {
			let sole: Vec<_> = (0..n).map(|f| ground_sole(out, f, side)).collect();
			for f in 1..n {
				let (a, b) = (&sole[f - 1], &sole[f]);
				for key in ["heel", "ball"] {
					let (pa, pb) = (a.get(key), b.get(key));
					let planted = pb[1] < plant_h && pa[1] < plant_h && (pb[1] - pa[1]).abs() < 0.0005;
					let hv = jm::hypot2(pb[0] - pa[0], pb[2] - pa[2]);
					if planted && hv > slide {
						push("SLIDE", format!("{side} {key} slides"), f as i64, hv, slide);
					}
				}
			}
		}
		for j in 0..sk.names.len() {
			let p = sk.parent[j];
			if p < 0 {
				continue;
			}
			let p = p as usize;
			let l0 = dist(sk.rest_world_pos[j], sk.rest_world_pos[p]);
			let drift = jm::max_of(&frames.iter().map(|fr| (dist(fr.s.p[j], fr.s.p[p]) - l0).abs()).collect::<Vec<_>>());
			if drift > 0.001 {
				push("LENGTH", format!("{}-{}", sk.names[p], sk.names[j]), 0, drift, 0.001);
			}
		}
		out.pop_checks(&l, &mut push);
		flip_checks(sk, frames, lim(&l, "flip"), &mut push, &throw_sweeps(sk, out), out.f0());
	}
	issues
}

/// A throwing arm's raised FLIP limit: { bone, from, to, limit } (absolute frames).
struct Flip {
	bone: String,
	from: i64,
	to: i64,
	limit: f64,
}

/// A carry let go with a fall velocity (a throw) sweeps its hand round the shoulder at about |v| / (shoulder to wrist)
/// a frame; from SWEEP_BEFORE frames before the release to the frame after it, that arm's FLIP limit is twice the sweep.
fn throw_sweeps(sk: &Skeleton, out: &dyn Out) -> Vec<Flip> {
	let spec = out.spec();
	let (objects, props, f0) = (get(spec, "objects"), get(spec, "props"), out.f0());
	let fps = num(get(spec, "fps")).unwrap_or(24.0);
	let mut flips = Vec::new();
	for (_, o) in entries(objects) {
		let v = get(get(o, "fall"), "v");
		let side = s(get(get(props, s(get(o, "prop")).unwrap_or("undefined")), "hand"));
		let rel = num(get(o, "release"));
		let (Some(v), Some(side), Some(rel)) = (v.as_arr(), side, rel) else { continue };
		if (side != "l" && side != "r") || rel.fract() != 0.0 || !rel.is_finite() {
			continue;
		}
		let rel = rel as i64;
		let Some(fr) = usize::try_from(rel - f0).ok().and_then(|i| out.frames().get(i)) else { continue };
		let side = if side == "l" { "Left" } else { "Right" };
		let r = dist(fr.s.p[sk.ix(&format!("{side}Hand"))], fr.s.p[sk.ix(&format!("{side}Arm"))]);
		let vv = v3(&Value::Arr(v.to_vec())).unwrap_or([f64::NAN; 3]);
		if r > 0.05 {
			flips.push(Flip { bone: format!("{side}ForeArm"), from: rel - SWEEP_BEFORE, to: rel + 1, limit: (2.0 * len(vv) * 180.0) / (fps * r * jm::PI) });
		}
	}
	flips
}

/// FLIP: a knee's or elbow's bend plane turns more than L.flip degrees a frame, read only on frames the limb is bent
/// FLIP_BEND or more from straight and from folded flat; across the frames between, the turn is shared out per frame.
fn flip_checks(sk: &Skeleton, frames: &[Frame], l_flip: f64, push: &mut Push, flips: &[Flip], f0: i64) {
	let bent = jm::sin(FLIP_BEND * jm::PI / 180.0);
	for side in ["Left", "Right"] {
		for [a, b, c] in [[format!("{side}UpLeg"), format!("{side}Leg"), format!("{side}Foot")], [format!("{side}Arm"), format!("{side}ForeArm"), format!("{side}Hand")]] {
			let (ia, ib, ic) = (sk.ix(&a), sk.ix(&b), sk.ix(&c));
			let mut prev: Option<V3> = None;
			let mut at = 0i64;
			for (f, fr) in frames.iter().enumerate() {
				let p = &fr.s.p;
				let up = sub(p[ib], p[ia]);
				let down = sub(p[ic], p[ib]);
				let nv = cross(up, down);
				if len(nv) < bent * len(up) * len(down) {
					continue;
				}
				let u = norm(nv);
				let turn = prev.map_or(0.0, |q| angle(u, q));
				let fi = f as i64;
				let gap = (fi - at) as f64;
				let mut lims = vec![l_flip];
				lims.extend(flips.iter().filter(|x| x.bone == b && fi + f0 >= x.from && fi + f0 <= x.to).map(|x| x.limit));
				let lim_ = jm::max_of(&lims);
				if turn / gap > lim_ {
					let over = if gap > 1.0 { format!(" over {} frames", ns(gap)) } else { String::new() };
					push("FLIP", format!("{b} bend plane jumps {}deg{over}", jm::to_fixed(turn, 0)), fi, turn / gap, lim_);
				}
				prev = Some(u);
				at = fi;
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn allowances() {
		let allow = cc_doc::json::parse(r#"[{"part":"hand","object":"cup","depth":0.02},{"part":"fingers","object":"shelf*","depth":0.03}]"#).unwrap();
		assert_eq!(allowance(&allow, "hand_r", "cup"), Some(0.02));
		assert_eq!(allowance(&allow, "fingers_l", "shelf_2"), Some(0.03));
		assert_eq!(allowance(&allow, "farm_l", "cup"), None);
		assert_eq!(allowance(&Value::Null, "hand_r", "cup"), None);
	}
	#[test]
	fn limits() {
		let l = limits_with(&cc_doc::json::parse(r#"{"flip":90}"#).unwrap());
		assert_eq!(lim(&l, "flip"), 90.0);
		assert_eq!(lim(&l, "plantH"), 0.012);
		assert_eq!(qa_limit("balance"), 0.08);
	}
}
