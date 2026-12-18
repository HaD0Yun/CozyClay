//! One conversion per pair of shapes the v3 ports hold the same JS object in. The JS has one object (a spec, the
//! skeleton, a solved frame); the lanes that ported its readers each wrote the fields they read as their own type. These
//! functions turn the compiler's types (the real ones: compiler/skeleton.rs, compiler/compile.rs, compiler/pose.rs) into
//! each reader's type, and plain data between the two value types (`crate::js::JsVal`, `cc_doc::Value`).
use cc_doc::Value;
use cc_pose::m::motion3_compiler_skeleton as ps;

use super::super::body::body_for;
use super::super::compiler::compile::Solved;
use super::super::compiler::pose::Diag;
use super::super::compiler::skeleton::{Landmarks, Skeleton, Sole, State};
use super::super::fix::take as ft;
use super::super::qa::host as qh;
use super::super::qa::seam_b as qb;
use crate::js::JsVal;

// ---- plain data ----

/// A JS value as JSON data: what JSON.stringify keeps (an undefined field is left out, an undefined item is null), a
/// typed array as a list of numbers. Maps, sets, functions and symbols are not data a seam passes: null.
pub fn value_of(v: &JsVal) -> Value {
	match v {
		JsVal::Undef | JsVal::Null => Value::Null,
		JsVal::Bool(b) => Value::Bool(*b),
		JsVal::Num(n) => Value::Num(*n),
		JsVal::Str(s) => Value::Str(s.clone()),
		JsVal::Arr(items) => Value::Arr(items.iter().map(value_of).collect()),
		JsVal::Obj(fields) => Value::Obj(fields.iter().filter(|(_, x)| *x != JsVal::Undef).map(|(k, x)| (k.clone(), value_of(x))).collect()),
		JsVal::Typed(_, values) => Value::Arr(values.iter().map(|x| Value::Num(*x)).collect()),
		JsVal::Map(_) | JsVal::Set(_) | JsVal::Fn(..) | JsVal::Sym(_) => Value::Null,
	}
}

/// JSON data as a JS value.
pub fn js_of(v: &Value) -> JsVal {
	match v {
		Value::Null => JsVal::Null,
		Value::Bool(b) => JsVal::Bool(*b),
		Value::Num(n) => JsVal::Num(*n),
		Value::Str(s) => JsVal::Str(s.clone()),
		Value::Arr(items) => JsVal::array(items.iter().map(js_of).collect()),
		Value::Obj(fields) => JsVal::object(fields.iter().map(|(k, x)| (k.clone(), js_of(x))).collect()),
	}
}

// ---- the skeleton ----

/// The compiler's skeleton as cc-pose's port of the same file holds it (edit_lanes, skills, correct read that one).
pub fn pose_skeleton(sk: &Skeleton) -> ps::Skeleton {
	let mut index: Vec<(String, usize)> = sk.index.iter().map(|(k, v)| (k.clone(), *v)).collect();
	index.sort_by_key(|(_, i)| *i);
	let l = &sk.landmarks;
	ps::Skeleton {
		model: sk.model.clone(),
		names: sk.names.clone(),
		index,
		parent: sk.parent.clone(),
		children: sk.children.clone(),
		subtree: sk.subtree.clone(),
		rest_local_pos: sk.rest_local_pos.clone(),
		rest_local_rot: sk.rest_local_rot.clone(),
		rest_world_pos: sk.rest_world_pos.clone(),
		rest_world_rot: sk.rest_world_rot.clone(),
		landmarks: ps::Landmarks {
			mouth: l.mouth,
			head_centre: l.head_centre,
			head_radii: l.head_radii.to_vec(),
			sole: ps::Sole { ball: l.sole.ball, tip: l.sole.tip, heel: l.sole.heel.map(|h| h.to_vec()) },
			scale: l.scale.clone(),
		},
		markers: sk.markers,
	}
}

/// cc-pose's skeleton as the compiler's (a skills or edit-lanes caller hands one back to the compiler).
pub fn compiler_skeleton(sk: &ps::Skeleton) -> Skeleton {
	let l = &sk.landmarks;
	let v3 = |v: &[f64]| [0, 1, 2].map(|i| v.get(i).copied().unwrap_or(f64::NAN));
	Skeleton {
		model: sk.model.clone(),
		names: sk.names.clone(),
		index: sk.index.iter().cloned().collect(),
		parent: sk.parent.clone(),
		children: sk.children.clone(),
		subtree: sk.subtree.clone(),
		rest_local_pos: sk.rest_local_pos.clone(),
		rest_local_rot: sk.rest_local_rot.clone(),
		rest_world_pos: sk.rest_world_pos.clone(),
		rest_world_rot: sk.rest_world_rot.clone(),
		landmarks: Landmarks {
			mouth: l.mouth,
			head_centre: l.head_centre,
			head_radii: v3(&l.head_radii),
			sole: Sole { ball: l.sole.ball, tip: l.sole.tip, heel: l.sole.heel.as_ref().map(|h| [h.first().copied().unwrap_or(f64::NAN), h.get(1).copied().unwrap_or(f64::NAN)]) },
			scale: l.scale.clone(),
		},
		markers: sk.markers,
	}
}

/// The skeleton as the first half of qa reads it, with body.js bodyFor's grids (mm) when the rig has a fitted body.
pub fn qa_skeleton(sk: &Skeleton) -> qh::Skeleton {
	let l = &sk.landmarks;
	qh::Skeleton {
		names: sk.names.clone(),
		parent: sk.parent.clone(),
		index: sk.index.iter().map(|(k, v)| (k.clone(), *v)).collect(),
		rest_world_pos: sk.rest_world_pos.clone(),
		rest_world_rot: sk.rest_world_rot.clone(),
		landmarks: qh::Landmarks {
			head_centre: l.head_centre,
			head_radii: l.head_radii,
			mouth: l.mouth,
			sole_ball: Some(l.sole.ball),
			sole_tip: Some(l.sole.tip),
			sole_heel: l.sole.heel,
			scale: l.scale.iter().flatten().cloned().collect(),
		},
		body: body_for(sk).map(|b| qh::Body {
			step: b.step,
			grids: b.grids.iter().map(|g| qh::Grid { b: g.b, dims: g.dims, min: g.min, data: g.data.iter().map(|x| *x as f64).collect() }).collect(),
			..Default::default()
		}),
	}
}

/// The skeleton as fix/ reads it.
pub fn fix_sk(sk: &Skeleton) -> ft::Sk {
	ft::Sk { index: sk.index.iter().map(|(k, v)| (k.clone(), *v)).collect(), rest_world_pos: sk.rest_world_pos.clone(), head_radii: true }
}

// ---- poses and solved frames ----

/// A world state as cc-pose holds it (every joint set).
pub fn pose_state(s: &State) -> ps::State {
	ps::State { p: s.p.iter().map(|p| Some(*p)).collect(), r: s.r.iter().map(|r| Some(*r)).collect() }
}

/// cc-pose's world state as the compiler's (a joint fk did not set reads NaN, as undefined does in arithmetic).
pub fn compiler_state(s: &ps::State) -> State {
	State { p: s.p.iter().map(|p| p.unwrap_or([f64::NAN; 3])).collect(), r: s.r.iter().map(|r| r.unwrap_or([[f64::NAN; 3]; 3])).collect() }
}

pub fn qa_pose(s: &State) -> qh::Pose {
	qh::Pose { p: s.p.clone(), r: s.r.clone() }
}

pub fn b_pose(s: &State) -> qb::Pose {
	qb::Pose { p: s.p.clone(), r: s.r.clone() }
}

/// A frame's diag as the JS object: its entries in written order, then props { <prop>: { <point>: [x, y, z], origin,
/// axes: { d, l, n } } }, then frame.
pub fn diag_js(d: &Diag) -> JsVal {
	let v = |p: [f64; 3]| JsVal::from_v3(p);
	let mut o: Vec<(String, JsVal)> = d.vals.clone();
	if !d.props.is_empty() {
		let props = d
			.props
			.iter()
			.map(|(name, pts)| {
				let mut f: Vec<(String, JsVal)> = pts.points.iter().map(|(k, p)| (k.clone(), v(*p))).collect();
				f.push(("origin".into(), v(pts.origin)));
				f.push(("axes".into(), JsVal::object(vec![("d".into(), v(pts.axes.d)), ("l".into(), v(pts.axes.l)), ("n".into(), v(pts.axes.n))])));
				(name.clone(), JsVal::object(f))
			})
			.collect();
		o.push(("props".into(), JsVal::object(props)));
	}
	if let Some(f) = d.frame {
		o.push(("frame".into(), JsVal::Num(f)));
	}
	JsVal::object(o)
}

/// out.frames[i] as the first half of qa reads it.
pub fn qa_frame(f: &Solved) -> qh::Frame {
	qh::Frame { s: qa_pose(&f.s), diag: value_of(&diag_js(&f.diag)), c: value_of(&f.c.to_js()) }
}

/// out.frames[i] as the second half of qa reads it.
pub fn b_frame(f: &Solved) -> qb::Frame {
	qb::Frame { s: b_pose(&f.s), diag: diag_js(&f.diag), c: f.c.to_js() }
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::v3::compiler::skeleton::{create_skeleton_text, rest_state, shipped_rig};

	#[test]
	fn values_round_trip_and_undefined_is_left_out() {
		let v = JsVal::object(vec![("a".into(), JsVal::Num(1.5)), ("u".into(), JsVal::Undef), ("l".into(), JsVal::array(vec![JsVal::Str("x".into()), JsVal::Undef]))]);
		let plain = value_of(&v);
		assert_eq!(plain.to_json(), r#"{"a":1.5,"l":["x",null]}"#);
		assert_eq!(value_of(&js_of(&plain)), plain);
	}

	#[test]
	fn skeletons_round_trip() {
		let sk = create_skeleton_text(shipped_rig("x-bot-tpose").unwrap()).unwrap();
		let back = compiler_skeleton(&pose_skeleton(&sk));
		assert_eq!(back.names, sk.names);
		assert_eq!(back.index, sk.index);
		assert_eq!(back.rest_world_pos, sk.rest_world_pos);
		assert_eq!(back.landmarks, sk.landmarks);
		let p = pose_skeleton(&sk);
		assert!(p.index.windows(2).all(|w| w[0].1 < w[1].1));
		let q = qa_skeleton(&sk);
		assert_eq!(q.i("Hips"), sk.idx("Hips"));
		assert!(q.body.is_some());
		let s = rest_state(&sk);
		assert_eq!(compiler_state(&pose_state(&s)), s);
	}
}
