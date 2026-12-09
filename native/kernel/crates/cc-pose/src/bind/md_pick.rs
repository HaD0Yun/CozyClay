//! The object range pins' rebuild on the kernel (md-pick): domains/motion.js useMotion's effect that runs after the
//! active character's take or the active character changed. Pins on an object that is gone lose their keys; every
//! other object pin is baked again on the object as it stands now, into the live IK state only (the projection: no
//! edit, no undo entry). Each bake starts from the saved layer and replaces the live state, so a pin on a gone object
//! that comes before a baked pin gets its saved keys back, as in the Studio. The kernel runs the motion domain's port
//! of that effect (`Controller::rebuild_object_pins`) on the page's document and answers the live IK state it left,
//! in the saved form (motion-intent-codec.js), for the page's live state (src/kernel/pose-pick.js). The pose pick over
//! a take needs no new kernel code: the page runs it as the motion bus command `ik.applyPose`.
use super::session::{motion_of, Outcome, RunOptions};
use crate::m::domains_motion::{js, Motion, ProtocolError};
use crate::m::domains_motion_motion_intent_codec as codec;
use crate::trace::TVal;
use cc_doc::json::Value;

fn refused(e: &ProtocolError) -> Value {
	Value::obj(vec![("ok", Value::Bool(false)), ("code", Value::str(&e.code)), ("message", Value::str(&e.message)), ("output", Value::Null)])
}

/// The live IK state of the active character in the saved form: `keys`, `pins`, `pinResiduals` (the codec's rows),
/// `tracked` (the track ids), and `reset`: a pin baked into the projection assigned the domain's whole range pin state
/// (createIkState's empty chains, targets and plants included: domains/motion.js bakeRangePin's
/// `Object.assign(live, state)`), so the page assigns a fresh IK state before these fields.
fn live_state(m: &mut Motion) -> Value {
	let live = m.domain.live_ik();
	let tracked = match live.get("tracked") {
		TVal::Set(items) => Value::Arr(items.iter().map(js::to_json).collect()),
		_ => Value::Arr(Vec::new()),
	};
	Value::obj(vec![
		("keys", js::to_json(&codec::encode_motion_keys(live.get("keys")))),
		("pins", js::to_json(&codec::encode_range_pins(live.get("pins")))),
		("pinResiduals", js::to_json(&codec::encode_range_pin_residuals(live.get("pinResiduals")))),
		("tracked", tracked),
		("reset", Value::Bool(!live.get("chains").truthy())),
	])
}

/// `pose { rebuildPins: true, active, frame }`: the object range pins' rebuild of the active character on the
/// project document `root`. Edits nothing (the outcome carries no document); the receipt's `output.live` is the live
/// IK state it left (`live_state`).
pub fn rebuild_pins(root: &Value, opts: &RunOptions) -> Outcome {
	let none = |receipt| Outcome { receipt, root: None, changed: Vec::new() };
	let mut m = match motion_of(root, opts) {
		Ok(m) => m,
		Err(e) => return none(refused(&e)),
	};
	let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
		// App resolves the active rig's chains whenever it shows one (setIkChains), in Pose mode or not
		if !m.ctl.ik_chains.truthy() {
			m.ctl.ik_chains = m.domain.live_ik().get("chains").clone();
		}
		m.rebuild_object_pins();
		live_state(&mut m)
	}));
	match ran {
		Ok(live) => none(Value::obj(vec![("ok", Value::Bool(true)), ("code", Value::Null), ("message", Value::Null), ("output", Value::obj(vec![("live", live)]))])),
		Err(p) => {
			let text = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "the port stopped".to_string());
			none(refused(&ProtocolError::new("NOT_BOUND", text)))
		}
	}
}
