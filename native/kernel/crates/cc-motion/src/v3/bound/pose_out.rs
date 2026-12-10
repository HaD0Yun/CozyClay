//! object_pose `PoseOut` for `Compiled` (group seam-lanes).
//!
//! Two reads hand out a reference the compile result does not hold in the shape asked, so they keep it per thread:
//! `frame` answers `Rc<State>` (object-pose's per-frame caches key on its address) while a solved frame holds its state
//! inline, and `time_map` answers `&dyn Fn` while the compile holds the fixes' retime as data. Each is made once per
//! solved frame / per retime and handed out again after.
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Deref;
use std::rc::{Rc, Weak};

use super::super::compiler::channels::channels_at;
use super::super::compiler::compile::{self as cc, Out, Solved};
use super::super::compiler::hold::Pose3;
use super::super::compiler::math::V3;
use super::super::compiler::pose::Res;
use super::super::compiler::skeleton::{bone_point, Skeleton, State};
use super::super::edit_lanes::{Body, Pose as EPose};
use super::super::edit_vals::{get, truthy};
use super::super::fix::take::TimeMap;
use super::super::free_motion::{corners, BoxPose, FreeCache};
use super::super::object_pose::{object_boxes_at, PoseCache, PoseOut};
use super::super::people::person_joint;
use super::super::refs::{opening_of, parse};
use super::super::seat::{seat_offset, SeatCache};
use super::lanes::{anchor_at, bone_of};
use super::{Compiled, Ports};
use crate::math as jm;
use cc_doc::json::Value;

thread_local! {
	/// A solved frame's state as an Rc, by the frame's address; the Weak keeps the address from being reused.
	static STATES: RefCell<HashMap<usize, (Weak<Solved>, Rc<State>)>> = RefCell::new(HashMap::new());
	static STATES_CAP: Cell<usize> = const { Cell::new(4096) };
	/// A retime as a function, by the retime's address (the closure keeps the retime, so the address stays its own).
	static MAPS: RefCell<HashMap<usize, &'static dyn Fn(f64) -> f64>> = RefCell::new(HashMap::new());
}

fn state_of(fr: &Rc<Solved>) -> Rc<State> {
	STATES.with(|m| {
		let mut m = m.borrow_mut();
		let key = Rc::as_ptr(fr) as usize;
		if let Some((w, s)) = m.get(&key) {
			if w.upgrade().is_some_and(|x| Rc::ptr_eq(&x, fr)) {
				return s.clone();
			}
		}
		let cap = STATES_CAP.with(Cell::get);
		if m.len() >= cap {
			m.retain(|_, (w, _)| w.strong_count() > 0);
			STATES_CAP.with(|c| c.set(cap.max(2 * m.len())));
		}
		let s = Rc::new(fr.s.clone());
		m.insert(key, (Rc::downgrade(fr), s.clone()));
		s
	})
}

fn map_key(tm: &Rc<dyn Any>) -> usize {
	Rc::as_ptr(tm) as *const () as usize
}

fn map_fn(tm: &Rc<dyn Any>) -> Option<&'static dyn Fn(f64) -> f64> {
	tm.downcast_ref::<TimeMap>()?;
	let key = map_key(tm);
	MAPS.with(|m| {
		if let Some(f) = m.borrow().get(&key) {
			return Some(*f);
		}
		let keep = tm.clone();
		let f: &'static dyn Fn(f64) -> f64 = Box::leak(Box::new(move |x: f64| keep.downcast_ref::<TimeMap>().map_or(x, |t| t.at(x))));
		m.borrow_mut().insert(key, f);
		Some(f)
	})
}

fn pose3_of(v: &crate::js::JsVal) -> Pose3 {
	Pose3 { pos: cc::v3_of(v.get("pos")).unwrap_or([f64::NAN; 3]), r: cc::m3_of(v.get("R")).unwrap_or([[f64::NAN; 3]; 3]) }
}

/// refs.js boxesPoint: the centre, top or base of the boxes' world bounds.
fn boxes_point(boxes: &[BoxPose], which: Option<&str>) -> V3 {
	let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
	for p in boxes.iter().flat_map(corners) {
		for i in 0..3 {
			lo[i] = jm::min(lo[i], p[i]);
			hi[i] = jm::max(hi[i], p[i]);
		}
	}
	let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
	match which {
		Some("top") => [c[0], hi[1], c[2]],
		Some("base") => [c[0], lo[1], c[2]],
		_ => c,
	}
}

/// refs.js refPoint(out', f, ref) with out' = now ? { ...out, f0: f, frames: [now] } : out. `now` is a pose without
/// its diag and channels, so a prop or anchor ref on it reads None, and an object ref reads the boxes of the compile
/// (object_pose::object_boxes_at on `c`).
fn ref_point_on<O: Deref<Target = Out>>(c: &Compiled<O>, f: i64, r: &str, now: Option<&State>) -> Option<V3> {
	let fr = match now {
		Some(_) => None,
		None => {
			let i = f - c.out.f0 as i64;
			if i < 0 {
				return None;
			}
			Some(c.out.frames.borrow().get(i as usize).cloned().flatten()?)
		}
	};
	let r = parse(r)?;
	let s: &State = match (now, &fr) {
		(Some(s), _) => s,
		(None, Some(fr)) => &fr.s,
		_ => return None,
	};
	let sk: &Skeleton = c.sk();
	match r.kind.as_str() {
		"joint" | "bone" => {
			let bone = bone_of(sk, &r.name)?;
			s.p.get(sk.idx(&bone)?).copied()
		}
		"prop" => fr.as_ref()?.diag.prop(&r.name, r.point.as_deref().unwrap_or("")),
		"anchor" => {
			if !truthy(get(get(c.spec_value(), "anchors"), &r.name)) || fr.is_none() {
				return None;
			}
			anchor_at(c, &r.name, (f - c.out.f0 as i64) as usize, f)
		}
		"landmark" => {
			let local = match r.name.as_str() {
				"mouth" => sk.landmarks.mouth,
				"headCentre" => sk.landmarks.head_centre,
				_ => return None,
			};
			Some(bone_point(s, sk.idx("Head")?, local))
		}
		"object" => {
			let boxes: Vec<BoxPose> = object_boxes_at(c, &r.name, f as f64).ok().flatten()?.into_iter().map(|(_, b)| b).collect();
			if r.point.as_deref() == Some("rim") {
				let bodies: Vec<Body> = boxes.iter().map(|b| Body::new(b.pos, b.r, b.half)).collect();
				opening_of(&bodies).map(|op| op.o)
			} else {
				Some(boxes_point(&boxes, r.point.as_deref()))
			}
		}
		"person" => person_joint(c.scene_value(), &r.name, r.point.as_deref().unwrap_or(""), f as f64),
		_ => None,
	}
}

impl<O: Deref<Target = Out>> PoseOut for Compiled<O> {
	type L = Ports;
	fn lanes(&self) -> &Ports {
		&self.ports
	}
	fn sk(&self) -> &Skeleton {
		&self.out.ctx.sk
	}
	fn spec(&self) -> &Value {
		self.spec_value()
	}
	fn scene(&self) -> &Value {
		self.scene_value()
	}
	fn f0(&self) -> i64 {
		self.out.f0 as i64
	}
	fn frame(&self, i: i64) -> Option<Rc<State>> {
		if i < 0 {
			return None;
		}
		let fr = self.out.frames.borrow().get(i as usize).cloned().flatten()?;
		Some(state_of(&fr))
	}
	fn frames_len(&self) -> usize {
		self.out.frames.borrow().len()
	}
	fn frame_count(&self) -> f64 {
		self.out.frame_count as f64
	}
	fn fps(&self) -> Option<f64> {
		Some(self.out.fps)
	}
	fn time_map(&self) -> Option<&dyn Fn(f64) -> f64> {
		let tm = self.out.time_map.borrow();
		map_fn(tm.as_ref()?)
	}
	fn map_id(&self) -> usize {
		self.out.time_map.borrow().as_ref().map_or(0, map_key)
	}
	/// solveFrame(out.ctx, channelsAt(out.baked, f), f).s
	fn solve_frame(&self, f: i64) -> Res<Rc<State>> {
		let c = channels_at(&self.out.baked.borrow(), if f < 0 { usize::MAX } else { f as usize });
		Ok(Rc::new(cc::solve_frame(&self.out, &c, f as f64, true)?.s))
	}
	fn objects_at(&self, f: i64, id: &str) -> Option<Pose3> {
		let all = self.out.objects_at(f as f64).ok().flatten()?;
		let b = all.get(id);
		if b.is_nullish() {
			return None;
		}
		Some(pose3_of(b))
	}
	fn has_hold(&self) -> bool {
		self.out.ctx.hold.borrow().is_some()
	}
	fn hold_attaching(&self, id: &str) -> bool {
		self.out.ctx.hold.borrow().as_ref().is_some_and(|h| h.attaching(id))
	}
	/// ctx.hold.attachAt(id, f): object_keys::HoldHook::attach_at. The compile keeps its hook as compiler/seam
	/// `HoldHook`, which names no attachAt, so a keyed carry's offset cannot be read through it here.
	fn hold_attach_at(&self, id: &str, f: f64) -> Res<Pose3> {
		Err(format!("object-pose: hold.attachAt({id}, {f}) is not on the compiler seam's HoldHook"))
	}
	/// seatOffset(sk, spec, scene, id, o, offset); the JS's per-scene cache is not kept (the same answer, solved again).
	fn seat_offset(&self, id: &str, o: &Value, offset: &Pose3) -> Pose3 {
		let p = seat_offset(&self.ports, &mut SeatCache::default(), self.pose_sk(), self.spec_value(), self.scene_value(), id, o, &EPose { pos: offset.pos, r: offset.r });
		Pose3 { pos: p.pos, r: p.r }
	}
	fn ref_point(&self, f: i64, r: &str, now: Option<&State>) -> Option<V3> {
		ref_point_on(self, f, r, now)
	}
	fn resolve_bone(&self, name: &str) -> Option<String> {
		bone_of(&self.out.ctx.sk, name)
	}
	fn free_cache(&self) -> &FreeCache {
		&self.free_cache
	}
	fn pose_cache(&self) -> &PoseCache {
		&self.pose_cache
	}
}

#[cfg(test)]
mod tests {
	use super::super::compiled_out::tests::keyed;
	use super::*;
	use crate::v3::fix::take::Piece;
	use crate::v3::object_pose::{in_hand_at, span_of};

	#[test]
	fn reads_frames_maps_and_refs() {
		let c = Compiled::new(keyed(0));
		assert_eq!(PoseOut::f0(&c), 0);
		assert_eq!(PoseOut::frame_count(&c), 12.0);
		let a = PoseOut::frame(&c, 3).unwrap();
		assert!(Rc::ptr_eq(&a, &PoseOut::frame(&c, 3).unwrap()), "one Rc per solved frame");
		assert!(PoseOut::frame(&c, 12).is_none() && PoseOut::frame(&c, -1).is_none());
		assert_eq!(PoseOut::resolve_bone(&c, "LEFTHAND").as_deref(), Some("LeftHand"));
		assert!(!c.has_hold());
		assert!(PoseOut::objects_at(&c, 0, "cup").is_none(), "no tracks before a bake");
		// joint refs read the frame's pose
		let hand = PoseOut::ref_point(&c, 2, "joint:LeftHand", None).unwrap();
		assert_eq!(hand, a.p[c.sk().i("LeftHand")]);
		assert!(PoseOut::ref_point(&c, 2, "joint:Nope", None).is_none());
		assert!(PoseOut::ref_point(&c, 40, "joint:LeftHand", None).is_none());
		let now = State { p: a.p.iter().map(|p| [p[0] + 1.0, p[1], p[2]]).collect(), r: a.r.clone() };
		assert_eq!(PoseOut::ref_point(&c, 40, "joint:LeftHand", Some(&now)).unwrap()[0], hand[0] + 1.0);
		assert!(PoseOut::ref_point(&c, 2, "landmark:mouth", None).is_some());
		// the carry's span and in-hand frames, through PoseOut
		let cup = c.spec_value().get("objects").and_then(|o| o.get("cup")).unwrap().clone();
		assert_eq!(span_of(&c, &cup), (4.0, 8.0));
		assert!(in_hand_at(&cup, 5.0) && !in_hand_at(&cup, 9.0));
		assert_eq!(c.map_id(), 0);
		assert!(PoseOut::time_map(&c).is_none());
		*c.out.time_map.borrow_mut() = Some(Rc::new(TimeMap { passes: vec![vec![Piece { cuts: vec![0.0, 11.0], t: vec![0.0, 22.0], stretch: 2.0 }]] }));
		let m = PoseOut::time_map(&c).unwrap();
		assert_eq!(m(4.0), 8.0);
		assert_ne!(c.map_id(), 0);
		// spanOf maps grab and release through the retime
		assert_eq!(span_of(&c, &cup), (8.0, 16.0));
	}
}
