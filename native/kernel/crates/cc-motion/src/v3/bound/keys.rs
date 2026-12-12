//! object_keys `KeysHost` for `KeysView` and `SecondGripView` for `HeldGrip` (group seam-env).
//!
//! object-keys.js holdHook(ctx, out, solvePlain, solveLed) reads the running compile through `out` and `ctx`. The Rust
//! compile hands its `Out` to every hold-hook call (compiler/seam `HoldHook`), so the view keeps what does not change
//! during a compile (the skeleton, the spec and the scene as JSON data, the frame count) and reads the rest through the
//! `Out` of the call it is inside (`at`, set by bound/hold.rs for the length of each call).
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use cc_doc::json::Value;
use cc_pose::m::motion3_compiler_skeleton as ps;

use super::conv;
use super::env::with_compiled;
use super::Ports;
use crate::v3::compiler::channels::{channels_at, Baked};
use crate::v3::compiler::compile::{solve_frame, Out, Solved};
use crate::v3::compiler::hold::{Held, Pose3};
use crate::v3::compiler::math::V3;
use crate::v3::compiler::pose::{Ch, Chans, Res};
use crate::v3::compiler::seam::TimeMap;
use crate::v3::compiler::skeleton::{Skeleton, State};
use crate::v3::compiler::socket_grip::grasped_by;
use crate::v3::edit_lanes::Pose as EPose;
use crate::v3::fix::take::TimeMap as FixTimeMap;
use crate::v3::object_keys::{KeysHost, SecondGripView};
use crate::v3::object_pose::resting_at;
use crate::v3::seat::{seat_offset, SeatCache};
use crate::v3::second_hand::{grip_gate, second_grip, second_hold, SecondGrip};

/// The `Out` the hook is being called with (null between calls), shared by the hook and its view.
pub type At = Rc<Cell<*const Out>>;

/// holdHook's ctx, out, solvePlain and solveLed over the running compile.
pub struct KeysView {
	at: At,
	sk: Rc<Skeleton>,
	/// out.ctx.sk as cc-pose holds it (seat.js and second-hand.js read that one).
	pose_sk: Rc<ps::Skeleton>,
	spec: Value,
	scene: Value,
	frame_count: f64,
	/// seat.js's WeakMap on the scene: the seats found so far.
	seats: RefCell<SeatCache>,
	/// The time maps and bakes the hook has seen: held weakly, so no later one takes the address of one the hook's
	/// caches are keyed on (the identity of a JS object).
	maps: RefCell<Vec<Weak<dyn Any>>>,
	bakes: RefCell<Vec<Weak<Baked>>>,
}

impl KeysView {
	/// The view of compile `out` (its context as it stands when the hook is made: compile.js holdHook(ctx, out, ..)).
	pub fn new(out: &Out, at: At) -> KeysView {
		let sk = out.ctx.sk.clone();
		KeysView {
			at,
			pose_sk: Rc::new(conv::pose_skeleton(&sk)),
			sk,
			spec: conv::value_of(&out.ctx.spec),
			scene: conv::value_of(&out.ctx.scene),
			frame_count: out.frame_count as f64,
			seats: RefCell::new(SeatCache::default()),
			maps: RefCell::new(Vec::new()),
			bakes: RefCell::new(Vec::new()),
		}
	}
	fn out(&self) -> &Out {
		let p = self.at.get();
		assert!(!p.is_null(), "object keys: the hold hook's view was read outside a hook call");
		// SAFETY: `at` is set by bound/hold.rs to the `&Out` of the hook call on the stack for the length of that call
		// and restored after it; the view is read only from inside such a call.
		unsafe { &*p }
	}
	/// solveFrame(ctx, channelsAt(out.baked, f), f, lead).
	fn solve(&self, f: f64, lead: bool) -> Res<Solved> {
		solve_at(self.out(), f, lead)
	}
}

/// solveFrame(out.ctx, channelsAt(out.baked, f), f, lead): frame f solved (a frame that is no index reads NaN channels).
pub fn solve_at(out: &Out, f: f64, lead: bool) -> Res<Solved> {
	let i = if f >= 0.0 && f.fract() == 0.0 { f as usize } else { usize::MAX };
	let c = channels_at(&out.baked.borrow(), i);
	solve_frame(out, &c, f, lead)
}

/// out.timeMap(f). The fixes keep the retime's map as `fix::take::TimeMap` (or a plain function).
pub fn map_at(m: &TimeMap, f: f64) -> f64 {
	if let Some(t) = m.downcast_ref::<FixTimeMap>() {
		return t.at(f);
	}
	if let Some(g) = m.downcast_ref::<Box<dyn Fn(f64) -> f64>>() {
		return g(f);
	}
	panic!("out.timeMap holds neither a fix::take::TimeMap nor a Box<dyn Fn(f64) -> f64>")
}

fn pose3(p: &EPose) -> Pose3 {
	Pose3 { pos: p.pos, r: p.r }
}
fn epose(p: &Pose3) -> EPose {
	EPose { pos: p.pos, r: p.r }
}

impl KeysHost for KeysView {
	type C = Chans;
	type Grip = HeldGrip;
	fn sk(&self) -> &Rc<Skeleton> {
		&self.sk
	}
	fn spec(&self) -> &Value {
		&self.spec
	}
	fn scene(&self) -> &Value {
		&self.scene
	}
	fn frame_count(&self) -> f64 {
		self.frame_count
	}
	fn time_map(&self, f: f64) -> Option<f64> {
		self.out().time_map.borrow().as_ref().map(|m| map_at(m, f))
	}
	fn map_id(&self) -> usize {
		let m = self.out().time_map.borrow().clone();
		let Some(m) = m else { return 0 };
		let id = Rc::as_ptr(&m) as *const () as usize;
		let mut seen = self.maps.borrow_mut();
		if !seen.iter().any(|w| w.as_ptr() as *const () as usize == id) {
			seen.push(Rc::downgrade(&m));
		}
		id
	}
	fn baked_id(&self) -> usize {
		let b = self.out().baked.borrow().clone();
		let id = Rc::as_ptr(&b) as usize;
		let mut seen = self.bakes.borrow_mut();
		if !seen.iter().any(|w| w.as_ptr() as usize == id) {
			seen.push(Rc::downgrade(&b));
		}
		id
	}
	fn baked(&self, ch: &str, f: f64) -> Option<f64> {
		self.out().weight_at(ch, f)
	}
	fn solve_plain(&self, f: f64) -> Res<Rc<State>> {
		Ok(Rc::new(self.solve(f, false)?.s))
	}
	fn solve_led(&self, f: f64) -> Res<(Rc<State>, Rc<Chans>)> {
		let fr = self.solve(f, true)?;
		Ok((Rc::new(fr.s), Rc::new(fr.c)))
	}
	fn resting_at(&self, id: &str, f: f64) -> Res<Option<Pose3>> {
		Ok(with_compiled(self.out(), |c| resting_at(c, id, f)))
	}
	fn seat_offset(&self, id: &str, o: &Value, offset: &Pose3) -> Pose3 {
		// taken for the call (a seat found inside it, were one, is kept by the outer call's put back)
		let mut cache = self.seats.take();
		let p = seat_offset(&Ports, &mut cache, &self.pose_sk, &self.spec, &self.scene, id, o, &epose(offset));
		*self.seats.borrow_mut() = cache;
		pose3(&p)
	}
	fn grasped_by(&self, id: &str, k: &str) -> bool {
		let out = self.out();
		grasped_by(&out.ctx.spec, &out.ctx.scene, id, k)
	}
	fn second_grip(&self, id: &str, s: &State, c: &Chans, axis: V3) -> Option<HeldGrip> {
		HeldGrip::new(self.pose_sk.clone(), &self.spec, id, s, c, axis)
	}
	fn second_hold(&self, grip: &HeldGrip, w: f64, roll: f64, gate: f64, pole: V3) -> Held {
		let h = second_hold(grip.grip(), w, roll, gate, pole);
		let measured = grip.0.clone();
		Held {
			w: h.w,
			palm: pose3(&h.palm),
			measure: Box::new(move |s2: &State| pose3(&measured.grip.measure(&conv::pose_state(s2)))),
			pole: Some(h.pole),
			second: Some(h.second),
			pin: Some(h.pin.to_string()),
			comfort: false,
		}
	}
}

static PORTS: Ports = Ports;

/// What a `SecondGrip` borrows, owned: the grip is declared first so it is dropped before the skeleton and the pose it
/// points into (both on the heap, so they do not move with the struct).
struct GripParts {
	grip: SecondGrip<'static, Ports>,
	_s: Box<ps::State>,
	_sk: Rc<ps::Skeleton>,
}

/// second-hand.js secondGrip's answer, owned (shared with the hold's `measure`, which is the grip's own method).
pub struct HeldGrip(Rc<GripParts>);

impl HeldGrip {
	/// secondGrip(sk, spec, id, s, c, axis).
	pub fn new(sk: Rc<ps::Skeleton>, spec: &Value, id: &str, s: &State, c: &Chans, axis: V3) -> Option<HeldGrip> {
		let state = Box::new(conv::pose_state(s));
		// SAFETY: both point into heap data `GripParts` owns and keeps unmoved for as long as the grip that borrows them
		// (the grip is dropped first); the 'static lifetime never leaves this type (the methods reborrow it shorter).
		let sk_ref: &'static ps::Skeleton = unsafe { &*Rc::as_ptr(&sk) };
		let s_ref: &'static ps::State = unsafe { &*(&*state as *const ps::State) };
		// c[`w_${name}_l`]: a number, a channel that is no number reads NaN, a missing one undefined
		let ch = |k: &str| match c.get(k) {
			None => None,
			Some(Ch::Num(x)) => Some(*x),
			Some(_) => Some(f64::NAN),
		};
		let grip = second_grip(&PORTS, sk_ref, spec, id, s_ref, &ch, axis)?;
		Some(HeldGrip(Rc::new(GripParts { grip, _s: state, _sk: sk })))
	}
	fn grip(&self) -> &SecondGrip<'_, Ports> {
		&self.0.grip
	}
}

impl SecondGripView for HeldGrip {
	fn cost(&self, r: f64) -> f64 {
		self.grip().cost(r)
	}
	fn point(&self, r: f64) -> V3 {
		self.grip().point(r)
	}
	fn softmin(&self) -> f64 {
		self.grip().softmin()
	}
	fn gate(&self, roll: f64) -> f64 {
		grip_gate(self.grip(), roll)
	}
	fn arm_best(&self, roll: f64) -> (f64, V3) {
		let arm = self.grip().arm(roll);
		(arm.best_th, arm.best_pole)
	}
	fn arm_at(&self, roll: f64, th: f64) -> (f64, V3, V3) {
		let (pv, elbow, cost) = self.grip().arm(roll).at(th);
		(cost, elbow, pv)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::js::parse;
	use crate::v3::compiler::compile::{compile_motion, CompileOpts};
	use crate::v3::compiler::seam::install;
	use crate::v3::compiler::skeleton::{create_skeleton_text, shipped_rig};

	#[test]
	fn the_view_reads_the_compile_it_is_pointed_at() {
		install(Rc::new(Ports));
		let spec = parse(r#"{"schema":"cozyclay.motion-spec.v1","fps":24,"frames":20,"fix":false,"keys":[{"f":0,"set":{"root":[0,1.0,0],"foot_l":[0.1,0.087,0],"foot_r":[-0.1,0.087,0],"yaw":0}},{"f":19,"set":{"yaw":30,"armw_l":0}}]}"#).unwrap();
		let sk = Rc::new(create_skeleton_text(shipped_rig("x-bot-tpose").unwrap()).unwrap());
		let out = compile_motion(&spec, sk.clone(), &parse(r#"{"objects":{}}"#).unwrap(), CompileOpts { fixes: false, ..Default::default() }).unwrap();
		let at: At = Rc::new(Cell::new(&out as *const Out));
		let view = KeysView::new(&out, at.clone());
		assert!(Rc::ptr_eq(view.sk(), &sk));
		assert_eq!(view.frame_count(), 20.0);
		assert_eq!(get_num(view.spec(), "fps"), 24.0);
		assert_eq!(view.time_map(3.0), None);
		assert_eq!(view.map_id(), 0);
		assert_eq!(view.baked_id(), view.baked_id());
		assert_eq!(view.baked("yaw", 19.0), Some(30.0));
		assert_eq!(view.baked("yaw", 1.5), None);
		// solvePlain(f) and solveLed(f): with no keyed carry both are the frame the compile solved
		assert_eq!(*view.solve_plain(7.0).unwrap(), out.frame(7).unwrap().s);
		let (s, c) = view.solve_led(7.0).unwrap();
		assert_eq!(*s, out.frame(7).unwrap().s);
		assert_eq!(c.raw("yaw"), out.frame(7).unwrap().c.raw("yaw"));
		// no carry, no grab: socket-grip.js graspedBy
		assert!(!view.grasped_by("cup", "r"));
		// a carry the left hand holds is no second grip (second-hand.js: only a right-hand carry has one)
		let left = cc_doc::json::parse(r#"{"props":{"p":{"hand":"l"}},"objects":{"cup":{"prop":"p"}}}"#).unwrap();
		assert!(HeldGrip::new(view.pose_sk.clone(), &left, "cup", &out.frame(7).unwrap().s, &c, [0.0, 1.0, 0.0]).is_none());
		at.set(std::ptr::null());
	}

	fn get_num(v: &Value, k: &str) -> f64 {
		crate::v3::edit_vals::get(v, k).as_f64().unwrap()
	}

	#[test]
	fn time_maps_are_read_as_the_fixes_keep_them() {
		let m: TimeMap = Rc::new(FixTimeMap::default());
		assert_eq!(map_at(&m, 4.5), 4.5);
		let g: TimeMap = Rc::new(Box::new(|f: f64| 2.0 * f) as Box<dyn Fn(f64) -> f64>);
		assert_eq!(map_at(&g, 4.5), 9.0);
	}
}
