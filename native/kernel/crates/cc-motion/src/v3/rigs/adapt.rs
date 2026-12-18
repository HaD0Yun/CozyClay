//! Port of `native/kernel/crates/cc-motion/rigs/adapt.js`. A character skeleton in any supported naming convention (templates.rs), rest
//! pose (T or A) and proportions, as a motion3 rig: the canonical Mixamo bones of x-bot-tpose.json, in its order and
//! hierarchy, with this skeleton's joints, so createSkeleton accepts it and every skill and spec compiles on it
//! (index.rs register_rig makes it a model).
//!   raw  { model?, units: "cm" | "m", bones: [{ name, parent, localPos, localQuat [x, y, z, w] }], mesh?, landmarks? }
//!        parent indexes bones (-1 a root). Extra bones (twist and roll bones, IK targets, a root or armature above the
//!        hips, metacarpals, face bones) are skipped: a canonical bone's joint is its source bone's, wherever that hangs.
//!        landmarks (optional, raw units and axes): { mouth, headEllipsoid: { centre, radii }, sole: { ball, tip } }.
//!   template  forces the template; else detect_template picks it (report.detected).
//! The take compiled on the rig drives the canonical bones; report.retarget says, per canonical bone, which source bone
//! it is and the bind offset that turns a canonical world rotation into the source bone's (source = canonical x offset),
//! with the source's axes (report.axes: canonical = axes x source) and its rest pose already normalised.
//! The floor is the source's y 0 (z 0 in a Z-up source) when the ankles stand 2 cm or more and at most 15% of the
//! height above it; otherwise the ankle is put at 0.039 of the stature, the lateral malleolus height of the published
//! segment tables, and report.grounded says "estimated". The source's horizontal placement is kept: an armature at x 3 m
//! has its hips at x 3 m in the bind (skills place the body by their own `at`, so the takes do not move with it).
use super::adapt_measure::{landmarks_for, measure, Own};
use super::adapt_pose::{canonical_frames, facing_axes, fill_missing, normalise, ratios, side_index, source_pose, Named, Pose};
use super::templates::{detect_template, map_bones, template, template_ids};
use crate::v3::val::{arr, num_text, rows, stringify, text, vec3};
use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{add, apply, mul, quat_from_mat, scale, sub, t as tr, M3, V};
use cc_pose::m::motion3_compiler_skeleton::Skeleton;
use cc_pose::m::motion3_rigs_index::{rig_json, skeleton_for_typed};
use std::sync::Arc;

const SIDES: [&str; 2] = ["Left", "Right"];
const CM: f64 = 100.0;
const ANKLE_RATIO: f64 = 0.039;
const MIN_ANKLE: f64 = 0.02;
const MAX_ANKLE: f64 = 0.15;
// A stature outside these is a wrong raw.units, not a body. The collision body's refit grid grows with the cube of the
// size (X Bot rescaled, measured: 10 m 2.6e7 cells 1 s, 20 m 2e8 cells 7 s; 181 m, a cm skeleton declared m, did not
// finish in 90 s).
const MIN_STATURE: f64 = 0.1;
const MAX_STATURE: f64 = 10.0;

fn r6(v: f64) -> f64 {
	cc_doc::math::round(v * 1e6) / 1e6
}

/// `REF`: the X Bot's skeleton.
pub fn reference() -> Arc<Skeleton> {
	skeleton_for_typed("x-bot-tpose").expect("the X Bot rig")
}

fn required() -> Vec<String> {
	let mut out = vec!["Hips".to_string(), "Head".to_string()];
	for s in SIDES {
		for p in ["Arm", "ForeArm", "Hand", "UpLeg", "Leg", "Foot"] {
			out.push(format!("{s}{p}"));
		}
	}
	out
}

/// `check(raw)`: the raw skeleton's shape, refused with the JS's words.
fn check(raw: &Value) -> Result<(), String> {
	let bones = match raw.get("bones") {
		Some(Value::Arr(b)) if !b.is_empty() => b,
		_ => return Err("adaptRig: raw.bones must be a non-empty array of { name, parent, localPos, localQuat }".to_string()),
	};
	let units = raw.get("units").and_then(Value::as_str);
	if units != Some("cm") && units != Some("m") {
		return Err(format!("adaptRig: raw.units must be \"cm\" or \"m\", got {}", stringify(raw.get("units"))));
	}
	// a non-finite value would carry NaN into every joint below the bone and through every take compiled on the rig
	for (i, b) in bones.iter().enumerate() {
		let who = match b.get("name") {
			Some(n) if !n.is_null() => n.to_json(),
			_ => i.to_string(),
		};
		for (field, n) in [("localPos", 3), ("localQuat", 4)] {
			let Some(v) = b.get(field) else { continue };
			let ok = matches!(v, Value::Arr(a) if a.len() == n && a.iter().all(|x| x.as_f64().is_some_and(f64::is_finite)));
			if !ok {
				let got = match v {
					Value::Arr(a) => format!("[{}]", a.iter().map(|x| if x.is_null() { String::new() } else { text(Some(x)) }).collect::<Vec<_>>().join(", ")),
					other => other.to_json(),
				};
				return Err(format!("adaptRig: bone {who} {field} must be {n} finite numbers, got {got}"));
			}
		}
		// a name, a 1-based index or the bone's own index would hang the bone (and its subtree) somewhere else without a word
		let p = b.get("parent").and_then(Value::as_f64);
		let ok = p.is_some_and(|p| p.is_finite() && p == p.trunc() && p >= -1.0 && p < bones.len() as f64 && p != i as f64);
		if !ok {
			return Err(format!("adaptRig: bone {who} parent must be an index into raw.bones (-1 for a root) other than its own ({i}), got {}", stringify(b.get("parent"))));
		}
	}
	Ok(())
}

/// `ownLandmarks(raw, B, dy)`: the source's own landmarks in canonical metres, or None.
fn own_landmarks(raw: &Value, b: &M3, dy: f64) -> Option<Own> {
	let l = raw.get("landmarks").filter(|v| crate::v3::val::truthy(Some(v)))?;
	let k = if raw.get("units").and_then(Value::as_str) == Some("m") { 1.0 } else { 0.01 };
	let point = |p: Option<&Value>| match p {
		Some(Value::Arr(_)) => Some(add(apply(b, scale(vec3(p).unwrap_or([f64::NAN; 3]), k)), [0.0, dy, 0.0])),
		_ => None,
	};
	// each canonical radius is the source's along the source axis nearest it: an axis convention (Z-up) swaps them, a turn does not mix them
	let e = l.get("headEllipsoid");
	let nearest = |row: &V| (0..3).fold(0, |mm, i| if row[i].abs() > row[mm].abs() { i } else { mm });
	let head = match (e.and_then(|e| e.get("centre")), e.and_then(|e| e.get("radii"))) {
		(Some(c), Some(r)) if crate::v3::val::truthy(Some(c)) && crate::v3::val::truthy(Some(r)) => {
			let radii = crate::v3::val::nums(Some(r));
			Some((point(Some(c)), b.map(|row| radii.get(nearest(&row)).copied().unwrap_or(f64::NAN) * k)))
		}
		_ => None,
	};
	let sole = l.get("sole").filter(|s| crate::v3::val::truthy(Some(s))).map(|s| {
		let f = |key: &str| s.get(key).and_then(Value::as_finite).map(|v| v * k);
		(f("ball"), f("tip"))
	});
	Some(Own { mouth: point(l.get("mouth")), head_ellipsoid: head, sole })
}

/// `ground(J, ankle0)`: puts the floor at y 0 (see the head of this file): shifts J; answers (dy, grounded).
fn ground(j: &mut Named<V>, ankle0: f64) -> (f64, &'static str) {
	let ankle = (j.at("LeftFoot")[1] + j.at("RightFoot")[1]) / 2.0;
	let above = j.at("HeadTop_End")[1] - ankle;
	let own = ankle0 >= MIN_ANKLE && ankle0 <= MAX_ANKLE * (above + ankle0);
	let dy = (if own { ankle0 } else { (ANKLE_RATIO * above) / (1.0 - ANKLE_RATIO) }) - ankle;
	for (_, p) in j.0.iter_mut() {
		*p = add(*p, [0.0, dy, 0.0]);
	}
	(dy, if own { "source" } else { "estimated" })
}

/// The rig JSON's bones: canonical order and parents, bind in cm.
fn bones_of(rf: &Skeleton, j: &Named<V>, r: &Named<M3>) -> Value {
	Value::Arr(
		rf.names
			.iter()
			.enumerate()
			.map(|(jj, name)| {
				let p = rf.parent[jj];
				let world_pos = scale(j.at(name), CM).map(r6);
				let world_quat = quat_from_mat(&r.at(name));
				if p < 0 {
					return Value::obj(vec![("name", Value::str(name)), ("parent", Value::Num(-1.0)), ("localPos", arr(&world_pos)), ("localQuat", arr(&world_quat)), ("worldPos", arr(&world_pos)), ("worldQuat", arr(&world_quat))]);
				}
				let pn = &rf.names[p as usize];
				let rp = tr(&r.at(pn));
				let local_pos = scale(apply(&rp, sub(j.at(name), j.at(pn))), CM).map(r6);
				Value::obj(vec![
					("name", Value::str(name)),
					("parent", Value::Num(p as f64)),
					("localPos", arr(&local_pos)),
					("localQuat", arr(&quat_from_mat(&mul(&rp, &r.at(name))))),
					("worldPos", arr(&world_pos)),
					("worldQuat", arr(&world_quat)),
				])
			})
			.collect(),
	)
}

/// adaptRig's answer: the rig (x-bot-tpose.json's shape), its template id and the report { template, detected: { id,
/// score }, mapped: { canonical: source name }, missing: [canonical names made up], extra: [source names skipped],
/// restPose: "T" | "A", grounded, axes, measured: { heightM, legLengthM, armLengthM, ankleHeightM, ... }, retarget }.
#[derive(Clone, Debug, PartialEq)]
pub struct Adapted {
	pub rig: Value,
	pub template: String,
	pub report: Value,
}

impl Adapted {
	/// { rig, template, report }, as the JS answers.
	pub fn to_value(&self) -> Value {
		Value::obj(vec![("rig", self.rig.clone()), ("template", Value::str(&self.template)), ("report", self.report.clone())])
	}
}

/// `adaptRig(raw, { template })`.
pub fn adapt_rig(raw: &Value, forced: Option<&str>) -> Result<Adapted, String> {
	check(raw)?;
	let rf = reference();
	let x_bot = rig_json("x-bot-tpose").map(|t| cc_pose::m::motion_ik::tval_to_value(&t)).unwrap_or(Value::Null);
	let src = source_pose(raw)?;
	let (detected_id, detected_score) = detect_template(&src.names);
	let id = forced.map(str::to_string).unwrap_or_else(|| detected_id.clone());
	let Some(t) = template(&id) else {
		return Err(format!("adaptRig: no template \"{id}\" (templates: {})", template_ids().join(", ")));
	};
	let (idx, _) = map_bones(t, &src.names);
	let index = |n: &str| idx.iter().find(|(k, _)| k == n).map(|(_, i)| *i);
	let lacking: Vec<String> = required().into_iter().filter(|n| index(n).is_none()).collect();
	if !lacking.is_empty() {
		return Err(format!("adaptRig: the {id} template finds no {} among the source bones", lacking.join(", ")));
	}
	let b = facing_axes(&|n| index(n).map(|i| src.p[i]))?;
	let mut pose = Pose::default();
	for (n, i) in &idx {
		pose.j.set(n, apply(&b, src.p[*i]));
		pose.sr.set(n, mul(&b, &src.r[*i]));
	}
	let ankle0 = (pose.j.at("LeftFoot")[1] + pose.j.at("RightFoot")[1]) / 2.0;
	let arm_down = normalise(&rf, &mut pose);
	let mapped = |n: &str| index(n).is_some();
	let r = ratios(&rf, &pose.j, &mapped);
	fill_missing(&rf, &mut pose.j, &r);
	let (dy, grounded) = ground(&mut pose.j, ankle0);
	let stature = pose.j.at("HeadTop_End")[1];
	if !(stature >= MIN_STATURE && stature <= MAX_STATURE) {
		return Err(format!(
			"adaptRig: the skeleton stands {} m read as raw.units \"{}\", outside {} to {} m: check raw.units",
			num_text(r6(stature)),
			text(raw.get("units")),
			num_text(MIN_STATURE),
			num_text(MAX_STATURE)
		));
	}
	// a made-up ball stands on the floor as the X Bot's does; every toe segment lies as level as the X Bot's, because
	// toe-off (limbs.js orientFoot) flattens it in one frame and a sloped one would drag the heel. The source's own toe
	// stays in report.retarget.
	let y = |n: &str| rf.idx(n).map(|i| rf.rest_world_pos[i][1]).unwrap_or(f64::NAN);
	for s in SIDES {
		let (ball, tip) = (format!("{s}ToeBase"), format!("{s}Toe_End"));
		let k = r.foot[side_index(s)];
		if index(&ball).is_none() {
			let mut p = pose.j.at(&ball);
			p[1] = y(&ball) * k;
			pose.j.set(&ball, p);
		}
		let mut p = pose.j.at(&tip);
		p[1] = pose.j.at(&ball)[1] + (y(&tip) - y(&ball)) * k;
		pose.j.set(&tip, p);
	}
	let frames = canonical_frames(&rf, &pose.j);
	let model = match raw.get("model") {
		Some(m) if !m.is_null() => m.clone(),
		_ => Value::str(format!("{id}-rig")),
	};
	let own = own_landmarks(raw, &b, dy);
	let landmarks = landmarks_for(&rf, x_bot.get("landmarks").unwrap_or(&Value::Null), &pose.j, &frames, &r, own.as_ref());
	let girth = landmarks.path(&["scale", "girth"]).cloned().unwrap_or(Value::Null);
	let mesh = match raw.get("mesh") {
		Some(m) => m.clone(),
		None => Value::Null,
	};
	let rig = Value::obj(vec![("model", model), ("units", Value::str("cm")), ("mesh", mesh), ("bones", bones_of(&rf, &pose.j, &frames)), ("landmarks", landmarks)]);
	let used: Vec<usize> = idx.iter().map(|(_, i)| *i).collect();
	let retarget = Value::Obj(
		idx.iter()
			.map(|(n, i)| {
				let offset = quat_from_mat(&mul(&tr(&frames.at(n)), &pose.sr.at(n))).map(r6);
				(n.clone(), Value::obj(vec![("source", Value::str(&src.names[*i])), ("offset", arr(&offset))]))
			})
			.collect(),
	);
	let report = Value::obj(vec![
		("template", Value::str(&id)),
		("detected", Value::obj(vec![("id", Value::str(&detected_id)), ("score", Value::Num(detected_score))])),
		("mapped", Value::Obj(rf.names.iter().filter_map(|n| index(n).map(|i| (n.clone(), Value::str(&src.names[i])))).collect())),
		("missing", Value::Arr(rf.names.iter().filter(|n| index(n).is_none()).map(|n| Value::str(n)).collect())),
		("extra", Value::Arr(src.names.iter().enumerate().filter(|(i, _)| !used.contains(i)).map(|(_, n)| Value::str(n)).collect())),
		("restPose", Value::str(if arm_down > 20.0 { "A" } else { "T" })),
		("grounded", Value::str(grounded)),
		("axes", rows(&b.map(|row| row.map(r6)))),
		("measured", measure(&rf, &pose.j, &r, vec![("upperArmDownDeg", Value::Num(cc_doc::math::round(arm_down * 10.0) / 10.0)), ("girthScale", girth)])),
		("retarget", retarget),
	]);
	Ok(Adapted { rig, template: id, report })
}

#[cfg(test)]
pub(crate) mod tests {
	use super::*;

	/// The X Bot's own bones read back as a raw skeleton (cm, mixamorig names).
	fn x_bot_raw() -> Value {
		let rig = rig_json("x-bot-tpose").map(|t| cc_pose::m::motion_ik::tval_to_value(&t)).unwrap();
		let bones = rig
			.get("bones")
			.and_then(Value::as_arr)
			.unwrap()
			.iter()
			.map(|b| Value::obj(vec![("name", Value::str(format!("mixamorig:{}", b.get("name").and_then(Value::as_str).unwrap()))), ("parent", b.get("parent").cloned().unwrap()), ("localPos", b.get("localPos").cloned().unwrap()), ("localQuat", b.get("localQuat").cloned().unwrap())]))
			.collect();
		Value::obj(vec![("units", Value::str("cm")), ("bones", Value::Arr(bones))])
	}

	/// A stick figure in metres with its arms 20 degrees down; stick-js.json is what adapt.js and retarget.js answer
	/// for it in Node.
	pub(crate) fn stick_raw() -> Value {
		let bones: Vec<Value> = [
			("Root", -1.0, [0.0, 0.0, 0.0]), ("Hips", 0.0, [0.0, 1.0, 0.0]), ("Spine", 1.0, [0.0, 0.1, 0.0]), ("Head", 2.0, [0.0, 0.5, 0.0]),
			("LeftArm", 2.0, [0.2, 0.35, 0.0]), ("LeftForeArm", 4.0, [0.28, -0.1, 0.0]), ("LeftHand", 5.0, [0.25, -0.05, 0.0]),
			("RightArm", 2.0, [-0.2, 0.35, 0.0]), ("RightForeArm", 7.0, [-0.28, -0.1, 0.0]), ("RightHand", 8.0, [-0.25, -0.05, 0.0]),
			("LeftUpLeg", 1.0, [0.09, -0.05, 0.0]), ("LeftLeg", 10.0, [0.0, -0.45, 0.0]), ("LeftFoot", 11.0, [0.0, -0.42, 0.0]), ("LeftToeBase", 12.0, [0.0, -0.05, 0.12]),
			("RightUpLeg", 1.0, [-0.09, -0.05, 0.0]), ("RightLeg", 14.0, [0.0, -0.45, 0.0]), ("RightFoot", 15.0, [0.0, -0.42, 0.0]), ("RightToeBase", 16.0, [0.0, -0.05, 0.12]),
		]
		.iter()
		.map(|(name, parent, p)| Value::obj(vec![("name", Value::str(*name)), ("parent", Value::Num(*parent)), ("localPos", arr(p))]))
		.collect();
		Value::obj(vec![("units", Value::str("m")), ("bones", Value::Arr(bones))])
	}

	pub(crate) fn stick_js() -> Value {
		cc_doc::json::parse(include_str!("stick-js.json")).unwrap()
	}

	pub(crate) fn near(a: &Value, b: &Value) {
		match (a, b) {
			(Value::Num(x), Value::Num(y)) => assert!((x - y).abs() <= 1e-9 * (1.0 + y.abs()), "{x} vs {y}"),
			(Value::Arr(x), Value::Arr(y)) => {
				assert_eq!(x.len(), y.len());
				x.iter().zip(y).for_each(|(x, y)| near(x, y));
			}
			(Value::Obj(x), Value::Obj(y)) => {
				assert_eq!(x.iter().map(|(k, _)| k).collect::<Vec<_>>(), y.iter().map(|(k, _)| k).collect::<Vec<_>>());
				x.iter().zip(y).for_each(|((_, x), (_, y))| near(x, y));
			}
			_ => assert_eq!(a, b),
		}
	}

	#[test]
	fn a_stick_figure_as_the_js_adapts_it() {
		let want = stick_js();
		let out = adapt_rig(&stick_raw(), None).unwrap();
		assert_eq!(out.report.path(&["detected", "score"]), want.get("score"));
		assert_eq!(out.report.get("restPose").and_then(Value::as_str), Some("T"));
		assert_eq!(out.report.get("extra"), Some(&crate::v3::val::strs(&["Root"])));
		assert_eq!(out.report.get("missing").and_then(Value::as_arr).map(|a| a.len() as f64), want.get("missing").and_then(Value::as_f64));
		near(out.report.get("measured").unwrap(), want.get("measured").unwrap());
		let bones = out.rig.get("bones").and_then(Value::as_arr).unwrap();
		near(&bones[0], want.get("hips").unwrap());
		near(bones.iter().find(|b| b.get("name").and_then(Value::as_str) == Some("LeftHand")).unwrap(), want.get("hand").unwrap());
		near(out.rig.get("landmarks").unwrap(), want.get("lm").unwrap());
	}

	#[test]
	fn refuses_with_the_js_words() {
		assert_eq!(check(&Value::obj(vec![("units", Value::str("cm"))])).unwrap_err(), "adaptRig: raw.bones must be a non-empty array of { name, parent, localPos, localQuat }");
		let bad = cc_doc::json::parse(r#"{"units":"in","bones":[{"name":"a","parent":-1}]}"#).unwrap();
		assert_eq!(check(&bad).unwrap_err(), "adaptRig: raw.units must be \"cm\" or \"m\", got \"in\"");
		let bad = cc_doc::json::parse(r#"{"units":"cm","bones":[{"name":"a","parent":0}]}"#).unwrap();
		assert_eq!(check(&bad).unwrap_err(), "adaptRig: bone \"a\" parent must be an index into raw.bones (-1 for a root) other than its own (0), got 0");
		let bad = cc_doc::json::parse(r#"{"units":"cm","bones":[{"name":"a","parent":-1,"localPos":[1,null,2]}]}"#).unwrap();
		assert_eq!(check(&bad).unwrap_err(), "adaptRig: bone \"a\" localPos must be 3 finite numbers, got [1, , 2]");
	}

	#[test]
	fn the_x_bot_adapts_onto_itself() {
		let out = adapt_rig(&x_bot_raw(), None).unwrap();
		assert_eq!(out.template, "mixamo");
		assert_eq!(out.report.path(&["detected", "id"]).and_then(Value::as_str), Some("mixamo"));
		assert_eq!(out.report.get("restPose").and_then(Value::as_str), Some("T"));
		assert_eq!(out.report.get("missing").and_then(Value::as_arr).map(<[Value]>::len), Some(0));
		assert_eq!(out.report.get("grounded").and_then(Value::as_str), Some("source"));
		let measured = out.report.get("measured").unwrap();
		let h = measured.get("heightM").and_then(Value::as_f64).unwrap();
		let rf = reference();
		let top = rf.rest_world_pos[rf.idx("HeadTop_End").unwrap()][1];
		assert!((h - top).abs() < 2e-4, "{h} {top}");
		assert_eq!(measured.get("bodyScale").and_then(Value::as_f64), Some(1.0));
		// the bones come back where the X Bot has them
		let hips = out.rig.get("bones").and_then(|b| b.as_arr()).unwrap()[0].get("worldPos").cloned().unwrap();
		let want = rf.rest_world_pos[0];
		for (i, v) in hips.as_arr().unwrap().iter().enumerate() {
			assert!((v.as_f64().unwrap() / 100.0 - want[i]).abs() < 1e-4);
		}
		assert!(adapt_rig(&x_bot_raw(), Some("nope")).unwrap_err().starts_with("adaptRig: no template \"nope\" (templates: mixamo, ue5,"));
	}
}
