//! src/motion3/compiler/anchors.js: hand-target anchors and hand-held props.
//!
//! spec.anchors = { name: anchor }: world { p }, body { p } (root-relative, turned by the root yaw), bone { bone, offset },
//! segment { from, to, t, offset, reach } (slides toward `from` until the arm reaches), object { object, local } (a point
//! fixed to a scene object or group where it is at that frame), landmark { name }, prop { prop, point, offset } (a
//! point on a prop held by the other hand; off its carry, the point stays on that object: propOnCarry), person { person,
//! bone, offset } (another character's joint where its installed take has it).
//! spec.props = { name: { hand, origin: [bones], points: { name: [d, l, n] } } }: offsets along the palm axes (m).
use super::compile::{entries, spread, truthy, v3_js, v3_of, m3_of, with_field, Out};
use super::limbs::palm_axes;
use super::math::{add, apply, len, norm, ry, scale, sub, t, dot, V3};
use super::overlap::prop_key;
use super::pose::{side_name, Chans, Diag, PropPoints, Res};
use super::seam::{self, Now};
use super::skeleton::{bone_point, Skeleton, State};
use super::support_hold::support_at;
use super::vocab::grasp_points;
use crate::js::JsVal;
use crate::math as jm;

/// Shoulder to wrist with the arm straight (rest bone lengths), m.
pub fn arm_reach(sk: &Skeleton, k: &str) -> f64 {
	let side = side_name(k);
	let p = &sk.rest_world_pos;
	len(sub(p[sk.i(&format!("{side}ForeArm"))], p[sk.i(&format!("{side}Arm"))])) + len(sub(p[sk.i(&format!("{side}Hand"))], p[sk.i(&format!("{side}ForeArm"))]))
}

/// A joint by a name the spec gave: a missing one is the JS's TypeError.
fn joint(sk: &Skeleton, name: &JsVal) -> Res<usize> {
	let n = prop_key(name);
	sk.idx(&n).ok_or_else(|| format!("TypeError: Cannot read properties of undefined (joint \"{n}\")"))
}

/// Resolve a named anchor to a world point for the current (partial) frame state; `side` the hand it is a target for
/// while the compiler solves it, None for a reader of a solved frame. A body anchor's point inside the skin resolves
/// onto it with fix.self (ctx.keepOut).
pub fn resolve_anchor(out: &Out, name: &str, s: &State, diag: &Diag, c: &Chans, side: Option<&str>) -> Res<V3> {
	let a = out.ctx.spec.get("anchors").get(name).clone();
	if !truthy(&a) {
		return Err(format!("MOTION_SPEC_INVALID: unknown anchor \"{name}\""));
	}
	let p = anchor_point(out, &a, name, s, diag, c, side)?;
	if a.get("kind").str() == Some("body") {
		if let Some(wb) = &out.ctx.keep_out {
			let env = seam::env();
			let clear = env.hand_clear();
			let sk = &out.ctx.sk;
			let once = env.keep_out(wb, sk, s, p, clear).unwrap_or(p);
			return Ok(env.keep_out(wb, sk, s, once, clear).unwrap_or(once));
		}
	}
	Ok(p)
}

// pose.js solves the right arm, then the left
const ARMS: [&str; 2] = ["r", "l"];
fn arm_index(k: &str) -> i32 {
	ARMS.iter().position(|x| *x == k).map(|i| i as i32).unwrap_or(-1)
}

/// The pose { pos, R } an object anchor's `local` is in at frame diag.frame: where the object is then. The hand that
/// carries the object keeps the scene pose; the right hand cannot aim at what the left carries (refused).
pub fn object_frame(out: &Out, a: &JsVal, name: &str, s: &State, diag: &Diag, c: Option<&Chans>, side: Option<&str>) -> Res<JsVal> {
	let object = prop_key(a.get("object"));
	let f = diag.frame;
	let still = || -> Res<JsVal> {
		let fr = f.unwrap_or(f64::NAN);
		let r = out.resting_at(&object, fr)?;
		if !r.is_nullish() {
			return Ok(r);
		}
		if let Some(at) = out.objects_at(fr)? {
			let b = at.get(&object);
			if !b.is_nullish() {
				return Ok(b.clone());
			}
		}
		Ok(seam::env().group_of(&out.ctx.scene, &object))
	};
	let hand = match f {
		Some(fr) => out.object_hand(&object, fr)?,
		None => None,
	};
	if let (Some(sd), Some(h)) = (side, hand.as_deref()) {
		if arm_index(h) > arm_index(sd) {
			let hand_word = if h == "l" { "left" } else { "right" };
			return Err(format!("MOTION_SPEC_INVALID: anchor \"{name}\" is on \"{object}\", which the {hand_word} hand holds at f{}; the right arm is solved before the left, so the right hand cannot follow it. Carry \"{object}\" in the right hand (a right-hand prop) and put the left hand on it, or give the right hand another anchor", jm::num_str(f.unwrap_or(f64::NAN))));
		}
	}
	let pose = match f {
		Some(fr) if !(hand.is_some() && hand.as_deref() == side) => nested(out, name, &object, fr, || out.object_pose(&object, fr, Some(&Now { s, diag: Some(diag), c })))?,
		_ => still()?,
	};
	if !truthy(&pose) {
		return Err(format!("MOTION_SPEC_INVALID: anchor \"{name}\" names unknown object \"{object}\""));
	}
	Ok(pose)
}

// Reading an object may solve another frame, whose hands read objects again; a deeper chain than MAX_NEST is a loop.
const MAX_NEST: usize = 16;
pub fn nested<T>(out: &Out, name: &str, object: &str, f: f64, read: impl FnOnce() -> Res<T>) -> Res<T> {
	let nest = &out.ctx.nest;
	if nest.get() >= MAX_NEST {
		return Err(format!("MOTION_SPEC_INVALID: anchor \"{name}\" on \"{object}\" at f{} reads a pose that needs this frame solved again (an anchor and carry loop); anchor the hand on a point that does not ride on the hand it moves", jm::num_str(f)));
	}
	nest.set(nest.get() + 1);
	let r = read();
	nest.set(nest.get() - 1);
	r
}

fn offset_of(a: &JsVal) -> V3 {
	v3_of(a.get("offset")).unwrap_or([0.0, 0.0, 0.0])
}
/// x ?? d for a number field.
fn num_or(v: &JsVal, d: f64) -> f64 {
	match v {
		JsVal::Undef | JsVal::Null => d,
		x => x.num().unwrap_or(f64::NAN),
	}
}
/// A pose's { pos, R } read off a JS value.
fn pose_pr(p: &JsVal) -> (V3, super::math::M3) {
	(v3_of(p.get("pos")).unwrap_or([f64::NAN; 3]), m3_of(p.get("R")).unwrap_or([[f64::NAN; 3]; 3]))
}

#[allow(clippy::too_many_arguments)]
fn anchor_point(out: &Out, a: &JsVal, name: &str, s: &State, diag: &Diag, c: &Chans, side: Option<&str>) -> Res<V3> {
	let sk = &out.ctx.sk;
	let kind = a.get("kind").str().unwrap_or("");
	match kind {
		"world" => Ok(v3_of(a.get("p")).unwrap_or([f64::NAN; 3])),
		"body" => Ok(add(c.v3_or("root", s.p[sk.i("Hips")]), apply(&ry(c.or("yaw", 0.0)), v3_of(a.get("p")).unwrap_or([f64::NAN; 3])))),
		"bone" => Ok(add(s.p[joint(sk, a.get("bone"))?], offset_of(a))),
		"segment" => {
			let pa = s.p[joint(sk, a.get("from"))?];
			let pb = s.p[joint(sk, a.get("to"))?];
			let off = offset_of(a);
			let at = |tt: f64| add(add(pa, scale(sub(pb, pa), tt)), off);
			if !truthy(a.get("reach")) {
				return Ok(at(num_or(a.get("t"), 0.5)));
			}
			let reach = prop_key(a.get("reach"));
			let sh = s.p[sk.i(&format!("{}Arm", side_name(&reach)))];
			let r = 0.95 * arm_reach(sk, &reach);
			let t_min = num_or(a.get("tMin"), 0.15);
			let mut tt = num_or(a.get("t"), 0.45);
			while tt >= t_min {
				if len(sub(at(tt), sh)) <= r {
					return Ok(at(tt));
				}
				tt -= 0.01;
			}
			Ok(at(t_min))
		}
		"object" => {
			if truthy(a.get("grasp")) && matches!(a.get("local"), JsVal::Undef) {
				let w = anchor_socket(out, name, s, diag, Some(c), side)?;
				return Ok(v3_of(w.get("p")).unwrap_or([f64::NAN; 3]));
			}
			let o = object_frame(out, a, name, s, diag, Some(c), side)?;
			let (pos, r) = pose_pr(&o);
			Ok(add(pos, apply(&r, v3_of(a.get("local")).unwrap_or([0.0, 0.0, 0.0]))))
		}
		"landmark" => {
			let lname = prop_key(a.get("name"));
			match sk.landmarks.point(&lname) {
				Some(local) => Ok(bone_point(s, sk.i("Head"), local)),
				None => Err(format!("MOTION_SPEC_INVALID: unknown landmark \"{lname}\"")),
			}
		}
		"prop" => {
			let (prop, point) = (prop_key(a.get("prop")), prop_key(a.get("point")));
			let p = match prop_on_carry(out, a, name, diag.frame)? {
				Some(p) => Some(p),
				None => diag.prop(&prop, &point),
			};
			match p {
				Some(p) => Ok(add(p, offset_of(a))),
				None => Err(format!("MOTION_SPEC_INVALID: anchor \"{name}\" needs prop {prop}.{point}, which is held by an arm solved later")),
			}
		}
		"person" => {
			let env = seam::env();
			match env.person_joint(&out.ctx.scene, a.get("person"), a.get("bone"), diag.frame.unwrap_or(0.0)) {
				Some(p) => Ok(add(p, offset_of(a))),
				None => Err(format!(
					"MOTION_SPEC_INVALID: anchor \"{name}\" names person \"{}\" bone \"{}\", which the scene does not have (people: {})",
					prop_key(a.get("person")),
					prop_key(a.get("bone")),
					env.people_list(&out.ctx.scene)
				)),
			}
		}
		_ => Err(format!("MOTION_SPEC_INVALID: anchor \"{name}\" has unknown kind \"{}\"", prop_key(a.get("kind")))),
	}
}

/// A point of a prop on a hand that carries an object, at a frame that hand does not hold it: where the point sits on
/// the object at the grab (or the release) nearest in time, carried with the object. None when no carry of that hand
/// applies (the palm's point is used).
fn prop_on_carry(out: &Out, a: &JsVal, name: &str, f: Option<f64>) -> Res<Option<V3>> {
	let spec = &out.ctx.spec;
	let hand = spec.get("props").get(&prop_key(a.get("prop"))).get("hand").clone();
	let Some(f) = f else { return Ok(None) };
	if !truthy(&hand) {
		return Ok(None);
	}
	let env = seam::env();
	let mut pick: Option<(String, f64)> = None;
	for (id, o) in entries(spec.get("objects")) {
		if !env.is_carried(&o) || spec.get("props").get(&prop_key(o.get("prop"))).get("hand") != &hand {
			continue;
		}
		let (grab, release) = out.carry_span(&o);
		if f >= grab && f <= release {
			return Ok(None);
		}
		let at = if f < grab { grab } else { release };
		if pick.as_ref().map(|p| (f - at).abs() < (f - p.1).abs()).unwrap_or(true) {
			pick = Some((id, at));
		}
	}
	let Some((pid, pat)) = pick else { return Ok(None) };
	let (prop, point) = (prop_key(a.get("prop")), prop_key(a.get("point")));
	let there = nested(out, name, &pid, pat, || match out.solved_at(pat)? {
		Some(fr) => Ok(fr.diag.prop(&prop, &point)),
		None => Err("TypeError: Cannot read properties of undefined (reading 'diag')".to_string()),
	})?;
	let was = out.object_pose(&pid, pat, None)?;
	let now = out.object_pose(&pid, f, None)?;
	match there {
		Some(there) if truthy(&was) && truthy(&now) => {
			let (wp, wr) = pose_pr(&was);
			let (np, nr) = pose_pr(&now);
			Ok(Some(add(np, apply(&nr, apply(&t(&wr), sub(there, wp))))))
		}
		_ => Ok(None),
	}
}

/// The socket an object anchor with `grasp` takes the hand by, in world space on its object's pose that frame:
/// { p, axis?, from?, thumb? }, p the anchor's point. Picked once per compile (ctx.sockets); an object with no socket
/// gives the bare point.
pub fn anchor_socket(out: &Out, name: &str, s: &State, diag: &Diag, c: Option<&Chans>, side: Option<&str>) -> Res<JsVal> {
	let ctx = &out.ctx;
	let env = seam::env();
	let a = ctx.spec.get("anchors").get(name).clone();
	let object = prop_key(a.get("object"));
	let pose_of = |id: &str| object_frame(out, &with_field(&a, "object", JsVal::Str(id.to_string())), name, s, diag, c, side);
	if a.get("grasp").str() == Some("support") && truthy(ctx.scene.get("objects").get(&object).get("half")) {
		let pose_at = |id: &str, frame: Option<f64>| -> Res<JsVal> {
			let mut d = diag.clone();
			d.frame = frame;
			object_frame(out, &with_field(&a, "object", JsVal::Str(id.to_string())), name, s, &d, c, side)
		};
		return support_at(out, name, &a, s, diag, side, &pose_at, c);
	}
	let local = match v3_of(a.get("local")) {
		Some(l) if truthy(a.get("local")) => {
			let (pos, r) = pose_pr(&pose_of(&object)?);
			Some(add(pos, apply(&r, l)))
		}
		_ => None,
	};
	let anchor_joint = || s.p[ctx.sk.i(&side.map(|k| format!("{}Arm", side_name(k))).unwrap_or_else(|| "Hips".into()))];
	if !ctx.sockets.borrow().contains_key(name) {
		let near = local.unwrap_or_else(anchor_joint);
		let pick = if truthy(a.get("socket")) {
			let k = env.socket_named(&ctx.scene, &object, a.get("socket"));
			if k.is_nullish() {
				None
			} else {
				Some(k)
			}
		} else {
			let mut all: Vec<(JsVal, f64)> = Vec::new();
			for k in env.sockets_of(&ctx.scene, &object) {
				let owner = prop_key(k.get("owner"));
				let d = env.socket_distance(&env.socket_world(&k, &pose_of(&owner)?), near);
				all.push((k, d));
			}
			all.sort_by(|x, y| (x.1 - y.1).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
			all.into_iter().next().map(|x| x.0)
		};
		ctx.sockets.borrow_mut().insert(name.to_string(), pick);
	}
	let sock = ctx.sockets.borrow().get(name).cloned().flatten();
	let mut w = match &sock {
		Some(k) => env.socket_world(k, &pose_of(&prop_key(k.get("owner")))?),
		None => {
			let p = match local {
				Some(l) => l,
				None => v3_of(pose_of(&object)?.get("pos")).unwrap_or([f64::NAN; 3]),
			};
			JsVal::object(vec![("p".into(), v3_js(p))])
		}
	};
	if let Some(k) = sock.as_ref().filter(|k| truthy(k.get("rim"))) {
		let owner_pose = pose_of(&prop_key(k.get("owner")))?;
		w = rim_hold(out, name, side, &owner_pose, &w, local.unwrap_or_else(anchor_joint));
	} else if let Some(l) = local {
		w = with_field(&w, "p", v3_js(l));
	} else if truthy(w.get("axis")) && w.get("radius").num().is_some_and(|r| r > 0.0) {
		// a thick body (a cup) holds its axis further off the finger middles than the grasp's point does: the point
		// moves out from the axis toward the hand's shoulder by the difference
		let inset = grasp_points(a.get("grasp").str().unwrap_or("")).map(|g| g[2]).unwrap_or(0.0).abs();
		let out_by = w.get("radius").num().unwrap() - inset;
		let sh = s.p[ctx.sk.i(&format!("{}Arm", side.map(side_name).unwrap_or("Right")))];
		let wp = v3_of(w.get("p")).unwrap_or([f64::NAN; 3]);
		let axis = v3_of(w.get("axis")).unwrap_or([f64::NAN; 3]);
		let v = sub(sh, wp);
		let across = sub(v, scale(axis, dot(v, axis)));
		if out_by > 1e-4 && len(across) > 1e-6 {
			w = with_field(&w, "p", v3_js(add(wp, scale(norm(across), out_by))));
		}
	}
	// a socket with neither an axis nor a side (a box, a wall): the palm faces against the face of the body nearest the point
	if !truthy(w.get("axis")) && !truthy(w.get("from")) {
		let mut boxes = Vec::new();
		for id in env.parts_of(&ctx.scene, &object) {
			let half = ctx.scene.get("objects").get(&id).get("half").clone();
			boxes.push(with_field(&pose_of(&id)?, "half", half));
		}
		let wp = v3_of(w.get("p")).unwrap_or([f64::NAN; 3]);
		w = with_field(&w, "from", env.face_from(&boxes, wp));
	}
	Ok(w)
}

/// A rim socket held by hand `side`: the rim point nearest q the first time it is asked, kept in the rim's own axes.
fn rim_hold(out: &Out, name: &str, side: Option<&str>, pose: &JsVal, w: &JsVal, q: V3) -> JsVal {
	let env = seam::env();
	let rims = &out.ctx.rims;
	// asked with no hand (a contact check, a goal): the spot a hand already holds
	let held = if side.is_some() { None } else { rims.borrow().iter().map(|(k, _)| k.clone()).find(|k| k.starts_with(&format!("{name}|")) && !k.ends_with('|')) };
	let key = held.unwrap_or_else(|| format!("{name}|{}", side.unwrap_or("")));
	let have = rims.borrow().iter().any(|(k, _)| *k == key);
	if !have {
		let (rp, raxis) = env.rim_point(w, q);
		let (pos, r) = pose_pr(pose);
		let back = |v: V3| apply(&t(&r), v);
		rims.borrow_mut().push((key.clone(), (back(sub(rp, pos)), back(raxis))));
	}
	let (at, axis) = rims.borrow().iter().find(|(k, _)| *k == key).map(|(_, v)| *v).unwrap();
	env.socket_world(&JsVal::object(vec![("at".into(), v3_js(at)), ("axis".into(), v3_js(axis))]), pose)
}

/// Points of every prop held by hand k, in world space, written to diag.props.
pub fn measure_props(out: &Out, k: &str, s: &State, diag: &mut Diag) {
	let sk = &out.ctx.sk;
	for (name, prop) in entries(out.ctx.spec.get("props")) {
		if prop.get("hand").str() != Some(k) {
			continue;
		}
		let ax = palm_axes(sk, s, side_name(k));
		let origin_bones = prop.get("origin").arr().unwrap_or(&[]);
		let sum = origin_bones.iter().fold([0.0, 0.0, 0.0], |acc, b| add(acc, sk.idx(&prop_key(b)).map(|j| s.p[j]).unwrap_or([f64::NAN; 3])));
		let origin = scale(sum, 1.0 / origin_bones.len() as f64);
		let mut points = Vec::new();
		for (pn, v) in entries(prop.get("points")) {
			let [d, l, n] = v3_of(&v).unwrap_or([f64::NAN; 3]);
			points.push((pn, add(origin, add(scale(ax.d, d), add(scale(ax.l, l), scale(ax.n, n))))));
		}
		diag.set_prop(&name, PropPoints { points, origin, axes: ax });
	}
}

/// { ...pose, half } of a body, for the readers that measure against boxes.
pub fn with_half(pose: &JsVal, half: &JsVal) -> JsVal {
	spread(pose, &JsVal::object(vec![("half".into(), half.clone())]))
}
