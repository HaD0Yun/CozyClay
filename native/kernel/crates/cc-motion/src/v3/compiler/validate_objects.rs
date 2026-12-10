//! src/motion3/compiler/validate-objects.js: validation of spec.objects (C3): a hinge { pivot, axis?, channel }, a
//! carry { prop, grab?, release?, at?, along?, visible?, level?, keys? }, a switch { visible?, level? }, a follow
//! { follow, offset?, aim?, visible?, level? } and a free entry { keys?, fall?, visible?, level? }.
use super::compile::{entries, truthy};
use super::seam;
use super::spring::spring_range;
use super::validate_common::{is_finite, is_integer, is_plain, keys_of, object_ok, text, Errs};
use super::validate_parts::PartsOpts;
use super::vocab::{did_you_mean, fmt, is_vec3, CARRY_GRASPS};
use crate::js::JsVal;
use crate::math as jm;

const KEY: &str = "{ f, pos: [x, y, z], rot: [x, y, z, w] } or { f, pos, aim: [x, y, z], roll? }";
const FALL: &str = "{ at, onto?, bounce?, tumble?, v? }";
fn is_quat(q: &JsVal) -> bool {
	q.arr().is_some_and(|a| a.len() == 4 && a.iter().all(is_finite)) && {
		let q = q.q4().unwrap();
		(jm::hypot(&q) - 1.0).abs() <= 0.01
	}
}
fn is_dir(v: &JsVal) -> bool {
	is_vec3(v) && {
		let [x, y, z] = v.v3().unwrap();
		jm::hypot3(x, y, z) > 1e-9
	}
}
fn undef(v: &JsVal) -> bool {
	matches!(v, JsVal::Undef)
}

/// A key's rotation: rot (a unit quaternion) or aim (a world direction for its +Y) with an optional roll, not both.
fn key_turn_ok(errs: &mut Errs, kat: &str, k: &JsVal) {
	if !undef(k.get("rot")) && !undef(k.get("aim")) {
		return errs.err(format!("{kat} gives both rot and aim; give one: rot [x, y, z, w], or aim [x, y, z] (the world direction its +Y points) with roll"));
	}
	if undef(k.get("aim")) {
		if !undef(k.get("roll")) {
			errs.err(format!("{kat}.roll turns the object about aim; give aim [x, y, z] with it, or leave roll out (rot fixes the roll)"));
		}
		if !undef(k.get("lean")) {
			errs.err(format!("{kat}.lean lets the compiler lean aim; give aim [x, y, z] with it (rot is used exactly)"));
		}
		if !is_quat(k.get("rot")) {
			errs.err(format!("{kat}.rot must be a unit quaternion [x, y, z, w], got {}{}", fmt(k.get("rot")), if undef(k.get("rot")) { "; or give aim [x, y, z], the world direction its +Y points" } else { "" }));
		}
		return;
	}
	if !is_dir(k.get("aim")) {
		errs.err(format!("{kat}.aim must be a non-zero world direction [x, y, z] for the object's +Y (a bat: knob to barrel), got {}", fmt(k.get("aim"))));
	}
	if !undef(k.get("roll")) && !is_finite(k.get("roll")) {
		errs.err(format!("{kat}.roll must be degrees about aim (a number), got {}", fmt(k.get("roll"))));
	}
	let lean = k.get("lean");
	if !undef(lean) && !lean.num().is_some_and(|x| x.is_finite() && (0.0..=45.0).contains(&x)) {
		errs.err(format!("{kat}.lean must be the most degrees the compiler may lean aim (0..45), got {}", fmt(lean)));
	}
}

/// objects.<id>.keys (C14): whole frames inside grab..release (free: the whole take), one per frame.
fn validate_keys(errs: &mut Errs, at: &str, o: &JsVal, frames: f64, free: bool) {
	let Some(keys) = o.get("keys").arr() else {
		return errs.err(format!("{at}.keys must be an array of {KEY}"));
	};
	let env = seam::env();
	let key_fields = env.fields("OBJECT_KEY_FIELDS");
	let last = if frames.fract() == 0.0 && frames.is_finite() { frames - 1.0 } else { f64::INFINITY };
	let or_num = |v: &JsVal, d: f64| if v.is_nullish() { d } else { v.num().unwrap_or(f64::NAN) };
	let lo = if free { 0.0 } else { or_num(o.get("grab"), 0.0) };
	let hi = if free { last } else { or_num(o.get("release"), last) };
	let mut seen: Vec<(f64, usize)> = Vec::new();
	for (i, k) in keys.iter().enumerate() {
		let kat = format!("{at}.keys[{i}]");
		if !is_plain(k) {
			errs.err(format!("{kat} must be {KEY}, got {}", fmt(k)));
			continue;
		}
		for f in keys_of(k) {
			if !key_fields.contains(&f) {
				errs.unknown(format!("{kat} has unknown field \"{f}\"{}; a key is {KEY}", did_you_mean(&f, &key_fields)));
			}
		}
		if !is_integer(k.get("f")) {
			errs.err(format!("{kat}.f must be a whole frame, got {}", fmt(k.get("f"))));
		} else {
			let f = k.get("f").num().unwrap();
			if f < lo || f > hi {
				errs.err(if free {
					format!("{kat}.f = {} is outside the take (0..{})", jm::num_str(f), jm::num_str(hi))
				} else {
					format!("{kat}.f = {} is outside grab..release ({}..{}); keys pose a carried object only while it is in hand (drop its prop to move it on its own, C17)", jm::num_str(f), jm::num_str(lo), jm::num_str(hi))
				});
			} else if let Some((_, j)) = seen.iter().find(|(g, _)| *g == f) {
				errs.err(format!("{kat}.f = {}: keys[{j}] is at that frame already; one key per frame", jm::num_str(f)));
			} else {
				seen.push((f, i));
			}
		}
		if !is_vec3(k.get("pos")) {
			errs.err(format!("{kat}.pos must be [x, y, z], the world position of the object's base (a group: its root), got {}", fmt(k.get("pos"))));
		}
		key_turn_ok(errs, &kat, k);
	}
}

/// An object: ref a follow entry may use: one no follow entry moves.
fn still_ref(spec: &JsVal, errs: &mut Errs, scene: &JsVal, at: &str, reference: &str) {
	let Some(rest) = reference.strip_prefix("object:") else { return };
	if rest.is_empty() {
		return;
	}
	// /^object:(.+?)(?:\.(?:center|top|base))?$/s
	let id = ["center", "top", "base"].iter().find_map(|s| rest.strip_suffix(&format!(".{s}")).filter(|x| !x.is_empty())).unwrap_or(rest);
	let env = seam::env();
	let mut movers: Vec<String> = Vec::new();
	for p in env.parts_of(scene, id) {
		let mut chain = vec![p.clone()];
		chain.extend(scene.get("objects").get(&p).get("ancestors").arr().unwrap_or(&[]).iter().map(text));
		if let Some(m) = chain.into_iter().find(|k| env.moves_record(spec.get("objects").get(k))) {
			movers.push(m);
		}
	}
	if let Some(by) = movers.iter().find(|k| env.is_follow(spec.get("objects").get(k))) {
		errs.err(format!("{at} \"{reference}\": \"{id}\" moves with the follow entry objects.{by}; a follow entry rides a joint, landmark, prop or anchor point, or an object no follow entry moves"));
	}
}

/// follow (C16): a point ref, offset along the record's own axes, aim "face" | "up" | [x, y, z] | a point ref.
fn validate_follow(spec: &JsVal, errs: &mut Errs, o: &PartsOpts, at: &str, e: &JsVal) {
	let env = seam::env();
	let follow = text(e.get("follow"));
	let ok = env.check_ref(spec, &mut |m| errs.err(m), o.sk, o.scene, &format!("{at}.follow"), &follow);
	if ok {
		still_ref(spec, errs, o.scene, &format!("{at}.follow"), &follow);
	}
	if !undef(e.get("offset")) && !is_vec3(e.get("offset")) {
		errs.err(format!("{at}.offset must be [x, y, z], metres along the record's own axes after aim (+Y along aim), got {}", fmt(e.get("offset"))));
	}
	let aim = e.get("aim");
	if undef(aim) || aim.str() == Some("face") || aim.str() == Some("up") {
		return;
	}
	if aim.arr().is_some() {
		if !is_dir(aim) {
			errs.err(format!("{at}.aim must be a non-zero world direction [x, y, z], got {}", fmt(aim)));
		}
		return;
	}
	let is_ref = aim.str().is_some_and(|s| {
		let n = s.bytes().take_while(|c| c.is_ascii_lowercase()).count();
		n > 0 && s.as_bytes().get(n) == Some(&b':')
	});
	if !is_ref {
		return errs.err(format!("{at}.aim must be \"face\", \"up\", a world direction [x, y, z] or a point ref (toward it), where the record's +Y points; got {}", fmt(aim)));
	}
	let aim_s = aim.str().unwrap().to_string();
	if env.check_ref(spec, &mut |m| errs.err(m), o.sk, o.scene, &format!("{at}.aim"), &aim_s) {
		still_ref(spec, errs, o.scene, &format!("{at}.aim"), &aim_s);
	}
}

fn frame_ok(errs: &mut Errs, at: &str, v: &JsVal, frames: f64) -> bool {
	if undef(v) {
		return true;
	}
	let whole = frames.fract() == 0.0 && frames.is_finite();
	if is_integer(v) && v.num().unwrap() >= 0.0 && (!whole || v.num().unwrap() < frames) {
		return true;
	}
	errs.err(format!("{at} must be a whole frame 0..{}, got {}", if whole { jm::num_str(frames - 1.0) } else { "frames-1".into() }, fmt(v)));
	false
}

/// objects.<id>.fall (C17): { at, onto?, bounce?, tumble? } or a list, each on its own frame.
fn validate_falls(errs: &mut Errs, at: &str, o: &JsVal, frames: f64, scene: &JsVal, carry: bool) {
	let env = seam::env();
	let fall_fields = env.fields("FALL_FIELDS");
	let is_list = o.get("fall").arr().is_some();
	let list: Vec<JsVal> = match o.get("fall").arr() {
		Some(a) => a.to_vec(),
		None => vec![o.get("fall").clone()],
	};
	if list.is_empty() {
		errs.err(format!("{at}.fall is an empty list; give {FALL} or a list of them"));
	}
	let mut seen: Vec<f64> = Vec::new();
	for (i, fl) in list.iter().enumerate() {
		let fat = if is_list { format!("{at}.fall[{i}]") } else { format!("{at}.fall") };
		if !is_plain(fl) {
			errs.err(format!("{fat} must be {FALL} (at: the frame it starts to fall), got {}", fmt(fl)));
			continue;
		}
		for k in keys_of(fl) {
			if !fall_fields.contains(&k) {
				errs.unknown(format!("{fat} has unknown field \"{k}\"{}; a fall is {FALL}", did_you_mean(&k, &fall_fields)));
			}
		}
		if undef(fl.get("at")) {
			errs.err(format!("{fat}.at must be the whole frame it starts to fall"));
		} else if frame_ok(errs, &format!("{fat}.at"), fl.get("at"), frames) {
			let fa = fl.get("at").num().unwrap();
			if seen.contains(&fa) {
				errs.err(format!("{fat}.at = {}: another fall starts on that frame", jm::num_str(fa)));
			}
			seen.push(fa);
			let g = if o.get("grab").is_nullish() { 0.0 } else { o.get("grab").num().unwrap_or(f64::NAN) };
			let r = o.get("release");
			if carry && fa >= g && (undef(r) || fa < r.num().unwrap_or(f64::NAN)) {
				errs.err(format!("{fat}.at = {} is while it is in hand (grab {}..release {}); a carried object falls before its grab or from its release on", jm::num_str(fa), jm::num_str(g), if r.is_nullish() { "end".to_string() } else { text(r) }));
			}
		}
		if !undef(fl.get("onto")) {
			object_ok(errs, scene, &format!("{fat}.onto"), fl.get("onto"), true);
		}
		let bounce = fl.get("bounce");
		if !undef(bounce) && !bounce.num().is_some_and(|x| x.is_finite() && (0.0..=0.6).contains(&x)) {
			errs.err(format!("{fat}.bounce must be 0..0.6 (the share of its landing speed it bounces back with; 0 lands dead), got {}", fmt(bounce)));
		}
		let v = fl.get("v");
		if !undef(v) && !((carry && v.str() == Some("hand")) || is_vec3(v)) {
			errs.err(format!("{fat}.v must be [vx, vy, vz] m/s (the velocity it leaves with){}, got {}", if carry { " or \"hand\" (the velocity the hand gives it at the release)" } else { "" }, fmt(v)));
		}
		let tumble = fl.get("tumble");
		if !undef(tumble) && !matches!(tumble, JsVal::Bool(_)) {
			errs.err(format!("{fat}.tumble must be true (it rolls to rest on a stable face, the default) or false (it drops straight down as it was), got {}", fmt(tumble)));
		}
	}
}

/// objects.<id>.spring: { length?, stiffness?, damping? }, each a number in its SPRING range.
fn validate_spring(errs: &mut Errs, at: &str, o: &JsVal) {
	let env = seam::env();
	let sp = o.get("spring");
	let spr = "{ length?, stiffness?, damping? }";
	if !is_plain(sp) {
		return errs.err(format!("{at}.spring must be {spr}, got {}", fmt(sp)));
	}
	let fields = env.fields("SPRING_FIELDS");
	for k in keys_of(sp) {
		if !fields.contains(&k) {
			errs.unknown(format!("{at}.spring has unknown field \"{k}\"{}; a spring is {spr}", did_you_mean(&k, &fields)));
		}
	}
	for k in &fields {
		let v = sp.get(k);
		let Some(r) = spring_range(k) else { continue };
		let what = match k.as_str() {
			"length" => "string or rod length, m",
			"stiffness" => "how fast it swings back, 1/s^2",
			_ => "how soon it settles, 1 = no overshoot",
		};
		if !undef(v) && !v.num().is_some_and(|x| x.is_finite() && x >= r.min && x <= r.max) {
			errs.err(format!("{at}.spring.{k} must be {}..{} ({what}), got {}", jm::num_str(r.min), jm::num_str(r.max), fmt(v)));
		}
	}
}

/// A grasp that starts like the given one (4+ letters), else the nearest by edit distance.
fn prefix_len(a: &str, b: &str) -> usize {
	a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count()
}
fn grasp_hint(given: &JsVal) -> String {
	if given.str() == Some("support") {
		return "; support holds a box in both hands: reachGrip each hand onto an object anchor with grasp support".into();
	}
	let t = text(given);
	let best = CARRY_GRASPS.iter().copied().reduce(|a, b| if prefix_len(b, &t) > prefix_len(a, &t) { b } else { a }).unwrap();
	if prefix_len(best, &t) >= 4 {
		format!("; did you mean \"{best}\"?")
	} else {
		did_you_mean(&t, &CARRY_GRASPS)
	}
}

fn mass_ok(errs: &mut Errs, at: &str, o: &JsVal) {
	let m = o.get("mass");
	if !undef(m) && !m.num().is_some_and(|x| x.is_finite() && (0.01..=60.0).contains(&x)) {
		errs.err(format!("{at}.mass must be kg in 0.01..60, got {}", fmt(m)));
	}
}

fn channels_ok(errs: &mut Errs, at: &str, o: &JsVal) {
	if !undef(o.get("visible")) && !o.get("visible").str().is_some_and(|s| !s.is_empty()) {
		errs.err(format!("{at}.visible must name a channel (shown above 0.5)"));
	}
	if !undef(o.get("level")) && !o.get("level").str().is_some_and(|s| !s.is_empty()) {
		errs.err(format!("{at}.level must name a channel (the record's level 0..4: 0 dark, 1 as authored; it scales its light, glow and effect rate)"));
	}
}

pub fn validate_objects(spec: &JsVal, errs: &mut Errs, o: &PartsOpts) {
	let env = seam::env();
	let scene = o.scene;
	let frames = o.frames;
	for (id, e) in entries(spec.get("objects")) {
		let at = format!("objects.{id}");
		let kind = if !undef(e.get("prop")) {
			"carry"
		} else if env.is_follow(&e) {
			"follow"
		} else if env.is_free(&e) {
			"free"
		} else if env.is_switch(&e) {
			"switch"
		} else {
			"hinge"
		};
		let fields = env.fields_of("OBJECT_FIELDS", kind).unwrap_or_default();
		// a switch and a follow take any record (a light, an effect); the others a body or a group
		if (kind != "switch" && kind != "follow") || !truthy(scene.get("others").get(&id)) {
			object_ok(errs, scene, &at, &JsVal::Str(id.clone()), true);
		}
		if kind == "hinge" && !undef(e.get("spring")) {
			errs.err(format!("{at}.spring: spring is not for hinged objects; a hinge turns only by its channel (give spring to a carry or a free entry)"));
		}
		for f in keys_of(&e) {
			if !fields.contains(&f) && !(kind == "hinge" && (f == "keys" || f == "fall" || f == "spring")) {
				errs.unknown(format!("{at} ({kind}) has unknown field \"{f}\"{}; fields: {}", did_you_mean(&f, &fields), fields.join(", ")));
			}
		}
		mass_ok(errs, &at, &e);
		match kind {
			"follow" => {
				validate_follow(spec, errs, o, &at, &e);
				channels_ok(errs, &at, &e);
			}
			"switch" => {
				if undef(e.get("visible")) && undef(e.get("level")) {
					errs.err(format!("{at} needs visible or level (a channel): a switch shows, hides or dims \"{id}\" without moving it; a carry needs prop, a hinge pivot and channel"));
				}
				channels_ok(errs, &at, &e);
			}
			"free" => {
				if !undef(e.get("keys")) {
					validate_keys(errs, &at, &e, frames, true);
				}
				if !undef(e.get("fall")) {
					validate_falls(errs, &at, &e, frames, scene, false);
				}
				if !undef(e.get("spring")) {
					validate_spring(errs, &at, &e);
				}
				channels_ok(errs, &at, &e);
			}
			"carry" => {
				if !truthy(spec.get("props").get(&text(e.get("prop")))) {
					errs.err(format!("{at}.prop \"{}\" is not in spec.props", text(e.get("prop"))));
				}
				for f in ["at", "along"] {
					if !undef(e.get(f)) && !is_vec3(e.get(f)) {
						errs.err(format!("{at}.{f} must be [d, l, n] along the palm axes, got {}", fmt(e.get(f))));
					}
				}
				let grasp = e.get("grasp");
				if !undef(grasp) && !grasp.str().is_some_and(|g| CARRY_GRASPS.contains(&g)) {
					errs.err(format!("{at}.grasp must be one of {}{}, got {}", CARRY_GRASPS.join(", "), grasp_hint(grasp), fmt(grasp)));
				}
				channels_ok(errs, &at, &e);
				let (g, r) = (e.get("grab"), e.get("release"));
				if frame_ok(errs, &format!("{at}.grab"), g, frames) && frame_ok(errs, &format!("{at}.release"), r, frames) && !undef(g) && !undef(r) && !(g.num().unwrap() < r.num().unwrap()) {
					errs.err(format!("{at}: grab ({}) must come before release ({})", text(g), text(r)));
				}
				if !undef(e.get("keys")) {
					validate_keys(errs, &at, &e, frames, false);
				}
				if !undef(e.get("fall")) {
					validate_falls(errs, &at, &e, frames, scene, true);
				}
				if !undef(e.get("spring")) {
					validate_spring(errs, &at, &e);
				}
			}
			_ => {
				if !undef(e.get("keys")) || !undef(e.get("fall")) {
					errs.err(format!("{at}: a hinge turns by its channel \"{}\", keyed in spec.keys; keys and fall move an object with no pivot, axis or channel (C17), or a carried one (prop)", text(e.get("channel"))));
				}
				if !is_vec3(e.get("pivot")) {
					errs.err(format!("{at}.pivot must be [x, y, z] (world hinge point), got {}", fmt(e.get("pivot"))));
				}
				let axis = e.get("axis");
				if !undef(axis) && (!is_vec3(axis) || { let [x, y, z] = axis.v3().unwrap(); jm::hypot3(x, y, z) < 1e-9 }) {
					errs.err(format!("{at}.axis must be a non-zero [x, y, z], got {}", fmt(axis)));
				}
				if !e.get("channel").str().is_some_and(|s| !s.is_empty()) {
					errs.err(format!("{at}.channel must name the angle channel (degrees)"));
				}
			}
		}
	}
}
