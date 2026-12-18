//! src/domains/motion/take-source.js (62 lines), ported one to one into the crate cc-told (lane told-answer, native/kernel/PORT-told.md). The JS is
//! the specification: for the same input the same output (numbers within 1e-5, text a model reads byte for byte); a
//! behaviour that looks wrong is ported as it is and listed in PORT-told.md. Checked against the module's traces:
//!   CC_TOLD_TRACES=<traces dir> cargo test -j 2 -p cc-told --test traces -- --exact records_take_source
//! and as a whole by the told oracles (tools/oracle/told). Written as stubs by tools/oracle/told/stubs.mjs.
//! Covers only takeSource, normalizeTakeSource, the paths an install of a motion reaches.
#![allow(unused_variables, clippy::all)]
use super::literal::{mul3, rx, ry, rz, M3};
use crate::studio::attach::same_key;
use crate::studio::scene::jsx::*;
use cc_motion::trace::{Adapter, Call};
use cc_motion::types::Res;

const TAKE_SCHEMA: &str = "cozyclay.take.v3";
const SPEC_SCHEMA: &str = "cozyclay.motion-spec.v1";
const NO_BODY: [&str; 3] = ["empty", "plane", "cutout"];
fn m3_js(r: &M3) -> JsVal {
	a(r.iter().map(|row| nums(row)).collect())
}
fn pose_of(o_: &JsVal) -> (JsVal, JsVal) {
	let r = mul3(&rx(or_n(o_.get("rotX"), 0.0)), &mul3(&ry(or_n(o_.get("rot"), 0.0)), &rz(or_n(o_.get("rotZ"), 0.0))));
	(nums(&[or_n(o_.get("x"), 0.0), or_n(o_.get("y"), 0.0), or_n(o_.get("z"), 0.0)]), m3_js(&r))
}
/// motion3/scene.js motionScene(objects): { objects, groups, others }.
pub fn motion_scene(objects: &JsVal) -> JsVal {
	let rows: Vec<&JsVal> = arr(objects).iter().filter(|r| truthy(r)).collect();
	let by_id = |id: &JsVal| rows.iter().rev().find(|r| same_key(r.get("id"), id)).copied();
	let mut out = Ob::new();
	let mut others = Ob::new();
	for o_ in arr(objects) {
		if !truthy(o_) || truthy(o_.get("hidden")) {
			continue;
		}
		let size = [or_n(o_.get("footprint").get("width"), 1.0) * or_n(o_.get("scaleX"), 1.0), or_n(o_.get("height"), 1.0) * or_n(o_.get("scaleY"), 1.0), or_n(o_.get("footprint").get("depth"), 1.0) * or_n(o_.get("scaleZ"), 1.0)];
		let mut up: Vec<&JsVal> = Vec::new();
		let mut p = by_id(o_.get("parent"));
		while let Some(x) = p {
			if up.iter().any(|y| std::ptr::eq(*y, x)) || truthy(x.get("attach")) {
				break;
			}
			up.push(x);
			p = by_id(x.get("parent"));
		}
		let ancestors = a(up.iter().map(|x| x.get("id").clone()).collect());
		let id = js_string(o_.get("id"));
		if o_.get("renderer").str().is_some_and(|r| NO_BODY.contains(&r)) || !(size[0] > 0.0 && size[1] > 0.0 && size[2] > 0.0) {
			let mut e = Ob::new().with("renderer", o_.get("renderer").clone()).with("ancestors", ancestors);
			if truthy(o_.get("grasp")) {
				e.set("grasp", o_.get("grasp").clone());
			}
			others.set(&id, e.done());
			continue;
		}
		let (pos, r) = pose_of(o_);
		let mut e = Ob::new().with("name", o_.get("name").clone()).with("renderer", o_.get("renderer").clone()).with("pos", pos).with("R", r).with("half", nums(&[size[0] / 2.0, size[1] / 2.0, size[2] / 2.0])).with("ancestors", ancestors);
		if !up.is_empty() {
			e.set("ancestorPoses", a(up.iter().map(|x| { let (p_, r_) = pose_of(x); o(vec![("pos", p_), ("R", r_)]) }).collect()));
		}
		if truthy(o_.get("glow")) {
			e.set("glow", b(true));
		}
		if truthy(o_.get("grasp")) {
			e.set("grasp", o_.get("grasp").clone());
		}
		out.set(&id, e.done());
	}
	let out = out.done();
	let groups = groups_of(&out);
	o(vec![("objects", out), ("groups", groups), ("others", others.done())])
}
/// groupsOf({ objects }).
fn groups_of(objects: &JsVal) -> JsVal {
	let mut groups: Vec<(String, JsVal, JsVal, JsVal, Vec<JsVal>)> = Vec::new();
	for (id, o_) in entries(objects) {
		let anc = arr(o_.get("ancestors")).to_vec();
		for (i, g) in anc.iter().enumerate() {
			let gk = js_string(g);
			let pose = o_.get("ancestorPoses").get(&i.to_string());
			if !groups.iter().any(|x| x.0 == gk) {
				groups.push((gk.clone(), or(pose.get("pos"), &nums(&[0.0, 0.0, 0.0])).clone(), or(pose.get("R"), &a(vec![nums(&[1.0, 0.0, 0.0]), nums(&[0.0, 1.0, 0.0]), nums(&[0.0, 0.0, 1.0])])).clone(), a(anc[i + 1..].to_vec()), Vec::new()));
			}
			let child = if i > 0 { anc[i - 1].clone() } else { s(id.clone()) };
			let e = groups.iter_mut().find(|x| x.0 == gk).unwrap();
			if !e.4.iter().any(|c| same_key(c, &child)) {
				e.4.push(child);
			}
		}
	}
	let mut ob = Ob::new();
	for (k, pos, r, anc, children) in groups {
		ob.set(&k, o(vec![("pos", pos), ("R", r), ("ancestors", anc), ("children", a(children))]));
	}
	ob.done()
}
fn size_of(v: &JsVal) -> JsVal {
	let sc = v.get("scale");
	if !truthy(v.get("spec").get("raw")) && is_fin(sc) && !(!(sc.num().unwrap() > 0.0) || (sc.num().unwrap() - 1.0).abs() <= 1e-6) {
		o(vec![("scale", sc.clone())])
	} else {
		o(vec![])
	}
}
/// `takeSource(take, sceneObjects = [])`.
pub fn take_source_v(take: &JsVal, scene_objects: &JsVal) -> JsVal {
	if take.get("schema").str() != Some(TAKE_SCHEMA) || !plain(take.get("spec")) {
		return NULL;
	}
	let mut scene = Ob::new().spread(&motion_scene(scene_objects));
	if plain(take.get("people")) {
		scene.set("people", take.get("people").clone());
	}
	let placement = o(vec![("position", if take.get("placement").get("position").is_nullish() { nums(&[0.0, 0.0, 0.0]) } else { take.get("placement").get("position").clone() }), ("yaw", if take.get("placement").get("yaw").is_nullish() { n(0.0) } else { take.get("placement").get("yaw").clone() })]);
	Ob::new().with("schema", s(TAKE_SCHEMA)).with("rig", take.get("rig").clone()).with("spec", take.get("spec").clone()).spread(&size_of(take)).with("placement", placement).with("scene", scene.done()).done()
}
pub fn take_source(take: &JsVal, scene_objects: &JsVal) -> Res<JsVal> {
	Ok(take_source_v(take, if matches!(scene_objects, JsVal::Undef) { &NULL } else { scene_objects }))
}
fn finite3(v: &JsVal) -> bool {
	is_arr(v) && arr(v).len() == 3 && arr(v).iter().all(is_fin)
}
/// normalizeTakeSource(value).
pub fn normalize_take_source_v(value: &JsVal) -> Result<JsVal, cc_motion::types::Thrown> {
	if !plain(value) || value.get("schema").str() != Some(TAKE_SCHEMA) || value.get("rig").str().is_none() {
		return Ok(NULL);
	}
	let spec = value.get("spec");
	if !plain(spec) || spec.get("schema").str() != Some(SPEC_SCHEMA) || !is_fin(spec.get("frames")) {
		return Ok(NULL);
	}
	let pl = value.get("placement");
	if !plain(pl) || !finite3(pl.get("position")) || !is_fin(pl.get("yaw")) {
		return Ok(NULL);
	}
	let objects = if plain(value.get("scene").get("objects")) { value.get("scene").get("objects").clone() } else { o(vec![]) };
	let mut scene = Ob::new().with("objects", objects);
	if plain(value.get("scene").get("others")) {
		scene.set("others", value.get("scene").get("others").clone());
	}
	let people = value.get("scene").get("people");
	if plain(people) {
		let ok = entries(people).iter().all(|(_, p)| plain(p) && is_arr(p.get("names")) && is_arr(p.get("P")) && arr(p.get("P")).len() as f64 == or_n(p.get("frames"), f64::NAN) * arr(p.get("names")).len() as f64);
		if ok {
			scene.set("people", people.clone());
		}
	}
	if !matches!(value.get("edit"), JsVal::Undef | JsVal::Null) && !(is_arr(value.get("edit")) && arr(value.get("edit")).is_empty()) {
		return Err(thrown("normalizeTakeSource: a take's timing edit is not ported (a motion's install writes none)"));
	}
	if !matches!(value.get("baked"), JsVal::Undef | JsVal::Null) && !(is_arr(value.get("baked")) && arr(value.get("baked")).is_empty()) {
		return Err(thrown("normalizeTakeSource: a take's baked fixes are not ported (a motion's install writes none)"));
	}
	let mut ob = Ob::new().with("schema", s(TAKE_SCHEMA)).with("rig", value.get("rig").clone()).with("spec", spec.clone()).spread(&size_of(value)).with("placement", o(vec![("position", pl.get("position").clone()), ("yaw", pl.get("yaw").clone())])).with("scene", scene.done());
	if value.get("takeId").str().is_some_and(|t| !t.is_empty()) {
		ob.set("takeId", value.get("takeId").clone());
	}
	Ok(json_clone_keep(&ob.done()))
}
/// structuredClone of what the source holds (plain values: kept as they are).
fn json_clone_keep(v: &JsVal) -> JsVal {
	v.clone()
}
/// `normalizeTakeSource(value)`.
pub fn normalize_take_source(value: &JsVal) -> Res<JsVal> {
	normalize_take_source_v(value)
}

/// The trace adapters of this module: (exported JS name, run on a sample).
pub fn adapters() -> Vec<(&'static str, Adapter)> {
	vec![
		("takeSource", |call: &mut Call| {
			let take: JsVal = call.arg(0);
			let scene_objects: JsVal = call.arg(1);
			let result_ = take_source(&take, &scene_objects);
			call.done(result_)
		}),
		("normalizeTakeSource", |call: &mut Call| {
			let value: JsVal = call.arg(0);
			let result_ = normalize_take_source(&value);
			call.done(result_)
		}),
	]
}
