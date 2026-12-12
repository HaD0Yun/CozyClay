//! Port of `native/kernel/crates/cc-motion/rigs/adapt-measure.js`. Body measurements and landmarks of an adapted rig (adapt.rs), from its
//! canonical bind joints J (m, floor at y 0) and frames R. The landmarks are the X Bot rig's (x-bot-tpose.json), carried
//! by the head and scaled by the head's size, unless the source sent its own; the sole and the proportions the compiler
//! reads in place of X Bot constants:
//!   sole.ball / sole.tip  how far the sole lies below the ToeBase / Toe_End joints at bind (cm; qa/geometry.js): the
//!                         joints' height above the floor, the tip 0.6 cm less (the toe's skin turns up at its end:
//!                         0.5 cm on the Y Bot, 0.7 cm on the X Bot).
//!   sole.heel             [back, up] of the heel point from the ankle at bind (cm; the X Bot's 4.5 and 0.5), back
//!                         scaled by the foot's length.
//!   scale                 { foot, hand, arm, hips, girth }: the rig's foot (ankle to ball), hand (wrist to middle
//!                         knuckle), arm (shoulder to wrist), hip width and stature over the X Bot's, for the hand-size
//!                         grasp offsets and finger radii, the stance width and the legs' SELF limits, the hanging arm
//!                         (skills/stance.rs) and the body capsules' radii (girth).
use super::adapt_pose::{at, Named, Ratios};
use crate::v3::val::arr;
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, dist, scale, sub, t as tr, M3, V};
use cc_pose::m::motion3_compiler_skeleton::Skeleton;

const CM: f64 = 100.0;
const TIP_UP: f64 = 0.6;

fn r4(v: f64) -> f64 {
	cc_doc::math::round(v * 1e4) / 1e4
}
fn mean(f: &dyn Fn(&str) -> f64) -> f64 {
	(f("Left") + f("Right")) / 2.0
}

/// `measure(ref, J, r, extra)`: report.measured, the rig's body in metres (ratios and angles as named).
pub fn measure(rf: &Skeleton, j: &Named<V>, r: &Ratios, extra: Vec<(&str, Value)>) -> Value {
	let ln = |a: &str, b: &str| dist(j.at(a), j.at(b));
	let ref_foot = mean(&|s| dist(at(rf, &format!("{s}Foot")), at(rf, &format!("{s}ToeBase"))));
	let mut out = vec![
		("heightM", r4(j.at("HeadTop_End")[1])),
		("hipsHeightM", r4(j.at("Hips")[1])),
		("ankleHeightM", r4(mean(&|s| j.at(&format!("{s}Foot"))[1]))),
		("legLengthM", r4(mean(&|s| ln(&format!("{s}UpLeg"), &format!("{s}Leg")) + ln(&format!("{s}Leg"), &format!("{s}Foot"))))),
		("armLengthM", r4(mean(&|s| ln(&format!("{s}Arm"), &format!("{s}ForeArm")) + ln(&format!("{s}ForeArm"), &format!("{s}Hand"))))),
		("handLengthM", r4(mean(&|s| ln(&format!("{s}Hand"), &format!("{s}HandMiddle1")) + ln(&format!("{s}HandMiddle1"), &format!("{s}HandMiddle4"))))),
		("footLengthM", r4(mean(&|s| ln(&format!("{s}Foot"), &format!("{s}ToeBase")) + ln(&format!("{s}ToeBase"), &format!("{s}Toe_End"))))),
		("ballHeightM", r4(mean(&|s| j.at(&format!("{s}ToeBase"))[1]))),
		("shoulderWidthM", r4(ln("LeftArm", "RightArm"))),
		("hipWidthM", r4(ln("LeftUpLeg", "RightUpLeg"))),
		("trunkLengthM", r4(ln("Hips", "Neck"))),
		("headScale", r4(r.head)),
		("bodyScale", r4(r.body)),
		("footScale", r4(mean(&|s| ln(&format!("{s}Foot"), &format!("{s}ToeBase"))) / ref_foot)),
	]
	.into_iter()
	.map(|(k, v)| (k.to_string(), Value::Num(v)))
	.collect::<Vec<_>>();
	for (k, v) in extra {
		match out.iter_mut().find(|(n, _)| n == k) {
			Some(e) => e.1 = v,
			None => out.push((k.to_string(), v)),
		}
	}
	Value::Obj(out)
}

/// `proportions(ref, J, r)`: the rig's proportions to the X Bot that the compiler reads (landmarks.scale).
fn proportions(rf: &Skeleton, j: &Named<V>, r: &Ratios) -> Value {
	let ref_w = dist(at(rf, "LeftUpLeg"), at(rf, "RightUpLeg"));
	let girth = j.at("HeadTop_End")[1] / at(rf, "HeadTop_End")[1];
	let m2 = |v: [f64; 2]| r4((v[0] + v[1]) / 2.0);
	Value::obj(vec![
		("foot", Value::Num(m2(r.foot))),
		("hand", Value::Num(m2(r.hand))),
		("arm", Value::Num(m2(r.arm))),
		("hips", Value::Num(r4(dist(j.at("LeftUpLeg"), j.at("RightUpLeg")) / ref_w))),
		("girth", Value::Num(r4(girth))),
	])
}

/// The source's own landmarks in canonical metres, each optional (adapt.rs ownLandmarks).
#[derive(Clone, Debug, Default)]
pub struct Own {
	pub mouth: Option<V>,
	/// (centre, radii)
	pub head_ellipsoid: Option<(Option<V>, V)>,
	/// (ball, tip)
	pub sole: Option<(Option<f64>, Option<f64>)>,
}

/// `landmarksFor(ref, L, J, R, r, own)`: the rig landmarks (cm, world at bind, as x-bot-tpose.json has them). `l` = the
/// X Bot's landmarks (cm).
pub fn landmarks_for(rf: &Skeleton, l: &Value, j: &Named<V>, r_frames: &Named<M3>, r: &Ratios, own: Option<&Own>) -> Value {
	let h = rf.idx("Head").unwrap_or(0);
	let to_head = |p: V| apply(&tr(&rf.rest_world_rot[h]), sub(scale(p, 0.01), rf.rest_world_pos[h]));
	let carry = |p: V| scale(add(j.at("Head"), apply(&r_frames.at("Head"), scale(to_head(p), r.head))), CM);
	let v3 = |v: Option<&Value>| crate::v3::val::vec3(v).unwrap_or([f64::NAN; 3]);
	let ball = mean(&|s| j.at(&format!("{s}ToeBase"))[1]) * CM;
	let tip = mean(&|s| j.at(&format!("{s}Toe_End"))[1]) * CM - TIP_UP;
	let heel = [r4(4.5 * ((r.foot[0] + r.foot[1]) / 2.0)), 0.5];
	let le = l.get("headEllipsoid");
	let mouth = match own.and_then(|o| o.mouth) {
		Some(m) => scale(m, CM),
		None => carry(v3(l.get("mouth"))),
	};
	let head = match own.and_then(|o| o.head_ellipsoid.as_ref()) {
		Some((centre, radii)) => Value::obj(vec![("centre", arr(&scale(centre.unwrap_or([f64::NAN; 3]), CM))), ("radii", arr(&scale(*radii, CM)))]),
		None => Value::obj(vec![("centre", arr(&carry(v3(le.and_then(|e| e.get("centre")))))), ("radii", arr(&scale(v3(le.and_then(|e| e.get("radii"))), r.head)))]),
	};
	let own_sole = own.and_then(|o| o.sole);
	let sole_ball = match own_sole.and_then(|s| s.0) {
		Some(b) => b * CM,
		None => ball,
	};
	let sole_tip = match own_sole.and_then(|s| s.1) {
		Some(t) => t * CM,
		None => tip,
	};
	Value::obj(vec![
		("mouth", arr(&mouth)),
		("headEllipsoid", head),
		("headJoint", arr(&scale(j.at("Head"), CM))),
		("headTop", arr(&scale(j.at("HeadTop_End"), CM))),
		("sole", Value::obj(vec![("ball", Value::Num(r4(sole_ball))), ("tip", Value::Num(r4(sole_tip))), ("heel", arr(&heel))])),
		("scale", proportions(rf, j, r)),
	])
}
