//! qa/hints-contact.js: hints for contact-type issues: a body part inside a box, the floor, the head, the torso or the
//! other limb. Each answers a world move (direction x amount) for whatever drives that part.
use super::com::{balance_at, offset_words};
use super::explain::{gi, gs, Ctx, Driver};
use super::fmt::{m3, vec};
use super::foot_checks::{foot_depths, foot_probes};
use super::geometry::{ankle_y, box_normal, capsules_for, head_depth, leg_gap, sd_box, seg_dist, seg_points, Capsule};
use super::goals::vstr;
use super::host::*;
use crate::math as jm;
use cc_doc::Value;

const MARGIN: f64 = 0.003;
/// The most a foot hint lifts a foot over a body it went into through a side (a stair riser); higher, it backs out.
const LIFT_MAX: f64 = 0.25;

/// A group's number field (NaN when none).
pub fn gn(g: &Value, key: &str) -> f64 {
	num(get(g, key)).unwrap_or(f64::NAN)
}

/// sideOf: /(^|_)l$|^Left/ -> "l", /(^|_)r$|^Right/ -> "r".
pub fn side_of(name: &str) -> Option<&'static str> {
	if name == "l" || name.ends_with("_l") || name.starts_with("Left") {
		Some("l")
	} else if name == "r" || name.ends_with("_r") || name.starts_with("Right") {
		Some("r")
	} else {
		None
	}
}

/// A fix { channel, f, delta }.
pub fn fix_delta(channel: &str, f: i64, delta: V3) -> Value {
	Value::obj(vec![("channel", Value::str(channel)), ("f", Value::Num(f as f64)), ("delta", vv(delta))])
}
/// A fix { channel, f, value }.
pub fn fix_value(channel: &str, f: i64, value: Value) -> Value {
	Value::obj(vec![("channel", Value::str(channel)), ("f", Value::Num(f as f64)), ("value", value)])
}
fn fix_path(path: String, delta: V3) -> Value {
	Value::obj(vec![("path", Value::str(path)), ("delta", vv(delta))])
}

/// fix moving anchor `name` of hand k by a world delta at f: its own point, in the frame that point is written in.
fn anchor_fix(x: &Ctx, name: &str, f: i64, delta: V3, k: &str) -> Option<Value> {
	let a = get(get(x.spec, "anchors"), name);
	let path = |field: &str| format!("/anchors/{name}/{field}");
	match s(get(a, "kind")) {
		Some("world") => Some(fix_path(path("p"), delta)),
		Some("body") => Some(fix_path(path("p"), apply(&ry(-num(get(&x.fr(f).c, "yaw")).unwrap_or(0.0)), delta))),
		Some("bone") | Some("segment") | Some("prop") | Some("person") => Some(fix_path(path("offset"), delta)),
		Some("object") => {
			// local is in the object's axes where that hand's target read it (anchors.js objectFrame)
			let fr = x.fr(f);
			let mut diag = if is_obj(&fr.diag) { fr.diag.clone() } else { Value::Obj(Vec::new()) };
			diag.set("frame", Value::Num(f as f64));
			let at_f = Frame { s: fr.s.clone(), diag, c: fr.c.clone() };
			let r = x.out.object_frame(a, name, &at_f, k);
			Some(fix_path(path("local"), apply(&t(&r), delta)))
		}
		_ => None,
	}
}

/// True when `local` (+ delta), a point in body `id`'s axes from its base pivot, is inside that body (a group: never).
fn inside_body(x: &Ctx, id: &str, local: &Value, delta: Option<V3>) -> bool {
	let Some(half) = v3(get(get(get(x.out.scene(), "objects"), id), "half")) else { return false };
	let a = v3(local).unwrap_or([0.0; 3]);
	let d = delta.unwrap_or([0.0; 3]);
	let q = [a[0] + d[0], a[1] + d[1], a[2] + d[2]];
	q[0].abs() < half[0] && q[1] > 0.0 && q[1] < 2.0 * half[1] && q[2].abs() < half[2]
}

/// The hint for a hand on an object anchor with no fit of that hand: the weight puts only the wrist on the point and
/// the hand keeps its own turn. reachGrip puts the hand on with a fit; the move stays as the second choice unless it
/// puts the point inside the body, where its fix is dropped. None when the hand has a fit or is not on an object
/// anchor, and on the carrying hand's own anchor on what it carries.
fn bare_anchor_hint(x: &Ctx, d: &Driver, k: &str, mv: &Hint, why: &str) -> Option<Hint> {
	let anchor = d.anchor.as_deref()?;
	let a = get(get(x.spec, "anchors"), anchor);
	if s(get(a, "kind")) != Some("object") || d.fit.is_some() {
		return None;
	}
	let obj = vstr(get(a, "object"));
	let mut ids = vec![obj.clone()];
	ids.extend(arr(get(get(get(x.out.scene(), "objects"), &obj), "ancestors")).iter().map(vstr));
	let props = get(x.spec, "props");
	let objects = get(x.spec, "objects");
	if ids.iter().any(|id| s(get(get(props, &vstr(get(get(objects, id), "prop"))), "hand")) == Some(k)) {
		return None;
	}
	let fix_path_is = mv.fix.as_ref().is_some_and(|f| s(get(f, "path")) == Some(format!("/anchors/{anchor}/local").as_str()));
	let inside = fix_path_is && inside_body(x, &obj, get(a, "local"), mv.fix.as_ref().and_then(|f| v3(get(f, "delta"))));
	let grasp = get(a, "grasp");
	if !truthy(grasp) && !inside {
		return None;
	}
	let bare = format!(
		"anchor {anchor} has no fit, so {} puts only the {} wrist on its point and the hand keeps its own turn{}",
		d.ch,
		if k == "l" { "left" } else { "right" },
		if truthy(grasp) { format!(" (grasp {} turns the hand only through a fit)", vstr(grasp)) } else { String::new() }
	);
	let grip = format!("put the hand on {obj} with reachGrip {{ anchor: \"{anchor}\", side: \"{k}\" }} over that span (a fit that takes the grasp, closes the fingers and lets the hand touch {obj})");
	if inside {
		return Some(Hint { cause: mv.cause.clone(), hint: format!("{bare}: {grip}; moving the point would put the wrist inside {obj}{why}"), fix: None });
	}
	Some(Hint { cause: mv.cause.clone(), hint: format!("{bare}: {grip}, or {}", mv.hint), fix: mv.fix.clone() })
}

/// cause + hint (+ fix) for moving a body part (capsule name, prop_<name>, hand_<k>) by `delta` at frame f.
pub fn move_hint(x: &Ctx, part: &str, f: i64, delta: V3, why: &str) -> Hint {
	let prop = part.strip_prefix("prop_").filter(|p| !p.is_empty());
	let k: String = match prop {
		Some(p) => s(get(get(get(x.spec, "props"), p), "hand")).unwrap_or("undefined").to_string(),
		None => side_of(part).unwrap_or("null").to_string(),
	};
	let (label, cause, fix, shown, driver);
	if part.starts_with("hand_") || part.starts_with("farm_") || part.starts_with("uarm_") || prop.is_some() {
		let d = x.hand(&k, f);
		let mut lbl = d.label.clone();
		let fx = match &d.anchor {
			Some(an) => anchor_fix(x, an, f, delta, &k),
			None if d.ch == format!("hand_{k}") => Some(fix_delta(&d.ch, f, delta)),
			None => None,
		};
		// an object anchor moves its point on the object (local, in the object's axes), never the object
		let anchors = get(x.spec, "anchors");
		let on = d.anchor.as_deref().map(|an| get(anchors, an)).filter(|a| s(get(a, "kind")) == Some("object")).map(|a| vstr(get(a, "object")));
		let mut sh = delta;
		if let (Some(on), Some(fx)) = (&on, &fx) {
			lbl = format!("anchors.{}.local (a point on {on}, in {on}'s axes; {on} stays)", d.anchor.as_deref().unwrap_or(""));
			sh = v3(get(fx, "delta")).unwrap_or(delta);
		}
		let cs = match &d.anchor {
			Some(an) => format!("anchor {an}{} via {}", d.fit.map_or(String::new(), |i| format!(" (fits[{i}])")), x.cause(&d.ch, f)),
			None => x.cause(&d.ch, f),
		};
		// a support hold with no local is the compiler's to place (compiler/anchors.js supportAt)
		if let Some(on) = &on {
			let a = get(anchors, d.anchor.as_deref().unwrap_or(""));
			if s(get(a, "grasp")) == Some("support") && a.get("local").is_none() {
				return Hint {
					cause: cs,
					hint: format!("{part} needs {} m at f{f}{why}; anchor {} is a support hold the compiler places on {on} (the palm low on its side face, the fingers under it): keep it without local, which would pin the palm higher with the fingers off the bottom", vec(&delta), d.anchor.as_deref().unwrap_or("")),
					fix: None,
				};
			}
		}
		label = lbl;
		cause = cs;
		fix = fx;
		shown = sh;
		driver = Some(d);
	} else if part.starts_with("shin_") || part.starts_with("foot_") || part.starts_with("sole_") {
		label = format!("foot_{k}");
		cause = x.cause(&label, f);
		fix = Some(fix_delta(&label, f, delta));
		shown = delta;
		driver = None;
	} else {
		// a body held since its key (it breathes and sways there, compiler/idle.js): move what placed it (patch.js hold)
		label = "root".into();
		cause = x.cause("root", f);
		let mut fx = fix_delta("root", f, delta);
		if cause.starts_with("root held since ") {
			fx.set("hold", Value::Bool(true));
		}
		fix = Some(fx);
		shown = delta;
		driver = None;
	}
	// a key the walk generator wrote: the agent changes the walk, not the key
	let spaced = format!(" {cause}");
	let walk = (spaced.contains(" walk ") || spaced.contains(" walkTo ")) && (cause.contains("step") || cause.contains("start") || cause.contains("end"));
	if walk && !label.starts_with("anchor") {
		return Hint { cause, hint: format!("walk path: {label} needs {} m at f{f}{why}; change that walk's heading/turnDistance/step (or give one a {{ range: [lo, hi] }})", vec(&delta)), fix: None };
	}
	let mv = Hint { cause, hint: format!("{label}: move {} m at f{f}{why}", vec(&shown)), fix };
	driver.and_then(|d| bare_anchor_hint(x, &d, &k, &mv, why)).unwrap_or(mv)
}

fn capsule(x: &Ctx, name: &str) -> Option<Capsule> {
	capsules_for(x.sk).into_iter().find(|c| c.0 == name)
}

/// Deepest point of a capsule in a box at frame f and the box's outward normal there.
fn deepest(x: &Ctx, f: i64, part: &str, b: &ObjBox) -> (V3, V3, f64) {
	let (_, ja, jb, _) = capsule(x, part).expect("a capsule of the part");
	let s = &x.fr(f).s;
	let pts = seg_points(s.p[x.i(&ja)], s.p[x.i(&jb)], 9);
	let ds: Vec<f64> = pts.iter().map(|p| sd_box(*p, b)).collect();
	let m = jm::min_of(&ds);
	let i = ds.iter().position(|d| *d == m).unwrap_or(0);
	(pts[i], box_normal(pts[i], b), m)
}

/// The scene body `id` at absolute frame f.
fn box_at(x: &Ctx, f: i64, id: &str) -> Option<ObjBox> {
	x.out.objects_at(x.rel(f)).into_iter().find(|(k, _)| k == id).map(|(_, b)| b)
}

fn box_hint(x: &Ctx, g: &Value, part: &str, id: &str, need: f64) -> Option<Hint> {
	let f = gi(g, "worstFrame");
	let b = box_at(x, f, id)?;
	capsule(x, part)?;
	let (_, n, _) = deepest(x, f, part, &b);
	Some(move_hint(x, part, f, scale(n, need), &format!(" (out of {id})")))
}

/// A foot in a box (foot-checks.js): through a side face the foot rises over the box's top by what its deepest probe
/// lacks, with the way straight out of that side as the other choice; through the top face it comes out along that face.
fn foot_hint(x: &Ctx, g: &Value, part: &str, id: &str) -> Option<Hint> {
	let f = gi(g, "worstFrame");
	let b = box_at(x, f, id)?;
	let probes = foot_probes(x.sk, &x.fr(f).s, if part.ends_with("_l") { "Left" } else { "Right" });
	let d = foot_depths(&probes, &b);
	let need = gn(g, "worst") - gn(g, "limit") + MARGIN;
	if !(d.side > 0.0) {
		return d.top_at.map(|p| move_hint(x, part, f, scale(box_normal(p, &b), need), &format!(" (out of {id}'s top)")));
	}
	let under = |p: V3| 2.0 * b.h()[1] - apply(&t(&b.r), sub(p, b.pos))[1];
	let rise = jm::max_of(&probes.iter().filter(|p| sd_box(**p, &b) < 0.0).map(|p| under(*p)).collect::<Vec<_>>()) + MARGIN;
	let out = scale(box_normal(d.side_at.unwrap_or([f64::NAN; 3]), &b), need);
	// a step's riser is cleared by lifting the swing; a panel the foot kicks or a wall is left the way the foot came
	if rise > LIFT_MAX {
		return Some(move_hint(x, part, f, out, &format!(" (out of {id}'s side)")));
	}
	let mut r = move_hint(x, part, f, apply(&b.r, [0.0, rise, 0.0]), &format!(" (over {id}'s top; its {} m is through a side)", jm::to_fixed(gn(g, "worst"), 3)));
	if r.hint.starts_with("walk path") {
		r.hint += "; a higher lift raises the swing";
	} else {
		r.hint += &format!("; or move {} m out of that side", vec(&out));
	}
	Some(r)
}

fn toward_from(x: &Ctx, g: &Value, part: &str, from: V3, need: f64, what: &str) -> Hint {
	move_hint(x, part, gi(g, "worstFrame"), scale(norm(from), need), &format!(" (away from the {what})"))
}

/// Probe points of a hand or prop at frame f (as the FACE/BODY checks probe them).
fn probes(x: &Ctx, f: i64, nm: &str) -> Vec<V3> {
	let fr = x.fr(f);
	if nm.starts_with("hand_") {
		let side = if nm.ends_with('l') { "Left" } else { "Right" };
		return seg_points(fr.s.p[x.i(&format!("{side}Hand"))], fr.s.p[x.i(&format!("{side}HandMiddle3"))], 5);
	}
	let name = nm.get(5..).unwrap_or("");
	entries(get(get(&fr.diag, "props"), name)).iter().filter(|(k, _)| k != "origin").filter_map(|(_, p)| v3(p)).collect()
}

/// The most a hand's reachGrip world anchor rises over a scene box's top it went into (#819).
const GRIP_LIFT: f64 = 0.035;
/// A hand whose reachGrip world anchor sits too low over a scene box's top: that anchor rises by what the hit lacks.
fn grip_lift(x: &Ctx, g: &Value, part: &str, id: &str, need: f64) -> Option<Hint> {
	let f = gi(g, "worstFrame");
	let k = side_of(part).unwrap_or("null");
	let b = box_at(x, f, id);
	let d = x.hand(k, f);
	let grip = d.anchor.is_some() && x.keys(&d.ch).iter().any(|key| key.src.ends_with(" reachGrip"));
	let hand_part = part == "hand_l" || part == "hand_r";
	let world = d.anchor.as_deref().is_some_and(|an| s(get(get(get(x.spec, "anchors"), an), "kind")) == Some("world"));
	let b = b?;
	if !hand_part || truthy(get(get(x.spec, "objects"), id)) || !grip || !world || !(need > 0.0 && need <= GRIP_LIFT) {
		return None;
	}
	(deepest(x, f, part, &b).1[1] > 0.5).then(|| move_hint(x, part, f, [0.0, need, 0.0], &format!(" (over {id}'s top)")))
}

/// "<a> into <b>": (a, b) with no white space in either (/^(\S+) into (\S+)$/).
fn into_pair(subject: &str) -> Option<(&str, &str)> {
	let (a, b) = subject.split_once(" into ")?;
	let ok = |t: &str| !t.is_empty() && !t.contains(char::is_whitespace);
	(ok(a) && ok(b)).then_some((a, b))
}

/// BODY's move: an arm out along the fitted skin where it goes deepest, else a part out of the torso capsule.
fn body_hint(x: &Ctx, g: &Value) -> Option<Hint> {
	let (nm, part) = into_pair(gs(g, "subject")).unwrap_or(("", ""));
	let cap = capsule(x, part);
	let f = gi(g, "worstFrame");
	let s = &x.fr(f).s;
	let need = gn(g, "worst") - gn(g, "limit") + MARGIN;
	// an arm on the fitted skin (body-checks.js): the hand target moves out along the skin where it goes deepest
	let limb = ["hand", "farm", "uarm"].into_iter().find_map(|l| nm.strip_prefix(l).and_then(|r| r.strip_prefix('_')).filter(|k| *k == "l" || *k == "r").map(|k| (l, k)));
	if let Some((l, k)) = limb.filter(|_| x.sk.body.is_some()) {
		let bone = x.i(&format!("{}{}", if k == "l" { "Left" } else { "Right" }, match l {
			"hand" => "Hand",
			"farm" => "ForeArm",
			_ => "Arm",
		}));
		let hit = x.out.limb_depth(s, bone);
		if let Some(out) = hit.p.and_then(|p| x.out.body_normal(s, p, bone)) {
			let mut r = move_hint(x, nm, f, scale(out, need), &format!(" (out of the {part})"));
			if l != "hand" {
				r.hint += &format!("; or turn elbow_{k} away from the {part}");
			}
			return Some(r);
		}
	}
	let (_, ja, jb, _) = cap?;
	let (a, b) = (s.p[x.i(&ja)], s.p[x.i(&jb)]);
	let ab = sub(b, a);
	let axis = |p: V3| add(a, scale(ab, clamp(dot(sub(p, a), ab) / dot(ab, ab), 0.0, 1.0)));
	let ps = probes(x, f, nm);
	let first = *ps.first().expect("Reduce of empty array with no initial value");
	let p = ps.iter().skip(1).fold(first, |best, q| if len(sub(*q, axis(*q))) < len(sub(best, axis(best))) { *q } else { best });
	Some(toward_from(x, g, nm, sub(p, axis(p)), need, "torso"))
}

/// "<a> x <b>": (a, b) with no white space in a (/^(\S+) x (.+)$/).
pub fn x_pair(subject: &str) -> Option<(&str, &str)> {
	let i = subject.find(" x ")?;
	let (a, b) = (&subject[..i], &subject[i + 3..]);
	(!a.is_empty() && !a.contains(char::is_whitespace) && !b.is_empty()).then_some((a, b))
}

/// contactHints: the hint of a COLLIDE, PERSON, CLEARANCE, GROUND, FACE, BODY, SELF, OBJECT or BALANCE group.
pub fn contact_hint(kind: &str, x: &Ctx, g: &Value) -> Option<Hint> {
	let subject = gs(g, "subject");
	let (worst, limit) = (gn(g, "worst"), gn(g, "limit"));
	let f = gi(g, "worstFrame");
	match kind {
		"COLLIDE" => {
			let (part, id) = x_pair(subject)?;
			if (part == "foot_l") || (part == "foot_r") {
				return foot_hint(x, g, part, id);
			}
			if let Some(lift) = grip_lift(x, g, part, id, worst - limit + MARGIN) {
				return Some(lift);
			}
			let mut r = box_hint(x, g, part, id, worst - limit + MARGIN)?;
			let fix = get(x.spec, "fix");
			if (part.starts_with("hand_") || part.starts_with("farm_")) && !truthy(get(fix, "penetration")) && worst - limit <= 0.05 {
				r.hint += "; or fix.penetration: 0.02 pushes shallow hand hits out";
				if !matches!(fix, Value::Bool(false)) {
					r.fix = Some(Value::obj(vec![("path", Value::str("/fix/penetration")), ("value", Value::Num(0.02))]));
				}
			}
			Some(r)
		}
		"PERSON" => {
			let (part, rest) = x_pair(subject)?;
			let id = rest.strip_prefix("person:").filter(|i| !i.is_empty())?;
			let mine = capsule(x, part)?;
			let p0 = get(get(x.out.scene(), "people"), id);
			if !truthy(p0) {
				return None;
			}
			let s = &x.fr(f).s;
			let pts = seg_points(s.p[x.i(&mine.1)], s.p[x.i(&mine.2)], 9);
			// (other, p, q, depth)
			let near = |(other, c, d, q): &(String, V3, V3, f64)| {
				let cd = sub(*d, *c);
				let dd = jm::max(dot(cd, cd), 1e-12);
				pts.iter()
					.map(|p| {
						let at_ = add(*c, scale(cd, clamp(dot(sub(*p, *c), cd) / dd, 0.0, 1.0)));
						(other.clone(), *p, at_, mine.3 + q - len(sub(*p, at_)))
					})
					.reduce(|m, x| if x.3 > m.3 { x } else { m })
					.expect("segment points")
			};
			let hit = x.out.person_capsules(p0, f).iter().map(near).reduce(|m, x| if x.3 > m.3 { x } else { m }).expect("Reduce of empty array with no initial value");
			let (other, hp, hq, _) = hit;
			let away = if len(sub(hp, hq)) > 1e-6 {
				norm(sub(hp, hq))
			} else {
				let dx = hp[0] - hq[0];
				norm([if dx == 0.0 || dx.is_nan() { 1.0 } else { dx }, 0.0, hp[2] - hq[2]])
			};
			let r = move_hint(x, part, f, scale(away, worst - limit + MARGIN), &format!(" (out of {}'s {other})", vstr(get(p0, "name"))));
			Some(Hint { hint: format!("{}; or, for a touch you mean, checks.allow [{{ part: \"{part}\", object: \"person:{id}\", depth: {} }}]", r.hint, ns(m3(worst + MARGIN))), ..r })
		}
		"CLEARANCE" => {
			let k = arr(get(get(x.spec, "checks"), "clearance")).iter().find(|c| subject.starts_with(&format!("{}:", vstr(get(c, "name")))))?;
			box_hint(x, g, &vstr(get(k, "part")), &vstr(get(k, "object")), gn(k, "min") - worst + MARGIN)
		}
		"GROUND" => {
			let k = if subject.starts_with("Left") { "l" } else { "r" };
			let fr = x.fr(f);
			let c = &fr.c;
			let fold = get(&fr.diag, &format!("leg_fold_{k}"));
			// the knee on its stop left the ankle under its target (compiler/limbs.js): raising the foot folds it further
			if truthy(fold) {
				let why = x.out.knee_why("the sole is in the floor because the knee is on its stop: ", fold);
				return x.out.knee_fold_hint(x, k, f, &why, get(c, &format!("foot_{k}")));
			}
			let fp = get(c, &format!("fpitch_{k}"));
			let pitch = if truthy(fp) { format!(", or less fpitch_{k} (now {} deg; + lifts the heel)", ns(m3(num(fp).unwrap_or(f64::NAN)))) } else { String::new() };
			Some(Hint {
				cause: x.cause(&format!("foot_{k}"), f),
				hint: format!("foot_{k}: raise {} m at f{f} (foot_* is the ankle; it stands {} m above the floor){pitch}", ns(m3(worst + 0.001)), ns(ankle_y(x.sk))),
				fix: Some(fix_delta(&format!("foot_{k}"), f, [0.0, worst + 0.001, 0.0])),
			})
		}
		"FACE" => {
			let nm = subject.strip_suffix(" into head").unwrap_or(subject);
			let s = &x.fr(f).s;
			let c = bone_point(s, x.i("Head"), x.sk.landmarks.head_centre);
			let ps = probes(x, f, nm);
			let first = *ps.first().expect("Reduce of empty array with no initial value");
			let p = ps.iter().skip(1).fold(first, |best, q| if head_depth(x.sk, s, *q) > head_depth(x.sk, s, best) { *q } else { best });
			let mut r = toward_from(x, g, nm, sub(p, c), worst - limit + MARGIN, "head");
			r.hint += &x.out.self_note(x, g, Some(nm));
			Some(r)
		}
		"BODY" => {
			let mut r = body_hint(x, g)?;
			let part = subject.find(" into ").map(|i| &subject[..i]).filter(|a| !a.is_empty() && !a.contains(char::is_whitespace));
			r.hint += &x.out.self_note(x, g, part);
			Some(r)
		}
		"SELF" => {
			let s = &x.fr(f).s;
			let p = |name: &str| s.p[x.i(name)];
			if subject == "hands overlap" {
				let d = norm(sub(p("LeftHand"), p("RightHand")));
				let need = (worst - limit + MARGIN) / 2.0;
				let r = move_hint(x, "hand_l", f, scale(d, need), "");
				return Some(Hint { cause: r.cause, hint: format!("{}; and {}", r.hint, move_hint(x, "hand_r", f, scale(d, -need), "").hint), fix: move_hint(x, "hand_l", f, scale(d, 2.0 * need), "").fix });
			}
			let shins = subject == "shins touch";
			let min = leg_gap(x.sk, subject);
			let (a, b) = if shins { ("Leg", "Foot") } else { ("UpLeg", "Leg") };
			let gap = seg_dist(p(&format!("Left{a}")), p(&format!("Left{b}")), p(&format!("Right{a}")), p(&format!("Right{b}")));
			let mut d = sub(p(&format!("Left{b}")), p(&format!("Right{b}")));
			d[1] = 0.0;
			let need = (min - gap + MARGIN) / 2.0;
			let dir = norm(d);
			Some(Hint {
				cause: x.cause("foot_l", f),
				hint: format!(
					"foot_l: move {} m and foot_r {} m at f{f} ({} {} m apart, need {}). Put a knee pole on every sit key: start at x +-0.06 and widen by 0.02 until SELF clears; if KNEE (bends backward) appears, go back one step; the KNEE hint's pole (x 0) is the baseline",
					vec(&scale(dir, need)),
					vec(&scale(dir, -need)),
					if shins { "shins" } else { "thighs" },
					ns(m3(gap)),
					ns(min)
				),
				fix: Some(fix_delta("foot_l", f, scale(dir, 2.0 * need))),
			})
		}
		"OBJECT" => {
			let (id, oid) = subject.split_once(" into ").filter(|(a, b)| !a.is_empty() && !a.contains(char::is_whitespace) && !b.is_empty())?;
			let ch = s(get(get(get(x.spec, "objects"), id), "channel")).filter(|c| !c.is_empty())?;
			let baked = x.out.baked(ch);
			let at_ = |f: i64| usize::try_from(f).ok().and_then(|i| baked.and_then(|b| b.get(i))).and_then(num).unwrap_or(0.0);
			let first = gn(g, "first");
			let clean = if first > 0.0 { at_(first as i64 - 1) } else { at_(0) };
			Some(Hint {
				cause: x.cause(ch, f),
				hint: format!("{ch}: keep it within {} deg (it reaches {} at f{f}, {} m into {oid}), or move {oid}", ns(m3(clean)), ns(m3(at_(f))), ns(m3(worst))),
				fix: Some(fix_value(ch, f, Value::Num(clean))),
			})
		}
		"BALANCE" => {
			if subject == "no foot on the ground" {
				return Some(Hint { cause: x.cause("root", f), hint: format!("at f{f} lower foot_l or foot_r onto the ground, the floor or the top of an object under it (the ankle stands {} m above it), or declare checks.supports for the seat the hips rest on", ns(ankle_y(x.sk))), fix: None });
			}
			// the mass-weighted centre of mass toward the support polygon's nearest point, to within limit - 1 cm of it (com.js)
			let b = balance_at(x.out, x.rel(f))?;
			if b.margin >= 0.0 {
				return None;
			}
			let d = -b.margin;
			let lim = num(get(g, "limit")).unwrap_or(0.08);
			let keep = jm::min(d, jm::max(0.0, lim - 0.01));
			let tt = (d - keep) / d;
			let delta = [(b.near[0] - b.com[0]) * tt, 0.0, (b.near[1] - b.com[2]) * tt];
			Some(Hint { cause: x.cause("root", f), hint: format!("root: move {} m at f{f} (centre of mass {}, toward the nearest edge of the support polygon), or step a foot under it", vec(&delta), offset_words(&b)), fix: Some(fix_delta("root", f, delta)) })
		}
		_ => None,
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn names() {
		assert_eq!(side_of("hand_l"), Some("l"));
		assert_eq!(side_of("LeftLeg"), Some("l"));
		assert_eq!(side_of("Right sole"), Some("r"));
		assert_eq!(side_of("torso_hi"), None);
		assert_eq!(x_pair("fingers_l x crate 2"), Some(("fingers_l", "crate 2")));
		assert_eq!(x_pair("a b x c"), None);
		assert_eq!(into_pair("hand_r into torso_hi"), Some(("hand_r", "torso_hi")));
		assert_eq!(fix_delta("root", 4, [0.0, 0.1, 0.0]).to_json(), r#"{"channel":"root","f":4,"delta":[0,0.1,0]}"#);
	}
}
