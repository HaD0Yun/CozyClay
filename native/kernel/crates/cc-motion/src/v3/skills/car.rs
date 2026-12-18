//! Port of `src/motion3/skills/car.js`. Car skills, extracted from the car-exit fixture. The choreography is written in
//! the template car's frame: the car centred on the origin facing +Z, its driver door on +X, seat base at y 0.4. The
//! skills place it from the scene: the seat gives the car's position and yaw, the door gives the hinge, side "r" mirrors
//! everything. Tuned on the X Bot: seated heights are the template's, standing heights follow the rig.
use super::book::{identity_frame, place_channel, place_dir, scene_box, skill_error, swap_side, yaw_of, Frame, KeyBook};
use super::host::Ctx;
use crate::v3::val::{arr, m3, num_text, stringify, strs, text, vec3};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, ry, sub, V};

const SEAT_REF: V = [0.54, 0.4, -0.075];
const FLOOR: f64 = 0.4;
const X_HIPS: f64 = 1.0427487182617188;

fn n(x: f64) -> Value {
	Value::Num(x)
}
fn set(fields: Vec<(&str, Value)>) -> Value {
	Value::obj(fields)
}

/// Seat, door and handle ids from args ({ car: "Car" } fills the template's names).
struct Ids {
	seat: Option<String>,
	seat_back: Option<String>,
	door: Option<String>,
	handle: Option<String>,
	wheel: Option<String>,
}

fn car_ids(args: &Value, side: &str) -> Ids {
	let car = args.get("car").filter(|v| !v.is_null());
	let pick = |k: &str, suffix: &str| match args.get(k).filter(|v| !v.is_null()) {
		Some(v) => Some(text(Some(v))),
		// `car && \`${car}...\``: a car that is falsy names nothing
		None => car.filter(|c| crate::v3::val::truthy_ref(c)).map(|c| format!("{}{suffix}", text(Some(c)))),
	};
	Ids {
		seat: pick("seat", "_Seat_Driver"),
		seat_back: pick("seatBack", "_Seat_Driver_Back"),
		door: pick("door", &format!("_Door_{}", side.to_uppercase())),
		handle: pick("handle", "_Door_Handle"),
		wheel: pick("wheel", "_Steering_Wheel"),
	}
}

/// The template-to-scene frame for a car whose driver seat is `seat`.
fn car_frame(ctx: &Ctx, seat: Option<&str>, side: &str) -> Result<Frame, String> {
	let b = scene_box(ctx, "seat", seat)?;
	let pos = vec3(b.get("pos")).unwrap_or([f64::NAN; 3]);
	if (pos[1] - FLOOR).abs() > 0.05 {
		return Err(skill_error(&ctx.tag, &format!("seat \"{}\" stands at y {}; the car skills are tuned for a seat base at y {} (a car on the ground)", seat.unwrap_or("undefined"), num_text(pos[1]), num_text(FLOOR))));
	}
	let mut fr = identity_frame();
	fr.yaw = yaw_of(&m3(b.get("R")).unwrap_or([[f64::NAN; 3]; 3]));
	fr.mirror = side == "r";
	let o = sub(pos, apply(&ry(fr.yaw), if fr.mirror { [-SEAT_REF[0], SEAT_REF[1], SEAT_REF[2]] } else { SEAT_REF }));
	fr.origin = [o[0], 0.0, o[2]];
	fr.names = vec![("lthigh".into(), "rthigh".into()), ("rthigh".into(), "lthigh".into())];
	Ok(fr)
}

/// The hands on the thighs, pushing to stand up; letting go as the thighs turn under them, the palms and forearms
/// sweep a few centimetres into them for a few frames (the open case of fix/self.js: it moves wrists, not palms); the
/// hands, both on the thighs over knees close together, touch.
fn thigh_contact() -> Vec<Value> {
	[("hand", "thigh*", 0.07), ("farm", "thigh*", 0.07), ("hand", "hips", 0.07), ("farm", "hips", 0.07), ("hand_l", "hand_r", 0.035)]
		.iter()
		.map(|(part, object, depth)| set(vec![("part", Value::str(*part)), ("object", Value::str(*object)), ("depth", n(*depth))]))
		.collect()
}

fn allow(part: &str, object: &str, depth: f64) -> Value {
	set(vec![("part", Value::str(part)), ("object", Value::str(object)), ("depth", n(depth))])
}

/// rigHeights(sk): A the rig's ankle height, H(y) a template hips height moved by the rig's hips over the X Bot's.
struct Heights {
	a: f64,
	hips: f64,
}
impl Heights {
	fn h(&self, y: f64) -> f64 {
		y + (self.hips - X_HIPS)
	}
}
fn rig_heights(ctx: &Ctx) -> Heights {
	Heights { a: ctx.rest("LeftFoot")[1], hips: ctx.rest("Hips")[1] }
}

/// `sitInSeat({ car | seat (+ seatBack, wheel), offset = [0, 0.17, 0.02], floor })`: seated, hands forward at the wheel.
pub fn sit_in_seat(ctx: &mut Ctx) -> Result<Value, String> {
	let ids = car_ids(&ctx.args, "l");
	let b = scene_box(ctx, "seat", ids.seat.as_deref())?;
	let hts = rig_heights(ctx);
	let br = m3(b.get("R")).unwrap_or([[f64::NAN; 3]; 3]);
	let pos = vec3(b.get("pos")).unwrap_or([f64::NAN; 3]);
	let half = vec3(b.get("half")).unwrap_or([f64::NAN; 3]);
	let y = yaw_of(&br);
	let turn = |v: V| apply(&ry(y), v);
	let off = match ctx.arg("offset").filter(|v| !v.is_null()) {
		Some(v) => vec3(Some(v)).unwrap_or([f64::NAN; 3]),
		None => [0.0, 0.17, 0.02],
	};
	let floor = match ctx.arg("floor").filter(|v| !v.is_null()) {
		Some(v) => v.as_f64().unwrap_or(f64::NAN),
		None => pos[1],
	};
	let root = add(add(pos, apply(&br, [0.0, 2.0 * half[1], 0.0])), turn(off));
	let foot = |x: f64| {
		let mut p = add(root, turn([x, 0.0, 0.452]));
		p[1] = floor + hts.a;
		arr(&p)
	};
	let hand = |x: f64| arr(&add(root, turn([x, 0.348, 0.324])));
	let s = set(vec![
		("root", arr(&root)),
		("yaw", n(y)),
		("pitch", n(0.0)),
		("spine_pitch", n(-12.0)),
		("spine_yaw", n(0.0)),
		("spine_roll", n(0.0)),
		("head_yaw", n(0.0)),
		("head_pitch", n(10.0)),
		("foot_l", foot(0.17)),
		("foot_r", foot(-0.17)),
		("fyaw_l", n(y)),
		("fyaw_r", n(y)),
		("fpitch_l", n(0.0)),
		("fpitch_r", n(0.0)),
		("knee_l", arr(&[0.15, 0.2, 1.0])),
		("knee_r", arr(&[-0.15, 0.2, 1.0])),
		("armw_l", n(1.0)),
		("armw_r", n(1.0)),
		("hand_l", hand(0.22)),
		("hand_r", hand(-0.22)),
		("elbow_l", arr(&[0.6, -1.0, -0.3])),
		("elbow_r", arr(&[-0.6, -1.0, -0.3])),
		("aswing_l", n(0.0)),
		("aswing_r", n(0.0)),
		("abend_l", n(0.0)),
		("abend_r", n(0.0)),
		("wtwist_l", n(0.0)),
		("wtwist_r", n(0.0)),
		("wflex_l", n(0.0)),
		("wflex_r", n(0.0)),
	]);
	let seat = ids.seat.clone().unwrap_or_default();
	let mut allows = vec![allow("torso_lo", &seat, 0.04), allow("hips", &seat, 0.04), allow("thigh", &seat, 0.045)];
	if let Some(back) = ids.seat_back.as_deref().filter(|b| !b.is_empty() && ctx.object(b).is_some()) {
		allows.push(allow("torso", back, 0.03));
	}
	if let Some(wheel) = ids.wheel.as_deref().filter(|w| !w.is_empty() && ctx.object(w).is_some()) {
		allows.push(allow("hand", wheel, 0.05));
	}
	Ok(set(vec![
		("keys", Value::Arr(vec![super::book::key(ctx.f0, s)])),
		("checks", set(vec![("supports", Value::Arr(vec![set(vec![("object", Value::str(&seat)), ("part", Value::str("hips")), ("tol", n(0.04))])])), ("allow", Value::Arr(allows))])),
		("end", n(ctx.f0)),
	]))
}

/// `exitCar({ car | seat+door+handle, side = "l", channel = "door" })`: reach the inner handle, pull and push the door,
/// let it swing open, swivel, legs out, stand up with the hands on the thighs, two steps away; ends at f0 + 246 standing
/// on a walk start stance heading car yaw + 125.
pub fn exit_car(ctx: &mut Ctx) -> Result<Value, String> {
	let side = match ctx.arg("side").filter(|v| !v.is_null()) {
		None => "l".to_string(),
		Some(Value::Str(s)) if s == "l" || s == "r" => s.clone(),
		Some(v) => return Err(skill_error(&ctx.tag, &format!("args.side must be \"l\" or \"r\", got {}", stringify(Some(v))))),
	};
	let ids = car_ids(&ctx.args, &side);
	let mut fr = car_frame(ctx, ids.seat.as_deref(), &side)?;
	let ch = match ctx.arg("channel").filter(|v| !v.is_null()) {
		Some(v) => text(Some(v)),
		None => "door".to_string(),
	};
	for (arg, id) in [("door", ids.door.as_deref()), ("handle", ids.handle.as_deref())] {
		scene_box(ctx, arg, id)?;
	}
	fr.negate.push(ch.clone());
	let defaults = set(vec![(ch.as_str(), n(0.0)), ("w_handle_l", n(0.0)), ("w_lthigh_l", n(0.0)), ("w_rthigh_r", n(0.0)), ("fingers_l", set(vec![("grip", n(0.0)), ("fist", n(0.0))]))]);
	let hts = rig_heights(ctx);
	let door = ctx.object(ids.door.as_deref().unwrap()).cloned().unwrap();
	let mirror = fr.mirror;
	let mut state = std::mem::replace(&mut ctx.state, Value::Null);
	let mut fresh = Value::Obj(Vec::new());
	for (c, v) in defaults.as_obj().unwrap() {
		if state.get(&place_channel(&fr, c)).is_none() {
			fresh.set(c, v.clone());
		}
	}
	let mut k = KeyBook::new(&mut state, ctx.f0, fr.clone());
	if !fresh.as_obj().unwrap().is_empty() {
		k.at(0.0, fresh);
	}
	choreography(&mut k, &ch, &hts);
	let keys = std::mem::take(&mut k.keys);
	drop(k);
	ctx.state = state;
	let dhalf = vec3(door.get("half")).unwrap_or([f64::NAN; 3]);
	let hx = (if mirror { -1.0 } else { 1.0 }) * dhalf[0];
	let hinge = set(vec![
		("pivot", arr(&add(vec3(door.get("pos")).unwrap_or([f64::NAN; 3]), apply(&m3(door.get("R")).unwrap_or([[f64::NAN; 3]; 3]), [hx, 0.0, dhalf[2]])))),
		("axis", arr(&[0.0, 1.0, 0.0])),
		("channel", Value::str(&ch)),
	]);
	let l = |s: &str| if mirror { swap_side(s) } else { s.to_string() };
	let nm = |s: &str| if mirror { if s == "lthigh" { "rthigh" } else if s == "rthigh" { "lthigh" } else { s } } else { s }.to_string();
	let seg = |s: &str, reach: &str| {
		set(vec![
			("kind", Value::str("segment")),
			("from", Value::str(l(&format!("{s}UpLeg")))),
			("to", Value::str(l(&format!("{s}Leg")))),
			("t", n(0.45)),
			("tMin", n(0.15)),
			("offset", arr(&[0.0, 0.07, 0.0])),
			("reach", Value::str(if mirror { if reach == "l" { "r" } else { "l" } } else { reach })),
		])
	};
	let hand = if mirror { "r" } else { "l" };
	let (door_id, handle_id) = (ids.door.clone().unwrap(), ids.handle.clone().unwrap());
	let mut objects = Value::Obj(Vec::new());
	objects.set(&door_id, hinge.clone());
	objects.set(&handle_id, hinge);
	let mut anchors = Value::obj(vec![("handle", set(vec![("kind", Value::str("object")), ("object", Value::str(&handle_id)), ("local", arr(&place_dir(&fr, [-0.005, 0.015, 0.0])))]))]);
	anchors.set(&nm("lthigh"), seg("Left", "l"));
	anchors.set(&nm("rthigh"), seg("Right", "r"));
	let mut allows = vec![allow("hand", &door_id, 0.03), allow("hand", &handle_id, 0.04)];
	allows.extend(thigh_contact());
	Ok(set(vec![
		("keys", Value::Arr(keys)),
		("objects", objects),
		("anchors", anchors),
		("props", set(vec![("grip", set(vec![("hand", Value::str(hand)), ("origin", strs(&[l("LeftHandIndex2"), l("LeftHandMiddle2")])), ("points", set(vec![("fingers", arr(&[0.0, 0.0, 0.0]))]))]))])),
		("fits", Value::Arr(vec![set(vec![("side", Value::str(hand)), ("anchor", Value::str("handle")), ("effector", set(vec![("prop", Value::str("grip")), ("point", Value::str("fingers"))]))])])),
		(
			"checks",
			set(vec![
				(
					"contacts",
					Value::Arr(vec![set(vec![
						("name", Value::str("fingers on the door handle")),
						("point", Value::str("prop:grip.fingers")),
						("target", Value::str("anchor:handle")),
						("tol", n(0.04)),
						("when", Value::str(format!("w_handle_{hand}"))),
					])]),
				),
				// the hands rest on the thighs and push on them to stand up: a contact the body check allows (qa/body-checks.js)
				("allow", Value::Arr(allows)),
			]),
		),
		("end", n(ctx.f0 + 246.0)),
	]))
}

fn p(x: f64, y: f64, z: f64) -> Value {
	arr(&[x, y, z])
}
fn fist(grip: f64, fist: f64) -> Value {
	set(vec![("grip", n(grip)), ("fist", n(fist))])
}

fn choreography(k: &mut KeyBook, door: &str, hts: &Heights) {
	let a = hts.a;
	let h = |y: f64| hts.h(y);
	// 1. reach for the inner handle, pull, push the door a little (f12-50)
	k.hold(12.0, &["w_handle_l", "fingers_l", "head_yaw", "spine_yaw", "spine_roll", "elbow_l", "hand_l"]);
	k.at(32.0, set(vec![("w_handle_l", n(1.0)), ("fingers_l", fist(1.0, 0.0)), ("head_yaw", n(35.0)), ("spine_yaw", n(10.0)), ("spine_roll", n(-8.0)), ("elbow_l", p(0.3, -1.0, -0.6)), ("hand_l", p(1.0, 0.96, 0.06))]));
	k.hold(32.0, &[door]);
	k.at(38.0, set(vec![(door, n(-3.0))]));
	k.at(50.0, set(vec![(door, n(-10.0)), ("spine_roll", n(-16.0)), ("spine_yaw", n(14.0))]));
	// 2. let go (the door holds still), then it swings open; hands rest on the thighs (f54-84)
	k.hold(54.0, &["w_handle_l", "fingers_l", "w_lthigh_l", "elbow_l", door]);
	k.at(66.0, set(vec![("w_handle_l", n(0.0)), ("fingers_l", fist(0.0, 0.0)), (door, n(-10.0))]));
	k.at(70.0, set(vec![("w_lthigh_l", n(1.0)), ("elbow_l", p(0.5, -0.3, -1.0)), ("spine_roll", n(-3.0)), ("spine_yaw", n(6.0))]));
	k.at(84.0, set(vec![(door, n(-68.0)), ("head_yaw", n(40.0))]));
	k.hold(64.0, &["w_rthigh_r", "elbow_r", "spine_pitch"]);
	k.at(80.0, set(vec![("w_rthigh_r", n(1.0)), ("elbow_r", p(-0.5, -0.3, -1.0)), ("spine_roll", n(0.0)), ("spine_yaw", n(0.0)), ("spine_pitch", n(0.0))]));
	// 3. swivel; the left leg goes out over the sill and down to the ground (f84-118)
	k.hold(84.0, &["yaw", "root", "foot_l", "foot_r", "fyaw_l", "fyaw_r", "knee_l", "knee_r"]);
	k.at(92.0, set(vec![("foot_r", p(0.4, FLOOR + a + 0.03, 0.36)), ("fyaw_r", n(15.0))]));
	k.at(97.0, set(vec![("foot_l", p(0.96, FLOOR + 0.22, 0.32)), ("fyaw_l", n(40.0)), ("knee_l", p(0.5, 0.4, 1.0)), ("yaw", n(30.0)), ("root", p(0.64, 0.915, -0.06))]));
	k.at(101.0, set(vec![("foot_r", p(0.56, FLOOR + a, 0.34)), ("fyaw_r", n(35.0))]));
	k.at(105.0, set(vec![("foot_l", p(1.18, FLOOR + 0.1, 0.1)), ("fyaw_l", n(60.0))]));
	k.at(116.0, set(vec![("foot_l", p(1.28, a, -0.12)), ("fyaw_l", n(75.0)), ("knee_l", p(0.4, 0.5, 1.0)), ("yaw", n(62.0)), ("root", p(0.82, 0.9, -0.06)), ("head_yaw", n(20.0)), ("knee_r", p(0.1, 0.6, 1.0)), ("spine_pitch", n(10.0))]));
	// 4. right leg out (f120-144)
	k.hold(120.0, &["foot_r", "fyaw_r"]);
	k.at(129.0, set(vec![("foot_r", p(0.94, FLOOR + 0.24, 0.36)), ("fyaw_r", n(65.0)), ("knee_r", p(0.0, 0.5, 1.0)), ("yaw", n(80.0)), ("root", p(0.86, 0.9, -0.03))]));
	k.at(135.0, set(vec![("foot_r", p(1.18, FLOOR + 0.1, 0.26)), ("fyaw_r", n(85.0))]));
	k.hold(142.0, &["foot_l", "fyaw_l"]);
	k.at(144.0, set(vec![("foot_r", p(1.29, a, 0.22)), ("fyaw_r", n(90.0)), ("knee_r", p(-0.1, 0.4, 1.0)), ("yaw", n(90.0)), ("root", p(0.88, 0.9, 0.02)), ("head_yaw", n(0.0)), ("knee_l", p(0.1, 0.4, 1.0)), ("spine_pitch", n(16.0))]));
	// 5. lean the weight over the feet with the hands pushing on the thighs, stand up (f144-196)
	k.hold(144.0, &["head_pitch", "pitch", "elbow_l", "elbow_r"]);
	k.at(152.0, set(vec![("spine_pitch", n(28.0)), ("head_pitch", n(-8.0)), ("root", p(0.91, 0.9, 0.02)), ("elbow_l", p(0.6, -0.2, -1.0)), ("elbow_r", p(-0.6, -0.2, -1.0))]));
	k.at(162.0, set(vec![("spine_pitch", n(50.0)), ("pitch", n(22.0)), ("head_pitch", n(-36.0)), ("root", p(0.99, 0.91, 0.02))]));
	k.at(174.0, set(vec![("root", p(1.09, 0.96, 0.02)), ("spine_pitch", n(36.0)), ("pitch", n(12.0)), ("head_pitch", n(-24.0))]));
	k.hold(166.0, &["armw_l", "armw_r"]);
	k.at(186.0, set(vec![("root", p(1.19, h(1.0), 0.02)), ("spine_pitch", n(12.0)), ("pitch", n(3.0)), ("head_pitch", n(-8.0)), ("armw_l", n(0.0)), ("armw_r", n(0.0))]));
	k.hold(187.0, &["w_lthigh_l", "w_rthigh_r"]);
	k.at(190.0, set(vec![("w_lthigh_l", n(0.0)), ("w_rthigh_r", n(0.0))]));
	k.at(196.0, set(vec![("root", p(1.21, h(1.005), 0.02)), ("spine_pitch", n(0.0)), ("pitch", n(0.0)), ("head_pitch", n(0.0))]));
	// 6. two steps away from the car with a weight shift (f196-246), onto the walk's start stance
	k.at(205.0, set(vec![("root", p(1.26, h(0.985), 0.165))]));
	k.hold(208.0, &["foot_l", "fyaw_l"]);
	k.at(212.0, set(vec![("root", p(1.3, h(0.985), 0.16))]));
	k.at(214.0, set(vec![("foot_l", p(1.4, a + 0.06, -0.12))]));
	k.at(220.0, set(vec![("foot_l", p(1.535, a, -0.132)), ("fyaw_l", n(110.0)), ("root", p(1.38, h(0.98), 0.05))]));
	k.at(230.0, set(vec![("root", p(1.5, h(0.975), -0.08))]));
	k.hold(232.0, &["foot_r", "fyaw_r"]);
	k.at(236.0, set(vec![("root", p(1.52, h(0.975), -0.085))]));
	k.at(239.0, set(vec![("foot_r", p(1.53, a + 0.07, 0.09))]));
	k.at(246.0, set(vec![("foot_r", p(1.765, a, -0.048)), ("fyaw_r", n(125.0)), ("yaw", n(110.0)), ("root", p(1.62, h(0.98), -0.08))]));
}
