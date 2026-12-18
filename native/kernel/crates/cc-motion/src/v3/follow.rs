//! src/motion3/follow.js. C16. Follow entries: spec.objects[id] = { follow: <ref>, offset?, aim?, visible?, level? } puts a
//! record on a point of the body at every frame. The ref is any point ref (refs.rs): landmark:mouth, joint:<Bone>,
//! prop:<prop>.<point>, anchor:<name>, object:<id>.
//!   aim     where the record's +Y points: "up" (default, world up), "face" (the Head bone's rest +Z), a world direction
//!           [x, y, z], or a ref (toward that point). The record turns the shortest way from upright onto it.
//!   offset  metres along the record's own axes after aim (+Y along aim), from the ref point.
use super::compiler::hold::Pose3;
use super::compiler::limbs::carried;
use super::compiler::math::{add, apply, len, mat_from_quat, norm, sub, V3};
use super::compiler::quat::arc_quat;
use super::compiler::skeleton::State;
use super::edit_vals::{get, v3_of};
use super::object_pose::PoseOut;
use crate::math as jm;
use cc_doc::json::Value;

const UP: V3 = [0.0, 1.0, 0.0];

/// aimDir(out, f, aim, from): the unit direction aim gives at absolute frame f (inside the window), `from` the followed
/// point. `now`: frame f is this pose.
fn aim_dir<O: PoseOut>(out: &O, f: f64, aim: &Value, from: V3, now: Option<&State>) -> V3 {
	if let Value::Arr(_) = aim {
		return norm(v3_of(aim).unwrap_or([f64::NAN; 3]));
	}
	let sk = out.sk();
	if aim.as_str() == Some("face") {
		let s = match now {
			Some(s) => Some(std::rc::Rc::new(s.clone())),
			None => out.frame(f as i64 - out.f0()),
		};
		return match s {
			Some(s) => norm(carried(sk, &s, sk.i("Head"), [0.0, 0.0, 1.0])),
			None => [f64::NAN; 3],
		};
	}
	let to = match aim {
		Value::Null => None,
		Value::Str(a) if a == "up" => None,
		Value::Str(a) => out.ref_point(f as i64, a, now),
		_ => None,
	};
	let d = match to {
		Some(t) => sub(t, from),
		None => UP,
	};
	if len(d) > 1e-9 {
		norm(d)
	} else {
		UP
	}
}

/// followPose(out, o, f): the world pose of the record follow entry o puts at absolute frame f of compile result out (a
/// frame outside the compiled window takes the nearest one in it), or None when the ref has no point there. `now`: the
/// pose of frame f while it is being solved (the JS's { ...out, f0: f, frames: [now] }).
pub fn follow_pose<O: PoseOut>(out: &O, o: &Value, f: f64, now: Option<&State>) -> Option<Pose3> {
	let ff = match now {
		Some(_) => f,
		None => {
			let lo = out.f0() as f64;
			jm::max(lo, jm::min(lo + out.frames_len() as f64 - 1.0, f))
		}
	};
	let follow = super::jsv::js_string(o.get("follow"));
	let p = out.ref_point(ff as i64, &follow, now)?;
	let r = mat_from_quat(arc_quat(UP, aim_dir(out, ff, get(o, "aim"), p, now)));
	Some(Pose3 { pos: add(p, apply(&r, v3_of(get(o, "offset")).unwrap_or([0.0; 3]))), r })
}
