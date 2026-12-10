//! skills/host `Host` for `Ports` (group seam-env): each method is the ported function or table the JS skills import,
//! on cc-pose's skeleton and states (converted to the compiler's with conv.rs where the function is the compiler's).
use std::collections::BTreeSet;

use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_math::r3::{M3, V};
use cc_pose::m::motion3_compiler_skeleton::{Skeleton, State};

use super::conv::{compiler_skeleton, compiler_state, js_of, pose_state, value_of};
use super::Ports;
use crate::v3::body::{keep_out, wrist_body, HAND_CLEAR};
use crate::v3::compiler::channels::Key;
use crate::v3::compiler::limbs::{fingers, palm_point};
use crate::v3::compiler::pose::{pose, tilt_frame, Ch, Chans, NoHooks};
use crate::v3::compiler::skeleton::rest_state;
use crate::v3::compiler::vocab;
use crate::v3::compiler::walk::{state_at, walk};
use crate::v3::compiler::walk_pelvis::pivot;
use crate::v3::edit_lanes::Body;
use crate::v3::edit_vals::{entries, get};
use crate::v3::fix::index::fix_options;
use crate::v3::free_motion::{free_pose_at, FreeCache, FreeCtx, G};
use crate::v3::qa::geometry::sd_box;
use crate::v3::qa::host::ObjBox;
use crate::v3::schema::fields::{USE_FIELDS, WALK_FIELDS};
use crate::v3::search::{find_params, Step};

fn keys_of(keys: &[Value]) -> Vec<Key> {
	keys.iter().map(|k| Key::from_js(&js_of(k))).collect()
}

fn strings(list: &[&str]) -> Vec<String> {
	list.iter().map(|s| s.to_string()).collect()
}

impl crate::v3::skills::host::Host for Ports {
	fn state_at(&self, keys: &[Value], f: f64) -> Value {
		value_of(&state_at(&keys_of(keys), f).to_js())
	}
	fn walk(&self, gen: &Value, keys: &[Value], sk: &Skeleton, tag: &str) -> Result<Vec<Value>, String> {
		let out = walk(&js_of(gen), &keys_of(keys), &compiler_skeleton(sk), tag)?;
		Ok(out.iter().map(|k| value_of(&k.to_js())).collect())
	}
	fn pivot(&self, ball: V, h: f64, fp: f64, foot: V) -> V {
		pivot(ball, h, fp, foot)
	}
	fn tilt_frame(&self, yaw: f64, pitch: f64, roll: f64) -> Option<M3> {
		tilt_frame(yaw, pitch, roll).map(|t| t.r)
	}
	fn pose(&self, sk: &Skeleton, c: &Value) -> State {
		let csk = compiler_skeleton(sk);
		let chans = Chans(entries(c).iter().map(|(k, v)| (k.clone(), Ch::from_js(&js_of(v)))).collect());
		// pose(sk, c) with no hooks: nothing in it fails
		let s = pose(&csk, &chans, &mut NoHooks).map(|r| r.0).unwrap_or_else(|_| rest_state(&csk));
		pose_state(&s)
	}
	fn palm_point(&self, sk: &Skeleton, side: &str, grasp: &str) -> Value {
		Value::Arr(palm_point(&compiler_skeleton(sk), side, grasp).iter().map(|x| Value::Num(*x)).collect())
	}
	fn fingers_relaxed(&self, sk: &Skeleton, s: &mut State, side: &str) {
		let csk = compiler_skeleton(sk);
		let mut cs = compiler_state(s);
		fingers(&csk, &mut cs, side, Some(&Vec::new()));
		// the joints the hand posed, and the ones that were set
		for i in 0..s.p.len().min(cs.p.len()) {
			if s.p[i].is_some() || !cs.p[i][0].is_nan() {
				s.p[i] = Some(cs.p[i]);
			}
			if s.r[i].is_some() || !cs.r[i][0][0].is_nan() {
				s.r[i] = Some(cs.r[i]);
			}
		}
	}
	fn did_you_mean(&self, name: &str, options: &[String]) -> String {
		vocab::did_you_mean(name, options)
	}
	fn suggest_field(&self, name: &str, fields: &[String]) -> String {
		vocab::suggest_field(name, &fields.iter().map(String::as_str).collect::<Vec<_>>())
	}
	fn fmt(&self, v: Option<&Value>) -> String {
		vocab::fmt(&v.map(js_of).unwrap_or(crate::js::JsVal::Undef))
	}
	fn finger_presets(&self) -> Vec<String> {
		strings(&vocab::FINGER_PRESETS)
	}
	fn grasp_fingers(&self, grasp: &str) -> Option<String> {
		vocab::grasp_fingers(grasp).map(String::from)
	}
	fn grasp_points(&self, grasp: &str) -> Option<V> {
		vocab::grasp_points(grasp)
	}
	fn palm_grasp(&self, grasp: &str) -> bool {
		vocab::is_palm_grasp(grasp)
	}
	fn use_fields(&self) -> Vec<String> {
		strings(&USE_FIELDS)
	}
	fn walk_fields(&self) -> Vec<String> {
		strings(&WALK_FIELDS)
	}
	fn walk_type(&self, field: &str) -> Value {
		get(&crate::v3::schema::types::walk_types(), field).clone()
	}
	fn fix_stance(&self, fix: Option<&Value>) -> Value {
		Value::Bool(fix_options(fix).stance)
	}
	fn repair_line(&self, at: &str, skill: Option<&str>) -> String {
		crate::v3::use_shape::repair_line(self, at, skill)
	}
	/// A range that is no [lo, hi] makes the JS throw here; the trait carries no error, so it lists no parameter and
	/// the spec's own search refuses that range (search.rs find_params, the same words).
	fn find_params(&self, spec: &Value) -> Vec<(Vec<Value>, Value)> {
		let step = |s: &Step| match s {
			Step::Key(k) => Value::Str(k.clone()),
			Step::Index(i) => Value::Num(*i as f64),
		};
		find_params(spec).map(|ps| ps.iter().map(|p| (p.path.iter().map(step).collect(), Value::Num(p.hi))).collect()).unwrap_or_default()
	}
	fn bottom_points(&self, pos: V, r: &M3, half: V) -> Vec<V> {
		crate::v3::sockets::bottom_points(pos, r, half)
	}
	fn on_floor(&self, scene: &Value, own: &[String], pts: &[V]) -> bool {
		let own: BTreeSet<String> = own.iter().cloned().collect();
		let bodies: Vec<(String, Body)> = entries(get(scene, "objects")).iter().map(|(id, b)| (id.clone(), Body::from_value(b))).collect();
		crate::v3::sockets::gap_under(self, scene, &own, pts, &bodies).1.is_none()
	}
	fn parts_of(&self, scene: &Value, id: &str) -> Vec<String> {
		crate::v3::object_pose::parts_of(scene, id)
	}
	fn person_joint(&self, scene: &Value, id: &str, bone: &str, f: f64) -> Option<V> {
		crate::v3::people::person_joint(scene, id, bone, f)
	}
	fn sd_box(&self, p: V, b: &Value) -> f64 {
		sd_box(p, &ObjBox::of(b))
	}
	/// freePoseAt(flight, id, f)?.pos on flight { spec, scene, timeMap } (a skill's flight has no time map).
	fn free_pose_at(&self, flight: &Value, id: &str, f: f64) -> Option<V> {
		let cache = FreeCache::default();
		let ctx = FreeCtx { l: self, spec: get(flight, "spec"), scene: get(flight, "scene"), time_map: None, map_id: 0, cache: &cache };
		free_pose_at(&ctx, id, f).map(|p| p.pos)
	}
	fn gravity(&self) -> f64 {
		G
	}
	fn mass_of(&self, spec: &Value, scene: &Value, id: &str) -> f64 {
		crate::v3::mass::mass_of(spec, scene, id)
	}
	fn is_group(&self, scene: &Value, id: &str) -> bool {
		!get(&crate::v3::scene::groups_of(scene), id).is_null()
	}
	fn keep_out_hand(&self, sk: &Skeleton, s: &State, p: V) -> V {
		let csk = compiler_skeleton(sk);
		match wrist_body(&csk) {
			Some(wb) => keep_out(&wb.body, &csk, &compiler_state(s), p, HAND_CLEAR, Some(&wb.skip)).unwrap_or(p),
			None => p,
		}
	}
}

#[cfg(test)]
mod tests {
	use crate::v3::skills::host::Host;
	use super::*;
	use cc_doc::json::parse;

	#[test]
	fn ports_answer_the_skills() {
		let p = Ports;
		let keys = vec![parse(r#"{"f":10,"set":{"a":2}}"#).unwrap(), parse(r#"{"f":0,"set":{"a":1,"b":3}}"#).unwrap()];
		assert_eq!(p.state_at(&keys, 5.0).to_json(), r#"{"a":1,"b":3}"#);
		assert_eq!(p.state_at(&keys, 10.0).to_json(), r#"{"a":2,"b":3}"#);
		assert_eq!(p.grasp_fingers("pinch").as_deref(), Some("cigarette"));
		assert_eq!(p.grasp_points("palm"), Some([-0.045, 0.0, 0.015]));
		assert!(p.palm_grasp("support") && !p.palm_grasp("power"));
		assert!(p.did_you_mean("fsit", &["fist".to_string(), "flat".to_string()]).contains("fist"));
		assert_eq!(p.fmt(None), "undefined");
		assert_eq!(p.fix_stance(Some(&parse(r#"{"stance":false}"#).unwrap())), Value::Bool(false));
		assert_eq!(p.fix_stance(None), Value::Bool(true));
		assert_eq!(p.use_fields(), vec!["skill", "args", "f0"]);
		let params = p.find_params(&parse(r#"{"frames":60,"use":[{"skill":"x","args":{"steps":{"range":[1,4]}}}]}"#).unwrap());
		assert_eq!(params.len(), 1);
		assert_eq!(params[0].1, Value::Num(4.0));
		assert_eq!(Value::Arr(params[0].0.clone()).to_json(), r#"["use",0,"args","steps"]"#);
		assert_eq!(p.gravity(), 9.8);
		let scene = parse(r#"{"objects":{"box":{"pos":[0,0,0],"R":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.5,0.5,0.5]}}}"#).unwrap();
		assert!((p.sd_box([0.0, 2.0, 0.0], get(get(&scene, "objects"), "box")) - 1.0).abs() < 1e-12);
		// the X Bot's tilt frame and pose
		let sk = cc_pose::m::motion3_rigs_index::skeleton_for_typed("x-bot-tpose").unwrap();
		assert!(p.tilt_frame(0.0, 10.0, 0.0).is_none());
		crate::v3::compiler::seam::install(std::rc::Rc::new(Ports));
		let hips = sk.index.iter().find(|(n, _)| n == "Hips").unwrap().1;
		let still = p.pose(&sk, &parse("{}").unwrap());
		let moved = p.pose(&sk, &parse(r#"{"root":[0,0,1]}"#).unwrap());
		assert_ne!(still.p[hips], moved.p[hips]);
	}

	/// sockets.js gapUnder (sockets.rs reads its boxes' distance through edit_lanes Lanes for Ports).
	#[test]
	#[ignore = "runs once group seam-lanes is joined (Lanes for Ports)"]
	fn on_floor_is_nothing_under_but_the_ground() {
		let p = Ports;
		let scene = parse(r#"{"objects":{"box":{"pos":[0,0,0],"R":[[1,0,0],[0,1,0],[0,0,1]],"half":[0.5,0.5,0.5]}}}"#).unwrap();
		// points standing on the box are not on the floor; points on the ground are
		assert!(!p.on_floor(&scene, &[], &[[0.0, 1.0, 0.0]]));
		assert!(p.on_floor(&scene, &[], &[[3.0, 0.0, 0.0]]));
	}
}
