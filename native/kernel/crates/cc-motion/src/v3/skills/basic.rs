//! Port of `src/motion3/skills/basic.js`. Basic skills: stand, walk, reach-and-grip. Each reads the channel state the
//! earlier keys leave at its f0 and returns keys plus whatever anchors, props, fits and checks it needs.
use super::book::{identity_frame, key, skill_error, KeyBook};
use super::host::Ctx;
use super::info::walk_end;
use super::reach_human::{early_transport, gaze_at, head_keyed, holds_open, transport_keys, CLOSE, GAZE};
use super::stance::{clear_stance, reach_stance};
use super::walk_fit::{fit_to, r2, walk_end_at, xz_text, REACH_TOL};
use crate::v3::val::{arr, fields, finite, m3, max_of, num, num_text, nums, stringify, strs, text, vec3};
use cc_doc::json::Value;
use cc_doc::math as m;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, mat_from_quat, ry, V};
use cc_pose::m::motion3_compiler_skeleton::rig_scale_typed;

/// Frames after a reachGrip's release within which the spec's own armw key counts as taking the arm again (half a second).
const RETAKE: f64 = 12.0;
/// A support hold's let-go: the share of the release that moves the hand off, and the share the weights stay on through.
const LETGO_OFF: f64 = 0.5;
const LETGO_HOLD: f64 = 0.5;
const LETGO_FALL: f64 = 1.0;
const LETGO_FMIN: f64 = 1.0;

/// `args.x ?? fallback` for a number arg.
fn or(v: Option<&Value>, fallback: f64) -> f64 {
	match v {
		None | Some(Value::Null) => fallback,
		Some(v) => v.as_f64().unwrap_or(f64::NAN),
	}
}

/// The fingers' point a reachGrip fits onto its anchor: the finger middles, or where a grasp holds the thing (the palm
/// is -n on the right hand).
fn grasp_point(ctx: &Ctx, grasp: Option<&str>, k: &str) -> V {
	match grasp.and_then(|g| ctx.host.grasp_points(g)) {
		Some(p) => [p[0], p[1], if k == "r" { -p[2] } else { p[2] }],
		None => [0.0; 3],
	}
}

/// `standIdle({ at: [x, z], heading = 0, until })`: a neutral standing pose, arms down (FK). Without `at` (and no root
/// keyed) before a reachGrip it stands within that hand's reach of the anchor, facing it; a stance in a scene body
/// slides out of it (stance.rs). Either says so in `placed`.
pub fn stand_idle(ctx: &mut Ctx) -> Result<Value, String> {
	let sk = ctx.sk;
	let ank = ctx.rest("LeftFoot")[1];
	let mut h = or(ctx.arg("heading").filter(|v| !v.is_null()).or_else(|| ctx.st("yaw").filter(|v| !v.is_null())), 0.0);
	let at_arg = ctx.arg("at").filter(|v| !v.is_null()).map(|v| nums(Some(v)));
	let mut base: Option<Vec<f64>> = at_arg.clone().or_else(|| ctx.st("root").filter(|v| crate::v3::val::truthy_ref(v)).map(|r| {
		let r = nums(Some(r));
		vec![r.first().copied().unwrap_or(f64::NAN), r.get(2).copied().unwrap_or(f64::NAN)]
	}));
	let mut placed: Option<Value> = None;
	match &base {
		None => {
			let Some(auto) = reach_stance(ctx) else {
				return Err(skill_error(&ctx.tag, "needs args.at: [x, z] (no root is keyed before f0), or a reachGrip after it to stand within reach of"));
			};
			base = Some(auto.at.to_vec());
			h = auto.heading;
			placed = Some(Value::obj(vec![("at", arr(&auto.at)), ("heading", Value::Num(h)), ("why", Value::str(format!("within reach of anchor {}", text(Some(&auto.anchor)))))]));
		}
		Some(b) if at_arg.is_some() && ctx.place != Value::Bool(false) => {
			let last = b.last().copied().unwrap_or(f64::NAN);
			if let Some((at, moved)) = clear_stance(ctx.host, sk, ctx.scene, [b[0], last], h) {
				base = Some(at.to_vec());
				placed = Some(Value::obj(vec![("at", arr(&at)), ("heading", Value::Num(h)), ("why", Value::str(format!("moved {} m out of a scene body", num_text(moved))))]));
			}
		}
		_ => {}
	}
	let base = base.unwrap();
	// the feet 9 cm either side of the X Bot's hips: an adapted rig's stance follows its hip width (rigs/adapt-measure.js)
	let c = [base.first().copied().unwrap_or(f64::NAN), 0.0, base.last().copied().unwrap_or(f64::NAN)];
	let r = ry(h);
	let foot = |v: V| {
		let mut p = add(c, apply(&r, v));
		p[1] = ank;
		arr(&p)
	};
	let w = 0.09 * rig_scale_typed(sk, "hips");
	let n = Value::Num;
	let set = Value::obj(vec![
		("root", arr(&[c[0], ctx.rest("Hips")[1] - 0.01, c[2]])),
		("yaw", n(h)),
		("pitch", n(0.0)),
		("roll", n(0.0)),
		("spine_yaw", n(0.0)),
		("spine_pitch", n(0.0)),
		("spine_roll", n(0.0)),
		("head_yaw", n(0.0)),
		("head_pitch", n(0.0)),
		("foot_l", foot([w, 0.0, -0.03])),
		("foot_r", foot([-w, 0.0, 0.03])),
		("fyaw_l", n(h)),
		("fyaw_r", n(h)),
		("fpitch_l", n(0.0)),
		("fpitch_r", n(0.0)),
		("knee_l", arr(&[0.05, 0.0, 1.0])),
		("knee_r", arr(&[-0.05, 0.0, 1.0])),
		("armw_l", n(0.0)),
		("armw_r", n(0.0)),
		("aswing_l", n(0.0)),
		("aswing_r", n(0.0)),
		("abend_l", n(0.0)),
		("abend_r", n(0.0)),
		("arm_hang", n(1.0)),
	]);
	let mut keys = vec![key(ctx.f0, set.clone())];
	let until = ctx.arg("until").cloned();
	if let Some(u) = &until {
		keys.push(Value::obj(vec![("f", u.clone()), ("set", set)]));
	}
	let mut out = Value::obj(vec![("keys", Value::Arr(keys)), ("end", until.filter(|u| !u.is_null()).unwrap_or(Value::Num(ctx.f0)))]);
	if let Some(p) = placed {
		out.set("placed", p);
	}
	Ok(out)
}

/// `walkTo({ to: [x, z] } | { heading: h | [h0, h1] }, steps, step = 0.5, turnDistance, ...)`: the walk generator from
/// the pose at f0. With `to` the heading turns toward the point and the step count covers the distance; with steps as
/// well the stride is fitted so they end there (fit_to). Ends 16 + steps * period + 18 frames after f0, feet together; a
/// take that ends after the last step holds that pose to its end. A walk with `to` that ends more than 0.1 m from it
/// says where in `placed`.
pub fn walk_to(ctx: &mut Ctx) -> Result<Value, String> {
	let (fl, fr, root) = (ctx.st("foot_l"), ctx.st("foot_r"), ctx.st("root"));
	if ![fl, fr, root].iter().all(|v| crate::v3::val::truthy(*v)) {
		return Err(skill_error(&ctx.tag, "needs a standing pose keyed before f0 (use standIdle or another skill first)"));
	}
	let mut gen = Value::obj(vec![("type", Value::str("walk")), ("f0", Value::Num(ctx.f0))]);
	for (k, v) in fields(Some(&ctx.args)) {
		gen.set(k, v.clone());
	}
	gen.remove("to");
	gen.remove("arrive");
	let h0 = or(ctx.st("yaw"), 0.0);
	let step = or(ctx.arg("step"), 0.5);
	let first = or(ctx.arg("firstStep"), 0.4);
	let mut adjust = None;
	let to = ctx.arg("to").filter(|v| crate::v3::val::truthy_ref(v)).map(|v| nums(Some(v)));
	if let Some(to) = &to {
		let (l, r) = (vec3(fl).unwrap_or([f64::NAN; 3]), vec3(fr).unwrap_or([f64::NAN; 3]));
		let c0 = [(l[0] + r[0]) / 2.0, (l[2] + r[2]) / 2.0];
		let dx = to.first().copied().unwrap_or(f64::NAN) - c0[0];
		let dz = to.last().copied().unwrap_or(f64::NAN) - c0[1];
		let d = m::hypot(dx, dz);
		let mut h1 = m::atan2(dx, dz) * 180.0 / m::PI;
		while h1 - h0 > 180.0 {
			h1 -= 360.0;
		}
		while h1 - h0 < -180.0 {
			h1 += 360.0;
		}
		let heading = ctx.arg("heading").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| arr(&[h0, h1]));
		gen.set("heading", heading);
		let steps = match ctx.arg("steps").filter(|v| !v.is_null()) {
			Some(s) => s.clone(),
			None => Value::Num(2f64.max(2.0 + m::round((d - first) / step))),
		};
		gen.set("steps", steps);
		if let Some(Value::Num(hh)) = gen.get("heading").cloned() {
			gen.set("heading", arr(&[h0, hh]));
		}
		if ctx.fit.is_some() && d > REACH_TOL {
			let fitted = fit_to(ctx, gen, c0, d, h1)?;
			gen = fitted.gen;
			adjust = fitted.adjust;
		}
	}
	if let Some(Value::Num(hh)) = gen.get("heading").cloned() {
		gen.set("heading", arr(&[h0, hh]));
	}
	let keys = ctx.host.walk(&gen, &ctx.keys, ctx.sk, &ctx.tag)?;
	let end = walk_end(&gen);
	let last = ctx.frames - 1.0;
	let mut more: Vec<(&str, Value)> = Vec::new();
	if let Some(to) = &to {
		let at = walk_end_at(ctx, &keys);
		let miss = m::hypot(at[0] - to.first().copied().unwrap_or(f64::NAN), at[1] - to.last().copied().unwrap_or(f64::NAN));
		if miss > REACH_TOL {
			let heading = gen.get("heading").and_then(|h| h.as_arr()).and_then(|h| h.get(1)).and_then(Value::as_f64).unwrap_or(h0);
			more.push((
				"placed",
				Value::obj(vec![("at", arr(&at.map(r2))), ("heading", Value::Num(m::round(heading))), ("why", Value::str(format!("ends {} m from to {}", num_text(r2(miss)), xz_text(to))))]),
			));
		}
	}
	if let Some(a) = adjust {
		more.push(("adjust", a));
	}
	let f_of = |k: &Value| num(k.get("f")).unwrap_or(f64::NAN);
	// the settle after the last step only holds the pose: a take that ends in it ends the walk there
	if end > last && max_of(keys.iter().map(f_of).filter(|f| *f < end)) <= last {
		let mut out = Value::obj(vec![
			("keys", Value::Arr(keys.into_iter().filter(|k| f_of(k) <= last).collect())),
			("end", Value::Num(last)),
			("cut", Value::str(format!("settle cut at f{} (hold to the end)", num_text(last)))),
		]);
		for (k, v) in more {
			out.set(k, v);
		}
		return Ok(out);
	}
	let mut out = Value::obj(vec![("keys", Value::Arr(keys)), ("end", Value::Num(end))]);
	for (k, v) in more {
		out.set(k, v);
	}
	Ok(out)
}

/// base when `props` has no other prop of that name (the same one again is fine), else base_<side>, base_<side>2, ...
fn free_name(props: &Value, base: &str, k: &str, mine: &Value) -> String {
	let taken = |n: &str| props.get(n).is_some_and(|p| crate::v3::val::truthy_ref(p) && p.to_json() != mine.to_json());
	if !taken(base) {
		return base.to_string();
	}
	let mut name = format!("{base}_{k}");
	let mut i = 2;
	while taken(&name) {
		name = format!("{base}_{k}{i}");
		i += 1;
	}
	name
}

/// True when scene body `id` stands on the ground at frame f: nothing under its bottom but the floor (sockets.js
/// gapUnder), where its own spec.objects keys put it (linear between them, the last after them) or, unmoved, where the
/// scene has it. False when it moves some other way (a fall, a hinge, a group's keys): not known here.
fn on_ground(ctx: &Ctx, id: Option<&str>, f: f64) -> bool {
	let Some(id) = id else { return false };
	let Some(o) = ctx.object(id) else { return false };
	let Some(half) = vec3(o.get("half")) else { return false };
	let ancestors = o.get("ancestors").and_then(Value::as_arr).unwrap_or(&[]);
	if ancestors.iter().any(|g| g.as_str().is_some_and(|g| crate::v3::val::truthy(ctx.objects.get(g)))) {
		return false;
	}
	let entry = ctx.objects.get(id).filter(|e| crate::v3::val::truthy_ref(e));
	let mut keys: Vec<&Value> = entry.and_then(|e| e.get("keys")).and_then(Value::as_arr).unwrap_or(&[]).iter().filter(|k| finite(k.get("f")) && matches!(k.get("pos"), Some(Value::Arr(_)))).collect();
	keys.sort_by(|a, b| num(a.get("f")).unwrap().partial_cmp(&num(b.get("f")).unwrap()).unwrap_or(std::cmp::Ordering::Equal));
	if let Some(e) = entry {
		if keys.is_empty() || e.get("fall").is_some() || fields(Some(e)).iter().any(|(k, _)| !matches!(k.as_str(), "keys" | "visible" | "level")) {
			return false;
		}
	}
	let mut pos = vec3(o.get("pos")).unwrap_or([f64::NAN; 3]);
	let mut r = m3(o.get("R")).unwrap_or([[f64::NAN; 3]; 3]);
	if !keys.is_empty() {
		let fk = |k: &Value| num(k.get("f")).unwrap();
		let k = keys.iter().rev().find(|x| fk(x) <= f).copied().unwrap_or(keys[0]);
		let next = keys.iter().find(|x| fk(x) > f).copied();
		let t = match next {
			Some(nx) if fk(nx) > fk(k) => 0f64.max((f - fk(k)) / (fk(nx) - fk(k))),
			_ => 0.0,
		};
		let kp = vec3(k.get("pos")).unwrap_or([f64::NAN; 3]);
		let np = vec3(next.unwrap_or(k).get("pos")).unwrap_or([f64::NAN; 3]);
		pos = [0, 1, 2].map(|i| kp[i] + (np[i] - kp[i]) * t);
		if let Some(Value::Arr(_)) = k.get("rot") {
			let q = nums(k.get("rot"));
			r = mat_from_quat([0, 1, 2, 3].map(|i| q.get(i).copied().unwrap_or(f64::NAN)));
		} else if k.get("rot").is_some_and(crate::v3::val::truthy_ref) {
			r = [[f64::NAN; 3]; 3];
		}
	}
	let mut own = vec![id.to_string()];
	for p in ctx.host.parts_of(ctx.scene, id) {
		if !own.contains(&p) {
			own.push(p);
		}
	}
	let pts = ctx.host.bottom_points(pos, &r, half);
	ctx.host.on_floor(ctx.scene, &own, &pts)
}

/// What a hand on `obj` may touch: the object, or for a group (an Empty, no body of its own) every part under it.
fn touchable(scene: &Value, obj: Option<&str>) -> Vec<String> {
	let objects = fields(scene.get("objects"));
	let Some(obj) = obj.filter(|o| !o.is_empty()) else { return Vec::new() };
	if objects.iter().any(|(k, _)| k == obj) || obj.starts_with("person:") {
		return vec![obj.to_string()];
	}
	let parts: Vec<String> = objects
		.iter()
		.filter(|(_, o)| o.get("ancestors").and_then(Value::as_arr).is_some_and(|a| a.iter().any(|x| x.as_str() == Some(obj))))
		.map(|(k, _)| k.clone())
		.collect();
	if parts.is_empty() {
		vec![obj.to_string()]
	} else {
		parts
	}
}

/// `reachGrip({ anchor, side, reach = 20, hold = 22, release = 12, elbow, fingers = "grip", define, orient = true })`:
/// the hand goes to the anchor (defined elsewhere, or by `define`) over `reach` frames with the fingers closing, holds,
/// and lets go. Adds a fit of the fingertips on the anchor (on a body it also turns the hand into a grip; orient: false
/// leaves the hand's turn alone) and a contact check. A take that ends during the release holds the grip to its end.
pub fn reach_grip(ctx: &mut Ctx) -> Result<Value, String> {
	let k = match ctx.arg("side").and_then(Value::as_str) {
		Some(s @ ("l" | "r")) => s.to_string(),
		_ => return Err(skill_error(&ctx.tag, &format!("args.side must be \"l\" or \"r\", got {}", stringify(ctx.arg("side"))))),
	};
	let name = match ctx.arg("anchor").and_then(Value::as_str) {
		Some(n) if !(n.ends_with("_l") || n.ends_with("_r")) => n.to_string(),
		_ => return Err(skill_error(&ctx.tag, "args.anchor must name an anchor (not ending in _l/_r)")),
	};
	let reach = or(ctx.arg("reach"), 20.0);
	let hold = or(ctx.arg("hold"), 22.0);
	let release = or(ctx.arg("release"), 12.0);
	// the anchor the hand goes for: args.define, else the named one
	let target: Option<Value> = ctx.arg("define").filter(|v| !v.is_null()).cloned().or_else(|| ctx.anchors.get(&name).cloned());
	// an anchor that takes a grasp closes the hand to that grasp's fingers (sockets.js)
	let grasp: Option<String> = target.as_ref().and_then(|t| t.get("grasp")).and_then(Value::as_str).map(str::to_string);
	let preset: String = match ctx.arg("fingers").filter(|v| !v.is_null()) {
		Some(v) => text(Some(v)),
		None => grasp.as_deref().and_then(|g| ctx.host.grasp_fingers(g)).unwrap_or_else(|| "grip".to_string()),
	};
	let (w, fg, armw, el) = (format!("w_{name}_{k}"), format!("fingers_{k}"), format!("armw_{k}"), format!("elbow_{k}"));
	let was_fk = !num(ctx.st(&armw)).is_some_and(|x| x > 0.5);
	// a take that ends before the hand lets go cuts the hold or the release: the grip holds to the last frame
	let last = ctx.frames - 1.0;
	let f0 = ctx.f0;
	let cut = f0 + reach <= last && f0 + reach + hold + release > last;
	let held = (reach + hold).min(last - f0);
	for (c, v) in [(w.clone(), Value::Num(0.0)), (fg.clone(), Value::obj(vec![(preset.as_str(), Value::Num(0.0))])), (armw.clone(), Value::Num(0.0))] {
		if ctx.state.get(&c).is_none() {
			ctx.state.set(&c, v);
		}
	}
	// the head looks at what the hand goes for unless the keys already move it (reach-human.rs); read before the keys
	// move state; the reach's own view: a thing that spec.objects moves before the hand gets there is not at rest
	let end = reach + hold + release;
	ctx.until = Some(f0 + reach);
	let look = if head_keyed(&ctx.keys, f0, f0 + end) { None } else { gaze_at(ctx, target.as_ref(), &ctx.state) };
	let head = look.map(|_| (or(ctx.st("head_yaw"), 0.0), or(ctx.st("head_pitch"), 0.0)));
	let early = early_transport(ctx, target.as_ref());
	let mut state = std::mem::replace(&mut ctx.state, Value::Null);
	let mut heads: Vec<&str> = vec![&w, &fg, &armw, &el];
	if look.is_some() {
		heads.extend(["head_yaw", "head_pitch"]);
	}
	let w0 = num(state.get(&w)).unwrap_or(f64::NAN);
	let a0 = num(state.get(&armw)).unwrap_or(f64::NAN);
	let lerp = |a: f64, z: f64, t: f64| a + (z - a) * t;
	let close = m::round(CLOSE * reach);
	let opened = close > 0.0 && close < reach && holds_open(ctx, target.as_ref(), &state);
	let mut b = KeyBook::new(&mut state, f0, identity_frame());
	b.hold(0.0, &heads);
	// the transport's early-peaked bell; on a thing the open hand clears, the fingers stay open to CLOSE of the reach
	if early {
		for (f, t, ta) in transport_keys(reach) {
			b.at(f, Value::obj(vec![(w.as_str(), Value::Num(lerp(w0, 1.0, t))), (armw.as_str(), Value::Num(lerp(a0, 1.0, ta)))]));
		}
	}
	if opened {
		b.hold(close, &[&fg]);
	}
	if let Some((hy, hp)) = look {
		b.at(1f64.max(m::round(GAZE * reach)), Value::obj(vec![("head_yaw", Value::Num(hy)), ("head_pitch", Value::Num(hp))]));
	}
	let with_preset = |b: &KeyBook, v: f64| {
		let mut f = b.state.get(&fg).cloned().filter(|x| matches!(x, Value::Obj(_))).unwrap_or(Value::Obj(Vec::new()));
		f.set(&preset, Value::Num(v));
		f
	};
	let mut at_reach = Value::obj(vec![(w.as_str(), Value::Num(1.0)), (fg.as_str(), with_preset(&b, 1.0)), (armw.as_str(), Value::Num(1.0))]);
	if let Some(e) = ctx.arg("elbow").filter(|v| crate::v3::val::truthy_ref(v)) {
		at_reach.set(&el, e.clone());
	}
	b.at(reach, at_reach);
	b.hold(held, &heads);
	// an arm the spec's own keys take by IK again just after the release (armw_<k> on within RETAKE frames of its end)
	// keeps its IK weight through it
	let end_f = f0 + end;
	let retaken = ctx.keys.iter().any(|key| {
		let f = num(key.get("f")).unwrap_or(f64::NAN);
		key.get("src").and_then(Value::as_str).is_some_and(|s| s.starts_with("keys[")) && f > end_f - release && f <= end_f + RETAKE && or(key.get("set").and_then(|s| s.get(&armw)), 0.0) > 0.5
	});
	// a support hold lets go before the arm falls (compiler/anchors.js supportAt): letgo_<anchor>_<k> keyed 0 -> 1 over
	// LETGO_OFF of the release moves its anchor off the face while the weights stay on to LETGO_HOLD of it, then they
	// fall. A spec that takes the arm again keeps its own return keys (retaken)
	let target_object = target.as_ref().and_then(|t| t.get("object")).and_then(Value::as_str);
	let let_go = if grasp.as_deref() == Some("support") && !cut && !retaken && !on_ground(ctx, target_object, end_f) { Some(format!("letgo_{name}_{k}")) } else { None };
	let mut fin = end;
	if let Some(lg) = &let_go {
		let off = 1f64.max(m::round(LETGO_OFF * release));
		let keep = off.min(m::round(LETGO_HOLD * release));
		fin = (held + keep + m::round(LETGO_FALL * release).max(LETGO_FMIN)).min(last - f0);
		b.at(held, Value::obj(vec![(lg.as_str(), Value::Num(0.0))]));
		b.at(held + off.min(fin - held), Value::obj(vec![(lg.as_str(), Value::Num(1.0))]));
		if keep > 0.0 && held + keep < fin {
			b.hold(held + keep, &[&w, &armw]);
		}
	}
	if !cut {
		let mut set = Value::obj(vec![(w.as_str(), Value::Num(0.0)), (fg.as_str(), with_preset(&b, 0.0))]);
		if was_fk && !retaken {
			set.set(&armw, Value::Num(0.0));
		}
		if let Some((hy, hp)) = head {
			set.set("head_yaw", Value::Num(hy));
			set.set("head_pitch", Value::Num(hp));
		}
		if let Some(lg) = &let_go {
			set.set(lg, Value::Num(1.0));
		}
		b.at(fin, set);
	}
	// back on the face for the next reach onto it
	if let Some(lg) = &let_go {
		if f0 + fin + 1.0 <= last {
			b.at(fin + 1.0, Value::obj(vec![(lg.as_str(), Value::Num(0.0))]));
		}
	}
	let keys = std::mem::take(&mut b.keys);
	drop(b);
	ctx.state = state;
	// the fingers' prop is <anchor>Grip, unless the spec (or another skill) has a prop of that name of its own; a grasp
	// that presses a face (palm, support) puts the palm's own point on it (limbs.js palmPoint); every other grasp holds at
	// the finger middles
	let s = if k == "l" { "Left" } else { "Right" };
	let palm = grasp.as_deref().is_some_and(|g| ctx.host.palm_grasp(g));
	let fingers_prop = if palm {
		Value::obj(vec![("hand", Value::str(&k)), ("origin", strs(&[format!("{s}HandIndex1"), format!("{s}HandMiddle1")])), ("points", Value::obj(vec![("fingers", ctx.host.palm_point(ctx.sk, s, grasp.as_deref().unwrap()))]))])
	} else {
		Value::obj(vec![("hand", Value::str(&k)), ("origin", strs(&[format!("{s}HandIndex2"), format!("{s}HandMiddle2")])), ("points", Value::obj(vec![("fingers", arr(&grasp_point(ctx, grasp.as_deref(), &k)))]))])
	};
	let prop = free_name(&ctx.props, &format!("{name}Grip"), &k, &fingers_prop);
	let mut def = Value::Obj(Vec::new());
	if let Some(d) = ctx.arg("define").filter(|v| crate::v3::val::truthy_ref(v)) {
		def.set(&name, d.clone());
	}
	// the hand may touch what it grips: an object, or the other person (people.js) whose joint the anchor is on
	let kind = target.as_ref().and_then(|t| t.get("kind")).and_then(Value::as_str);
	let obj = match kind {
		Some("object") => target.as_ref().and_then(|t| t.get("object")).map(|o| text(Some(o))),
		Some("person") => Some(format!("person:{}", text(target.as_ref().and_then(|t| t.get("person"))))),
		_ => None,
	};
	let mut fit = Value::obj(vec![("side", Value::str(&k)), ("anchor", Value::str(&name)), ("effector", Value::obj(vec![("prop", Value::str(&prop)), ("point", Value::str("fingers"))]))]);
	if ctx.arg("orient") == Some(&Value::Bool(false)) {
		fit.set("orient", Value::Bool(false));
	}
	// a let-go moves the hand off on purpose with the weight still on: its contact is the hold's frames
	let when = if let_go.is_some() { arr(&[f0 + reach, f0 + held]) } else { Value::str(&w) };
	let contacts = Value::Arr(vec![Value::obj(vec![
		("name", Value::str(format!("fingers on {name}"))),
		("point", Value::str(format!("prop:{prop}.fingers"))),
		("target", Value::str(format!("anchor:{name}"))),
		("tol", Value::Num(0.04)),
		("when", when),
	])]);
	let allow = Value::Arr(touchable(ctx.scene, obj.as_deref()).into_iter().map(|object| Value::obj(vec![("part", Value::str("hand")), ("object", Value::str(object)), ("depth", Value::Num(0.04))])).collect());
	let mut out = Value::obj(vec![("keys", Value::Arr(keys)), ("end", Value::Num(if cut { last } else { f0 + reach + hold + release }))]);
	if cut {
		out.set("cut", Value::str(format!("{} cut at f{} (hold to the end)", if held < reach + hold { "hold" } else { "release" }, num_text(last))));
	}
	out.set("anchors", def);
	out.set("props", Value::Obj(vec![(prop.clone(), fingers_prop)]));
	out.set("fits", Value::Arr(vec![fit]));
	out.set("checks", Value::obj(vec![("contacts", contacts), ("allow", allow)]));
	if let Some(lg) = let_go {
		out.set("channels", strs(&[lg]));
	}
	Ok(out)
}
