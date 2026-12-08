//! Port of `src/motion/pose-key-door.js` (32 lines at 7ce50923), lane pose-take: Pose mode's other doors to a key (the
//! Sequencer key bar owns keying): a press on the Body lane's empty track keys the pose on screen at the frame pressed,
//! and the onion-skin toggle for the keyed poses. The key bar registers its keyer while Pose mode is on; the timeline
//! calls it without knowing the motion owner. A small external store, one per thread (the page's one).
use crate::trace::{self, Call, Res, TVal};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

type Keyer = Rc<dyn Fn(f64)>;
type Listener = Rc<dyn Fn()>;

thread_local! {
	static KEYER: RefCell<Option<(u64, Keyer)>> = const { RefCell::new(None) };
	static NEXT: Cell<u64> = const { Cell::new(1) };
	static GHOSTS: Cell<bool> = const { Cell::new(true) };
	static LISTENERS: RefCell<Vec<(u64, Listener)>> = const { RefCell::new(Vec::new()) };
}

fn next_id() -> u64 {
	NEXT.with(|n| {
		let id = n.get();
		n.set(id + 1);
		id
	})
}

/// `registerPoseKeyer(fn)`: fn(frame) keys the pose on screen at `frame`. Returns the unregister (which drops the
/// keyer only while it is still this one).
pub fn register_pose_keyer(keyer: Keyer) -> impl Fn() {
	let id = next_id();
	KEYER.with(|k| *k.borrow_mut() = Some((id, keyer)));
	move || {
		KEYER.with(|k| {
			let mut k = k.borrow_mut();
			if k.as_ref().is_some_and(|(i, _)| *i == id) {
				*k = None;
			}
		})
	}
}

/// A pointerdown on the Body lane, as the lane hands it over.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LanePress {
	pub button: f64,
	/// `event.target === event.currentTarget`: the press is on the empty track (not on a key or a band).
	pub on_track: bool,
	pub default_prevented: bool,
	pub propagation_stopped: bool,
}

/// `ikLanePress(event, frame)`: a left press on the empty track keys there (when a keyer is registered).
pub fn ik_lane_press(event: &mut LanePress, frame: f64) {
	let keyer = KEYER.with(|k| k.borrow().as_ref().map(|(_, f)| f.clone()));
	let Some(keyer) = keyer else { return };
	if event.button != 0.0 || !event.on_track {
		return;
	}
	event.default_prevented = true;
	event.propagation_stopped = true;
	keyer(frame);
}

/// Whether the keyed poses' ghosts show (a viewer setting, never saved, never undone; on by default).
pub fn pose_ghosts_on() -> bool {
	GHOSTS.with(Cell::get)
}

/// `setPoseGhosts(value)`: the listeners hear a change.
pub fn set_pose_ghosts(value: bool) {
	if GHOSTS.with(Cell::get) == value {
		return;
	}
	GHOSTS.with(|g| g.set(value));
	let listeners: Vec<Listener> = LISTENERS.with(|l| l.borrow().iter().map(|(_, f)| f.clone()).collect());
	for listener in listeners {
		listener();
	}
}

/// `usePoseGhosts`'s store: subscribe a listener; the answer unsubscribes it. Read the value with `pose_ghosts_on`.
pub fn subscribe_pose_ghosts(listener: Listener) -> impl Fn() {
	let id = next_id();
	LISTENERS.with(|l| l.borrow_mut().push((id, listener)));
	move || LISTENERS.with(|l| l.borrow_mut().retain(|(i, _)| *i != id))
}

/// `usePoseGhosts()`: the current value (the page re-reads it when a subscribed listener hears a change).
pub fn use_pose_ghosts() -> TVal {
	TVal::Bool(pose_ghosts_on())
}

/// A traced React pointer event as a lane press. The trace writes a DOM node as its kind only, so the target is the
/// current target exactly when the two decode to the same value.
fn press_of(event: &TVal) -> LanePress {
	LanePress { button: event.get("button").num(), on_track: event.get("target") == event.get("currentTarget"), default_prevented: event.get("defaultPrevented").truthy(), propagation_stopped: false }
}

/// The trace adapters: each runs one function on a recorded call (src/trace.rs).
pub const ADAPTERS: &[(&str, trace::Adapter)] = &[
	("registerPoseKeyer", |_c: &mut Call| -> Res<TVal> {
		let unregister = register_pose_keyer(Rc::new(|_| {}));
		let _ = unregister;
		Ok(TVal::Fn(String::new()))
	}),
	("ikLanePress", |c: &mut Call| -> Res<TVal> {
		// the Studio registers its keyer while Pose mode is on, where every traced press came from
		let _keep = register_pose_keyer(Rc::new(|_| {}));
		let mut press = press_of(c.arg(0));
		ik_lane_press(&mut press, trace::num(c.arg(1)));
		if let Some(TVal::Inst(_, fields)) = c.args.get_mut(0) {
			for (k, v) in fields.iter_mut() {
				match k.as_str() {
					"defaultPrevented" if press.default_prevented => *v = TVal::Bool(true),
					"isDefaultPrevented" if press.default_prevented => *v = TVal::Fn("functionThatReturnsTrue".into()),
					"isPropagationStopped" if press.propagation_stopped => *v = TVal::Fn("functionThatReturnsTrue".into()),
					// the event's window carries the editor's state, which the keyer (the key bar's keying, another
					// module) changes: not this module's to answer, so left out of the comparison
					"view" => *v = TVal::Cut,
					_ => {}
				}
			}
		}
		Ok(TVal::Undef)
	}),
	("setPoseGhosts", |c: &mut Call| -> Res<TVal> {
		set_pose_ghosts(c.arg(0).truthy());
		Ok(TVal::Undef)
	}),
];
