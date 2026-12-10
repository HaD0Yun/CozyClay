//! compiler/seam `HoldHook` for `HeldKeys`: object_keys::HoldHook (holdHook) on the running compile (group seam-env).
use std::cell::Cell;
use std::rc::Rc;

use super::keys::{solve_at, At, KeysView};
use crate::v3::compiler::compile::{Out, Solved};
use crate::v3::compiler::hold::Held;
use crate::v3::compiler::pose::{Chans, Res};
use crate::v3::compiler::skeleton::State;
use crate::v3::object_keys::{hold_hook, HoldHook};

/// The hold hook a compile keeps in out.ctx.hold: object-keys.js holdHook over a view of that compile.
pub struct HeldKeys {
	at: At,
	hook: HoldHook<KeysView>,
}

impl HeldKeys {
	/// holdHook(ctx, out, solvePlain, solveLed): None when no carry of out's spec has keys.
	pub fn of(out: &Out) -> Option<HeldKeys> {
		let at: At = Rc::new(Cell::new(std::ptr::null()));
		let hook = hold_hook(KeysView::new(out, at.clone()))?;
		Some(HeldKeys { at, hook })
	}
	/// The object_keys hook itself (entry, attach, attachAt, grips and the rest of its members), read on `out`.
	pub fn with<T>(&self, out: &Out, run: impl FnOnce(&HoldHook<KeysView>) -> T) -> T {
		let _on = On::new(&self.at, out);
		run(&self.hook)
	}
}

/// Points the view at the `Out` of the call for its length, and back at the one before after it (a hook call solves
/// frames, which call the hook again on the same compile).
struct On<'a> {
	at: &'a Cell<*const Out>,
	before: *const Out,
}
impl<'a> On<'a> {
	fn new(at: &'a Cell<*const Out>, out: &Out) -> On<'a> {
		On { at, before: at.replace(out as *const Out) }
	}
}
impl Drop for On<'_> {
	fn drop(&mut self) {
		self.at.set(self.before);
	}
}

impl crate::v3::compiler::seam::HoldHook for HeldKeys {
	fn lead(&self, out: &Out, k: &str, f: f64, s: &State, c: &Chans) -> Res<Option<Held>> {
		self.with(out, |h| h.lead(k, f, Some(s), Some(c)))
	}
	fn attaching(&self, id: &str) -> bool {
		self.hook.attaching(id)
	}
	fn span(&self, out: &Out, key: &str) -> Res<(f64, f64)> {
		Ok(self.with(out, |h| h.span(key)))
	}
	fn first_key(&self, out: &Out, key: &str) -> Res<f64> {
		Ok(self.with(out, |h| h.first_key(key)))
	}
	/// hold.plainFrame = solvePlain: frame g solved without the keys.
	fn plain_frame(&self, out: &Out, g: f64) -> Res<Option<Rc<Solved>>> {
		Ok(Some(Rc::new(solve_at(out, g, false)?)))
	}
	fn as_any(&self) -> Option<&dyn std::any::Any> {
		Some(self)
	}
}

/// object-keys.js holdHook's own members (entry, attachAt, grips, curveIn) read through out.ctx.hold: run on the hook,
/// or None when the compile keeps no hook (no carry of its spec has keys).
pub fn with_held<T>(out: &Out, run: impl FnOnce(&HoldHook<KeysView>) -> T) -> Option<T> {
	// the hook is taken out of the cell first: its members solve frames, which read out.ctx.hold again
	let hook = out.ctx.hold.borrow().clone()?;
	let keys = hook.as_any()?.downcast_ref::<HeldKeys>()?;
	Some(keys.with(out, run))
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::js::parse;
	use crate::v3::bound::Ports;
	use crate::v3::compiler::compile::{compile_motion, CompileOpts};
	use crate::v3::compiler::seam::{install, HoldHook as _};
	use crate::v3::compiler::skeleton::{create_skeleton_text, shipped_rig};

	#[test]
	fn the_hook_reads_the_keyed_carry_on_the_running_compile() {
		install(Rc::new(Ports));
		let plain = parse(r#"{"schema":"cozyclay.motion-spec.v1","fps":24,"frames":30,"fix":false,"keys":[{"f":0,"set":{"root":[0,1.0,0],"foot_l":[0.1,0.087,0],"foot_r":[-0.1,0.087,0],"yaw":0}},{"f":29,"set":{"yaw":20}}]}"#).unwrap();
		let sk = Rc::new(create_skeleton_text(shipped_rig("x-bot-tpose").unwrap()).unwrap());
		let mut out = compile_motion(&plain, sk, &parse(r#"{"objects":{}}"#).unwrap(), CompileOpts { fixes: false, ..Default::default() }).unwrap();
		// no carry has keys: no hook
		assert!(HeldKeys::of(&out).is_none());
		// the hook of a spec whose carry has keys, read on this compile
		let keyed = parse(r#"{"schema":"cozyclay.motion-spec.v1","fps":24,"frames":30,"fix":false,"props":{"p":{"hand":"r","origin":["RightHandMiddle1"]}},"objects":{"cup":{"prop":"p","grab":5,"release":20,"keys":[{"f":15,"pos":[0,1,0.3]},{"f":8,"pos":[0,1.1,0.3]}]}}}"#).unwrap();
		let was = std::mem::replace(&mut out.ctx.spec, keyed);
		let hook = HeldKeys::of(&out).expect("a keyed carry has a hook");
		out.ctx.spec = was;
		assert_eq!(hook.span(&out, "cup").unwrap(), (5.0, 20.0));
		assert_eq!(hook.first_key(&out, "cup").unwrap(), 8.0);
		assert!(!hook.attaching("cup"));
		// plainFrame(g): frame g solved without the keys, as the compile solved it
		let fr = hook.plain_frame(&out, 12.0).unwrap().unwrap();
		assert_eq!(fr.s, out.frame(12).unwrap().s);
		// the view is pointed back at nothing after each call
		assert!(hook.at.get().is_null());
	}
}
