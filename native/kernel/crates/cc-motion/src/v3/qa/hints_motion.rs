//! qa/hints-motion.js. Hints for motion-type issues (reach, knees and elbows past their stop, pole flips, sliding, pops,
//! floating, opted-in speed and acceleration) and for the spec's own checks (contacts, orient, below, appear). Orient
//! and below try small changes of the wrist or elbow channels on the worst frame and scale the best one to the needed
//! amount.
use std::rc::Rc;

use super::hints_goal::body_move;
use super::hints_knee::{knee_fold_hint, knee_why};
use super::seam_b::{baked_at, cm, entries, fx, ix, items, js_str, m3s, nn, ns, num, obj, spread, truthy, v3_of, vec, Explain, Fix, Frame, Group, Hint, JsVal, V3};
use super::spec_checks::{point_of, split_ref};
use crate::math as jm;

/// LIMB: [root joint, middle joint, end joint, pole channel] by limb.
fn limb(name: &str) -> [&'static str; 4] {
	if name == "Leg" {
		["UpLeg", "Leg", "Foot", "knee"]
	} else {
		["Arm", "ForeArm", "Hand", "elbow"]
	}
}
fn side_of(s: &str) -> &'static str {
	if s.starts_with("Left") {
		"l"
	} else {
		"r"
	}
}
fn big(k: &str) -> &'static str {
	if k == "l" {
		"Left"
	} else {
		"Right"
	}
}
fn weight_of(ch: &str) -> f64 {
	if ch.starts_with("w_") || ch.starts_with("armw") {
		0.5
	} else if ch.starts_with("root") || ch.starts_with("foot") || ch.starts_with("hand") {
		1.0
	} else if ch.starts_with("knee") || ch.starts_with("elbow") {
		0.2
	} else {
		0.01
	}
}
fn order(a: f64, b: f64) -> std::cmp::Ordering {
	(a - b).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal)
}
fn r4(v: f64) -> f64 {
	jm::round(v * 1e4) / 1e4
}
fn need_v3(v: &JsVal, what: &str) -> V3 {
	v.v3().unwrap_or_else(|| panic!("Cannot read properties of undefined ({})", what))
}

/// Channels that move joint j, ranked by how much each changed into frame f (metres-equivalent).
fn movers(x: &dyn Explain, j: &str, f: i64) -> Vec<String> {
	let k = side_of(j);
	let out = x.out();
	let b = out.baked();
	let s = |v: &[&str]| v.iter().map(|c| c.to_string()).collect::<Vec<_>>();
	let list: Vec<String> = if j == "Head" {
		s(&["head_yaw", "head_pitch", "spine_pitch", "spine_yaw", "root", "yaw"])
	} else if j.contains("Hand") || j.contains("ForeArm") {
		let mut l = vec![format!("hand_{}", k), format!("armw_{}", k), format!("elbow_{}", k), format!("aswing_{}", k), format!("abend_{}", k)];
		l.extend(entries(b).into_iter().map(|(ch, _)| ch).filter(|ch| super::hints_goal::is_weight_of(ch, k)));
		l.extend(s(&["spine_yaw", "spine_pitch", "root", "yaw"]));
		l
	} else if j.contains("Foot") || j.contains("Leg") {
		vec![format!("foot_{}", k), format!("knee_{}", k), format!("fpitch_{}", k), "root".into()]
	} else {
		s(&["root", "yaw", "pitch"])
	};
	let change = |ch: &str| {
		let (a, c) = (baked_at(out, ch, f - 1), baked_at(out, ch, f));
		if matches!(a, JsVal::Undef) || matches!(c, JsVal::Undef) || (matches!(a, JsVal::Null | JsVal::Obj(_)) && a.arr().is_none()) {
			return 0.0;
		}
		(if a.arr().is_some() { cm::dist(v3_of(a), v3_of(c)) } else { (nn(c, f64::NAN) - nn(a, f64::NAN)).abs() }) * weight_of(ch)
	};
	let mut kept: Vec<String> = list.into_iter().filter(|ch| truthy(b.get(ch))).collect();
	kept.sort_by(|p, q| order(change(q), change(p)));
	kept
}

fn speed_hint(x: &dyn Explain, g: &Group, power: f64) -> Option<Hint> {
	let j = g.subject.split(' ').next().unwrap_or("");
	let f = g.worst_frame;
	let ch = movers(x, j, f).into_iter().next().unwrap_or_else(|| "root".into());
	let (prev, next) = x.bracket(&ch, f as f64);
	if let Some(stepped) = x.keys(&ch).into_iter().find(|k| k.step && (k.f - f as f64).abs() <= 1.0) {
		return Some(Hint { cause: x.cause(&ch, f), hint: format!("{}: a step key jumps at f{}; ease it over 4+ frames (key the old value 4 frames earlier, drop the step)", ch, ns(jm::round(stepped.f))), fix: None });
	}
	let factor = jm::ceil(jm::pow(g.worst / g.limit, power) * 1.1 * 10.0) / 10.0;
	let a = jm::round(prev.map(|p| p.f).unwrap_or((f - 4) as f64));
	let b = jm::round(next.map(|n| n.f).unwrap_or((f + 4) as f64));
	let extra = jm::ceil((b - a) * (factor - 1.0));
	// /^w_(.+)_[lr]$/
	let anchor = ch.strip_prefix("w_").and_then(|r| r.strip_suffix("_l").or_else(|| r.strip_suffix("_r"))).filter(|r| !r.is_empty());
	Some(Hint {
		cause: x.cause(&ch, f),
		hint: format!("retime: stretch f{}-f{} by {}x (+{} frames, move the keys from f{} on later){}", ns(a), ns(b), ns(factor), ns(extra), ns(b), anchor.map(|a| format!(" - the hand switches to anchor {} too fast", a)).unwrap_or_default()),
		fix: if x.spec().get("fix") == &JsVal::Bool(false) { None } else { Some(Fix::path_value("/fix/retime".into(), JsVal::Bool(true))) },
	})
}

/// A check point (joint:/prop:/anchor:) on a freshly solved frame.
fn point_on(x: &dyn Explain, fr: &Frame, r: &str) -> Option<V3> {
	let (kind, rest) = split_ref(r);
	let rest = rest.unwrap_or("undefined");
	match kind {
		"joint" => x.sk().index(rest).and_then(|i| fr.s.p.get(i).copied()),
		"prop" => {
			let mut parts = rest.split('.');
			let p = parts.next().unwrap_or("");
			let pt = parts.next().unwrap_or("undefined");
			fr.diag.get("props").get(p).get(pt).v3()
		}
		_ => x.out().resolve_anchor(rest, &fr.s, &fr.diag, &fr.c),
	}
}

struct Probe {
	ch: String,
	value: f64,
	gain: f64,
	unit: f64,
}

/// Try channel changes on frame f; returns the best { ch, value, gain } for measure() (higher is better).
fn probe(x: &dyn Explain, f: i64, tries: &[(String, f64, f64)], measure: &dyn Fn(&Frame) -> f64) -> (Option<Probe>, f64) {
	let out = x.out();
	let c0 = out.channels_at(f);
	let base = measure(x.fr(f));
	let mut best: Option<Probe> = None;
	for (ch, value, unit) in tries {
		let gain = measure(&out.solve_frame(&spread(&c0, &JsVal::object(vec![(ch.clone(), num(*value))])), f)) - base;
		if gain > 1e-6 && best.as_ref().is_none_or(|b| gain / unit > b.gain / b.unit) {
			best = Some(Probe { ch: ch.clone(), value: *value, gain, unit: *unit });
		}
	}
	(best, base)
}

/// floatArc's answer: a fix along a ballistic arc, or the prescription past MAX_FIX.
enum FloatArc {
	Presc { off: f64, frames: f64, apex: f64, height: f64, fits: f64, from: i64, to: i64 },
	Arc { f: i64, dy: f64, from: i64, to: i64, arc_from: i64, delta: Vec<f64>, f0: i64, keys: Vec<(i64, f64)> },
}
/// arc.dyAt: the correction at absolute frame f (0 outside the run).
fn dy_at(delta: &[f64], f0: i64, arc_from: i64, f: f64) -> f64 {
	let i = f - f0 as f64 - arc_from as f64 - 1.0;
	let d = if i >= 0.0 && i.fract() == 0.0 { delta.get(i as usize).copied().unwrap_or(0.0) } else { 0.0 };
	jm::round(d * 1e4) / 1e4
}

/// / f(\d+)-f(\d+)/: the first such run in a subject.
fn run_of(s: &str) -> Option<(i64, i64)> {
	let b = s.as_bytes();
	for i in 0..b.len() {
		if b[i] != b' ' || b.get(i + 1) != Some(&b'f') {
			continue;
		}
		let mut j = i + 2;
		let s1 = j;
		while j < b.len() && b[j].is_ascii_digit() {
			j += 1;
		}
		if j == s1 || b.get(j) != Some(&b'-') || b.get(j + 1) != Some(&b'f') {
			continue;
		}
		let e1 = j;
		j += 2;
		let s2 = j;
		while j < b.len() && b[j].is_ascii_digit() {
			j += 1;
		}
		if j == s2 {
			continue;
		}
		return Some((s[s1..e1].parse().ok()?, s[s2..j].parse().ok()?));
	}
	None
}

/// The ballistic arc of a FLOAT group's run (its subject names f<a>-f<b>): the worst frame, the correction at any frame,
/// the keys that follow it; the prescription past MAX_FIX; None without anchors.
fn float_arc(x: &dyn Explain, g: &Group) -> Option<FloatArc> {
	let out = x.out();
	let f0 = out.f0();
	let (a, b) = run_of(&g.subject).unwrap_or((g.first, g.last));
	let hips = ix(x.sk(), "Hips");
	let y: Vec<f64> = out.frames().iter().map(|fr| fr.s.p[hips][1]).collect();
	let fps = out.fps().unwrap_or(24.0);
	let gr = 9.81 / (fps * fps);
	let Some(arc) = out.ballistic_arc(&y, a - f0, b - f0, gr) else {
		let p = out.arc_prescription(&y, a - f0, b - f0, gr)?;
		return Some(FloatArc::Presc { off: p.off, frames: p.frames, apex: p.apex, height: p.height, fits: p.fits, from: a - 1, to: b + 1 });
	};
	let at = |q: i64| (q + f0, dy_at(&arc.delta, f0, arc.from, (q + f0) as f64));
	let (f, dy) = at(arc.worst);
	Some(FloatArc::Arc { f, dy, from: arc.from + f0, to: arc.to + f0, arc_from: arc.from, delta: arc.delta.clone(), f0, keys: out.arc_frames(&arc).into_iter().map(at).collect() })
}

/// Root keys moved up or down by the arc: the agent's root key within 2 frames moves by the arc at its own frame, else
/// a key is added; the anchors get their own height unless a root key sits within 2 frames. `roots` are the frames'
/// root channels (X.fr(f).c.root) at the arc's keys and anchors, read when the hint was made.
fn arc_ops(user: &JsVal, keys: &[(i64, f64)], from: i64, to: i64, dy: &dyn Fn(f64) -> f64, roots: &[(i64, JsVal)]) -> Vec<JsVal> {
	let uk = items(user.get("keys"));
	let mut ops = if user.get("keys").arr().is_some() { Vec::new() } else { vec![obj(vec![("op", JsVal::Str("add".into())), ("path", JsVal::Str("/keys".into())), ("value", JsVal::array(vec![]))])] };
	let root_at = |f: i64| roots.iter().find(|(g, _)| *g == f).map(|(_, r)| r.clone()).unwrap_or(JsVal::Undef);
	let is_root3 = |k: &JsVal| k.get("set").get("root").arr().is_some_and(|r| r.len() == 3);
	let mut used: Vec<usize> = Vec::new();
	for &(f, d0) in keys {
		let kf = |k: &JsVal| nn(k.get("f"), f64::NAN);
		let i = uk.iter().position(|k| is_root3(k) && (kf(k) - f as f64).abs() <= 2.0 && kf(k) > from as f64 && kf(k) < to as f64);
		if i.is_some_and(|i| used.contains(&i)) {
			continue;
		}
		let r = match i {
			Some(i) => uk[i].get("set").get("root").clone(),
			None => root_at(f),
		};
		let d = match i {
			Some(i) => dy(kf(&uk[i])),
			None => d0,
		};
		let Some(r) = r.arr() else { continue };
		if let Some(i) = i {
			used.push(i);
		}
		let rn = |j: usize| r.get(j).map(|v| nn(v, f64::NAN)).unwrap_or(f64::NAN);
		let value = JsVal::array(vec![num(r4(rn(0))), num(r4(rn(1) + d)), num(r4(rn(2)))]);
		ops.push(match i {
			Some(i) => obj(vec![("op", JsVal::Str("replace".into())), ("path", JsVal::Str(format!("/keys/{}/set/root", i))), ("value", value)]),
			None => obj(vec![("op", JsVal::Str("add".into())), ("path", JsVal::Str("/keys/-".into())), ("value", obj(vec![("f", num(f as f64)), ("set", obj(vec![("root", value)]))]))]),
		});
	}
	// the anchors keep their height: without a root key near takeoff and landing the channel would ease into the arc early and hold its last key after
	let near = |f: i64| uk.iter().any(|k| k.get("set").get("root").arr().is_some() && (nn(k.get("f"), f64::NAN) - f as f64).abs() <= 2.0);
	for f in [from, to] {
		let r = root_at(f);
		if !near(f) {
			if let Some(r) = r.arr() {
				ops.push(obj(vec![("op", JsVal::Str("add".into())), ("path", JsVal::Str("/keys/-".into())), ("value", obj(vec![("f", num(f as f64)), ("set", obj(vec![("root", JsVal::array(r.iter().map(|v| num(r4(nn(v, f64::NAN)))).collect()))]))]))]));
			}
		}
	}
	ops
}

fn hip_or_shoulder(x: &dyn Explain, k: &str, f: i64, limb_name: &str) -> V3 {
	x.fr(f).s.p[ix(x.sk(), &format!("{}{}", big(k), limb(limb_name)[0]))]
}

/// The validator refuses a knee pole whose z is under -0.7 of its length (compiler/validate.js); a hint's pole stays
/// above this.
const POLE_BACK: f64 = -0.5;
/// The knee pole (body frame, unit) that bends leg S toward its front at frame f: the knee's front on the hip-ankle line
/// (checks.js kneeFront) in the frame pose.js reads the poles in (the root's yaw, or its tilt once the body turns well
/// past upright). The IK reads a pole only across the hip-ankle line, so moving it along that line keeps the bend: a
/// front that faces back in the body frame (the hip folded far up) moves along it until the validator takes it. None
/// when none does. Before, the pole followed the toe, and a kneel's pointed foot gave a backward pole the validator
/// refused (bench v2).
fn knee_pole(x: &dyn Explain, side: &str, f: i64) -> Option<V3> {
	let fr = x.fr(f);
	let sk = x.sk();
	let u = cm::norm(cm::sub(fr.s.p[ix(sk, &format!("{}Foot", side))], fr.s.p[ix(sk, &format!("{}UpLeg", side))]));
	let out = x.out();
	let front = out.knee_front(sk, &fr.s, side, u)?;
	let c = &fr.c;
	let yaw = nn(c.get("yaw"), 0.0);
	let body = cm::T(out.tilt_frame(yaw, nn(c.get("pitch"), 0.0), nn(c.get("roll"), 0.0)).unwrap_or_else(|| cm::ry(yaw)));
	let p = cm::apply(body, front);
	let along = cm::apply(body, u);
	let s = jm::sign(along[2]);
	let up = if s == 0.0 || s.is_nan() { 1.0 } else { s };
	for t in [0.0, 0.5, 1.0, 2.0, 4.0] {
		let q = cm::add(p, cm::scale(along, t * up));
		if q[2] >= POLE_BACK * cm::len(q) {
			return Some(cm::norm(q));
		}
	}
	None
}

/// /^(leg|arm)_miss_([lr])$/
fn miss_subject(s: &str) -> Option<(&str, &str)> {
	let (limb, k) = s.split_once("_miss_")?;
	((limb == "leg" || limb == "arm") && (k == "l" || k == "r")).then_some((limb, k))
}

pub fn reach(x: &dyn Explain, g: &Group) -> Option<Hint> {
	let (limb_name, k) = match miss_subject(&g.subject) {
		Some((l, k)) => (Some(l), k.to_string()),
		None => (None, "undefined".to_string()),
	};
	let f = g.worst_frame;
	let need = g.worst + 0.002;
	let out = x.out();
	let fr = x.fr(f);
	if limb_name == Some("leg") {
		// an ankle target nearer the hip than the knee folds (compiler/limbs.js): the hips up off it
		let fold = fr.diag.get(&format!("leg_fold_{}", k));
		if truthy(fold) {
			let why = knee_why(out, &format!("the ankle target is {} m inside the shin's reach: ", m3s(g.worst)), nn(fold, f64::NAN));
			return Some(knee_fold_hint(x, &k, f, &why, need_v3(fr.c.get(&format!("foot_{}", k)), "foot target")));
		}
		let t = fr.c.get(&format!("foot_{}", k)).v3().unwrap_or([0.0, 0.0, 0.0]);
		let h = hip_or_shoulder(x, &k, f, "Leg");
		let v = cm::sub(t, h);
		let r = cm::dist(h, t) - g.worst;
		let disc = v[1] * v[1] - cm::dot(v, v) + r * r;
		let side = [v[0], 0.0, v[2]];
		let alt = if disc >= 0.0 {
			format!("or root down {} m{}", m3s(-v[1] - jm::sqrt(disc) + 0.002), if g.worst <= 0.05 { " (fix.reach does this when on)" } else { "" })
		} else {
			format!("or root {} m toward the foot (the foot is {} m sideways of the hip: the root and foot keys disagree)", vec(&cm::scale(cm::norm(side), cm::len(side) - r * 0.95)), m3s(cm::len(side)))
		};
		let d = cm::scale(cm::norm(cm::sub(h, t)), need);
		return Some(Hint { cause: x.cause(&format!("foot_{}", k), f), hint: format!("foot_{}: move {} m toward the hip at f{}, {}", k, vec(&d), f, alt), fix: Some(Fix::delta(&format!("foot_{}", k), f as f64, d)) });
	}
	let sk = x.sk();
	let s_name = big(&k);
	let dir = cm::norm(cm::sub(fr.s.p[ix(sk, &format!("{}Hand", s_name))], fr.s.p[ix(sk, &format!("{}Arm", s_name))]));
	// a target nearer the shoulder than the elbow folds (compiler/limbs.js): out from the shoulder, or the body back from it
	let fold = fr.diag.get(&format!("arm_fold_{}", k));
	if truthy(fold) {
		let r = out.move_hint(x, &format!("hand_{}", k), f, cm::scale(dir, need), &format!(" (the hand target is {} m inside the forearm's reach: the elbow would fold {}deg; it bends to {}deg and stops at {}deg)", m3s(g.worst), ns(jm::round(nn(fold, f64::NAN))), ns(out.elbow_fold()), ns(out.elbow_stop())));
		return Some(Hint { cause: r.cause, hint: format!("{}, or bring root {} m back from it", r.hint, vec(&cm::scale([-dir[0], 0.0, -dir[2]], need))), fix: r.fix });
	}
	let r = out.move_hint(x, &format!("hand_{}", k), f, cm::scale(dir, -need), "");
	// a hand on a point the scene or the spec pins (an object anchor, one a goal or contact check names) stays: the body comes closer
	let spec = x.spec();
	let drive = x.hand(&k, f);
	let goals = if spec.get("goals").is_nullish() { JsVal::array(vec![]) } else { spec.get("goals").clone() };
	let contacts = if spec.get("checks").get("contacts").is_nullish() { JsVal::array(vec![]) } else { spec.get("checks").get("contacts").clone() };
	let refs = super::patch::stringify(&JsVal::array(vec![goals, contacts]));
	let pinned = drive.anchor.as_ref().is_some_and(|a| spec.get("anchors").get(a).get("kind").str() == Some("object") || refs.contains(&format!("\"anchor:{}\"", a)));
	let fit = drive.fit.map(|i| spec.get("fits").get(&i.to_string()).clone()).unwrap_or(JsVal::Undef);
	// a fit pushes the wrist target far past reach; the body comes as far as the effector is short
	let eff_prop = fit.get("effector").get("prop");
	let eff = if truthy(eff_prop) { fr.diag.get("props").get(&js_str(eff_prop)).get(&js_str(fit.get("effector").get("point"))).v3() } else { None };
	let gap = match eff {
		Some(e) => {
			let anchor = point_on(x, fr, &format!("anchor:{}", drive.anchor.clone().unwrap_or_else(|| "undefined".into()))).expect("Cannot read properties of undefined (the anchor)");
			cm::dist(e, cm::add(anchor, fit.get("offset").v3().unwrap_or([0.0, 0.0, 0.0]))) + 0.01
		}
		None => need,
	};
	if pinned {
		if let Some(body) = body_move(x, &k, f, jm::min(need, gap), "") {
			return Some(Hint { cause: r.cause, hint: format!("{} (out of reach by {} m), or {}", body.hint, m3s(g.worst), r.hint), fix: Some(body.fix) });
		}
	}
	Some(Hint { cause: r.cause, hint: format!("{} (out of reach by {} m), or bring root {} m closer", r.hint, m3s(g.worst), vec(&cm::scale([dir[0], 0.0, dir[2]], need))), fix: r.fix })
}

pub fn knee(x: &dyn Explain, g: &Group) -> Option<Hint> {
	let k = side_of(&g.subject);
	let s_name = big(k);
	let f = g.worst_frame;
	let sk = x.sk();
	let p = &x.fr(f).s.p;
	if g.subject.contains("backward") {
		let conv = "a knee pole is +z forward, +x the character's left";
		return Some(match knee_pole(x, s_name, f) {
			None => Hint { cause: x.cause(&format!("knee_{}", k), f), hint: format!("knee_{}: the knee bends away from its front at f{}; key a pole toward the front of the knee there ({})", k, f, conv), fix: None },
			Some(pole) => Hint {
				cause: x.cause(&format!("knee_{}", k), f),
				hint: format!("knee_{}: key {} (body frame: the knee's front, the hips' forward down the leg) at f{}; {}", k, vec(&pole), f, conv),
				fix: Some(Fix::value(&format!("knee_{}", k), f as f64, JsVal::from_v3(pole))),
			},
		});
	}
	// past the stop (the solver stops every knee at KNEE_STOP, so this pose came from outside it): the hips up off the foot
	if g.subject.contains(" folds ") {
		let why = format!(" (the knee folds {}deg, past its {}deg stop; it bends freely to {}deg)", m3s(g.worst), ns(g.limit), ns(x.out().knee_fold()));
		return Some(knee_fold_hint(x, k, f, &why, p[ix(sk, &format!("{}Foot", s_name))]));
	}
	let (h, kn, a) = (p[ix(sk, &format!("{}UpLeg", s_name))], p[ix(sk, &format!("{}Leg", s_name))], p[ix(sk, &format!("{}Foot", s_name))]);
	let (la, lb) = (cm::dist(h, kn), cm::dist(kn, a));
	let inner = (180.0 - (g.limit - 5.0)) * std::f64::consts::PI / 180.0;
	let want = jm::sqrt(la * la + lb * lb - 2.0 * la * lb * jm::cos(inner));
	let d = cm::scale(cm::norm(cm::sub(a, h)), want - cm::dist(h, a));
	Some(Hint {
		cause: x.cause(&format!("foot_{}", k), f),
		hint: format!("foot_{}: move {} m away from the hip at f{} (the knee folds {} deg, limit {})", k, vec(&d), f, m3s(g.worst), ns(g.limit)),
		fix: Some(Fix::delta(&format!("foot_{}", k), f as f64, d)),
	})
}

// the solver stops every elbow at ELBOW_STOP, so a fold past it comes from outside the solver: the hand out from the shoulder
pub fn elbow(x: &dyn Explain, g: &Group) -> Option<Hint> {
	let k = side_of(&g.subject);
	let s_name = big(k);
	let f = g.worst_frame;
	let sk = x.sk();
	let p = &x.fr(f).s.p;
	let out = x.out();
	let (a, e, w) = (p[ix(sk, &format!("{}Arm", s_name))], p[ix(sk, &format!("{}ForeArm", s_name))], p[ix(sk, &format!("{}Hand", s_name))]);
	let delta = cm::scale(cm::norm(cm::sub(w, a)), out.reach_at(cm::dist(a, e), cm::dist(e, w), out.elbow_fold()) - cm::dist(a, w));
	Some(out.move_hint(x, &format!("hand_{}", k), f, delta, &format!(" (the elbow folds {}deg, past its {}deg stop; it bends freely to {}deg)", m3s(g.worst), ns(g.limit), ns(out.elbow_fold()))))
}

pub fn flip(x: &dyn Explain, g: &Group) -> Option<Hint> {
	// /^(Left|Right)(Leg|ForeArm) /
	let (s_name, rest) = if let Some(r) = g.subject.strip_prefix("Left") { ("Left", r) } else { ("Right", g.subject.strip_prefix("Right")?) };
	let limb_name = if rest.starts_with("Leg ") { "Leg" } else if rest.starts_with("ForeArm ") { "ForeArm" } else { return None };
	let f = g.worst_frame;
	let k = side_of(s_name);
	let [r, m, e, pole] = limb(limb_name);
	let sk = x.sk();
	let out = x.out();
	let spec = x.spec();
	// / over (\d+) frames$/
	let gap = g.subject.strip_suffix(" frames").and_then(|h| h.rsplit_once(" over ")).map(|(_, d)| d).filter(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit())).map(|d| d.parse::<f64>().unwrap_or(f64::NAN)).unwrap_or(1.0);
	// an elbow on its stop: the target passes near the shoulder and the stopped hand swings round it, whatever the pole
	let fd = &x.fr(f).diag;
	let arm_fold = fd.get(&format!("arm_fold_{}", k));
	let hold_fold = fd.get(&format!("hold_{}", k)).get("fold");
	let asked = if limb_name == "ForeArm" { if arm_fold.is_nullish() { hold_fold.clone() } else { arm_fold.clone() } } else { JsVal::Bool(false) };
	if truthy(&asked) {
		let held = if truthy(hold_fold) {
			entries(spec.get("objects")).into_iter().find(|(_, o)| !items(o.get("keys")).is_empty() && spec.get("props").get(&js_str(o.get("prop"))).get("hand").str() == Some(k)).map(|(id, _)| id)
		} else {
			None
		};
		return Some(Hint {
			cause: match &held { Some(h) => format!("objects.{}.keys", h), None => x.cause(&x.hand(k, f).ch, f) },
			hint: format!("the {} the elbow to fold {}deg at f{}, past its {}deg stop, so the hand swings round the shoulder on the stop: move {} out from the shoulder (REACH says how far)",
				match &held { Some(h) => format!("keys of {} ask", h), None => "hand target asks".into() }, ns(jm::round(nn(&asked, f64::NAN))), f, ns(out.elbow_stop()), if held.is_some() { "the keyed pose" } else { "the target" }),
			fix: None,
		});
	}
	let bend_at = |q: i64| {
		let p = &x.fr(q).s.p;
		let j = |n: &str| p[ix(sk, &format!("{}{}", s_name, n))];
		cm::angle(cm::sub(j(m), j(r)), cm::sub(j(e), j(m)))
	};
	// a flip over several frames passed through the straight (or folded) frames between: the straightest names it
	let count = jm::max(1.0, gap - 1.0) as i64;
	let frames: Vec<i64> = (0..count).map(|i| if gap > 1.0 { f - 1 - i } else { f }).collect();
	let fb = frames.iter().skip(1).fold(frames[0], |p, q| if bend_at(*q) < bend_at(p) { *q } else { p });
	let bend = bend_at(fb);
	let ch = format!("{}_{}", pole, k);
	let prev_pole = baked_at(out, &ch, (f - 1).max(0)).clone();
	if truthy(&prev_pole) && cm::len(v3_of(&prev_pole)) < 0.5 {
		return Some(Hint { cause: x.cause(&ch, f), hint: format!("{}: the pole passes near zero (length {}) at f{} while it turns between opposite keys; add an in-between pole key (e.g. the average direction, normalised) so it turns, not shrinks", ch, m3s(cm::len(v3_of(&prev_pole))), f), fix: None });
	}
	let leg = limb_name == "Leg";
	let straight = if bend < 12.0 { format!("the limb is almost straight at f{} (bend {} deg), so the pole cannot hold it: bring the {} target ~0.02 m toward the {}, or ", fb, m3s(bend), if leg { "foot" } else { "hand" }, if leg { "hip" } else { "shoulder" }) } else { String::new() };
	let held = truthy(&prev_pole);
	Some(Hint {
		cause: x.cause(&ch, f),
		hint: format!("{}: {}keep the pole on one side through f{}{}", ch, straight, f, if held { format!(" (key {} there)", vec(&v3_of(&prev_pole))) } else { String::new() }),
		fix: if held { Some(Fix::value(&ch, f as f64, prev_pole)) } else { None },
	})
}

pub fn slide(x: &dyn Explain, g: &Group) -> Option<Hint> {
	let k = side_of(&g.subject);
	let s_name = big(k);
	let key = if g.subject.contains("heel") { "heel" } else { "ball" };
	let out = x.out();
	let f0 = (g.first - 1).max(0);
	let at = |f: i64| {
		let s = out.sole_points(x.sk(), &x.fr(f).s, s_name);
		if key == "heel" { s.heel } else { s.ball }
	};
	let (a_last, a_f0) = (at(g.last), at(f0));
	let slid = jm::hypot2(a_last[0] - a_f0[0], a_last[2] - a_f0[2]);
	let hold = baked_at(out, &format!("foot_{}", k), f0).clone();
	// the ankle stays and the foot turns flat on the floor (fyaw): the turn is the slide
	let turn = out.baked().get(&format!("fyaw_{}", k));
	let end = baked_at(out, &format!("foot_{}", k), g.last);
	let tn = |f: i64| nn(baked_at(out, &format!("fyaw_{}", k), f), f64::NAN);
	if truthy(turn) && truthy(&hold) && truthy(end) {
		let (hv, ev) = (v3_of(&hold), v3_of(end));
		if jm::hypot2(ev[0] - hv[0], ev[2] - hv[2]) < slid / 2.0 && (tn(g.last) - tn(f0)).abs() > 1.0 {
			return Some(Hint {
				cause: x.cause(&format!("fyaw_{}", k), g.worst_frame),
				hint: format!("fyaw_{}: the flat foot turns {} -> {} deg over f{}-f{} and the {} slides {} m; key fyaw_{} {} at f{} so it turns once the foot is up, or lift the heel first (fpitch_{} +) so it pivots on the ball", k, m3s(tn(f0)), m3s(tn(g.last)), f0, g.last, key, m3s(slid), k, m3s(tn(f0)), g.last, k),
				fix: Some(Fix::value(&format!("fyaw_{}", k), g.last as f64, baked_at(out, &format!("fyaw_{}", k), f0).clone())),
			});
		}
	}
	let held = truthy(&hold);
	Some(Hint {
		cause: x.cause(&format!("foot_{}", k), g.worst_frame),
		hint: format!("foot_{}: hold it still over f{}-f{}{}; the {} slides {} m{}", k, f0, g.last, if held { format!(" (key {} at both ends)", vec(&v3_of(&hold))) } else { String::new() }, key, m3s(slid), if slid < 0.01 { "; fix.slide locks this when on" } else { "" }),
		fix: if held { Some(Fix::value(&format!("foot_{}", k), g.last as f64, hold)) } else { None },
	})
}

pub fn speed(x: &dyn Explain, g: &Group) -> Option<Hint> {
	speed_hint(x, g, 1.0)
}
pub fn pop(x: &dyn Explain, g: &Group) -> Option<Hint> {
	speed_hint(x, g, 0.5)
}

pub fn float(x: &dyn Explain, g: &Group) -> Option<Hint> {
	let out = x.out();
	let base = format!("over f{}-f{} lower the root or key foot_l/foot_r back onto the ground, the floor or the top of an object under the foot (the ankle stands {} m above it); a jump needs the hips to rise and fall; a seat or ledge the hips rest on goes in checks.supports (a foot on an object's top needs none)", g.first, g.last, ns(out.ankle_y(x.sk())));
	let m2 = |v: f64| fx(jm::round(v * 100.0) / 100.0, 2);
	match float_arc(x, g) {
		None => Some(Hint { cause: x.cause("root", g.worst_frame), hint: base, fix: None }),
		Some(FloatArc::Presc { off, frames, apex, height, fits, from, to }) => {
			let other = fits >= 2.0 && fits != frames;
			Some(Hint {
				cause: x.cause("root", g.worst_frame),
				hint: format!("hips held {} m {} a ballistic arc over {} frames (f{}-f{}): either {} the apex to {} m above takeoff{}; or {}", m2(off.abs()), if off > 0.0 { "below" } else { "above" }, ns(frames), from, to, if apex > height { "raise" } else { "lower" }, m2(apex),
					if other { format!(", or {} the air run to {} frames for this apex ({} m)", if fits < frames { "shorten" } else { "lengthen" }, ns(fits), m2(height)) } else { String::new() }, base),
				fix: None,
			})
		}
		Some(FloatArc::Arc { f, dy, from, to, arc_from, delta, f0, keys }) => {
			let follow = if keys.len() > 1 { format!(" (keys at {} follow the arc)", keys.iter().map(|(kf, kd)| format!("f{} {}", kf, vec(&[0.0, *kd, 0.0]))).collect::<Vec<_>>().join(", ")) } else { String::new() };
			// the ops read the frames' root channels when the hint is made (the JS closure reads X.fr later: the same frames)
			let mut roots: Vec<(i64, JsVal)> = Vec::new();
			for q in keys.iter().map(|k| k.0).chain([from, to]) {
				if !roots.iter().any(|(g, _)| *g == q) {
					roots.push((q, x.fr(q).c.get("root").clone()));
				}
			}
			let ops_keys = keys.clone();
			let ops = Rc::new(move |user: &JsVal| Some(arc_ops(user, &ops_keys, from, to, &|f| dy_at(&delta, f0, arc_from, f), &roots)));
			Some(Hint {
				cause: x.cause("root", f),
				hint: format!("hips should be {} cm {} at f{} (ballistic arc from f{} to f{}): root {} m there{}; or {}", ns(jm::round(dy.abs() * 100.0)), if dy < 0.0 { "lower" } else { "higher" }, f, from, to, vec(&[0.0, dy, 0.0]), follow, base),
				fix: Some(Fix { ops: Some(ops), ..Fix::delta("root", f as f64, [0.0, dy, 0.0]) }),
			})
		}
	}
}

pub fn length(_x: &dyn Explain, _g: &Group) -> Option<Hint> {
	Some(Hint { cause: "compiler".into(), hint: "a bone changed length: report the spec, this is a compiler fault".into(), fix: None })
}

fn check_of(x: &dyn Explain, list: &str, g: &Group) -> Option<JsVal> {
	items(x.spec().get("checks").get(list)).iter().find(|c| g.subject.starts_with(&format!("{}:", js_str(c.get("name"))))).cloned()
}
/// /^prop:([^.]+)/
fn prop_name(r: &str) -> Option<&str> {
	let rest = r.strip_prefix("prop:")?;
	let p = rest.split('.').next().unwrap_or("");
	(!p.is_empty()).then_some(p)
}

pub fn contact(x: &dyn Explain, g: &Group) -> Option<Hint> {
	let ck = check_of(x, "contacts", g)?;
	let f = g.worst_frame;
	let i = x.rel(f);
	let out = x.out();
	let spec = x.spec();
	let (point, target) = (js_str(ck.get("point")), js_str(ck.get("target")));
	let a = point_of(out, i, &point).expect("Cannot read properties of null (the contact point)");
	let b = point_of(out, i, &target).expect("Cannot read properties of null (the contact target)");
	let delta = cm::sub(b, a);
	let prop = prop_name(&point);
	let k_val = match prop {
		Some(p) => spec.get("props").get(p).get("hand").clone(),
		None => JsVal::Str(side_of(point.get(6..).unwrap_or("")).into()),
	};
	let k = js_str(&k_val);
	let diag = &x.fr(f).diag;
	let over = jm::max(nn(diag.get(&format!("reach_over_{}", k)), 0.0), nn(diag.get(&format!("arm_miss_{}", k)), 0.0));
	let anchor = target.strip_prefix("anchor:").filter(|a| !a.is_empty());
	let anchor_val = anchor.map(|a| JsVal::Str(a.into())).unwrap_or(JsVal::Undef);
	let fit = items(spec.get("fits")).iter().position(|ft| ft.get("side") == &k_val && ft.get("anchor") == &anchor_val);
	let cause = match fit {
		Some(fi) => format!("fits[{}] ({} -> anchor {})", fi, k, anchor.unwrap_or("undefined")),
		None => out.move_hint(x, &format!("hand_{}", k), f, delta, "").cause,
	};
	let to_root = cm::scale(cm::norm([delta[0], 0.0, delta[2]]), over + 0.01);
	let fold = diag.get(&format!("arm_fold_{}", k));
	let target_name = anchor.unwrap_or("the target");
	if over > 0.002 && truthy(fold) {
		let sh = x.fr(f).s.p[ix(x.sk(), &format!("{}Arm", big(&k)))];
		let back = cm::scale(cm::norm([sh[0] - b[0], 0.0, sh[2] - b[2]]), over + 0.01);
		return Some(Hint { cause, hint: format!("inside the forearm's reach by {} m at f{} (the elbow would fold {}deg; it stops at {}deg): bring root {} m back from {}, or move the target out from the shoulder", m3s(over), f, ns(jm::round(nn(fold, f64::NAN))), ns(out.elbow_stop()), vec(&back), target_name), fix: Some(Fix::delta("root", f as f64, back)) });
	}
	if over > 0.002 {
		return Some(Hint { cause, hint: format!("out of reach by {} m at f{}: bring root {} m toward {}, or move the target", m3s(over), f, vec(&to_root), target_name), fix: Some(Fix::delta("root", f as f64, to_root)) });
	}
	let r = out.move_hint(x, &format!("hand_{}", k), f, delta, "");
	let add = match (fit, anchor) {
		(None, Some(an)) => format!("; or add fits: [{{ side: \"{}\", anchor: \"{}\", effector: {} }}]", k, an, match prop {
			Some(p) => format!("{{ prop: \"{}\", point: \"{}\" }}", p, point.split('.').nth(1).unwrap_or("undefined")),
			None => "{ joints: [...] }".into(),
		}),
		_ => String::new(),
	};
	Some(Hint { cause, hint: format!("{}{}", r.hint, add), fix: r.fix })
}

pub fn orient(x: &dyn Explain, g: &Group) -> Option<Hint> {
	let ck = check_of(x, "orient", g)?;
	let f = g.worst_frame;
	let spec = x.spec();
	let out = x.out();
	let from_ref = js_str(ck.get("from"));
	let k = match prop_name(&from_ref) {
		Some(p) => js_str(spec.get("props").get(p).get("hand")),
		None => side_of(from_ref.get(6..).unwrap_or("")).to_string(),
	};
	let min_cos = nn(ck.get("minCos"), 0.64);
	let to_ref = js_str(ck.get("to"));
	let along = ck.get("along").clone();
	let sk = x.sk();
	let cos = |fr: &Frame| {
		let dir = match along.str() {
			Some("up") => [0.0, 1.0, 0.0],
			Some("face") => out.carried(sk, &fr.s, ix(sk, "Head"), [0.0, 0.0, 1.0]),
			_ => cm::norm(v3_of(&along)),
		};
		let (t, fm) = (point_on(x, fr, &to_ref).expect("orient: the to point"), point_on(x, fr, &from_ref).expect("orient: the from point"));
		cm::dot(cm::norm(cm::sub(t, fm)), dir)
	};
	let c = out.channels_at(f);
	let tw = nn(c.get(&format!("wtwist_{}", k)), 0.0);
	let fxv = nn(c.get(&format!("wflex_{}", k)), 0.0);
	let (twc, flc) = (format!("wtwist_{}", k), format!("wflex_{}", k));
	let tries = [(twc.clone(), cm::clamp(tw + 15.0, -85.0, 85.0), 15.0), (twc.clone(), cm::clamp(tw - 15.0, -85.0, 85.0), 15.0), (flc.clone(), cm::clamp(fxv + 15.0, -70.0, 70.0), 15.0), (flc.clone(), cm::clamp(fxv - 15.0, -70.0, 70.0), 15.0)];
	let (best, base) = probe(x, f, &tries, &cos);
	let Some(best) = best else {
		return Some(Hint { cause: x.cause(&twc, f), hint: format!("turn the prop another way: wrist twist/flex do not help at f{} (cos {}, needs {}); change elbow_{} or the prop points", f, m3s(base), ns(min_cos), k), fix: None });
	};
	let twist = best.ch.starts_with("wtwist");
	let (from, lim) = if twist { (tw, 85.0) } else { (fxv, 70.0) };
	let want = cm::clamp(from + (best.value - from) * jm::min(4.0, (min_cos - base + 0.03) / best.gain), -lim, lim);
	Some(Hint { cause: x.cause(&best.ch, f), hint: format!("{}: key {} deg at f{} (now {}; cos {}, needs {})", best.ch, m3s(want), f, m3s(from), m3s(base), ns(min_cos)), fix: Some(Fix::value(&best.ch, f as f64, num(want))) })
}

pub fn below(x: &dyn Explain, g: &Group) -> Option<Hint> {
	let ck = check_of(x, "below", g)?;
	let f = g.worst_frame;
	let out = x.out();
	let sk = x.sk();
	let (joint, rf) = (js_str(ck.get("joint")), js_str(ck.get("ref")));
	let k = side_of(&joint);
	let ch = format!("{}_{}", if joint.contains("Leg") { "knee" } else { "elbow" }, k);
	let c0 = out.channels_at(f);
	let pole = c0.get(&ch).v3().unwrap_or([0.0, -1.0, -0.3]);
	let drop = |fr: &Frame| fr.s.p[ix(sk, &rf)][1] - fr.s.p[ix(sk, &joint)][1];
	// candidate poles (body frame), nearest to the current one first among those that are enough
	let min = nn(ck.get("min"), 0.08);
	let need = min + 0.01;
	let base = drop(x.fr(f));
	let polls: [V3; 9] = [[0.0, -1.0, 0.0], [0.5, -1.0, 0.0], [-0.5, -1.0, 0.0], [0.0, -1.0, -0.4], [0.0, -1.0, 0.4], [0.5, -1.0, 0.5], [-0.5, -1.0, 0.5], [0.5, -1.0, -0.4], [-0.5, -1.0, -0.4]];
	let mut tries: Vec<(V3, f64, f64)> = polls.iter().map(|p| (*p, drop(&out.solve_frame(&spread(&c0, &JsVal::object(vec![(ch.clone(), JsVal::from_v3(*p))])), f)), cm::angle(*p, pole))).collect();
	let mut ok: Vec<(V3, f64, f64)> = tries.iter().copied().filter(|t| t.1 >= need).collect();
	ok.sort_by(|p, q| order(p.2, q.2));
	let best = match ok.first() {
		Some(b) => *b,
		None => {
			tries.sort_by(|p, q| order(q.1, p.1));
			tries[0]
		}
	};
	if !(best.1 > base) {
		return Some(Hint { cause: x.cause(&ch, f), hint: format!("{}: no pole change lowers {} at f{}; lower the hand target instead", ch, joint, f), fix: None });
	}
	Some(Hint {
		cause: x.cause(&ch, f),
		hint: format!("{}: key {} (body frame: +y up, +z forward) at f{} ({} {} m below {} -> {}, needs {})", ch, vec(&best.0), f, joint, m3s(base), rf, m3s(best.1), ns(min)),
		fix: Some(Fix::value(&ch, f as f64, JsVal::from_v3(best.0))),
	})
}

pub fn appear(x: &dyn Explain, g: &Group) -> Option<Hint> {
	let ck = check_of(x, "appear", g)?;
	let f = g.worst_frame;
	let out = x.out();
	let f0 = out.f0();
	let (joint, anchor, channel) = (js_str(ck.get("joint")), js_str(ck.get("anchor")), js_str(ck.get("channel")));
	let mut best: Option<(i64, f64)> = None;
	for q in (f0.max(f - 24))..=((f0 + out.frames().len() as i64 - 1).min(f + 24)) {
		let a = point_of(out, x.rel(q), &format!("joint:{}", joint)).expect("APPEAR: the joint");
		let b = point_of(out, x.rel(q), &format!("anchor:{}", anchor)).expect("APPEAR: the anchor");
		let d = cm::len(cm::sub(a, b));
		if best.is_none_or(|bst| d < bst.1) {
			best = Some((q, d));
		}
	}
	let (bq, bd) = best.expect("Cannot read properties of null (reading 'd')");
	let tol = nn(ck.get("tol"), 0.035);
	Some(Hint {
		cause: x.cause(&channel, f),
		hint: if bd <= tol {
			format!("{}: move the step from f{} to f{} ({} {} m from {} there)", channel, f, bq, joint, m3s(bd), anchor)
		} else {
			format!("{} never gets within {} m of {} near f{} (closest {} m at f{}): hold its weight w_{}_{} at 1 around the switch", joint, ns(tol), anchor, f, m3s(bd), bq, anchor, side_of(&joint))
		},
		fix: None,
	})
}

/// motionHints: the hint functions by kind.
pub fn motion_hints(kind: &str) -> Option<fn(&dyn Explain, &Group) -> Option<Hint>> {
	Some(match kind {
		"REACH" => reach,
		"KNEE" => knee,
		"ELBOW" => elbow,
		"FLIP" => flip,
		"SLIDE" => slide,
		"SPEED" => speed,
		"POP" | "ACC" => pop,
		"FLOAT" => float,
		"LENGTH" => length,
		"CONTACT" => contact,
		"ORIENT" => orient,
		"BELOW" => below,
		"APPEAR" => appear,
		_ => return None,
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn subjects() {
		assert_eq!(run_of("no foot on the ground f10-f14, hips fall at 0% of g"), Some((10, 14)));
		assert_eq!(run_of("f10-f14"), None);
		assert_eq!(miss_subject("leg_miss_l"), Some(("leg", "l")));
		assert_eq!(miss_subject("arm_miss_x"), None);
		assert_eq!(prop_name("prop:cup.rim"), Some("cup"));
		assert_eq!(weight_of("armw_l"), 0.5);
		assert_eq!(weight_of("fyaw_l"), 0.01);
		assert_eq!(dy_at(&[0.1, 0.2, 0.3], 0, 4, 6.0), 0.2);
		assert_eq!(dy_at(&[0.1, 0.2, 0.3], 0, 4, 6.5), 0.0);
	}
	#[test]
	fn arc_keys() {
		let user = obj(vec![("keys", JsVal::array(vec![obj(vec![("f", num(12.0)), ("set", obj(vec![("root", JsVal::array(vec![num(0.0), num(1.0), num(0.0)]))]))])]))]);
		let roots = vec![(10, JsVal::array(vec![num(0.0), num(0.9), num(0.0)])), (20, JsVal::array(vec![num(0.0), num(0.95), num(0.0)])), (8, JsVal::array(vec![num(0.0), num(0.9), num(0.0)])), (24, JsVal::array(vec![num(0.0), num(0.9), num(0.0)]))];
		let ops = arc_ops(&user, &[(10, 0.05), (20, 0.02)], 8, 24, &|_| 0.04, &roots);
		// key 0 (f12, within 2 of f10) moves by the arc at its own frame; f20 gets a key; the anchors f8 and f24 keep theirs (f8: none near)
		assert_eq!(ops[0].get("path").str(), Some("/keys/0/set/root"));
		assert_eq!(ops[0].get("value"), &JsVal::array(vec![num(0.0), num(1.04), num(0.0)]));
		assert_eq!(ops[1].get("value").get("f"), &num(20.0));
		assert_eq!(ops.len(), 4);
	}
}
