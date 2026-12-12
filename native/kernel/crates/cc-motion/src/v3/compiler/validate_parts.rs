//! src/motion3/compiler/validate-parts.js: validation of the spec parts other than keys: anchors, props, fits,
//! generators, checks and fix; objects (validate_objects.rs) and goals (validate_goals.rs) run from here too. Unknown
//! fields go through Errs::unknown, which ignores them on a lenient reload.
use super::compile::{entries, truthy};
use super::seam;
use super::skeleton::Skeleton;
use super::validate_common::{bone_ok, is_finite, is_integer, is_object, is_plain, keys_of, object_ok, ref_ok, text, Errs};
use super::validate_goals::validate_goals;
use super::validate_objects::validate_objects;
use super::vocab::{conventions, did_you_mean, fmt, is_vec3, suggest_field, GRASPS};
use crate::js::JsVal;
use crate::math as jm;

/// The options every part reads: the rig and scene, the take's length and the past-the-end advice.
pub struct PartsOpts<'a> {
	pub sk: Option<&'a Skeleton>,
	pub scene: &'a JsVal,
	pub frames: f64,
	pub past: &'a str,
}

fn is_side(v: &JsVal) -> bool {
	matches!(v.str(), Some("l" | "r"))
}

/// Every field of obj not in fields goes to unknown, with a suggestion and the list.
pub fn fields_ok(errs: &mut Errs, at: &str, obj: &JsVal, fields: &[String]) {
	if !is_plain(obj) {
		return;
	}
	let refs: Vec<&str> = fields.iter().map(String::as_str).collect();
	for f in keys_of(obj) {
		if !fields.contains(&f) {
			errs.unknown(format!("{at} has unknown field \"{f}\"{} (fields: {})", suggest_field(&f, &refs), fields.join(", ")));
		}
	}
}

fn validate_anchors(spec: &JsVal, errs: &mut Errs, o: &PartsOpts) {
	let env = seam::env();
	for (name, a) in entries(spec.get("anchors")) {
		let at = format!("anchors.{name}");
		if name.ends_with("_l") || name.ends_with("_r") {
			let base = &name[..name.len() - 2];
			errs.err(format!("{at}: an anchor name may not end in _l or _r (the weight channel w_{name}_l would read as anchor \"{base}\"); the side goes on the weight channel, so name it \"{base}\""));
		}
		let kind = text(a.get("kind"));
		let fields = if truthy(&a) { env.fields_of("ANCHOR_FIELDS", &kind) } else { None };
		let Some(fields) = fields else {
			errs.err(format!("{at}.kind must be one of {}, got {}", env.table_keys("ANCHOR_FIELDS").join(", "), fmt(a.get("kind"))));
			continue;
		};
		let mut all = vec!["kind".to_string()];
		all.extend(fields);
		fields_ok(errs, &format!("{at} ({kind})"), &a, &all);
		for f in ["p", "offset", "local"] {
			if !matches!(a.get(f), JsVal::Undef) && !is_vec3(a.get(f)) {
				errs.err(format!("{at}.{f} must be [x, y, z], got {}", fmt(a.get(f))));
			}
		}
		if (kind == "world" || kind == "body") && matches!(a.get("p"), JsVal::Undef) {
			errs.err(format!("{at} ({kind}) needs p: [x, y, z]{}", if kind == "body" { format!(", {}", conventions::POLE) } else { String::new() }));
		}
		if kind == "bone" {
			bone_ok(errs, o.sk, &at, a.get("bone"));
		}
		if kind == "segment" {
			bone_ok(errs, o.sk, &format!("{at}.from"), a.get("from"));
			bone_ok(errs, o.sk, &format!("{at}.to"), a.get("to"));
			if !matches!(a.get("reach"), JsVal::Undef) && !is_side(a.get("reach")) {
				errs.err(format!("{at}.reach must be \"l\" or \"r\""));
			}
		}
		if kind == "object" && object_ok(errs, o.scene, &at, a.get("object"), true) {
			let grasp = a.get("grasp");
			if !matches!(grasp, JsVal::Undef) && !grasp.str().is_some_and(|g| GRASPS.contains(&g)) {
				errs.err(format!("{at}.grasp must be one of {}, got {}", GRASPS.join(", "), fmt(grasp)));
			}
			let object = text(a.get("object"));
			if !matches!(a.get("socket"), JsVal::Undef) && truthy(o.scene.get("objects")) && !truthy(&env.socket_named(o.scene, &object, a.get("socket"))) {
				let names: Vec<String> = env.sockets_of(o.scene, &object).iter().map(|k| text(k.get("name"))).collect();
				let list = if names.is_empty() { "none".to_string() } else { names.join(", ") };
				errs.err(format!("{at}.socket: \"{object}\" has no socket {} (sockets: {list})", fmt(a.get("socket"))));
			}
			if !matches!(a.get("socket"), JsVal::Undef) && matches!(grasp, JsVal::Undef) {
				errs.err(format!("{at}.socket needs grasp ({}): the socket says how the hand takes it", GRASPS.join(", ")));
			}
		}
		if kind == "person" {
			let bone = if a.get("bone").is_nullish() { JsVal::Str(String::new()) } else { a.get("bone").clone() };
			if env.person_joint(o.scene, a.get("person"), &bone, 0.0).is_none() {
				errs.err(format!(
					"{at} (person) needs person: the id of another character with an installed take (people: {}) and bone: one of its joints, got {} {}",
					env.people_list(o.scene),
					fmt(a.get("person")),
					fmt(a.get("bone"))
				));
			}
		}
		if kind == "landmark" && a.get("name").str() != Some("mouth") {
			errs.err(format!("{at}: the only landmark is \"mouth\", got {}", fmt(a.get("name"))));
		}
		if kind == "prop" {
			let (p, pt) = (text(a.get("prop")), text(a.get("point")));
			if !truthy(spec.get("props").get(&p).get("points").get(&pt)) && a.get("point").str() != Some("origin") {
				errs.err(format!("{at} needs prop point {p}.{pt}, which spec.props does not define"));
			}
		}
	}
}

fn validate_props(spec: &JsVal, errs: &mut Errs, o: &PartsOpts) {
	let env = seam::env();
	let prop_fields = env.fields("PROP_FIELDS");
	for (name, p) in entries(spec.get("props")) {
		let at = format!("props.{name}");
		fields_ok(errs, &at, &p, &prop_fields);
		if !is_side(p.get("hand")) {
			errs.err(format!("{at}.hand must be \"l\" or \"r\", got {}", fmt(p.get("hand"))));
		}
		match p.get("origin").arr() {
			Some(origin) if !origin.is_empty() => {
				for b in origin {
					bone_ok(errs, o.sk, &format!("{at}.origin"), b);
				}
			}
			_ => errs.err(format!("{at}.origin must list one or more bones")),
		}
		for (pt, v) in entries(p.get("points")) {
			if !is_vec3(&v) {
				errs.err(format!("{at}.points.{pt} must be [d, l, n] along the palm axes, got {}", fmt(&v)));
			}
		}
	}
	let fit_fields = env.fields("FIT_FIELDS");
	for (i, fit) in spec.get("fits").arr().unwrap_or(&[]).iter().enumerate() {
		let at = format!("fits[{i}]");
		fields_ok(errs, &at, fit, &fit_fields);
		if !is_side(fit.get("side")) {
			errs.err(format!("{at}.side must be \"l\" or \"r\", got {}", fmt(fit.get("side"))));
		}
		let anchor = text(fit.get("anchor"));
		if !truthy(spec.get("anchors").get(&anchor)) {
			errs.err(format!("{at}.anchor \"{anchor}\" is not in spec.anchors{}", did_you_mean(&anchor, &keys_of(spec.get("anchors")))));
		}
		let e = fit.get("effector");
		if !matches!(e.get("prop"), JsVal::Undef) {
			let pn = text(e.get("prop"));
			let p = spec.get("props").get(&pn);
			if !truthy(p) {
				errs.err(format!("{at}.effector.prop \"{pn}\" is not in spec.props{}", did_you_mean(&pn, &keys_of(spec.get("props")))));
			} else if e.get("point").str() != Some("origin") && !truthy(p.get("points").get(&text(e.get("point")))) {
				let mut pts = keys_of(p.get("points"));
				pts.push("origin".into());
				errs.err(format!("{at}.effector {pn}.{} is not a point of spec.props.{pn} (points: {})", text(e.get("point")), pts.join(", ")));
			}
		} else if let Some(joints) = e.get("joints").arr() {
			for j in joints {
				bone_ok(errs, o.sk, &format!("{at}.effector"), j);
			}
		} else {
			errs.err(format!("{at}.effector must be {{ prop, point }} or {{ joints: [bone, ...] }}"));
		}
		if !matches!(fit.get("offset"), JsVal::Undef) && !is_vec3(fit.get("offset")) {
			errs.err(format!("{at}.offset must be [x, y, z]"));
		}
		if !matches!(fit.get("orient"), JsVal::Undef | JsVal::Bool(_)) {
			errs.err(format!("{at}.orient must be true or false (false: the hand takes no grip turn), got {}", fmt(fit.get("orient"))));
		}
	}
}

fn validate_generators(spec: &JsVal, errs: &mut Errs, o: &PartsOpts) {
	let env = seam::env();
	let walk_fields = env.fields("WALK_FIELDS");
	let frames = o.frames;
	for (i, g) in spec.get("generators").arr().unwrap_or(&[]).iter().enumerate() {
		let at = format!("generators[{i}]");
		if g.get("type").str() != Some("walk") {
			errs.err(format!("{at}.type must be \"walk\", got {}", fmt(g.get("type"))));
			continue;
		}
		fields_ok(errs, &at, g, &walk_fields);
		let f0 = g.get("f0");
		let f0n = f0.num().unwrap_or(f64::NAN);
		if !is_integer(f0) || f0n < 0.0 || f0n > frames - 1.0 {
			errs.err(format!("{at}.f0 must be an integer frame within 0..{}, got {}{}", jm::num_str(frames - 1.0), fmt(f0), if f0n > frames - 1.0 { o.past } else { "" }));
		}
		let heading = g.get("heading");
		if !matches!(heading, JsVal::Undef) && !heading.arr().is_some_and(|h| h.len() == 2 && h.iter().all(is_finite)) {
			errs.err(format!("{at}.heading must be [h0, h1] in degrees ({}), got {}", conventions::YAW, fmt(heading)));
		}
		for f in walk_fields.iter().skip(2) {
			if f != "heading" && !matches!(g.get(f), JsVal::Undef) && !is_finite(g.get(f)) {
				errs.err(format!("{at}.{f} must be a finite number, got {}", fmt(g.get(f))));
			}
		}
		let steps = g.get("steps");
		if !matches!(steps, JsVal::Undef) && !(is_integer(steps) && steps.num().unwrap() >= 1.0) {
			errs.err(format!("{at}.steps must be an integer >= 1, got {}", fmt(steps)));
		}
		let td = g.get("turnDistance");
		if !matches!(td, JsVal::Undef) && !td.num().is_some_and(|x| x > 0.0) {
			errs.err(format!("{at}.turnDistance must be > 0 m, got {}", fmt(td)));
		}
	}
}

fn validate_checks(spec: &JsVal, errs: &mut Errs, o: &PartsOpts) {
	let env = seam::env();
	let c = spec.get("checks");
	let check_fields = env.fields("CHECK_FIELDS");
	for k in keys_of(c) {
		if !check_fields.contains(&k) {
			errs.unknown(format!("checks.{k} is not a check{} (checks: {})", did_you_mean(&k, &check_fields), check_fields.join(", ")));
		}
	}
	let frames = o.frames;
	let when = |errs: &mut Errs, at: &str, w: &JsVal| {
		if matches!(w, JsVal::Undef | JsVal::Str(_)) {
			return;
		}
		let ok = w.arr().is_some_and(|a| a.len() == 2 && a.iter().all(is_integer) && {
			let (x, y) = (a[0].num().unwrap(), a[1].num().unwrap());
			x <= y && x >= 0.0 && y <= frames - 1.0
		});
		if !ok {
			let past = w.arr().is_some_and(|a| a.get(1).and_then(JsVal::num).is_some_and(|y| y > frames - 1.0));
			errs.err(format!("{at}.when must be a weight channel or [f0, f1] within 0..{}, got {}{}", jm::num_str(frames - 1.0), fmt(w), if past { o.past } else { "" }));
		}
	};
	// each list entry is an object with known fields; a bad entry is named once and skipped
	let each = |errs: &mut Errs, name: &str, check: &mut dyn FnMut(&mut Errs, &JsVal, usize)| {
		let v = c.get(name);
		let fields = env.fields_of("CHECK_ENTRY_FIELDS", name).unwrap_or_default();
		let shape = format!("{{ {} }}", fields.join(", "));
		if matches!(v, JsVal::Undef) {
			return;
		}
		let Some(list) = v.arr() else {
			return errs.err(format!("checks.{name} must be an array of {shape}, got {}", fmt(v)));
		};
		for (i, k) in list.iter().enumerate() {
			if !is_plain(k) {
				errs.err(format!("checks.{name}[{i}] must be {shape}, got {}", fmt(k)));
				continue;
			}
			fields_ok(errs, &format!("checks.{name}[{i}]"), k, &fields);
			check(errs, k, i);
		}
	};
	let sk = o.sk;
	each(errs, "contacts", &mut |errs, k, i| {
		ref_ok(spec, errs, sk, &format!("checks.contacts[{i}].point"), k.get("point"));
		ref_ok(spec, errs, sk, &format!("checks.contacts[{i}].target"), k.get("target"));
		when(errs, &format!("checks.contacts[{i}]"), k.get("when"));
	});
	each(errs, "orient", &mut |errs, k, i| {
		ref_ok(spec, errs, sk, &format!("checks.orient[{i}].from"), k.get("from"));
		ref_ok(spec, errs, sk, &format!("checks.orient[{i}].to"), k.get("to"));
		when(errs, &format!("checks.orient[{i}]"), k.get("when"));
		let along = k.get("along");
		if !(along.str() == Some("face") || along.str() == Some("up") || is_vec3(along)) {
			errs.err(format!("checks.orient[{i}].along must be \"face\", \"up\" or [x, y, z]"));
		}
	});
	each(errs, "below", &mut |errs, k, i| {
		bone_ok(errs, sk, &format!("checks.below[{i}].joint"), k.get("joint"));
		bone_ok(errs, sk, &format!("checks.below[{i}].ref"), k.get("ref"));
		when(errs, &format!("checks.below[{i}]"), k.get("when"));
	});
	each(errs, "clearance", &mut |errs, k, i| {
		object_ok(errs, o.scene, &format!("checks.clearance[{i}]"), k.get("object"), false);
		when(errs, &format!("checks.clearance[{i}]"), k.get("frames"));
	});
	each(errs, "appear", &mut |errs, k, i| {
		bone_ok(errs, sk, &format!("checks.appear[{i}].joint"), k.get("joint"));
		if !truthy(spec.get("anchors").get(&text(k.get("anchor")))) {
			errs.err(format!("checks.appear[{i}].anchor \"{}\" is not in spec.anchors", text(k.get("anchor"))));
		}
	});
	each(errs, "supports", &mut |errs, k, i| {
		object_ok(errs, o.scene, &format!("checks.supports[{i}]"), k.get("object"), false);
	});
	each(errs, "allow", &mut |_, _, _| {});
	let limits = env.qa_limit_names();
	for name in keys_of(c.get("limits")) {
		if !limits.contains(&name) {
			errs.unknown(format!("checks.limits.{name} is not a QA limit{}", did_you_mean(&name, &limits)));
		}
	}
	let fix = spec.get("fix");
	let fix_keys = env.fix_keys();
	if !matches!(fix, JsVal::Undef | JsVal::Bool(false)) && !is_object(fix) {
		errs.err(format!("spec.fix must be false or {{ {} }}", fix_keys.join(", ")));
	} else {
		for k in keys_of(fix) {
			if !fix_keys.contains(&k) {
				errs.unknown(format!("spec.fix.{k} is not a fix{} (fixes: {})", did_you_mean(&k, &fix_keys), fix_keys.join(", ")));
			}
		}
	}
	if truthy(fix) && !matches!(fix.get("grasp"), JsVal::Undef | JsVal::Bool(_)) {
		errs.err(format!("spec.fix.grasp must be true (fingers close on what a hand holds, the default) or false (the preset grip, the object at its grab-frame offset), got {}", fmt(fix.get("grasp"))));
	}
	if truthy(fix) && !matches!(fix.get("person"), JsVal::Undef | JsVal::Bool(_)) {
		errs.err(format!("spec.fix.person must be true (arms kept out of the other characters, the default) or false, got {}", fmt(fix.get("person"))));
	}
}

pub fn validate_parts(spec: &JsVal, errs: &mut Errs, o: &PartsOpts) {
	validate_anchors(spec, errs, o);
	validate_props(spec, errs, o);
	validate_objects(spec, errs, o);
	validate_generators(spec, errs, o);
	validate_checks(spec, errs, o);
	validate_goals(spec, errs, o);
}
