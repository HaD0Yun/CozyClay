//! Port of `src/motion3/skills/smoke-kit.js`. smokeCigarette from any posture, and dressed with kits.
//!   args.kit = { cig, lighter, exhale? }: the kit roots object.createKit made ride the props cig and lighter at the
//!   grip (at/along pin the root to the palm), and their lit parts switch with the skill's channels. A part is found by
//!   what it is, not by its name: under the cigarette a glowing body and a light (the ember: ember_vis, level ember) and
//!   an effect (the tip smoke: ember_vis); under the lighter a glowing body (the flame) and a light (flame_vis).
//!   exhale is the exhale kit's root (or any effect): it follows the mouth, facing forward, and shows while the exhale
//!   channel is on.
//!   squat: with the hips keyed low before f0 the cigarette rests over the right knee, not beside the hip where the
//!   thigh is, and the hand leaves (and comes back to) the lips straight ahead first (anchor mouthOut).
use super::book::skill_error;
use super::host::Ctx;
use crate::v3::val::{arr, fields, num, stringify, vec3};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, len, ry, scale, sub, V};
use cc_pose::m::motion3_compiler_skeleton::bone_point_typed;

const KIT_FIELDS: [&str; 3] = ["cig", "lighter", "exhale"];
/// Below this share of the rig's standing hips height the pose before f0 is a squat.
const SQUAT_HIPS: f64 = 0.7;
/// The resting cigarette hand over the right knee, from the knee joint in the body frame (m): out, up, forward.
const OVER_KNEE: V = [-0.05, 0.07, 0.1];
/// A knee farther than this share of the arm's length from the shoulder: the hand rests on the thigh short of it.
const REST_REACH: f64 = 0.88;
/// Where the hand goes first from the lips in a squat: this far straight ahead of the mouth (m, body frame).
const OUT_AHEAD: f64 = 0.2;
/// A squat's side pocket from the root (body frame, the left side; m): out, up, ahead.
const SIDE_POCKET: V = [0.245, 0.08, 0.02];
/// The pockets on the standing body (body frame: left +x), where the hands fetch the kit.
pub const POCKET_L: V = [0.13, -0.035, 0.08];
pub const POCKET_R: V = [-0.13, -0.035, 0.08];
/// How deep a kit may sit in the thigh its pocket is on, and in the hip over it.
const POCKET_DEPTH_CIG: f64 = 0.03;
const POCKET_DEPTH_LIGHTER: f64 = 0.045;
/// Squatting, the kit comes out of a side pocket past the fat leg capsules the scene check reads.
const SQUAT_POCKET: f64 = 0.07;
/// ...and the hand in a side pocket touches the thigh and the hip that deep (m).
const POCKET_TOUCH: f64 = 0.04;

/// [id, entry, body] of every record under group `root` in a motion scene (bodies and box-less records).
fn parts_under<'s>(scene: &'s Value, root: &str) -> Vec<(&'s str, &'s Value, bool)> {
	fields(scene.get("objects"))
		.iter()
		.map(|(id, o)| (id.as_str(), o, true))
		.chain(fields(scene.get("others")).iter().map(|(id, o)| (id.as_str(), o, false)))
		.filter(|(_, o, _)| o.get("ancestors").and_then(Value::as_arr).is_some_and(|a| a.iter().any(|x| x.as_str() == Some(root))))
		.collect()
}

fn root_of(ctx: &Ctx, kit: &Value, role: &str) -> Result<String, String> {
	match kit.get(role) {
		Some(Value::Str(id)) if ctx.host.is_group(ctx.scene, id) => Ok(id.clone()),
		other => {
			let k = if role == "cig" { "cigarette" } else { "lighter" };
			Err(skill_error(&ctx.tag, &format!("args.kit.{role} {} is not a group in the scene; object.createKit {{ kit: \"{k}\" }} answers its rootId", stringify(other))))
		}
	}
}

/// The frames kitObjects places: { cig, lit, unlit } and whether the squat pockets are used.
pub struct KitAt {
	pub cig: f64,
	pub lit: f64,
	pub unlit: f64,
	pub squat: bool,
}

/// `kitObjects(ctx, at)`: the spec.objects entries args.kit asks for and the pocket allowances (None without a kit).
pub fn kit_objects(ctx: &Ctx, at: &KitAt) -> Result<Option<(Value, Vec<Value>)>, String> {
	let Some(kit) = ctx.arg("kit") else { return Ok(None) };
	if !matches!(kit, Value::Obj(_)) {
		return Err(skill_error(&ctx.tag, &format!("args.kit must be {{ cig, lighter, exhale? }} (kit root ids), got {}", stringify(Some(kit)))));
	}
	for (f, _) in fields(Some(kit)) {
		if !KIT_FIELDS.contains(&f.as_str()) {
			return Err(skill_error(&ctx.tag, &format!("args.kit has unknown field \"{f}\"; fields: {}", KIT_FIELDS.join(", "))));
		}
	}
	let cig = root_of(ctx, kit, "cig")?;
	let lighter = root_of(ctx, kit, "lighter")?;
	let n = Value::Num;
	let mut objects = Value::Obj(Vec::new());
	objects.set(&cig, Value::obj(vec![("prop", Value::str("cig")), ("grab", n(at.cig)), ("at", arr(&[0.0, 0.0, 0.0])), ("along", arr(&[0.0, 0.0, 1.0])), ("visible", Value::str("cig_vis"))]));
	objects.set(&lighter, Value::obj(vec![("prop", Value::str("lighter")), ("grab", n(at.lit)), ("release", n(at.unlit)), ("at", arr(&[0.0, 0.0, 0.0])), ("along", arr(&[0.0, 1.0, 0.0])), ("visible", Value::str("lit_vis"))]));
	let renderer = |o: &Value| o.get("renderer").and_then(Value::as_str).map(str::to_string);
	for (id, o, body) in parts_under(ctx.scene, &cig) {
		if (body && crate::v3::val::truthy(o.get("glow"))) || (!body && renderer(o).as_deref() == Some("light")) {
			objects.set(id, Value::obj(vec![("visible", Value::str("ember_vis")), ("level", Value::str("ember"))]));
		} else if !body && renderer(o).as_deref() == Some("effect") {
			objects.set(id, Value::obj(vec![("visible", Value::str("ember_vis"))]));
		}
	}
	for (id, o, body) in parts_under(ctx.scene, &lighter) {
		if (body && crate::v3::val::truthy(o.get("glow"))) || (!body && renderer(o).as_deref() == Some("light")) {
			objects.set(id, Value::obj(vec![("visible", Value::str("flame_vis"))]));
		}
	}
	if let Some(exhale) = kit.get("exhale") {
		let known = match exhale {
			Value::Str(e) => ctx.scene.get("others").and_then(|o| o.get(e)).is_some_and(crate::v3::val::truthy_ref) || ctx.object(e).is_some_and(crate::v3::val::truthy_ref) || ctx.host.is_group(ctx.scene, e),
			_ => false,
		};
		if !known {
			return Err(skill_error(&ctx.tag, &format!("args.kit.exhale {} is not a scene object; object.createKit {{ kit: \"exhale\" }} answers its rootId (it follows the mouth)", stringify(Some(exhale)))));
		}
		// the exhale emitter's entry: at the lips, its +Y (the puff) along the face, shown while breathing out
		objects.set(exhale.as_str().unwrap(), Value::obj(vec![("follow", Value::str("landmark:mouth")), ("aim", Value::str("face")), ("visible", Value::str("exhale"))]));
	}
	let deep = |d: f64| if at.squat { SQUAT_POCKET } else { d };
	let mut allow: Vec<(String, String, f64)> = vec![
		("thigh_r".into(), cig.clone(), deep(POCKET_DEPTH_CIG)),
		("thigh_l".into(), lighter.clone(), deep(POCKET_DEPTH_LIGHTER)),
		("hips".into(), cig.clone(), deep(POCKET_DEPTH_CIG)),
		("hips".into(), lighter.clone(), deep(POCKET_DEPTH_LIGHTER)),
	];
	if at.squat {
		allow.push(("shin".into(), cig.clone(), SQUAT_POCKET));
		allow.push(("shin".into(), lighter.clone(), SQUAT_POCKET));
		// the hands in the side pockets brush the thigh and the hip (qa/body-checks.js)
		allow.push(("hand_l".into(), "thigh_l".into(), POCKET_TOUCH));
		allow.push(("hand_r".into(), "thigh_r".into(), POCKET_TOUCH));
		allow.push(("hand".into(), "hips".into(), POCKET_TOUCH));
	}
	let allow = allow.into_iter().map(|(part, object, depth)| Value::obj(vec![("part", Value::str(part)), ("object", Value::str(object)), ("depth", n(depth))])).collect();
	Ok(Some((objects, allow)))
}

/// squatAnchors' answer (body frame, m).
pub struct Squat {
	pub hold: V,
	pub mouth_out: V,
	pub lpocket: V,
	pub rpocket: V,
}

/// `squatAnchors(ctx)`: for a squat keyed before f0, the body-frame anchors: the resting hand over the right knee, the
/// point the hand leaves the lips toward, and the side pockets; None when the pose is not a squat.
pub fn squat_anchors(ctx: &Ctx) -> Option<Squat> {
	let root = vec3(ctx.st("root")).unwrap_or([f64::NAN; 3]);
	if !(root[1] < SQUAT_HIPS * ctx.rest("Hips")[1]) {
		return None;
	}
	let sk = ctx.sk;
	let s = ctx.host.pose(sk, &ctx.state);
	let at = |nm: &str| sk.idx(nm).and_then(|i| s.p[i]).unwrap_or([f64::NAN; 3]);
	let yaw = num(ctx.st("yaw").filter(|v| !v.is_null())).unwrap_or(0.0);
	let shoulder = at("RightArm");
	let body = |p: V| apply(&ry(-yaw), sub(p, root));
	let arm = len(sub(ctx.rest("RightForeArm"), ctx.rest("RightArm"))) + len(sub(ctx.rest("RightHand"), ctx.rest("RightForeArm")));
	let over = add(at("RightLeg"), apply(&ry(yaw), OVER_KNEE));
	let far = len(sub(over, shoulder));
	let hold = body(if far > REST_REACH * arm { add(shoulder, scale(sub(over, shoulder), REST_REACH * arm / far)) } else { over });
	let head = sk.idx("Head").unwrap_or(0);
	let out = add(body(bone_point_typed(&s, head, sk.landmarks.mouth)), [0.0, 0.0, OUT_AHEAD]);
	// squatting, the front pockets fold into the hip crease under the thighs: with fix.self (smoke.rs) the hands go to
	// the side pockets, SIDE_POCKET from the root (body frame), kept off the skin (the hand comes in from the side)
	let pocket = |sg: f64| {
		let p = add(root, apply(&ry(yaw), [sg * SIDE_POCKET[0], SIDE_POCKET[1], SIDE_POCKET[2]]));
		body(ctx.host.keep_out_hand(sk, &s, p))
	};
	let r3 = |p: V| p.map(|v| cc_doc::math::round(v * 1000.0) / 1000.0);
	Some(Squat { hold: r3(hold), mouth_out: r3(out), lpocket: r3(pocket(1.0)), rpocket: r3(pocket(-1.0)) })
}
