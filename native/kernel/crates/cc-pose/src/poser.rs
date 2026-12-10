//! Auto Pose's handle table for the Pose Details panel: the handle set of `src/poser/handles.js` and the tolerance
//! bounds of `src/poser/ui/handle-state.js`, read by `poser.handles` of the viewport module. The input builder of the
//! same files (effector lists, floor shift, network inputs, the sends of one drag, handle state) had no page caller
//! and was removed; the JS it was ported from can be read at commit 6926e9952f099847046a7478b5f5ad2ea05e84b1. What
//! the network's answer becomes on the rig is `m/poser_ui_rig_bridge.rs`.

/// What a handle can send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Send {
	Position,
	Rotation,
	LookAt,
}

/// A handle: its id, its joint, what it can send, whether it is on when the tool opens and held by default.
pub struct Handle {
	pub id: &'static str,
	pub joint: i64,
	pub sends: &'static [Send],
	pub start: bool,
	pub held: bool,
}

const PR: &[Send] = &[Send::Position, Send::Rotation];
const R: &[Send] = &[Send::Rotation];
const fn h(id: &'static str, joint: i64, sends: &'static [Send], start: bool, held: bool) -> Handle {
	Handle { id, joint, sends, start, held }
}

/// handles.js HANDLES.
pub const HANDLES: [Handle; 20] = [
	h("body", 0, &[], false, false),
	h("hips", 0, PR, true, false),
	h("spineLow", 1, R, false, false),
	h("spineMid", 2, R, false, false),
	h("chest", 3, PR, false, false),
	h("neck", 4, PR, false, false),
	h("head", 6, PR, false, false),
	h("lookAt", 6, &[Send::LookAt, Send::Rotation], true, false),
	h("leftShoulder", 10, R, false, false),
	h("rightShoulder", 16, R, false, false),
	h("leftHand", 13, PR, true, false),
	h("rightHand", 19, PR, true, false),
	h("leftElbow", 12, PR, false, false),
	h("rightElbow", 18, PR, false, false),
	h("leftFoot", 24, PR, true, true),
	h("rightFoot", 28, PR, true, true),
	h("leftKnee", 23, PR, false, false),
	h("rightKnee", 27, PR, false, false),
	h("leftToes", 25, PR, false, true),
	h("rightToes", 29, PR, false, true),
];

pub fn handle(id: &str) -> Option<&'static Handle> {
	HANDLES.iter().find(|h| h.id == id)
}

pub const TOLERANCE_MIN: f64 = 0.001;
pub const TOLERANCE_MAX: f64 = 0.5;

/// Whether the handle can be dragged to a point (it sends a position or a look-at point).
pub fn can_move(id: &str) -> bool {
	handle(id).is_some_and(|h| h.sends.iter().any(|k| *k == Send::Position || *k == Send::LookAt))
}

/// Whether the handle can be turned (it sends a rotation).
pub fn can_turn(id: &str) -> bool {
	handle(id).is_some_and(|h| h.sends.contains(&Send::Rotation))
}

/// The handle table the Pose Details panel lists: `[{ id, joint, canMove, canTurn }]` (the whole-body mover left out),
/// and the tolerance bounds of its sliders.
pub fn panel_handles() -> cc_doc::json::Value {
	use cc_doc::json::Value;
	let rows = HANDLES
		.iter()
		.filter(|h| h.id != "body")
		.map(|h| Value::obj(vec![("id", Value::str(h.id)), ("joint", Value::Num(h.joint as f64)), ("canMove", Value::Bool(can_move(h.id))), ("canTurn", Value::Bool(can_turn(h.id)))]))
		.collect();
	Value::obj(vec![("handles", Value::Arr(rows)), ("toleranceMin", Value::Num(TOLERANCE_MIN)), ("toleranceMax", Value::Num(TOLERANCE_MAX))])
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn handle_table() {
		assert_eq!(HANDLES.len(), 20);
		assert!(!can_move("spineLow") && can_turn("spineLow") && can_move("lookAt") && !can_move("tail"));
		let v = panel_handles();
		let s = v.to_json();
		assert!(s.contains("\"toleranceMin\":0.001") && s.contains("\"toleranceMax\":0.5"));
		assert!(!s.contains("\"body\""));
		assert!(s.contains("{\"id\":\"lookAt\",\"joint\":6,\"canMove\":true,\"canTurn\":true}"));
	}
}
