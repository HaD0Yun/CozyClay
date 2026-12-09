//! Port of the navigation pointer lock of controls.jsx `FlyControls` (lane page-modes): a held fly, pan or orbit asks
//! for the pointer lock so the cursor stays where the press began; at most two requests per hold (the press, and one
//! retry on the first move after a denial); a capture lost while a lock is pending or held is ignored; a lock granted
//! after the hold ended is handed straight back; the lock going ends the hold; Escape during a hold (or a pending or
//! held lock) ends it and keeps the App's own Escape from seeing it. The JS is the specification.
//!
//! `NavLock` is the listeners' own state (`lockPending`, `lockAttempts`); the hold itself (`gesture.current`) is the
//! session's (controls.rs) and comes in as `held`, the browser's lock as `locked`. Each function answers what the JS
//! listener does to the page: ask for the lock, give it back, end the hold, stop the event.
//!
//! `run_steps` drives the listeners with a small model of the hold and of the browser's lock (the measure's form,
//! tools/oracle/bind/modes-record.mjs runs the JS component over the same steps).
use cc_doc::json::Value;

/// What a listener asked of the page.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LockOut {
	/// `element.requestPointerLock()`.
	pub request: bool,
	/// `document.exitPointerLock()`.
	pub exit: bool,
	/// `endGesture()`: the hold ends.
	pub end: bool,
	/// `e.stopPropagation()` (Escape).
	pub stop: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NavLock {
	/// `lockPending`: a lock was requested and neither granted nor failed yet.
	pub pending: bool,
	/// `lockAttempts`: lock requests made during this hold.
	pub attempts: u32,
}

/// A pointer the JS asks no lock for (`pointerType` touch or pen).
pub fn lockless(pointer_type: &str) -> bool {
	pointer_type == "touch" || pointer_type == "pen"
}

impl NavLock {
	/// `requestNavLock()`: true when a request is made (the page makes it; a synchronous throw is `refused`).
	pub fn request(&mut self, locked: bool) -> bool {
		if self.pending || locked || self.attempts >= 2 {
			return false;
		}
		self.attempts += 1;
		self.pending = true;
		true
	}

	/// The request threw, or its promise was rejected: `lockPending = false`.
	pub fn refused(&mut self) {
		self.pending = false;
	}

	/// `releaseNavLock()`: true when the lock is given back (`exitPointerLock`).
	pub fn release(&mut self, locked: bool) -> bool {
		self.pending = false;
		locked
	}

	/// `onPointerDown` that started a hold: the count restarts and the press asks for the lock.
	pub fn pressed(&mut self, pointer_type: &str, locked: bool) -> LockOut {
		self.attempts = 0;
		LockOut { request: !lockless(pointer_type) && self.request(locked), ..Default::default() }
	}

	/// `onPointerMove` during a hold: the retry after a denial.
	pub fn moved(&mut self, held: bool, pointer_type: &str, locked: bool) -> LockOut {
		if !held || locked || self.pending || lockless(pointer_type) {
			return LockOut::default();
		}
		LockOut { request: self.request(locked), ..Default::default() }
	}

	/// The hold ended (`endGesture` past its checks): the lock is released.
	pub fn ended(&mut self, locked: bool) -> LockOut {
		LockOut { exit: self.release(locked), end: true, ..Default::default() }
	}

	/// `lostpointercapture`: ignored while a lock is pending or held during a hold; otherwise the hold ends (when the
	/// pointer is the hold's: the caller checks).
	pub fn lost_capture(&mut self, held: bool, locked: bool) -> LockOut {
		if !held || self.pending || locked {
			return LockOut::default();
		}
		self.ended(locked)
	}

	/// `pointerlockchange`.
	pub fn lock_changed(&mut self, held: bool, locked: bool) -> LockOut {
		self.pending = false;
		if locked {
			return LockOut { exit: !held, ..Default::default() };
		}
		if held {
			return self.ended(locked);
		}
		LockOut::default()
	}

	/// `pointerlockerror`.
	pub fn lock_error(&mut self) {
		self.pending = false;
	}

	/// `onEscapeCapture` (window, capture phase) for an Escape key.
	pub fn escape(&mut self, held: bool, locked: bool) -> LockOut {
		if !locked && !self.pending && !held {
			return LockOut::default();
		}
		let out = if held { self.ended(locked) } else { LockOut::default() };
		LockOut { stop: true, ..out }
	}

	/// The listeners removed (the controls disabled or unmounted): a lock they own is released.
	pub fn unmounted(&mut self, held: bool, locked: bool) -> LockOut {
		let owned = held || self.pending;
		LockOut { exit: owned && self.release(locked), ..Default::default() }
	}
}

pub fn out_value(o: &LockOut) -> Value {
	Value::obj(vec![("request", Value::Bool(o.request)), ("exit", Value::Bool(o.exit)), ("end", Value::Bool(o.end)), ("stop", Value::Bool(o.stop))])
}

/// The hold FlyControls keeps, as far as the lock reads it: `{ pointerId, button }`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Hold {
	pointer_id: i64,
	button: i64,
}

/// The listeners over a list of steps, with the browser's lock modelled: `{ op: "down", button, alt, pointerType,
/// pointerId }`, `move { pointerType }`, `up { button, pointerId }`, `cancel { pointerId }`, `lost { pointerId }`,
/// `grant` (the asked lock is given: pointerlockchange), `error` (pointerlockerror), `reject` (the request's promise
/// fails), `unlock` (the lock goes: pointerlockchange), `escape`, `blur`, `throwNext` (the next request throws),
/// `unmount`. Answers one row per step: `{ request, exit, held, stop }` (the counts of requests and exits in the
/// step) and the step's own lock afterwards (`locked`).
pub fn run_steps(steps: &[Value]) -> Value {
	let mut lock = NavLock::default();
	let mut hold: Option<Hold> = None;
	let (mut locked, mut asked, mut throw_next, mut mounted) = (false, false, false, true);
	let mut rows = Vec::new();
	for step in steps {
		let op = step.get("op").and_then(Value::as_str).unwrap_or("");
		let int = |k: &str| step.get(k).and_then(Value::as_f64).map(|v| v as i64);
		let pointer_type = step.get("pointerType").and_then(Value::as_str).unwrap_or("mouse").to_string();
		let (mut requests, mut exits, mut stop) = (0, 0, false);
		let mut apply = |o: LockOut, locked: &mut bool, asked: &mut bool, lock: &mut NavLock, throw_next: &mut bool| {
			if o.request {
				if *throw_next {
					*throw_next = false;
					lock.refused();
				} else {
					*asked = true;
				}
				requests += 1;
			}
			if o.exit {
				exits += 1;
				*locked = false;
			}
			stop |= o.stop;
		};
		if mounted {
			match op {
				"down" => {
					let button = int("button").unwrap_or(0);
					let alt = step.get("alt").and_then(Value::as_bool).unwrap_or(false);
					let navigates = button == 2 || button == 1 || (button == 0 && alt);
					if hold.is_none() && navigates {
						hold = Some(Hold { pointer_id: int("pointerId").unwrap_or(1), button });
						let o = lock.pressed(&pointer_type, locked);
						apply(o, &mut locked, &mut asked, &mut lock, &mut throw_next);
					}
				}
				"move" => {
					let o = lock.moved(hold.is_some(), &pointer_type, locked);
					apply(o, &mut locked, &mut asked, &mut lock, &mut throw_next);
				}
				"up" | "cancel" | "lost" => {
					let id = int("pointerId").unwrap_or(1);
					// the element's listener, then the window's (pointerup, pointercancel)
					let times = if op == "lost" { 1 } else { 2 };
					for _ in 0..times {
						let Some(h) = hold else { break };
						if h.pointer_id != id || (op == "up" && int("button").unwrap_or(0) != h.button) {
							continue;
						}
						let o = if op == "lost" { lock.lost_capture(true, locked) } else { lock.ended(locked) };
						if o.end {
							hold = None;
						}
						apply(o, &mut locked, &mut asked, &mut lock, &mut throw_next);
					}
				}
				"grant" | "unlock" => {
					if op == "grant" {
						if !asked {
							rows.push(Value::Null);
							continue;
						}
						asked = false;
						locked = true;
					} else {
						locked = false;
					}
					let o = lock.lock_changed(hold.is_some(), locked);
					if o.end {
						hold = None;
					}
					apply(o, &mut locked, &mut asked, &mut lock, &mut throw_next);
				}
				"error" => {
					asked = false;
					lock.lock_error();
				}
				"reject" => {
					asked = false;
					lock.refused();
				}
				"escape" => {
					let o = lock.escape(hold.is_some(), locked);
					if o.end {
						hold = None;
					}
					apply(o, &mut locked, &mut asked, &mut lock, &mut throw_next);
				}
				"blur" => {
					if hold.is_some() {
						hold = None;
						let o = lock.ended(locked);
						apply(o, &mut locked, &mut asked, &mut lock, &mut throw_next);
					}
				}
				"throwNext" => throw_next = true,
				"unmount" => {
					let o = lock.unmounted(hold.is_some(), locked);
					hold = None;
					mounted = false;
					apply(o, &mut locked, &mut asked, &mut lock, &mut throw_next);
				}
				_ => {}
			}
		} else if op == "grant" || op == "unlock" {
			// nothing listens; the browser's lock still changes
			if op == "grant" && asked {
				asked = false;
				locked = true;
			} else if op == "unlock" {
				locked = false;
			}
		}
		rows.push(Value::obj(vec![
			("request", Value::Num(requests as f64)),
			("exit", Value::Num(exits as f64)),
			("held", Value::Bool(hold.is_some())),
			("stop", Value::Bool(stop)),
			("locked", Value::Bool(locked)),
		]));
	}
	Value::Arr(rows)
}
