//! Port of `src/motion3/skills/catch.js`. catchObject: a hand meets a flying thing where it can reach and gives with it.
//! The thing flies as a free entry does, objects.<id>.fall { at, v } from its pose at `at` (flight.js); the skill samples
//! that flight and picks the first frame its point is in front of the chest (FRONT m ahead, between the hips and the
//! head) and SHELL m from the catching shoulder, no earlier than the hand can get there from f0 (REACH frames). The open
//! hand arrives ARRIVE frames before it, the finger middles on the point (a fit on a world anchor there); the fingers
//! close and the carry takes it at that frame (fills: prop, grab, grasp). Then the hand gives with it: along the incoming
//! velocity by clamp(0.08 + 0.02 x mass x speed, 0.08, 0.15) m over ABSORB frames, slowing to a stop, and eases back.
//! side "both", or a thing over HEAVY kg, adds the left hand on its left side along the same path. A flight that never
//! comes within reach is refused, naming its nearest frame and point; a hand that comes too late misses: QA CATCH.
use super::book::skill_error;
use super::host::Ctx;
use super::reach_human::transport_keys;
use crate::v3::val::{arr, fields, num, num_text, r3v, stringify, to_fixed, vec3};
use cc_doc::json::Value;
use cc_doc::math as m;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, clamp, dot, len, norm, ry, scale, sub, V};

const SHELL: [f64; 2] = [0.35, 0.65];
const FRONT: f64 = 0.15;
const REACH: f64 = 10.0;
const LONG: f64 = 20.0;
const ARRIVE: f64 = 2.0;
const ABSORB: usize = 6;
const BACK: f64 = 8.0;
const HEAVY: f64 = 1.0;

fn n(x: f64) -> Value {
	Value::Num(x)
}

/// The shoulder of side s and the body's forward on the keyed root and yaw of state: (hips, shoulder, head, fwd).
fn body_at(ctx: &Ctx, s: &str) -> (V, V, V, V) {
	let hips = vec3(ctx.st("root").filter(|v| !v.is_null())).unwrap_or_else(|| ctx.rest("Hips"));
	let r = ry(num(ctx.st("yaw")).unwrap_or(0.0));
	let h0 = ctx.rest("Hips");
	(hips, add(hips, apply(&r, sub(ctx.rest(&format!("{s}Arm")), h0))), add(hips, apply(&r, sub(ctx.rest("Head"), h0))), apply(&r, [0.0, 0.0, 1.0]))
}

/// `catchObject({ object, side })`.
pub fn catch_object(ctx: &mut Ctx) -> Result<Value, String> {
	let tag = ctx.tag.clone();
	let id = crate::v3::val::text(ctx.arg("object"));
	let side = match ctx.arg("side").filter(|v| !v.is_null()) {
		None => "r".to_string(),
		Some(Value::Str(s)) if s == "r" || s == "both" => s.clone(),
		Some(v) => return Err(skill_error(&tag, &format!("args.side must be \"r\" or \"both\", got {}", stringify(Some(v))))),
	};
	let o = ctx.objects.get(&id).cloned();
	let fps = ctx.fps;
	let fall = match o.as_ref().and_then(|o| o.get("fall")) {
		Some(Value::Arr(a)) => a.first().cloned(),
		other => other.cloned(),
	};
	if !matches!(fall.as_ref().and_then(|f| f.get("v")), Some(Value::Arr(_))) {
		return Err(skill_error(&tag, &format!("args.object \"{id}\" must fly: objects.{id}.fall {{ at, v: [vx, vy, vz] }}")));
	}
	let fall = fall.unwrap();
	let (hips, shoulder, head, fwd) = body_at(ctx, "Right");
	let flight = Value::obj(vec![
		("spec", Value::obj(vec![("objects", Value::Obj(vec![(id.clone(), Value::obj(vec![("fall", o.as_ref().unwrap().get("fall").cloned().unwrap())]))])), ("fps", n(fps))])),
		("scene", ctx.scene.clone()),
		("timeMap", Value::Null),
	]);
	let at = |f: f64| ctx.host.free_pose_at(&flight, &id, f).unwrap_or([f64::NAN; 3]);
	// the first frame of the flight in front of the chest within the shell around the shoulder; else the nearest one
	let mut pick: Option<(f64, V)> = None;
	let mut near: Option<(f64, V, f64)> = None;
	let mut f = num(fall.get("at")).unwrap_or(f64::NAN) + 1.0;
	while f < ctx.frames {
		let p = at(f);
		let d = len(sub(p, shoulder));
		let ahead = dot(sub(p, hips), fwd);
		let off = 0f64.max(SHELL[0] - d).max(d - SHELL[1]).max(FRONT - ahead).max(hips[1] - 0.1 - p[1]).max(p[1] - head[1]);
		if near.is_none_or(|nr| off < nr.2) {
			near = Some((f, p, off));
		}
		if off == 0.0 {
			pick = Some((f, p));
			break;
		}
		f += 1.0;
	}
	let Some((pf, p)) = pick else {
		let (nf, np, noff) = near.unwrap_or((f64::NAN, [f64::NAN; 3], f64::NAN));
		return Err(skill_error(
			&tag,
			&format!(
				"{id} never comes within reach of the right hand (in front of the chest, {}-{} m from the shoulder): nearest at f{}, [{}], {} m out; move the body (standIdle at) or the throw",
				num_text(SHELL[0]),
				num_text(SHELL[1]),
				num_text(nf),
				r3v(np).iter().map(|x| num_text(*x)).collect::<Vec<_>>().join(", "),
				to_fixed(noff, 2)
			),
		));
	};
	// the hand needs REACH frames from f0: a later pick it would get to in time; else it comes late to where the thing was
	let contact = pf.max(ctx.f0 + REACH + ARRIVE);
	let incoming = scale(sub(at(pf), at(pf - 1.0)), fps);
	let speed = len(incoming);
	let mass = ctx.host.mass_of(&Value::obj(vec![("objects", ctx.objects.clone())]), ctx.scene, &id);
	// the give's first frame takes 24% of it (1 - (5/6)^1.5): a cubic's 42% of a 3 kg ball's 0.15 m jolted the hands
	let give = clamp(0.08 + 0.02 * mass * speed, 0.08, 0.15);
	let u = norm(incoming);
	let ease = |t: f64| 1.0 - m::pow(1.0 - t, 1.5);
	let mut path = vec![p];
	for i in 0..ABSORB {
		path.push(add(p, scale(u, give * ease((i + 1) as f64 / ABSORB as f64))));
	}
	path.push(add(p, scale(u, give * 0.4)));
	let start = ctx.f0.max(contact - ARRIVE - LONG);
	let both = side == "both" || mass > HEAVY;
	// the left hand (both hands, or a heavy thing) on its left side, its finger middles across the thing from the right's
	let objects = fields(ctx.scene.get("objects"));
	let radius = objects
		.iter()
		.filter(|(k, e)| *k == id || e.get("ancestors").and_then(Value::as_arr).is_some_and(|a| a.iter().any(|x| x.as_str() == Some(id.as_str()))))
		.map(|(_, e)| crate::v3::val::max_of(crate::v3::val::nums(e.get("half"))))
		.fold(0f64, f64::max);
	let left = apply(&ry(num(ctx.st("yaw")).unwrap_or(0.0)), [1.0, 0.0, 0.0]);
	let mut keys = Vec::new();
	let mut props = Value::Obj(Vec::new());
	let mut anchors = Value::Obj(Vec::new());
	let mut fits = Vec::new();
	let mut channels = Vec::new();
	let key = |f: f64, set: Value| Value::obj(vec![("f", n(f)), ("set", set)]);
	for k in if both { vec!["r", "l"] } else { vec!["r"] } {
		let s = if k == "l" { "Left" } else { "Right" };
		let prop = if k == "r" { format!("{id}Catch") } else { format!("{id}CatchL") };
		let off = if k == "r" { [0.0; 3] } else { scale(left, 2.0 * radius + 0.04) };
		let (armw, fg) = (format!("armw_{k}"), format!("fingers_{k}"));
		let fingers = |v: f64| {
			let mut f = ctx.st(&fg).cloned().filter(|x| matches!(x, Value::Obj(_))).unwrap_or(Value::Obj(Vec::new()));
			f.set("spherical", n(v));
			f
		};
		let (open, shut) = (fingers(0.0), fingers(1.0));
		// the finger middles (the prop's origin) on the point at the catch, then on each point of the give: world anchors
		// with a fit each, the weight handed from one to the next frame by frame
		let names: Vec<String> = (0..path.len()).map(|i| format!("{prop}{i}")).collect();
		let w = |i: usize| format!("w_{}_{k}", names[i]);
		let a0 = num(ctx.st(&armw)).unwrap_or(0.0);
		let armw0 = ctx.st(&armw).filter(|v| !v.is_null()).cloned().unwrap_or(n(0.0));
		// the elbow down and out (body axes), so it swings out round the side, not in across the body
		keys.push(key(
			start,
			Value::obj(vec![(armw.as_str(), armw0), (w(0).as_str(), n(0.0)), (fg.as_str(), open.clone()), (format!("elbow_{k}").as_str(), arr(&if k == "r" { [-1.0, -0.5, -0.5] } else { [1.0, -0.5, -0.5] }))]),
		));
		// the reach's early-peaked transport, the arm's weight ahead of the aim's (reach-human.rs; as reachGrip)
		for (f, t, ta) in transport_keys(contact - ARRIVE - start) {
			keys.push(key(start + f, Value::obj(vec![(w(0).as_str(), n(t)), (armw.as_str(), n(a0 + (1.0 - a0) * ta))])));
		}
		keys.push(key(contact - ARRIVE, Value::obj(vec![(armw.as_str(), n(1.0)), (w(0).as_str(), n(1.0)), (fg.as_str(), open.clone())])));
		keys.push(key(contact, Value::obj(vec![(w(0).as_str(), n(1.0)), (fg.as_str(), shut)])));
		for i in 1..path.len() {
			let absorb = i <= ABSORB;
			let f = if absorb { contact + i as f64 } else { contact + ABSORB as f64 + BACK };
			keys.push(key(if absorb { f - 1.0 } else { contact + ABSORB as f64 }, Value::obj(vec![(w(i - 1).as_str(), n(1.0)), (w(i).as_str(), n(0.0))])));
			keys.push(key(f, Value::obj(vec![(w(i - 1).as_str(), n(0.0)), (w(i).as_str(), n(1.0))])));
		}
		props.set(&prop, Value::obj(vec![("hand", Value::str(k)), ("origin", crate::v3::val::strs(&[format!("{s}HandIndex2"), format!("{s}HandMiddle2")])), ("points", Value::obj(vec![("fingers", arr(&[0.0, 0.0, 0.0]))]))]));
		for (i, nm) in names.iter().enumerate() {
			anchors.set(nm, Value::obj(vec![("kind", Value::str("world")), ("p", arr(&r3v(add(path[i], off))))]));
			fits.push(Value::obj(vec![("side", Value::str(k)), ("anchor", Value::str(nm)), ("effector", Value::obj(vec![("prop", Value::str(&prop)), ("point", Value::str("fingers"))]))]));
			channels.push(Value::str(w(i)));
		}
	}
	Ok(Value::obj(vec![
		("keys", Value::Arr(keys)),
		("end", n(contact + ABSORB as f64 + BACK)),
		("props", props),
		("anchors", anchors),
		("fits", Value::Arr(fits)),
		("channels", Value::Arr(channels)),
		("fills", Value::Obj(vec![(id.clone(), Value::obj(vec![("prop", Value::str(format!("{id}Catch"))), ("grab", n(contact)), ("grasp", Value::str("spherical"))]))])),
		(
			"catch",
			Value::obj(vec![
				("contact", n(contact)),
				("point", arr(&r3v(p))),
				("speed", n(m::round(speed * 100.0) / 100.0)),
				("give", n(m::round(give * 1000.0) / 1000.0)),
				("hands", n(if both { 2.0 } else { 1.0 })),
			]),
		),
	]))
}
