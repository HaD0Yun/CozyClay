//! Port of `src/motion3/skills/smoke.js`. smokeCigarette, extracted from the car-exit fixture: the right hand takes a
//! cigarette from the right pocket to the lips, the left hand brings a lighter from the left pocket under the tip,
//! lights it, puts it back; exhale, look around, a second drag, hold until `until`. Everything is body-relative
//! (pockets, holding point) or measured (mouth), so it works wherever the character stands, and from any pose keyed
//! before f0 (a squat): the head turns from its own pitch, the right arm's poles lean with the torso (pitch +
//! spine_pitch), and a squat rests the hand over the knee (smoke_kit.rs). Channels exhale (1 while breathing out) and
//! ember (the tip's level: 0.6 idle, 2 on a drag) drive kits; args.kit binds them. It runs 265 frames from f0
//! (f0..f0+264); a shorter span down to 75% of that (199 frames) paces every beat to fit.
use super::book::{identity_frame, skill_error, KeyBook};
use super::host::Ctx;
use super::smoke_kit::{kit_objects, squat_anchors, KitAt, POCKET_L, POCKET_R};
use crate::v3::val::{arr, num, num_text, to_fixed};
use cc_doc::json::Value;
use cc_doc::math as m;
use cc_pose::m::motion3_compiler_math::r3::{apply, rx, V};

// Wrist twist / flex per hand pose (degrees), found by sweeping them against the QA checks.
const TW_M: f64 = 40.0;
const FX_M: f64 = 0.0;
const TW_H: f64 = 0.0;
const FX_H: f64 = 10.0;
const TW_L: f64 = -80.0;
const FX_L: f64 = -50.0;
// with fix.self on, the wrist at the mouth bends toward the back of the hand (15 deg standing, 20 squatting over the
// leaning chest): with the filter on the lips that brings the forearm off the chest
const FX_M_SELF: f64 = 15.0;
const FX_M_SQUAT: f64 = 20.0;
const EL_MOUTH_R: V = [0.4, -1.0, 0.6];
const EL_HOLD_R: V = [-0.4, -1.0, -0.3];
const EL_LIGHT_L: V = [0.9, -0.6, 0.3];
const ALL: [&str; 25] = [
	"armw_r", "armw_l", "w_rpocket_r", "w_lpocket_l", "w_hold_r", "w_mouth_r", "w_flame_l", "elbow_r", "elbow_l", "wtwist_r", "wflex_r", "wtwist_l", "wflex_l", "head_pitch", "head_yaw", "spine_pitch", "root", "fingers_l", "fingers_r", "cig_vis",
	"lit_vis", "flame_vis", "ember_vis", "exhale", "ember",
];
/// The last key at its own pace is f0 + NOMINAL; a span down to PACE_MIN of it is paced to fit.
const NOMINAL: f64 = 264.0;
const PACE_MIN: f64 = 0.75;

fn n(x: f64) -> Value {
	Value::Num(x)
}
fn set(f: Vec<(&str, Value)>) -> Value {
	Value::obj(f)
}
/// motion.compile takes only the timeline rate, so seconds in a refusal are at 24 fps.
fn secs(x: f64) -> String {
	to_fixed(x / 24.0, 1)
}
/// The lighting brings the hands together: the lighter's hand under the cigarette's, touching it (qa/body-checks.js).
fn lighting() -> Vec<Value> {
	[("hand_l", "hand_r", 0.045), ("hand_r", "hand_l", 0.045), ("farm_r", "hand_l", 0.02), ("hand_l", "farm_r", 0.02)]
		.iter()
		.map(|(p, o, d)| set(vec![("part", Value::str(*p)), ("object", Value::str(*o)), ("depth", n(*d))]))
		.collect()
}
fn defaults() -> Value {
	let fz = |a: &str, b: &str| set(vec![(a, n(0.0)), (b, n(0.0))]);
	set(vec![
		("armw_r", n(0.0)),
		("armw_l", n(0.0)),
		("w_rpocket_r", n(0.0)),
		("w_lpocket_l", n(0.0)),
		("w_hold_r", n(0.0)),
		("w_mouth_r", n(0.0)),
		("w_flame_l", n(0.0)),
		("elbow_r", arr(&[-0.5, -0.4, -1.0])),
		("elbow_l", arr(&[0.5, -0.4, -1.0])),
		("wtwist_r", n(0.0)),
		("wflex_r", n(0.0)),
		("wtwist_l", n(0.0)),
		("wflex_l", n(0.0)),
		("head_pitch", n(0.0)),
		("head_yaw", n(0.0)),
		("spine_pitch", n(0.0)),
		("fingers_l", fz("grip", "fist")),
		("fingers_r", set(vec![("cigarette", n(0.0))])),
		("cig_vis", n(0.0)),
		("lit_vis", n(0.0)),
		("flame_vis", n(0.0)),
		("ember_vis", n(0.0)),
		("exhale", n(0.0)),
		("ember", n(0.0)),
	])
}

/// `smokeCigarette({ until, kit })`.
pub fn smoke_cigarette(ctx: &mut Ctx) -> Result<Value, String> {
	let min_span = m::ceil(NOMINAL * PACE_MIN);
	// by default it holds to the last frame (or ends with its own motion while frames is "auto"); a span short of
	// NOMINAL down to MIN_SPAN is paced, a shorter one refused with what it needs
	let until_arg = ctx.arg("until").cloned();
	let until = match &until_arg {
		Some(v) if !v.is_null() => v.as_f64().unwrap_or(f64::NAN),
		_ => {
			if ctx.auto {
				ctx.f0 + NOMINAL
			} else {
				ctx.frames - 1.0
			}
		}
	};
	let span = until - ctx.f0;
	if span < min_span {
		let tail = if until_arg.is_none() { format!("so set frames >= {} or frames: \"auto\"", num_text(ctx.f0 + min_span + 1.0)) } else { format!("so set args.until >= {}", num_text(ctx.f0 + min_span)) };
		return Err(skill_error(
			&ctx.tag,
			&format!(
				"needs frames f{}..f{} at least: {} frames, {} s at 24 fps, paced {} ({} frames, {} s, at its own pace); it has f{}..f{}, {tail}",
				num_text(ctx.f0),
				num_text(ctx.f0 + min_span),
				num_text(min_span + 1.0),
				secs(min_span + 1.0),
				num_text(PACE_MIN),
				num_text(NOMINAL + 1.0),
				secs(NOMINAL + 1.0),
				num_text(ctx.f0),
				num_text(until)
			),
		));
	}
	if !matches!(ctx.st("root"), Some(Value::Arr(_))) {
		return Err(skill_error(&ctx.tag, "needs a pose keyed before f0 (root): standing or squatting"));
	}
	for (c, v) in defaults().as_obj().unwrap() {
		if ctx.state.get(c).is_none() {
			ctx.state.set(c, v.clone());
		}
	}
	ctx.state.set("head_yaw", n(0.0));
	// the pose before f0 stays: the head pitches from its own angle, the right arm's poles lean with the torso
	let head0 = num(ctx.st("head_pitch")).unwrap_or(f64::NAN);
	let lean = num(ctx.st("pitch").filter(|v| !v.is_null())).unwrap_or(0.0) + num(ctx.st("spine_pitch")).unwrap_or(f64::NAN);
	let hh = |v: f64| n(v + head0);
	let lean_on = lean != 0.0 && !lean.is_nan();
	let el_mouth = arr(&if lean_on { apply(&rx(lean), EL_MOUTH_R) } else { EL_MOUTH_R });
	let el_hold = arr(&if lean_on { apply(&rx(lean), EL_HOLD_R) } else { EL_HOLD_R });
	let squat = squat_anchors(ctx);
	let self_fix = ctx.self_fix;
	let fx_m = if self_fix {
		if squat.is_some() {
			FX_M_SQUAT
		} else {
			FX_M_SELF
		}
	} else {
		FX_M
	};
	if squat.is_some() {
		ctx.state.set("w_mouthOut_r", n(0.0));
	}
	// a short span scales every beat's frame by `pace` (>= 0.75): rounding keeps the keys in order, and a gap of 2 frames
	// or more stays at least 1, so each switch still happens with the hand where the contacts and appear checks want it
	let pace = if span < NOMINAL { span / NOMINAL } else { 1.0 };
	let t = |f: f64| m::round(f * pace);
	let root0 = ctx.st("root").cloned().unwrap();
	let yaw = num(ctx.st("yaw").filter(|v| !v.is_null())).unwrap_or(0.0);
	let is_squat = squat.is_some();
	let mut state = std::mem::replace(&mut ctx.state, Value::Null);
	let mut k = KeyBook::new(&mut state, ctx.f0, identity_frame());
	if pace != 1.0 {
		k.pace = Some(pace);
	}
	let with_out = |names: &[&'static str]| {
		let mut v = names.to_vec();
		if is_squat {
			v.push("w_mouthOut_r");
		}
		v
	};
	// The hand from the lips to the rest over f0+a..f0+b, and back; in a squat through mouthOut (smoke_kit.rs).
	let raise = |k: &mut KeyBook, a: f64, b: f64| {
		k.hold(a, &with_out(&["w_mouth_r", "w_hold_r", "wtwist_r", "wflex_r", "elbow_r", "head_pitch", "root"]));
		if is_squat {
			k.at(m::round((a + b) / 2.0), set(vec![("w_hold_r", n(0.0)), ("w_mouthOut_r", n(1.0)), ("w_mouth_r", n(0.0))]));
		}
		let mut s = set(vec![("w_mouth_r", n(1.0)), ("w_hold_r", n(0.0))]);
		if is_squat {
			s.set("w_mouthOut_r", n(0.0));
		}
		for (c, v) in [("wtwist_r", n(TW_M)), ("wflex_r", n(fx_m)), ("elbow_r", el_mouth.clone()), ("head_pitch", hh(6.0)), ("root", root0.clone())] {
			s.set(c, v);
		}
		k.at(b, s);
	};
	let lower = |k: &mut KeyBook, a: f64, b: f64| {
		k.hold(a, &with_out(&["w_mouth_r", "w_hold_r", "wtwist_r", "wflex_r", "elbow_r", "head_pitch"]));
		if is_squat {
			k.at(m::round((a + b) / 2.0), set(vec![("w_mouth_r", n(0.0)), ("w_mouthOut_r", n(1.0)), ("w_hold_r", n(0.0))]));
		}
		let mut s = set(vec![("w_mouth_r", n(0.0)), ("w_hold_r", n(1.0))]);
		if is_squat {
			s.set("w_mouthOut_r", n(0.0));
		}
		for (c, v) in [("wtwist_r", n(TW_H)), ("wflex_r", n(FX_H)), ("elbow_r", el_hold.clone()), ("head_pitch", hh(0.0))] {
			s.set(c, v);
		}
		k.at(b, s);
	};
	k.hold(0.0, &ALL);
	// right hand: pocket -> the cigarette appears -> mouth
	k.at(2.0, set(vec![("w_rpocket_r", n(1.0)), ("elbow_r", arr(&[-0.5, -0.4, -1.0]))]));
	k.hold(6.0, &["armw_r", "w_rpocket_r", "elbow_r", "fingers_r"]);
	k.at(20.0, set(vec![("armw_r", n(1.0))]));
	k.at(28.0, set(vec![("fingers_r", set(vec![("cigarette", n(1.0))]))]));
	k.step(28.0, "cig_vis", n(1.0));
	k.hold(36.0, &["w_rpocket_r", "w_mouth_r", "wtwist_r", "wflex_r", "elbow_r", "head_pitch"]);
	k.at(58.0, set(vec![("w_rpocket_r", n(0.0)), ("w_mouth_r", n(1.0)), ("wtwist_r", n(TW_M)), ("wflex_r", n(fx_m)), ("elbow_r", el_mouth.clone()), ("head_pitch", hh(6.0))]));
	// left hand: pocket -> the lighter appears -> under the cigarette tip
	k.at(2.0, set(vec![("w_lpocket_l", n(1.0)), ("elbow_l", arr(&[0.5, -0.4, -1.0]))]));
	k.hold(12.0, &["armw_l", "w_lpocket_l", "elbow_l", "fingers_l"]);
	k.at(26.0, set(vec![("armw_l", n(1.0))]));
	k.at(34.0, set(vec![("fingers_l", set(vec![("grip", n(0.0)), ("fist", n(1.0))]))]));
	k.step(35.0, "lit_vis", n(1.0));
	k.hold(44.0, &["w_lpocket_l", "w_flame_l", "wtwist_l", "wflex_l", "elbow_l"]);
	// Leave the folded thigh before turning the palm and elbow toward the cigarette.
	if is_squat && self_fix {
		k.hold(52.0, &["wtwist_l", "wflex_l", "elbow_l"]);
	}
	k.at(60.0, set(vec![("w_lpocket_l", n(0.0)), ("w_flame_l", n(1.0)), ("wtwist_l", n(TW_L)), ("wflex_l", n(FX_L)), ("elbow_l", arr(&EL_LIGHT_L))]));
	// light it: flame on, the ember appears, inhale
	k.step(63.0, "flame_vis", n(1.0));
	k.step(73.0, "ember_vis", n(1.0));
	k.step(79.0, "flame_vis", n(0.0));
	// the ember catches, glows up while she draws (f80-f90, f200-f212) and settles to 0.6; she breathes out twice
	k.step(73.0, "ember", n(1.0));
	k.at(80.0, set(vec![("ember", n(2.0))]));
	k.hold(90.0, &["ember"]);
	k.at(104.0, set(vec![("ember", n(0.6))]));
	k.hold(194.0, &["ember"]);
	k.at(200.0, set(vec![("ember", n(2.0))]));
	k.hold(212.0, &["ember"]);
	k.at(224.0, set(vec![("ember", n(0.6))]));
	k.step(116.0, "exhale", n(1.0));
	k.step(138.0, "exhale", n(0.0));
	k.step(238.0, "exhale", n(1.0));
	k.step(260.0, "exhale", n(0.0));
	// the left hand puts the lighter back and drops
	k.hold(80.0, &["w_flame_l", "w_lpocket_l", "wtwist_l", "wflex_l", "elbow_l"]);
	// a squat brings the lighter back to the pocket a little slower; with fix.self to the side pocket slower still
	let back = if is_squat && self_fix { 8.0 } else { 0.0 };
	k.at(
		if back != 0.0 { 96.0 + back } else if is_squat { 100.0 } else { 96.0 },
		set(vec![("w_flame_l", n(0.0)), ("w_lpocket_l", n(1.0)), ("wtwist_l", n(0.0)), ("wflex_l", n(0.0)), ("elbow_l", arr(&[0.5, -0.4, -1.0]))]),
	);
	k.hold(101.0 + back, &["fingers_l"]);
	k.step(102.0 + back, "lit_vis", n(0.0));
	k.hold(104.0 + back, &["armw_l", "w_lpocket_l"]);
	k.at(112.0, set(vec![("fingers_l", set(vec![("grip", n(0.0)), ("fist", n(0.0))]))]));
	k.at(120.0, set(vec![("armw_l", n(0.0)), ("w_lpocket_l", n(1.0))]));
	k.at(123.0, set(vec![("w_lpocket_l", n(0.0))]));
	// the right hand lowers to the holding position; exhale with the head up
	lower(&mut k, 92.0, 114.0);
	k.at(124.0, set(vec![("head_pitch", hh(-14.0))]));
	k.at(140.0, set(vec![("head_pitch", hh(0.0))]));
	// idle: weight onto the left leg, look around
	let lv = [m::cos(yaw * m::PI / 180.0), 0.0, -m::sin(yaw * m::PI / 180.0)];
	k.hold(120.0, &["root", "head_yaw"]);
	let r0 = crate::v3::val::nums(Some(&root0));
	let moved: Vec<f64> = r0.iter().enumerate().map(|(i, v)| v + 0.03 * lv.get(i).copied().unwrap_or(f64::NAN) - if i == 1 { 0.005 } else { 0.0 }).collect();
	k.at(146.0, set(vec![("root", arr(&moved)), ("head_yaw", n(-22.0))]));
	k.at(168.0, set(vec![("head_yaw", n(0.0))]));
	// second drag
	raise(&mut k, 170.0, 194.0);
	lower(&mut k, 212.0, 236.0);
	k.at(246.0, set(vec![("head_pitch", hh(-14.0))]));
	k.at(264.0, set(vec![("head_pitch", hh(0.0))]));
	k.hold_raw(span, &with_out(&ALL));
	let keys = std::mem::take(&mut k.keys);
	drop(k);
	ctx.state = state;
	let side = is_squat && self_fix;
	let kit = kit_objects(ctx, &KitAt { cig: ctx.f0 + t(28.0), lit: ctx.f0 + t(35.0), unlit: ctx.f0 + t(if side { 110.0 } else { 102.0 }), squat: side })?;
	let body = |p: V| set(vec![("kind", Value::str("body")), ("p", arr(&p))]);
	let mut anchors = set(vec![
		("lpocket", body(match &squat {
			Some(s) if self_fix => s.lpocket,
			_ => POCKET_L,
		})),
		("rpocket", body(match &squat {
			Some(s) if self_fix => s.rpocket,
			_ => POCKET_R,
		})),
		("hold", body(squat.as_ref().map(|s| s.hold).unwrap_or([-0.24, 0.03, 0.06]))),
	]);
	if let Some(s) = &squat {
		anchors.set("mouthOut", body(s.mouth_out));
	}
	anchors.set("mouth", set(vec![("kind", Value::str("landmark")), ("name", Value::str("mouth"))]));
	anchors.set("flame", set(vec![("kind", Value::str("prop")), ("prop", Value::str("cig")), ("point", Value::str("tip")), ("offset", arr(&[0.0, -0.02, 0.0]))]));
	let mut allow = kit.as_ref().map(|k| k.1.clone()).unwrap_or_default();
	allow.extend(lighting());
	let s = |x: &str| Value::str(x);
	let mut out = set(vec![("keys", Value::Arr(keys)), ("end", n(until))]);
	if pace < 1.0 {
		out.set("paced", n(m::floor(pace * 100.0) / 100.0));
	}
	out.set("channels", crate::v3::val::strs(&["exhale", "ember"]));
	if let Some((objects, _)) = kit {
		out.set("objects", objects);
	}
	out.set("anchors", anchors);
	out.set(
		"props",
		set(vec![
			("cig", set(vec![("hand", s("r")), ("origin", crate::v3::val::strs(&["RightHandIndex2", "RightHandMiddle2"])), ("points", set(vec![("filter", arr(&[0.0, 0.0, -0.026])), ("tip", arr(&[0.0, 0.0, 0.058]))]))])),
			("lighter", set(vec![("hand", s("l")), ("origin", crate::v3::val::strs(&["LeftHand", "LeftHandMiddle1"])), ("points", set(vec![("body", arr(&[0.01, 0.0, 0.0])), ("flame", arr(&[0.01, 0.036, 0.0]))]))])),
		]),
	);
	let eff = |prop: &str, point: &str| set(vec![("prop", s(prop)), ("point", s(point))]);
	out.set("fits", Value::Arr(vec![set(vec![("side", s("r")), ("anchor", s("mouth")), ("effector", eff("cig", "filter"))]), set(vec![("side", s("l")), ("anchor", s("flame")), ("effector", eff("lighter", "flame"))])]));
	out.set(
		"checks",
		set(vec![
			(
				"contacts",
				Value::Arr(vec![
					set(vec![("name", s("filter on the lips")), ("point", s("prop:cig.filter")), ("target", s("anchor:mouth")), ("tol", n(0.01)), ("when", s("w_mouth_r"))]),
					set(vec![("name", s("flame under the cigarette tip")), ("point", s("prop:lighter.flame")), ("target", s("anchor:flame")), ("tol", n(0.01)), ("when", s("flame_vis"))]),
				]),
			),
			(
				"orient",
				Value::Arr(vec![
					set(vec![("name", s("lit end points away from the face")), ("from", s("prop:cig.filter")), ("to", s("prop:cig.tip")), ("along", s("face")), ("minCos", n(0.64)), ("when", s("w_mouth_r"))]),
					set(vec![("name", s("lighter upright")), ("from", s("prop:lighter.body")), ("to", s("prop:lighter.flame")), ("along", s("up")), ("minCos", n(0.85)), ("when", s("flame_vis"))]),
				]),
			),
			("below", Value::Arr(vec![set(vec![("name", s("no chicken-wing elbow")), ("joint", s("RightForeArm")), ("ref", s("RightArm")), ("min", n(0.08)), ("when", s("w_mouth_r"))])])),
			(
				"appear",
				Value::Arr(vec![
					set(vec![("name", s("cigarette from the right pocket")), ("channel", s("cig_vis")), ("joint", s("RightHand")), ("anchor", s("rpocket")), ("tol", n(0.035))]),
					set(vec![("name", s("lighter from the left pocket")), ("channel", s("lit_vis")), ("joint", s("LeftHand")), ("anchor", s("lpocket")), ("tol", n(0.035))]),
				]),
			),
			("mouthPoints", crate::v3::val::strs(&["cig.filter"])),
			("allow", Value::Arr(allow)),
		]),
	);
	Ok(out)
}
